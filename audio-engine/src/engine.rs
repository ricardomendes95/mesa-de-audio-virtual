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
use std::time::{Duration, Instant};
use tokio::sync::oneshot;

use crate::device;
use crate::dsp;
use crate::effects;
use crate::params::{ChannelDspSnapshot, ChannelParams, FxParams, FxSnapshot};
use crate::recording::{self, RecorderHandle};

/// `timeBeginPeriod` (winmm.dll) -- eleva a resolucao do timer do
/// processo pra ~1ms, necessario pra `thread::sleep` de duracoes curtas
/// (sub-15ms) funcionar com precisao no Windows (ver uso em
/// `master_mix_thread_main`). Nunca chamamos `timeEndPeriod`: a mesa e um
/// processo dedicado de audio que vive ate o usuario fechar o app, entao
/// mantem a resolucao elevada pela vida inteira do processo, igual DAWs.
#[cfg(windows)]
mod winmm {
    #[link(name = "winmm")]
    extern "system" {
        pub fn timeBeginPeriod(uPeriod: u32) -> u32;
    }
}
#[cfg(not(windows))]
mod winmm {
    pub unsafe fn timeBeginPeriod(_period: u32) -> u32 {
        0
    }
}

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
    /// Pico do sinal pos-cadeia completa (OUT no medidor DYN).
    peak: Arc<AtomicU32>,
    /// Pico do sinal cru, antes de qualquer processamento (IN no medidor DYN).
    in_peak: Arc<AtomicU32>,
    /// Reducao de ganho atual do compressor em dB (>=0, COMP no medidor
    /// DYN) -- valor "instantaneo", nao acumulado como os picos acima.
    gain_reduction_db: Arc<AtomicU32>,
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
#[serde(rename_all = "camelCase")]
pub struct ChannelMeter {
    pub id: String,
    pub peak: f32,
    pub in_peak: f32,
    pub gain_reduction_db: f32,
}

/// Estado compartilhado, seguro entre threads (usado pelos callbacks de
/// audio E pelo IPC assincrono). Nunca contem um `cpal::Stream`.
pub struct Mixer {
    channels: Mutex<HashMap<String, ChannelDsp>>,
    master_peak: AtomicU32,
    master_gain_db: AtomicU32,
    output_sample_rate: AtomicU32,
    /// Dispositivo de saida do monitor selecionado (pode estar
    /// habilitado ou nao -- ver `monitor_enabled`).
    pub output_device_name: Mutex<String>,
    pub monitor_enabled: AtomicBool,
    /// Ponta produtora do ring buffer do monitor -- alimentada pela thread
    /// de mixagem (`master_mix_thread_main`) e consumida pelo stream do
    /// dispositivo de monitor. `None` quando o monitor esta desabilitado.
    monitor_producer: Mutex<Option<HeapProd<f32>>>,
    /// Nome do dispositivo VB-CABLE detectado (preenchido quando a saida
    /// virtual e habilitada) -- so informativo, nunca escolhido manualmente
    /// pelo usuario (RF-16: cria um mic virtual, nao importa por onde sai).
    pub virtual_output_device_name: Mutex<Option<String>>,
    pub virtual_output_enabled: AtomicBool,
    /// Ponta produtora do ring buffer da saida virtual -- mesma logica do
    /// `monitor_producer`, so que para o dispositivo VB-CABLE.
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
    /// Estado do teste de latencia (mic -> saida) em andamento, ver
    /// `arm_latency_probe`/`poll_latency_probe` e `master_mix_thread_main`.
    /// `active` e checado a cada callback de audio (canal armado e thread de
    /// mixagem), entao fica como atomic separado pra nao pagar lock de
    /// Mutex quando nao ha teste rodando (o caso comum).
    latency_probe_active: AtomicBool,
    latency_probe_channel_id: Mutex<Option<String>>,
    latency_probe_armed_at: Mutex<Option<Instant>>,
    latency_probe_injected_at: Mutex<Option<Instant>>,
    latency_probe_detected_at: Mutex<Option<Instant>>,
}

impl Mixer {
    fn new() -> Arc<Mixer> {
        Arc::new(Mixer {
            channels: Mutex::new(HashMap::new()),
            master_peak: f32_atomic(0.0),
            master_gain_db: f32_atomic(0.0),
            output_sample_rate: AtomicU32::new(48000),
            output_device_name: Mutex::new(String::new()),
            monitor_enabled: AtomicBool::new(false),
            monitor_producer: Mutex::new(None),
            virtual_output_device_name: Mutex::new(None),
            virtual_output_enabled: AtomicBool::new(false),
            virtual_output_producer: Mutex::new(None),
            fx: FxParams::default(),
            rta_consumer: Mutex::new(None),
            recording_consumer: Mutex::new(None),
            recordings_dir: Mutex::new("recordings".to_string()),
            latency_probe_active: AtomicBool::new(false),
            latency_probe_channel_id: Mutex::new(None),
            latency_probe_armed_at: Mutex::new(None),
            latency_probe_injected_at: Mutex::new(None),
            latency_probe_detected_at: Mutex::new(None),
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

    pub fn set_denoise(&self, channel_id: &str, enabled: bool) -> Result<(), String> {
        let guard = self.channels.lock().unwrap();
        let ch = guard.get(channel_id).ok_or("canal nao encontrado")?;
        ch.params.set_denoise(enabled);
        Ok(())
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

    /// Ganho do Master em dB, aplicado depois da soma dos canais/FX e antes
    /// do limiter (assim o limiter continua protegendo contra clipping
    /// mesmo com o Master "no vermelho"). Permite ate +12dB de boost, alem
    /// dos 0dB "unity" originais -- pedido do usuario para poder aumentar
    /// o volume geral quando os canais individuais nao bastam.
    pub fn set_master_gain(&self, db: f32) {
        store_f32(&self.master_gain_db, db.clamp(-96.0, 12.0));
    }

    pub fn master_gain_db(&self) -> f32 {
        load_f32(&self.master_gain_db)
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
                in_peak: f32::from_bits(h.in_peak.swap(0.0f32.to_bits(), Ordering::Relaxed)),
                gain_reduction_db: load_f32(&h.gain_reduction_db),
            })
            .collect();
        drop(guard);
        MeterSnapshot {
            channels,
            master_peak: f32::from_bits(self.master_peak.swap(0.0f32.to_bits(), Ordering::Relaxed)),
        }
    }

    /// Arma um teste de latencia (mic -> saida): a thread de mixagem injeta
    /// um bipe curto no Master no proximo chunk, e o callback de captura do
    /// canal indicado fica de olho pra detectar quando ele volta. So um
    /// teste por vez (armar um novo substitui qualquer um em andamento).
    pub fn arm_latency_probe(&self, channel_id: &str) -> Result<(), String> {
        if !self.channels.lock().unwrap().contains_key(channel_id) {
            return Err("canal nao encontrado".to_string());
        }
        *self.latency_probe_channel_id.lock().unwrap() = Some(channel_id.to_string());
        *self.latency_probe_armed_at.lock().unwrap() = Some(Instant::now());
        *self.latency_probe_injected_at.lock().unwrap() = None;
        *self.latency_probe_detected_at.lock().unwrap() = None;
        self.latency_probe_active.store(true, Ordering::Relaxed);
        Ok(())
    }

    /// Chamado periodicamente (a cada broadcast de meters, ~100ms -- ver
    /// `ipc.rs::run_meter_broadcast`) pra ver se o teste em andamento
    /// terminou: `Some(Ok(ms))` quando detectado, `Some(Err(..))` se expirou
    /// sem detectar (3s), `None` enquanto ainda esta esperando ou nao ha
    /// teste ativo.
    pub fn poll_latency_probe(&self) -> Option<Result<f32, String>> {
        if !self.latency_probe_active.load(Ordering::Relaxed) {
            return None;
        }
        let detected_at = *self.latency_probe_detected_at.lock().unwrap();
        if let Some(detected) = detected_at {
            let injected = self.latency_probe_injected_at.lock().unwrap().unwrap_or(detected);
            let ms = detected.saturating_duration_since(injected).as_secs_f32() * 1000.0;
            self.clear_latency_probe();
            return Some(Ok(ms));
        }
        let armed_at = self.latency_probe_armed_at.lock().unwrap();
        if armed_at.map(|t| t.elapsed() > Duration::from_secs(3)).unwrap_or(true) {
            drop(armed_at);
            self.clear_latency_probe();
            return Some(Err(
                "Nao detectado -- verifique o loopback (cabo da saida pra entrada, ou microfone perto da caixa/fone) e o volume do monitor".to_string(),
            ));
        }
        None
    }

    fn clear_latency_probe(&self) {
        self.latency_probe_active.store(false, Ordering::Relaxed);
        *self.latency_probe_channel_id.lock().unwrap() = None;
        *self.latency_probe_armed_at.lock().unwrap() = None;
        *self.latency_probe_injected_at.lock().unwrap() = None;
        *self.latency_probe_detected_at.lock().unwrap() = None;
    }
}

/// Remove caracteres invalidos em nomes de arquivo do Windows
/// (`< > : " / \ | ? *`) e espacos nas pontas, para o nome de gravacao
/// escolhido pelo usuario nao quebrar `WavWriter::create`.
fn sanitize_filename(name: &str) -> String {
    name.chars()
        .map(|c| if r#"<>:"/\|?*"#.contains(c) { '_' } else { c })
        .collect::<String>()
        .trim()
        .to_string()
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
    SetMonitorEnabled {
        enabled: bool,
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

    pub async fn set_monitor_enabled(&self, enabled: bool) -> Result<(), String> {
        let (tx, rx) = oneshot::channel();
        self.audio_tx
            .send(AudioCommand::SetMonitorEnabled { enabled, reply: tx })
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

    /// Gera o nome do arquivo e inicia a gravacao. Cria a pasta de
    /// gravacoes se ainda nao existir. Se `name` for informado (sanitizado
    /// contra caracteres invalidos em nomes de arquivo do Windows), vira o
    /// prefixo do arquivo (`<nome>_<timestamp>.wav`); sem nome, cai no
    /// formato padrao da secao 21 do doc (so o timestamp).
    pub async fn start_recording(&self, name: Option<String>) -> Result<String, String> {
        let dir = self.mixer.recordings_dir.lock().unwrap().clone();
        std::fs::create_dir_all(&dir).map_err(|e| format!("nao foi possivel criar a pasta de gravacoes: {e}"))?;

        let timestamp = chrono::Local::now().format("%Y-%m-%d_%H-%M-%S");
        let filename = match name.map(|n| sanitize_filename(&n)).filter(|n| !n.is_empty()) {
            Some(n) => format!("{n}_{timestamp}.wav"),
            None => format!("{timestamp}.wav"),
        };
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

    // Thread de mixagem: computa o Master (soma dos canais + FX + limiter)
    // de forma continua, independente de o monitor ou a saida virtual
    // estarem ligados -- ver `master_mix_thread_main` para o motivo.
    let mixer_for_mix = Arc::clone(&mixer);
    std::thread::Builder::new()
        .name("master-mix".into())
        .spawn(move || master_mix_thread_main(mixer_for_mix))
        .expect("falha ao iniciar a thread de mixagem");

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
        let name = device.name().unwrap_or_else(|_| "?".to_string());
        match open_relay_stream(&device, &mixer.monitor_producer) {
            Ok(stream) => {
                streams.insert("__output__".to_string(), stream);
                *mixer.output_device_name.lock().unwrap() = name;
                mixer.monitor_enabled.store(true, Ordering::Relaxed);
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
                    let name = device.name().unwrap_or_else(|_| "?".to_string());
                    if mixer.monitor_enabled.load(Ordering::Relaxed) {
                        let stream = open_relay_stream(&device, &mixer.monitor_producer)?;
                        streams.insert("__output__".to_string(), stream);
                    }
                    *mixer.output_device_name.lock().unwrap() = name;
                    Ok(())
                })();
                let _ = reply.send(result);
            }
            AudioCommand::SetMonitorEnabled { enabled, reply } => {
                let result = if enabled {
                    (|| {
                        let name = mixer.output_device_name.lock().unwrap().clone();
                        let device = if name.is_empty() {
                            host.default_output_device()
                        } else {
                            device::find_output_device(&name).or_else(|| host.default_output_device())
                        }
                        .ok_or_else(|| "nenhum dispositivo de saida encontrado".to_string())?;
                        let resolved_name = device.name().unwrap_or_else(|_| "?".to_string());
                        let stream = open_relay_stream(&device, &mixer.monitor_producer)?;
                        streams.insert("__output__".to_string(), stream);
                        *mixer.output_device_name.lock().unwrap() = resolved_name;
                        mixer.monitor_enabled.store(true, Ordering::Relaxed);
                        Ok(())
                    })()
                } else {
                    streams.remove("__output__");
                    *mixer.monitor_producer.lock().unwrap() = None;
                    mixer.monitor_enabled.store(false, Ordering::Relaxed);
                    Ok(())
                };
                let _ = reply.send(result);
            }
            AudioCommand::SetVirtualOutputEnabled { enabled, reply } => {
                let result = if enabled {
                    (|| {
                        let device = device::find_vbcable_output_device().ok_or_else(|| {
                            "VB-CABLE nao encontrado -- instale o driver de mic virtual".to_string()
                        })?;
                        let name = device.name().unwrap_or_else(|_| "?".to_string());
                        let stream = open_relay_stream(&device, &mixer.virtual_output_producer)?;
                        streams.insert("__virtual_output__".to_string(), stream);
                        *mixer.virtual_output_device_name.lock().unwrap() = Some(name);
                        mixer.virtual_output_enabled.store(true, Ordering::Relaxed);
                        Ok(())
                    })()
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

/// Tamanho de buffer que tentamos pedir ao driver (captura e saida), em
/// frames -- ~5.3ms a 48kHz. So e usado se o dispositivo anunciar um range
/// suportado (`SupportedBufferSize::Range`) que cubra esse valor (clampado);
/// se o dispositivo nao informar range (`Unknown`, comum em alguns drivers),
/// caimos no `BufferSize::Default` de sempre, sem tentar forcar nada.
const LOW_LATENCY_FRAMES: cpal::FrameCount = 256;

/// Tamanho dos ring buffers "elasticos" entre callbacks de audio com clocks
/// independentes (captura -> thread de mixagem, thread de mixagem -> saida
/// relay). Antes eram desproporcionais (~200ms na entrada, ~170ms na saida)
/// para absorver deriva de clock sem estourar -- mas isso deixa a latencia
/// medida (ver `Mixer::arm_latency_probe`) crescer sem limite conforme o
/// buffer enche aos poucos, em vez de estabilizar. 1024 amostras (~21ms a
/// 48kHz) da folga de sobra pra jitter de agendamento (o buffer de hardware
/// e 256 amostras, ~5ms) enquanto limita o pior caso de latencia acumulada.
const ELASTIC_RING_FRAMES: usize = 1024;

/// Deriva um `StreamConfig` com buffer pequeno a partir do config padrao do
/// dispositivo, clampado ao range que ele proprio anuncia suportar -- pedido
/// do usuario pra cortar a latencia de hardware entre microfone e retorno
/// (ver docs/context/DECISIONS.md). Sem isso, `BufferSize::Default` deixa o
/// Windows/driver escolher, que costuma ser maior que o necessario em modo
/// compartilhado do WASAPI.
fn low_latency_config(supported: &cpal::SupportedStreamConfig) -> StreamConfig {
    let mut cfg = supported.config();
    if let cpal::SupportedBufferSize::Range { min, max } = supported.buffer_size() {
        cfg.buffer_size = cpal::BufferSize::Fixed(LOW_LATENCY_FRAMES.clamp(*min, *max));
    }
    cfg
}

/// Abre um stream de saida "relay": so escoa o ring buffer alimentado pela
/// thread de mixagem (`master_mix_thread_main`), sem recalcular a mixagem
/// -- usado tanto pelo monitor quanto pela saida virtual, evitando abrir
/// dois callbacks de `cpal` que disputariam os consumidores de entrada por
/// canal (single-consumer).
fn open_relay_stream(
    device: &cpal::Device,
    producer_slot: &Mutex<Option<HeapProd<f32>>>,
) -> Result<cpal::Stream, String> {
    let config = device.default_output_config().map_err(|e| e.to_string())?;
    if config.sample_format() != SampleFormat::F32 {
        return Err(format!("Formato de saida nao suportado ainda: {:?}", config.sample_format()));
    }
    let stream_config = low_latency_config(&config);
    println!("Saida '{}': buffer = {:?}", device.name().unwrap_or_default(), stream_config.buffer_size);
    let out_channels = stream_config.channels as usize;

    let ring = HeapRb::<f32>::new(ELASTIC_RING_FRAMES);
    let (producer, mut consumer) = ring.split();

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
            move |err| eprintln!("Erro no stream de saida: {err}"),
            None,
        )
        .map_err(|e| e.to_string())?;

    stream.play().map_err(|e| e.to_string())?;
    *producer_slot.lock().unwrap() = Some(producer);
    Ok(stream)
}

/// Thread dedicada que computa o Master (soma dos canais + sends de FX +
/// limiter) continuamente, independente de o monitor fisico ou a saida
/// virtual estarem ligados -- pedido explicito do usuario: poder ativar e
/// desativar cada saida (monitor / mic virtual) de forma independente, sem
/// que uma dependa da outra estar tocando. Como nao ha mais um
/// `cpal::Stream` fixo "dono" da mixagem, o ritmo vem de um clock de
/// software (`Instant`, chunks de ~10ms) em vez do callback de hardware do
/// dispositivo -- os ring buffers elasticos (8192 amostras em cada saida)
/// absorvem o jitter do `sleep` do SO. RTA e gravacao continuam recebendo
/// o sinal do Master sempre, mesmo com monitor e saida virtual desligados.
fn master_mix_thread_main(mixer: Arc<Mixer>) {
    let sample_rate = mixer.output_sample_rate();
    let mut limiter = dsp::Limiter::new();
    let mut reverb = effects::Reverb::new(sample_rate);
    let mut delay_fx = effects::Delay::new(sample_rate);
    let mut chorus = effects::Chorus::new(sample_rate);
    const MASTER_CEILING_DB: f32 = -0.3;

    let rta_ring = HeapRb::<f32>::new(8192);
    let (mut rta_producer, rta_consumer) = rta_ring.split();
    *mixer.rta_consumer.lock().unwrap() = Some(rta_consumer);

    let rec_ring = HeapRb::<f32>::new((sample_rate as usize) * 2);
    let (mut rec_producer, rec_consumer) = rec_ring.split();
    *mixer.recording_consumer.lock().unwrap() = Some(rec_consumer);

    // Chunk pequeno de proposito: cada amostra so entra no Master depois que
    // o chunk inteiro em que ela caiu for processado, entao o tamanho do
    // chunk vira latencia direta. 64 amostras (~1.3ms a 48kHz) reduz isso
    // de ~10ms (chunk original) pra quase imperceptivel. Medido: o uso de
    // CPU da thread (~20-23% de um nucleo) e igual com CHUNK 64, 128 ou o
    // valor original 480 -- o custo e dominado pelo processamento de
    // reverb/delay/chorus a cada amostra (sempre ligado, mesmo sem sends),
    // nao pela frequencia de wake-ups da thread. Ou seja, reduzir o chunk
    // melhora a latencia sem custo extra de CPU. (Era 480/~10ms; reduzido a
    // pedido do usuario para cortar delay perceptivel no monitor -- ver
    // docs/context/DECISIONS.md.)
    //
    // O Windows so cumpre `thread::sleep` de forma confiavel na casa de 1ms
    // se o timer do processo for elevado para essa resolucao (o padrao do
    // SO e ~15.6ms, o que faria qualquer sleep sub-milissegundo estourar e
    // destruir a cadencia). `timeBeginPeriod(1)` (chamado uma vez abaixo)
    // resolve isso -- tecnica padrao em audio/timing de tempo real no
    // Windows (o mesmo truque usado por DAWs).
    unsafe {
        winmm::timeBeginPeriod(1);
    }
    const CHUNK: usize = 64;
    let chunk_dur = Duration::from_secs_f64(CHUNK as f64 / sample_rate as f64);
    let mut next_tick = Instant::now();

    // Teste de latencia (mic -> saida, ver `Mixer::arm_latency_probe`):
    // bipe curto injetado direto no Master, depois do ganho geral (assim
    // funciona mesmo com o Master baixo) e antes do limiter (assim nao
    // estoura o teto de forma descontrolada). `test_tone_remaining` conta
    // quantas amostras do bipe ainda faltam tocar.
    const TEST_TONE_FREQ_HZ: f32 = 2000.0;
    const TEST_TONE_AMPLITUDE: f32 = 0.8;
    const TEST_TONE_DURATION_MS: f32 = 6.0;
    let mut test_tone_remaining: usize = 0;
    let mut test_tone_phase: f32 = 0.0;

    loop {
        next_tick += chunk_dur;

        let reverb_room = load_f32(&mixer.fx.reverb.room_size);
        let reverb_damp = load_f32(&mixer.fx.reverb.damping);
        let delay_time = load_f32(&mixer.fx.delay.time_ms);
        let delay_fb = load_f32(&mixer.fx.delay.feedback);
        let delay_hc = load_f32(&mixer.fx.delay.high_cut_hz);
        let chorus_rate = load_f32(&mixer.fx.chorus.rate_hz);
        let chorus_depth = load_f32(&mixer.fx.chorus.depth_ms);
        let master_gain = 10f32.powf(mixer.master_gain_db() / 20.0);

        if mixer.latency_probe_active.load(Ordering::Relaxed) && test_tone_remaining == 0 {
            let mut injected_at = mixer.latency_probe_injected_at.lock().unwrap();
            if injected_at.is_none() {
                test_tone_remaining = ((TEST_TONE_DURATION_MS / 1000.0) * sample_rate) as usize;
                test_tone_phase = 0.0;
                *injected_at = Some(Instant::now());
            }
        }

        let mut local_peak = 0.0f32;
        if let Ok(mut guard) = mixer.channels.try_lock() {
            let any_solo = guard.values().any(|h| h.solo.load(Ordering::Relaxed));
            for _ in 0..CHUNK {
                let mut dry_sum = 0.0f32;
                let mut reverb_send = 0.0f32;
                let mut delay_send = 0.0f32;
                let mut chorus_send = 0.0f32;
                for handle in guard.values_mut() {
                    let s = handle.consumer.try_pop().unwrap_or(0.0);
                    // SOLO (secao 15 do doc): se qualquer canal esta em
                    // solo, so canais em solo chegam ao Master.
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

                let mut sum = (dry_sum + wet) * master_gain;
                if test_tone_remaining > 0 {
                    sum += TEST_TONE_AMPLITUDE
                        * (2.0 * std::f32::consts::PI * TEST_TONE_FREQ_HZ * test_tone_phase / sample_rate).sin();
                    test_tone_phase += 1.0;
                    test_tone_remaining -= 1;
                }
                sum = limiter.process(sum, sample_rate, MASTER_CEILING_DB).clamp(-1.0, 1.0);
                local_peak = local_peak.max(sum.abs());
                let _ = rta_producer.try_push(sum);
                let _ = rec_producer.try_push(sum);
                if let Ok(mut g) = mixer.monitor_producer.try_lock() {
                    if let Some(p) = g.as_mut() {
                        let _ = p.try_push(sum);
                    }
                }
                if let Ok(mut g) = mixer.virtual_output_producer.try_lock() {
                    if let Some(p) = g.as_mut() {
                        let _ = p.try_push(sum);
                    }
                }
            }
        }
        let prev = load_f32(&mixer.master_peak);
        if local_peak > prev {
            store_f32(&mixer.master_peak, local_peak);
        }

        // Margem de spin menor que o proprio chunk (~700us a 48kHz): dorme
        // ate perto da hora e so entao gira ocupado pro ultimo trecho, pra
        // nao perder precisao por causa da granularidade grosseira do
        // scheduler do Windows (~15ms por padrao).
        let now = Instant::now();
        if next_tick > now {
            let remaining = next_tick - now;
            const SPIN_MARGIN: Duration = Duration::from_micros(50);
            if remaining > SPIN_MARGIN {
                std::thread::sleep(remaining - SPIN_MARGIN);
            }
            while Instant::now() < next_tick {
                std::hint::spin_loop();
            }
        } else {
            next_tick = now;
        }
    }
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
    let stream_config = low_latency_config(&config);
    println!("Entrada '{}': buffer = {:?}", device.name().unwrap_or_default(), stream_config.buffer_size);
    let in_channels = stream_config.channels as usize;
    let sample_rate = stream_config.sample_rate.0 as f32;
    let ring = HeapRb::<f32>::new(ELASTIC_RING_FRAMES);
    let (mut producer, consumer) = ring.split();

    let gain_db = Arc::new(f32_atomic(0.0));
    let muted = Arc::new(AtomicBool::new(false));
    let peak = Arc::new(f32_atomic(0.0));
    let in_peak = Arc::new(f32_atomic(0.0));
    let gain_reduction_db = Arc::new(f32_atomic(0.0));
    let params = Arc::new(ChannelParams::default());

    let gain_cb = Arc::clone(&gain_db);
    let muted_cb = Arc::clone(&muted);
    let peak_cb = Arc::clone(&peak);
    let in_peak_cb = Arc::clone(&in_peak);
    let gr_cb = Arc::clone(&gain_reduction_db);
    let params_cb = Arc::clone(&params);

    // Id gerado aqui (antes do stream existir) pra poder ser capturado pela
    // closure do callback -- usado no teste de latencia pra saber se ESTE
    // canal e o alvo do probe armado no momento (`mixer.arm_latency_probe`).
    let id = uuid::Uuid::new_v4().to_string();
    let id_cb = id.clone();
    let mixer_cb = Arc::clone(mixer);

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

    // Supressao de ruido (RNNoise via `nnnoiseless`): trabalha em frames
    // fixos de `DenoiseState::FRAME_SIZE` amostras a 48kHz (mesma limitacao
    // ja documentada de nao ter resample -- assume que o dispositivo tambem
    // captura a 48kHz). Acumula amostras cruas (pre-gain) ate ter um frame
    // completo, roda o modelo, e so entao libera o frame inteiro para o
    // resto do pipeline -- adiciona no maximo ~20ms de latencia extra,
    // so quando habilitado.
    let mut denoiser = nnnoiseless::DenoiseState::new();
    let mut denoise_in: Vec<f32> = Vec::with_capacity(nnnoiseless::DenoiseState::FRAME_SIZE);
    let mut denoise_out = vec![0.0f32; nnnoiseless::DenoiseState::FRAME_SIZE];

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

                let denoise_enabled = params_cb.denoise.enabled.load(Ordering::Relaxed);

                let mut local_peak = 0.0f32;
                let mut local_gr = 0.0f32;
                let mut run_stage = |mono: f32, local_peak: &mut f32, local_gr: &mut f32| {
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
                        let (out, gr) = compressor.process(
                            sample, sample_rate, comp_threshold, comp_ratio, comp_attack,
                            comp_release, comp_makeup,
                        );
                        sample = out;
                        *local_gr = gr;
                    } else {
                        *local_gr = 0.0;
                    }

                    let processed = if is_muted { 0.0 } else { sample };
                    *local_peak = local_peak.max(processed.abs());
                    let _ = producer.try_push(processed);
                };

                // Teste de latencia (ver Mixer::arm_latency_probe): so este
                // canal, se for o alvo armado, fica de olho no bipe voltando
                // pelo microfone. Checagem cara (lock) feita uma vez por
                // callback, nao por amostra -- o resto e so comparacao.
                const LATENCY_DETECT_THRESHOLD: f32 = 0.05;
                let is_latency_target = mixer_cb.latency_probe_active.load(Ordering::Relaxed)
                    && mixer_cb.latency_probe_channel_id.lock().unwrap().as_deref() == Some(id_cb.as_str());
                let mut latency_detected_now = false;

                let mut local_in_peak = 0.0f32;
                for frame in data.chunks(in_channels) {
                    let mono = frame.iter().sum::<f32>() / in_channels as f32;
                    local_in_peak = local_in_peak.max(mono.abs());

                    if is_latency_target && !latency_detected_now && mono.abs() > LATENCY_DETECT_THRESHOLD {
                        latency_detected_now = true;
                    }

                    if denoise_enabled {
                        // nnnoiseless espera amostras PCM16 (escala -32768..32767),
                        // mesmo passadas como f32.
                        denoise_in.push(mono * 32768.0);
                        if denoise_in.len() == nnnoiseless::DenoiseState::FRAME_SIZE {
                            denoiser.process_frame(&mut denoise_out, &denoise_in);
                            denoise_in.clear();
                            for &s in denoise_out.iter() {
                                run_stage((s / 32768.0).clamp(-1.0, 1.0), &mut local_peak, &mut local_gr);
                            }
                        }
                    } else {
                        denoise_in.clear();
                        run_stage(mono, &mut local_peak, &mut local_gr);
                    }
                }
                if latency_detected_now {
                    let mut detected_at = mixer_cb.latency_probe_detected_at.lock().unwrap();
                    if detected_at.is_none() {
                        *detected_at = Some(Instant::now());
                    }
                }

                let prev = load_f32(&peak_cb);
                if local_peak > prev {
                    store_f32(&peak_cb, local_peak);
                }
                let prev_in = load_f32(&in_peak_cb);
                if local_in_peak > prev_in {
                    store_f32(&in_peak_cb, local_in_peak);
                }
                store_f32(&gr_cb, local_gr);
            },
            move |err| eprintln!("Erro no canal de entrada: {err}"),
            None,
        )
        .map_err(|e| e.to_string())?;

    stream.play().map_err(|e| e.to_string())?;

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
            in_peak,
            gain_reduction_db,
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
