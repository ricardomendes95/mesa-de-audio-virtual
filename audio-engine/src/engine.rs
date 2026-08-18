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
use ringbuf::{HeapCons, HeapProd, HeapRb};
use serde::Serialize;
use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::{Arc, Mutex};
use tokio::sync::oneshot;

use crate::device;
use crate::dsp;
use crate::effects;
use crate::params::{ChannelDspSnapshot, ChannelParams, FxParams, FxSnapshot};
use crate::recording::{self, RecorderHandle};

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
    solo: Arc<AtomicBool>,
    peak: Arc<AtomicU32>,
    consumer: HeapCons<f32>,
    params: Arc<ChannelParams>,
}

#[derive(Serialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct ChannelSummary {
    pub id: String,
    pub name: String,
    pub device_name: String,
    pub gain_db: f32,
    pub muted: bool,
    pub solo: bool,
    pub dsp: ChannelDspSnapshot,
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
    /// Nome do dispositivo de saida virtual (ex: VB-CABLE) selecionado pelo
    /// usuario, independente de estar habilitado no momento ou nao.
    pub virtual_output_device_name: Mutex<Option<String>>,
    pub virtual_output_enabled: AtomicBool,
    /// Ponta produtora do ring buffer da saida virtual -- alimentada pelo
    /// callback do stream de monitor (sempre que a saida virtual esta
    /// habilitada) e consumida pelo stream do dispositivo virtual. `None`
    /// quando a saida virtual esta desabilitada (o callback do monitor
    /// simplesmente pula o push nesse caso).
    virtual_output_producer: Mutex<Option<HeapProd<f32>>>,
    pub fx: FxParams,
    /// Amostras do Master (mono, pos-limiter) para o RTA. Consumidas
    /// periodicamente por `analyzer::RtaAnalyzer` (ver ipc.rs).
    pub rta_consumer: Mutex<Option<HeapCons<f32>>>,
    /// Amostras do Master (mono, pos-limiter) para o gravador. Consumidas
    /// continuamente pela thread de `recording.rs` (so escritas em disco
    /// quando ha uma gravacao ativa; descartadas caso contrario).
    pub recording_consumer: Mutex<Option<HeapCons<f32>>>,
    /// Pasta onde os WAVs sao salvos -- setada pelo Electron via IPC logo
    /// apos conectar (`setRecordingsDir`), para cair dentro do app-data
    /// (userData/recordings), consistente com o SQLite. Fallback relativo
    /// "recordings" se nunca for setada (ex: engine rodado standalone).
    pub recordings_dir: Mutex<String>,
}

impl Mixer {
    fn new() -> Arc<Mixer> {
        Arc::new(Mixer {
            channels: Mutex::new(HashMap::new()),
            master_peak: f32_atomic(0.0),
            output_sample_rate: AtomicU32::new(48000),
            output_device_name: Mutex::new(String::new()),
            virtual_output_device_name: Mutex::new(None),
            virtual_output_enabled: AtomicBool::new(false),
            virtual_output_producer: Mutex::new(None),
            fx: FxParams::default(),
            rta_consumer: Mutex::new(None),
            recording_consumer: Mutex::new(None),
            recordings_dir: Mutex::new("recordings".to_string()),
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

    /// SOLO afeta so a monitoracao/gravacao (o unico "master" que temos) --
    /// seção 15 do doc: quando qualquer canal esta em solo, so os canais em
    /// solo chegam ao Master; os demais sao excluidos independentemente do
    /// proprio mute.
    pub fn set_solo(&self, channel_id: &str, solo: bool) -> Result<(), String> {
        let guard = self.channels.lock().unwrap();
        let ch = guard.get(channel_id).ok_or("canal nao encontrado")?;
        ch.solo.store(solo, Ordering::Relaxed);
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
                solo: h.solo.load(Ordering::Relaxed),
                dsp: h.params.snapshot(),
            })
            .collect()
    }

    pub fn set_hpf(&self, channel_id: &str, enabled: Option<bool>, freq_hz: Option<f32>) -> Result<(), String> {
        let guard = self.channels.lock().unwrap();
        let ch = guard.get(channel_id).ok_or("canal nao encontrado")?;
        ch.params.set_hpf(enabled, freq_hz);
        Ok(())
    }

    #[allow(clippy::too_many_arguments)]
    pub fn set_eq_band(
        &self,
        channel_id: &str,
        band: usize,
        enabled: Option<bool>,
        freq_hz: Option<f32>,
        gain_db: Option<f32>,
        q: Option<f32>,
    ) -> Result<(), String> {
        let guard = self.channels.lock().unwrap();
        let ch = guard.get(channel_id).ok_or("canal nao encontrado")?;
        ch.params.set_eq_band(band, enabled, freq_hz, gain_db, q)
    }

    #[allow(clippy::too_many_arguments)]
    pub fn set_gate(
        &self,
        channel_id: &str,
        enabled: Option<bool>,
        threshold_db: Option<f32>,
        attack_ms: Option<f32>,
        hold_ms: Option<f32>,
        release_ms: Option<f32>,
        range_db: Option<f32>,
    ) -> Result<(), String> {
        let guard = self.channels.lock().unwrap();
        let ch = guard.get(channel_id).ok_or("canal nao encontrado")?;
        ch.params.set_gate(enabled, threshold_db, attack_ms, hold_ms, release_ms, range_db);
        Ok(())
    }

    pub fn set_sends(
        &self,
        channel_id: &str,
        reverb: Option<f32>,
        delay: Option<f32>,
        chorus: Option<f32>,
    ) -> Result<(), String> {
        let guard = self.channels.lock().unwrap();
        let ch = guard.get(channel_id).ok_or("canal nao encontrado")?;
        ch.params.set_sends(reverb, delay, chorus);
        Ok(())
    }

    pub fn set_reverb(&self, room_size: Option<f32>, damping: Option<f32>) {
        self.fx.set_reverb(room_size, damping);
    }

    pub fn set_delay(&self, time_ms: Option<f32>, feedback: Option<f32>, high_cut_hz: Option<f32>) {
        self.fx.set_delay(time_ms, feedback, high_cut_hz);
    }

    pub fn set_chorus(&self, rate_hz: Option<f32>, depth_ms: Option<f32>) {
        self.fx.set_chorus(rate_hz, depth_ms);
    }

    pub fn fx_snapshot(&self) -> FxSnapshot {
        self.fx.snapshot()
    }

    pub fn output_sample_rate(&self) -> f32 {
        self.output_sample_rate.load(Ordering::Relaxed) as f32
    }

    pub fn set_recordings_dir(&self, dir: String) {
        *self.recordings_dir.lock().unwrap() = dir;
    }

    #[allow(clippy::too_many_arguments)]
    pub fn set_compressor(
        &self,
        channel_id: &str,
        enabled: Option<bool>,
        threshold_db: Option<f32>,
        ratio: Option<f32>,
        attack_ms: Option<f32>,
        release_ms: Option<f32>,
        makeup_db: Option<f32>,
    ) -> Result<(), String> {
        let guard = self.channels.lock().unwrap();
        let ch = guard.get(channel_id).ok_or("canal nao encontrado")?;
        ch.params.set_compressor(enabled, threshold_db, ratio, attack_ms, release_ms, makeup_db);
        Ok(())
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
    SetVirtualOutputDevice {
        device_id: String,
        reply: oneshot::Sender<Result<(), String>>,
    },
    SetVirtualOutputEnabled {
        enabled: bool,
        reply: oneshot::Sender<Result<(), String>>,
    },
}

/// Alca leve (Send+Sync) usada pelo resto do programa para falar com o motor.
pub struct EngineHandle {
    pub mixer: Arc<Mixer>,
    audio_tx: std::sync::mpsc::Sender<AudioCommand>,
    pub recorder: RecorderHandle,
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

    pub async fn set_virtual_output_device(&self, device_id: String) -> Result<(), String> {
        let (tx, rx) = oneshot::channel();
        self.audio_tx
            .send(AudioCommand::SetVirtualOutputDevice { device_id, reply: tx })
            .map_err(|_| "audio thread indisponivel".to_string())?;
        rx.await.map_err(|_| "audio thread nao respondeu".to_string())?
    }

    pub async fn set_virtual_output_enabled(&self, enabled: bool) -> Result<(), String> {
        let (tx, rx) = oneshot::channel();
        self.audio_tx
            .send(AudioCommand::SetVirtualOutputEnabled { enabled, reply: tx })
            .map_err(|_| "audio thread indisponivel".to_string())?;
        rx.await.map_err(|_| "audio thread nao respondeu".to_string())?
    }

    /// Gera o nome do arquivo (timestamp, secao 21 do doc) e inicia a
    /// gravacao. Cria a pasta de gravacoes se ainda nao existir.
    pub async fn start_recording(&self) -> Result<String, String> {
        let dir = self.mixer.recordings_dir.lock().unwrap().clone();
        std::fs::create_dir_all(&dir).map_err(|e| format!("nao foi possivel criar a pasta de gravacoes: {e}"))?;

        // Nome no formato da secao 21 do doc de requisitos.
        let filename = format!("{}.wav", chrono::Local::now().format("%Y-%m-%d_%H-%M-%S"));
        let path = std::path::Path::new(&dir).join(filename);
        let path_str = path.to_string_lossy().to_string();

        self.recorder.start(path_str.clone()).await?;
        Ok(path_str)
    }

    pub async fn stop_recording(&self) -> Result<(), String> {
        self.recorder.stop().await.map(|_| ())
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

    let recorder = recording::spawn_recorder(Arc::clone(&mixer), mixer.output_sample_rate() as u32);

    Arc::new(EngineHandle { mixer, audio_tx, recorder })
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
            AudioCommand::SetVirtualOutputDevice { device_id, reply } => {
                *mixer.virtual_output_device_name.lock().unwrap() = Some(device_id.clone());
                let result = if mixer.virtual_output_enabled.load(Ordering::Relaxed) {
                    open_virtual_output(&device_id, &mixer, &mut streams)
                } else {
                    Ok(())
                };
                let _ = reply.send(result);
            }
            AudioCommand::SetVirtualOutputEnabled { enabled, reply } => {
                let result = if enabled {
                    let device_id = mixer.virtual_output_device_name.lock().unwrap().clone();
                    match device_id {
                        Some(device_id) => open_virtual_output(&device_id, &mixer, &mut streams),
                        None => Err("nenhum dispositivo de saida virtual selecionado".to_string()),
                    }
                } else {
                    streams.remove("__virtual_output__");
                    *mixer.virtual_output_producer.lock().unwrap() = None;
                    mixer.virtual_output_enabled.store(false, Ordering::Relaxed);
                    Ok(())
                };
                let _ = reply.send(result);
            }
        }
    }
}

/// (Re)abre o stream de saida virtual no dispositivo indicado, criando um
/// novo par produtor/consumidor de ring buffer -- o produtor passa a ser
/// alimentado pelo callback do stream de monitor (ver `build_output_stream`)
/// e o consumidor e movido para dentro do novo `cpal::Stream`.
fn open_virtual_output(
    device_id: &str,
    mixer: &Arc<Mixer>,
    streams: &mut HashMap<String, cpal::Stream>,
) -> Result<(), String> {
    let device = device::find_output_device(device_id)
        .ok_or_else(|| "dispositivo de saida virtual nao encontrado".to_string())?;
    let ring = HeapRb::<f32>::new(8192);
    let (producer, consumer) = ring.split();
    let stream = build_virtual_output_stream(&device, consumer)?;
    streams.insert("__virtual_output__".to_string(), stream);
    *mixer.virtual_output_producer.lock().unwrap() = Some(producer);
    mixer.virtual_output_enabled.store(true, Ordering::Relaxed);
    Ok(())
}

/// Stream de saida virtual: apenas escoa o ring buffer alimentado pelo
/// Master do stream de monitor (sem recalcular a mixagem) -- evita disputar
/// os consumidores de entrada por canal, que sao single-consumer.
fn build_virtual_output_stream(device: &cpal::Device, mut consumer: HeapCons<f32>) -> Result<cpal::Stream, String> {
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
                for frame in data.chunks_mut(out_channels) {
                    let sample = consumer.try_pop().unwrap_or(0.0);
                    for s in frame.iter_mut() {
                        *s = sample;
                    }
                }
            },
            move |err| eprintln!("Erro no stream de saida virtual: {err}"),
            None,
        )
        .map_err(|e| e.to_string())?;

    stream.play().map_err(|e| e.to_string())?;
    Ok(stream)
}

fn build_output_stream(device: &cpal::Device, mixer: Arc<Mixer>) -> Result<cpal::Stream, String> {
    let config = device.default_output_config().map_err(|e| e.to_string())?;
    if config.sample_format() != SampleFormat::F32 {
        return Err(format!("Formato de saida nao suportado ainda: {:?}", config.sample_format()));
    }
    let stream_config: StreamConfig = config.config();
    let out_channels = stream_config.channels as usize;

    let sample_rate = stream_config.sample_rate.0 as f32;
    let mut limiter = dsp::Limiter::new();
    let mut reverb = effects::Reverb::new(sample_rate);
    let mut delay_fx = effects::Delay::new(sample_rate);
    let mut chorus = effects::Chorus::new(sample_rate);
    const MASTER_CEILING_DB: f32 = -0.3;

    // Ring buffer com o sinal do Master (mono, pos-limiter) para o RTA.
    let rta_ring = HeapRb::<f32>::new(8192);
    let (mut rta_producer, rta_consumer) = rta_ring.split();
    *mixer.rta_consumer.lock().unwrap() = Some(rta_consumer);

    // Ring buffer com o sinal do Master (mono, pos-limiter) para o gravador
    // (ver recording.rs). Sempre alimentado; a thread do gravador decide
    // se escreve em disco ou descarta, dependendo se ha gravacao ativa.
    let rec_ring = HeapRb::<f32>::new((sample_rate as usize) * 2);
    let (mut rec_producer, rec_consumer) = rec_ring.split();
    *mixer.recording_consumer.lock().unwrap() = Some(rec_consumer);

    let stream = device
        .build_output_stream(
            &stream_config,
            move |data: &mut [f32], _| {
                let reverb_room = load_f32(&mixer.fx.reverb.room_size);
                let reverb_damp = load_f32(&mixer.fx.reverb.damping);
                let delay_time = load_f32(&mixer.fx.delay.time_ms);
                let delay_fb = load_f32(&mixer.fx.delay.feedback);
                let delay_hc = load_f32(&mixer.fx.delay.high_cut_hz);
                let chorus_rate = load_f32(&mixer.fx.chorus.rate_hz);
                let chorus_depth = load_f32(&mixer.fx.chorus.depth_ms);

                let mut local_peak = 0.0f32;
                if let Ok(mut guard) = mixer.channels.try_lock() {
                    let any_solo = guard.values().any(|h| h.solo.load(Ordering::Relaxed));
                    for frame in data.chunks_mut(out_channels) {
                        let mut dry_sum = 0.0f32;
                        let mut reverb_send = 0.0f32;
                        let mut delay_send = 0.0f32;
                        let mut chorus_send = 0.0f32;
                        for handle in guard.values_mut() {
                            let s = handle.consumer.try_pop().unwrap_or(0.0);
                            // SOLO (secao 15 do doc): se qualquer canal esta
                            // em solo, so canais em solo chegam ao Master.
                            if any_solo && !handle.solo.load(Ordering::Relaxed) {
                                continue;
                            }
                            dry_sum += s;
                            let sends = &handle.params.sends;
                            reverb_send += s * load_f32(&sends.reverb);
                            delay_send += s * load_f32(&sends.delay);
                            chorus_send += s * load_f32(&sends.chorus);
                        }

                        let wet = reverb.process(reverb_send, reverb_room, reverb_damp)
                            + delay_fx.process(delay_send, sample_rate, delay_time, delay_fb, delay_hc)
                            + chorus.process(chorus_send, sample_rate, chorus_rate, chorus_depth);

                        let mut sum = dry_sum + wet;
                        sum = limiter.process(sum, sample_rate, MASTER_CEILING_DB).clamp(-1.0, 1.0);
                        local_peak = local_peak.max(sum.abs());
                        let _ = rta_producer.try_push(sum);
                        let _ = rec_producer.try_push(sum);
                        if let Ok(mut guard) = mixer.virtual_output_producer.try_lock() {
                            if let Some(p) = guard.as_mut() {
                                let _ = p.try_push(sum);
                            }
                        }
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
    let sample_rate = stream_config.sample_rate.0 as f32;
    let out_sr = mixer.output_sample_rate.load(Ordering::Relaxed).max(1);

    let ring = HeapRb::<f32>::new(((out_sr as usize) / 5).max(4096));
    let (mut producer, consumer) = ring.split();

    let gain_db = Arc::new(f32_atomic(0.0));
    let muted = Arc::new(AtomicBool::new(false));
    let peak = Arc::new(f32_atomic(0.0));
    let params = Arc::new(ChannelParams::default());

    let gain_cb = Arc::clone(&gain_db);
    let muted_cb = Arc::clone(&muted);
    let peak_cb = Arc::clone(&peak);
    let params_cb = Arc::clone(&params);

    // Estado interno do pipeline (coeficientes + memoria dos filtros,
    // envelopes de gate/compressor). Vive so dentro desta closure -- nunca
    // acessado por outra thread. Recalculado apenas quando os atomics
    // (params_cb) mudam de valor, comparando com o ultimo valor usado.
    let mut hpf_biquad = dsp::Biquad::default();
    let mut hpf_last_freq = -1.0f32;
    let mut eq_biquads = [dsp::Biquad::default(); 4];
    let mut eq_last = [(f32::NAN, f32::NAN, f32::NAN); 4]; // (freq, gain, q) por banda
    let mut gate = dsp::Gate::new();
    let mut compressor = dsp::Compressor::new();

    let stream = device
        .build_input_stream(
            &stream_config,
            move |data: &[f32], _| {
                let gain = 10f32.powf(load_f32(&gain_cb) / 20.0);
                let is_muted = muted_cb.load(Ordering::Relaxed);

                let hpf_enabled = params_cb.hpf.enabled.load(Ordering::Relaxed);
                let hpf_freq = load_f32(&params_cb.hpf.freq_hz);
                if hpf_enabled && hpf_freq != hpf_last_freq {
                    hpf_biquad = dsp::Biquad::highpass(sample_rate, hpf_freq, 0.707);
                    hpf_last_freq = hpf_freq;
                }

                for (i, band) in params_cb.eq.iter().enumerate() {
                    if !band.enabled.load(Ordering::Relaxed) {
                        continue;
                    }
                    let f = load_f32(&band.freq_hz);
                    let g = load_f32(&band.gain_db);
                    let q = load_f32(&band.q);
                    if (f, g, q) != eq_last[i] {
                        eq_biquads[i] = dsp::Biquad::peaking(sample_rate, f, g, q);
                        eq_last[i] = (f, g, q);
                    }
                }

                let gate_enabled = params_cb.gate.enabled.load(Ordering::Relaxed);
                let gate_threshold = load_f32(&params_cb.gate.threshold_db);
                let gate_attack = load_f32(&params_cb.gate.attack_ms);
                let gate_hold = load_f32(&params_cb.gate.hold_ms);
                let gate_release = load_f32(&params_cb.gate.release_ms);
                let gate_range = load_f32(&params_cb.gate.range_db);

                let comp_enabled = params_cb.compressor.enabled.load(Ordering::Relaxed);
                let comp_threshold = load_f32(&params_cb.compressor.threshold_db);
                let comp_ratio = load_f32(&params_cb.compressor.ratio);
                let comp_attack = load_f32(&params_cb.compressor.attack_ms);
                let comp_release = load_f32(&params_cb.compressor.release_ms);
                let comp_makeup = load_f32(&params_cb.compressor.makeup_db);

                let mut local_peak = 0.0f32;
                for frame in data.chunks(in_channels) {
                    let mono = frame.iter().sum::<f32>() / in_channels as f32;
                    let mut sample = mono * gain;

                    if hpf_enabled {
                        sample = hpf_biquad.process(sample);
                    }
                    if gate_enabled {
                        sample = gate.process(
                            sample, sample_rate, gate_threshold, gate_attack, gate_hold,
                            gate_release, gate_range,
                        );
                    }
                    for (i, band) in params_cb.eq.iter().enumerate() {
                        if band.enabled.load(Ordering::Relaxed) {
                            sample = eq_biquads[i].process(sample);
                        }
                    }
                    if comp_enabled {
                        sample = compressor.process(
                            sample, sample_rate, comp_threshold, comp_ratio, comp_attack,
                            comp_release, comp_makeup,
                        );
                    }

                    let processed = if is_muted { 0.0 } else { sample };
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
    let dsp_snapshot = params.snapshot();

    mixer.channels.lock().unwrap().insert(
        id.clone(),
        ChannelDsp {
            name: channel_name.clone(),
            device_name: device_id.to_string(),
            gain_db,
            muted,
            solo: Arc::new(AtomicBool::new(false)),
            peak,
            consumer,
            params,
        },
    );
    streams.insert(id.clone(), stream);

    Ok(ChannelSummary {
        id,
        name: channel_name,
        device_name: device_id.to_string(),
        gain_db: 0.0,
        muted: false,
        solo: false,
        dsp: dsp_snapshot,
    })
}
