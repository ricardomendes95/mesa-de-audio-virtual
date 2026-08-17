//! Motor de mixagem.
//!
//! Design (ver docs/context/DECISIONS.md): `cpal::Stream` nao e `Send` no
//! Windows (streams WASAPI sao afins a thread/COM). Por isso os streams de
//! verdade vivem inteiramente dentro de uma thread dedicada (`audio_thread`,
//! nao-async), que e a unica a criar/derrubar dispositivos. O restante do
//! programa (IPC assincrono via tokio) enxerga apenas o `Mixer`
//! (Mutex/atomics, tudo Send+Sync) para leitura/escrita de gain, mute e
//! meters, e um canal de comandos (`AudioCommand`) para as poucas operacoes
//! que exigem abrir/fechar streams (criar canal, remover canal, trocar
//! saida) -- essas sao roteadas para a thread de audio e respondidas via
//! `oneshot`.
//!
//! Outras limitacoes conhecidas do estagio atual:
//! - Sem resample: assume que todos os dispositivos usam a mesma sample
//!   rate da saida (tipicamente 48kHz via WASAPI shared mode no Windows).
//! - Apenas amostras F32.
//! - Gain digital funciona tambem como fader por enquanto; pan e fader
//!   separados, EQ/Gate/Compressor entram na Etapa 4.

use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use cpal::{SampleFormat, StreamConfig};
use ringbuf::traits::{Consumer, Producer, Split};
use ringbuf::{HeapCons, HeapRb};
use serde::Serialize;
use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::{Arc, Mutex};
use tokio::sync::oneshot;

use crate::device;

fn f32_atomic(v: f32) -> AtomicU32 {
    AtomicU32::new(v.to_bits())
}
fn load_f32(a: &AtomicU32) -> f32 {
    f32::from_bits(a.load(Ordering::Relaxed))
}
fn store_f32(a: &AtomicU32, v: f32) {
    a.store(v.to_bits(), Ordering::Relaxed);
}

/// Estado de um canal acessivel por qualquer thread (sem o `cpal::Stream`).
struct ChannelDsp {
    name: String,
    device_name: String,
    gain_db: Arc<AtomicU32>,
    muted: Arc<AtomicBool>,
    peak: Arc<AtomicU32>,
    consumer: HeapCons<f32>,
}

#[derive(Serialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct ChannelSummary {
    pub id: String,
    pub name: String,
    pub device_name: String,
    pub gain_db: f32,
    pub muted: bool,
}

#[derive(Serialize, Clone, Debug)]
pub struct MeterSnapshot {
    pub channels: Vec<ChannelMeter>,
    pub master_peak: f32,
}

#[derive(Serialize, Clone, Debug)]
pub struct ChannelMeter {
    pub id: String,
    pub peak: f32,
}

/// Estado compartilhado, seguro entre threads (usado pelos callbacks de
/// audio E pelo IPC assincrono). Nunca contem um `cpal::Stream`.
pub struct Mixer {
    channels: Mutex<HashMap<String, ChannelDsp>>,
    master_peak: AtomicU32,
    output_sample_rate: AtomicU32,
    pub output_device_name: Mutex<String>,
}

impl Mixer {
    fn new() -> Arc<Mixer> {
        Arc::new(Mixer {
            channels: Mutex::new(HashMap::new()),
            master_peak: f32_atomic(0.0),
            output_sample_rate: AtomicU32::new(48000),
            output_device_name: Mutex::new(String::new()),
        })
    }

    pub fn set_gain(&self, channel_id: &str, db: f32) -> Result<(), String> {
        let guard = self.channels.lock().unwrap();
        let ch = guard.get(channel_id).ok_or("canal nao encontrado")?;
        store_f32(&ch.gain_db, db.clamp(-96.0, 24.0));
        Ok(())
    }

    pub fn set_mute(&self, channel_id: &str, muted: bool) -> Result<(), String> {
        let guard = self.channels.lock().unwrap();
        let ch = guard.get(channel_id).ok_or("canal nao encontrado")?;
        ch.muted.store(muted, Ordering::Relaxed);
        Ok(())
    }

    pub fn list_channels(&self) -> Vec<ChannelSummary> {
        self.channels
            .lock()
            .unwrap()
            .iter()
            .map(|(id, h)| ChannelSummary {
                id: id.clone(),
                name: h.name.clone(),
                device_name: h.device_name.clone(),
                gain_db: load_f32(&h.gain_db),
                muted: h.muted.load(Ordering::Relaxed),
            })
            .collect()
    }

    pub fn drain_meters(&self) -> MeterSnapshot {
        let guard = self.channels.lock().unwrap();
        let channels = guard
            .iter()
            .map(|(id, h)| ChannelMeter {
                id: id.clone(),
                peak: f32::from_bits(h.peak.swap(0.0f32.to_bits(), Ordering::Relaxed)),
            })
            .collect();
        drop(guard);
        MeterSnapshot {
            channels,
            master_peak: f32::from_bits(self.master_peak.swap(0.0f32.to_bits(), Ordering::Relaxed)),
        }
    }
}

enum AudioCommand {
    CreateChannel {
        device_id: String,
        name: Option<String>,
        reply: oneshot::Sender<Result<ChannelSummary, String>>,
    },
    RemoveChannel {
        channel_id: String,
        reply: oneshot::Sender<Result<(), String>>,
    },
    SetOutputDevice {
        device_id: String,
        reply: oneshot::Sender<Result<(), String>>,
    },
}

/// Alca leve (Send+Sync) usada pelo resto do programa para falar com o motor.
pub struct EngineHandle {
    pub mixer: Arc<Mixer>,
    audio_tx: std::sync::mpsc::Sender<AudioCommand>,
}

impl EngineHandle {
    pub async fn create_channel(
        &self,
        device_id: String,
        name: Option<String>,
    ) -> Result<ChannelSummary, String> {
        let (tx, rx) = oneshot::channel();
        self.audio_tx
            .send(AudioCommand::CreateChannel { device_id, name, reply: tx })
            .map_err(|_| "audio thread indisponivel".to_string())?;
        rx.await.map_err(|_| "audio thread nao respondeu".to_string())?
    }

    pub async fn remove_channel(&self, channel_id: String) -> Result<(), String> {
        let (tx, rx) = oneshot::channel();
        self.audio_tx
            .send(AudioCommand::RemoveChannel { channel_id, reply: tx })
            .map_err(|_| "audio thread indisponivel".to_string())?;
        rx.await.map_err(|_| "audio thread nao respondeu".to_string())?
    }

    pub async fn set_output_device(&self, device_id: String) -> Result<(), String> {
        let (tx, rx) = oneshot::channel();
        self.audio_tx
            .send(AudioCommand::SetOutputDevice { device_id, reply: tx })
            .map_err(|_| "audio thread indisponivel".to_string())?;
        rx.await.map_err(|_| "audio thread nao respondeu".to_string())?
    }
}

/// Inicializa o motor: sobe a thread de audio dedicada (que abre a saida
/// padrao) e devolve a alca compartilhavel assim que ela estiver pronta.
pub async fn spawn_engine() -> Arc<EngineHandle> {
    let mixer = Mixer::new();
    let (audio_tx, audio_rx) = std::sync::mpsc::channel::<AudioCommand>();
    let (ready_tx, ready_rx) = oneshot::channel::<()>();

    let mixer_for_thread = Arc::clone(&mixer);
    std::thread::Builder::new()
        .name("audio-thread".into())
        .spawn(move || audio_thread_main(mixer_for_thread, audio_rx, ready_tx))
        .expect("falha ao iniciar a thread de audio");

    let _ = ready_rx.await;

    Arc::new(EngineHandle { mixer, audio_tx })
}

fn audio_thread_main(
    mixer: Arc<Mixer>,
    rx: std::sync::mpsc::Receiver<AudioCommand>,
    ready_tx: oneshot::Sender<()>,
) {
    let mut streams: HashMap<String, cpal::Stream> = HashMap::new();

    let host = cpal::default_host();
    if let Some(device) = host.default_output_device() {
        match build_output_stream(&device, Arc::clone(&mixer)) {
            Ok(stream) => {
                streams.insert("__output__".to_string(), stream);
                *mixer.output_device_name.lock().unwrap() =
                    device.name().unwrap_or_else(|_| "?".to_string());
            }
            Err(e) => eprintln!("Falha ao abrir saida padrao: {e}"),
        }
    } else {
        eprintln!("Nenhum dispositivo de saida encontrado.");
    }

    let _ = ready_tx.send(());

    for cmd in rx.iter() {
        match cmd {
            AudioCommand::CreateChannel { device_id, name, reply } => {
                let result = create_channel(&device_id, name, &mixer, &mut streams);
                let _ = reply.send(result);
            }
            AudioCommand::RemoveChannel { channel_id, reply } => {
                mixer.channels.lock().unwrap().remove(&channel_id);
                streams.remove(&channel_id);
                let _ = reply.send(Ok(()));
            }
            AudioCommand::SetOutputDevice { device_id, reply } => {
                let result = (|| {
                    let device = device::find_output_device(&device_id)
                        .ok_or_else(|| "dispositivo de saida nao encontrado".to_string())?;
                    let stream = build_output_stream(&device, Arc::clone(&mixer))?;
                    streams.insert("__output__".to_string(), stream);
                    *mixer.output_device_name.lock().unwrap() =
                        device.name().unwrap_or_else(|_| "?".to_string());
                    Ok(())
                })();
                let _ = reply.send(result);
            }
        }
    }
}

fn build_output_stream(device: &cpal::Device, mixer: Arc<Mixer>) -> Result<cpal::Stream, String> {
    let config = device.default_output_config().map_err(|e| e.to_string())?;
    if config.sample_format() != SampleFormat::F32 {
        return Err(format!("Formato de saida nao suportado ainda: {:?}", config.sample_format()));
    }
    let stream_config: StreamConfig = config.config();
    let out_channels = stream_config.channels as usize;

    let stream = device
        .build_output_stream(
            &stream_config,
            move |data: &mut [f32], _| {
                let mut local_peak = 0.0f32;
                if let Ok(mut guard) = mixer.channels.try_lock() {
                    for frame in data.chunks_mut(out_channels) {
                        let mut sum = 0.0f32;
                        for handle in guard.values_mut() {
                            sum += handle.consumer.try_pop().unwrap_or(0.0);
                        }
                        sum = sum.clamp(-1.0, 1.0);
                        local_peak = local_peak.max(sum.abs());
                        for s in frame.iter_mut() {
                            *s = sum;
                        }
                    }
                } else {
                    for s in data.iter_mut() {
                        *s = 0.0;
                    }
                }
                let prev = load_f32(&mixer.master_peak);
                if local_peak > prev {
                    store_f32(&mixer.master_peak, local_peak);
                }
            },
            move |err| eprintln!("Erro no stream de saida: {err}"),
            None,
        )
        .map_err(|e| e.to_string())?;

    stream.play().map_err(|e| e.to_string())?;
    Ok(stream)
}

fn create_channel(
    device_id: &str,
    name: Option<String>,
    mixer: &Arc<Mixer>,
    streams: &mut HashMap<String, cpal::Stream>,
) -> Result<ChannelSummary, String> {
    let device = device::find_input_device(device_id)
        .ok_or_else(|| "dispositivo de entrada nao encontrado".to_string())?;
    let config = device.default_input_config().map_err(|e| e.to_string())?;
    if config.sample_format() != SampleFormat::F32 {
        return Err(format!("Formato de entrada nao suportado ainda: {:?}", config.sample_format()));
    }
    let stream_config: StreamConfig = config.config();
    let in_channels = stream_config.channels as usize;
    let out_sr = mixer.output_sample_rate.load(Ordering::Relaxed).max(1);

    let ring = HeapRb::<f32>::new(((out_sr as usize) / 5).max(4096));
    let (mut producer, consumer) = ring.split();

    let gain_db = Arc::new(f32_atomic(0.0));
    let muted = Arc::new(AtomicBool::new(false));
    let peak = Arc::new(f32_atomic(0.0));

    let gain_cb = Arc::clone(&gain_db);
    let muted_cb = Arc::clone(&muted);
    let peak_cb = Arc::clone(&peak);

    let stream = device
        .build_input_stream(
            &stream_config,
            move |data: &[f32], _| {
                let gain = 10f32.powf(load_f32(&gain_cb) / 20.0);
                let is_muted = muted_cb.load(Ordering::Relaxed);
                let mut local_peak = 0.0f32;
                for frame in data.chunks(in_channels) {
                    let mono = frame.iter().sum::<f32>() / in_channels as f32;
                    let processed = if is_muted { 0.0 } else { mono * gain };
                    local_peak = local_peak.max(processed.abs());
                    let _ = producer.try_push(processed);
                }
                let prev = load_f32(&peak_cb);
                if local_peak > prev {
                    store_f32(&peak_cb, local_peak);
                }
            },
            move |err| eprintln!("Erro no canal de entrada: {err}"),
            None,
        )
        .map_err(|e| e.to_string())?;

    stream.play().map_err(|e| e.to_string())?;

    let id = uuid::Uuid::new_v4().to_string();
    let channel_name = name.unwrap_or_else(|| device_id.to_string());

    mixer.channels.lock().unwrap().insert(
        id.clone(),
        ChannelDsp {
            name: channel_name.clone(),
            device_name: device_id.to_string(),
            gain_db,
            muted,
            peak,
            consumer,
        },
    );
    streams.insert(id.clone(), stream);

    Ok(ChannelSummary {
        id,
        name: channel_name,
        device_name: device_id.to_string(),
        gain_db: 0.0,
        muted: false,
    })
}
