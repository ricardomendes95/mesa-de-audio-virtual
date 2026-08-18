//! IPC entre o Audio Engine (Rust) e o Electron: WebSocket local em loopback,
//! mensagens JSON. Nunca transporta audio bruto -- apenas comandos, estado e
//! telemetria (meters). Ver docs/context/ARCHITECTURE.md e DECISIONS.md.

use crate::device;
use crate::engine::EngineHandle;
use futures_util::{SinkExt, StreamExt};
use serde::{Deserialize, Serialize};
use std::sync::Arc;
use std::time::Duration;
use tokio::net::{TcpListener, TcpSocket};
use tokio::sync::broadcast;
use tokio_tungstenite::tungstenite::Message;

pub const IPC_HOST: &str = "127.0.0.1";
pub const IPC_PORT: u16 = 47812;

#[derive(Deserialize)]
#[serde(tag = "type", rename_all = "camelCase")]
enum ClientCommand {
    ListInputDevices,
    ListOutputDevices,
    ListChannels,
    GetStatus,
    CreateChannel {
        #[serde(rename = "deviceId")]
        device_id: String,
        name: Option<String>,
    },
    RemoveChannel {
        #[serde(rename = "channelId")]
        channel_id: String,
    },
    SetGain {
        #[serde(rename = "channelId")]
        channel_id: String,
        db: f32,
    },
    SetMasterGain {
        db: f32,
    },
    SetMute {
        #[serde(rename = "channelId")]
        channel_id: String,
        muted: bool,
    },
    SetSolo {
        #[serde(rename = "channelId")]
        channel_id: String,
        solo: bool,
    },
    SetOutputDevice {
        #[serde(rename = "deviceId")]
        device_id: String,
    },
    SetMonitorEnabled {
        enabled: bool,
    },
    SetVirtualOutputEnabled {
        enabled: bool,
    },
    SetDenoise {
        #[serde(rename = "channelId")]
        channel_id: String,
        enabled: bool,
    },
    SetHpf {
        #[serde(rename = "channelId")]
        channel_id: String,
        enabled: Option<bool>,
        #[serde(rename = "freqHz")]
        freq_hz: Option<f32>,
    },
    SetEqBand {
        #[serde(rename = "channelId")]
        channel_id: String,
        band: usize,
        enabled: Option<bool>,
        #[serde(rename = "freqHz")]
        freq_hz: Option<f32>,
        #[serde(rename = "gainDb")]
        gain_db: Option<f32>,
        q: Option<f32>,
    },
    SetGate {
        #[serde(rename = "channelId")]
        channel_id: String,
        enabled: Option<bool>,
        #[serde(rename = "thresholdDb")]
        threshold_db: Option<f32>,
        #[serde(rename = "attackMs")]
        attack_ms: Option<f32>,
        #[serde(rename = "holdMs")]
        hold_ms: Option<f32>,
        #[serde(rename = "releaseMs")]
        release_ms: Option<f32>,
        #[serde(rename = "rangeDb")]
        range_db: Option<f32>,
    },
    SetCompressor {
        #[serde(rename = "channelId")]
        channel_id: String,
        enabled: Option<bool>,
        #[serde(rename = "thresholdDb")]
        threshold_db: Option<f32>,
        ratio: Option<f32>,
        #[serde(rename = "attackMs")]
        attack_ms: Option<f32>,
        #[serde(rename = "releaseMs")]
        release_ms: Option<f32>,
        #[serde(rename = "makeupDb")]
        makeup_db: Option<f32>,
    },
    SetSends {
        #[serde(rename = "channelId")]
        channel_id: String,
        reverb: Option<f32>,
        delay: Option<f32>,
        chorus: Option<f32>,
    },
    GetFxParams,
    SetReverb {
        #[serde(rename = "roomSize")]
        room_size: Option<f32>,
        damping: Option<f32>,
    },
    SetDelay {
        #[serde(rename = "timeMs")]
        time_ms: Option<f32>,
        feedback: Option<f32>,
        #[serde(rename = "highCutHz")]
        high_cut_hz: Option<f32>,
    },
    SetChorus {
        #[serde(rename = "rateHz")]
        rate_hz: Option<f32>,
        #[serde(rename = "depthMs")]
        depth_ms: Option<f32>,
    },
    SetRecordingsDir {
        path: String,
    },
    StartRecording {
        name: Option<String>,
    },
    StopRecording,
    MeasureLatency {
        #[serde(rename = "channelId")]
        channel_id: String,
    },
}

#[derive(Serialize)]
#[serde(tag = "type", rename_all = "camelCase")]
enum ServerEvent {
    InputDevices {
        devices: Vec<device::DeviceInfo>,
    },
    OutputDevices {
        devices: Vec<device::DeviceInfo>,
    },
    Channels {
        channels: Vec<crate::engine::ChannelSummary>,
    },
    ChannelCreated {
        channel: crate::engine::ChannelSummary,
    },
    ChannelRemoved {
        #[serde(rename = "channelId")]
        channel_id: String,
    },
    Meters {
        channels: Vec<crate::engine::ChannelMeter>,
        #[serde(rename = "masterPeak")]
        master_peak: f32,
        #[serde(rename = "recordingActive")]
        recording_active: bool,
        #[serde(rename = "recordingElapsedSeconds")]
        recording_elapsed_seconds: u32,
    },
    RecordingStarted {
        path: String,
    },
    RecordingStopped,
    LatencyMeasuring,
    LatencyMeasured {
        ms: f32,
    },
    LatencyFailed {
        message: String,
    },
    OutputDeviceChanged {
        #[serde(rename = "deviceName")]
        device_name: String,
        #[serde(rename = "monitorEnabled")]
        monitor_enabled: bool,
    },
    VirtualOutputChanged {
        #[serde(rename = "deviceName")]
        device_name: Option<String>,
        enabled: bool,
    },
    MasterGainChanged {
        db: f32,
    },
    Status {
        #[serde(rename = "outputDeviceName")]
        output_device_name: String,
        #[serde(rename = "monitorEnabled")]
        monitor_enabled: bool,
        #[serde(rename = "virtualOutputDeviceName")]
        virtual_output_device_name: Option<String>,
        #[serde(rename = "virtualOutputEnabled")]
        virtual_output_enabled: bool,
        #[serde(rename = "masterGainDb")]
        master_gain_db: f32,
    },
    Error {
        message: String,
    },
    FxParams {
        #[serde(flatten)]
        snapshot: crate::params::FxSnapshot,
    },
    Rta {
        bands: Vec<f32>,
    },
}

fn status_event(engine: &Arc<EngineHandle>) -> ServerEvent {
    ServerEvent::Status {
        output_device_name: engine.mixer.output_device_name.lock().unwrap().clone(),
        monitor_enabled: engine.mixer.monitor_enabled.load(std::sync::atomic::Ordering::Relaxed),
        virtual_output_device_name: engine.mixer.virtual_output_device_name.lock().unwrap().clone(),
        virtual_output_enabled: engine.mixer.virtual_output_enabled.load(std::sync::atomic::Ordering::Relaxed),
        master_gain_db: engine.mixer.master_gain_db(),
    }
}

async fn handle_command(engine: &Arc<EngineHandle>, cmd: ClientCommand) -> ServerEvent {
    match cmd {
        ClientCommand::ListInputDevices => ServerEvent::InputDevices {
            devices: device::list_input_devices(),
        },
        ClientCommand::ListOutputDevices => ServerEvent::OutputDevices {
            devices: device::list_output_devices(),
        },
        ClientCommand::ListChannels => ServerEvent::Channels {
            channels: engine.mixer.list_channels(),
        },
        ClientCommand::GetStatus => status_event(engine),
        ClientCommand::CreateChannel { device_id, name } => {
            match engine.create_channel(device_id, name).await {
                Ok(channel) => ServerEvent::ChannelCreated { channel },
                Err(message) => ServerEvent::Error { message },
            }
        }
        ClientCommand::RemoveChannel { channel_id } => {
            match engine.remove_channel(channel_id.clone()).await {
                Ok(()) => ServerEvent::ChannelRemoved { channel_id },
                Err(message) => ServerEvent::Error { message },
            }
        }
        ClientCommand::SetGain { channel_id, db } => match engine.mixer.set_gain(&channel_id, db) {
            Ok(()) => ServerEvent::Channels {
                channels: engine.mixer.list_channels(),
            },
            Err(message) => ServerEvent::Error { message },
        },
        ClientCommand::SetMute { channel_id, muted } => {
            match engine.mixer.set_mute(&channel_id, muted) {
                Ok(()) => ServerEvent::Channels {
                    channels: engine.mixer.list_channels(),
                },
                Err(message) => ServerEvent::Error { message },
            }
        }
        ClientCommand::SetMasterGain { db } => {
            engine.mixer.set_master_gain(db);
            ServerEvent::MasterGainChanged { db: engine.mixer.master_gain_db() }
        }
        ClientCommand::SetSolo { channel_id, solo } => match engine.mixer.set_solo(&channel_id, solo) {
            Ok(()) => ServerEvent::Channels { channels: engine.mixer.list_channels() },
            Err(message) => ServerEvent::Error { message },
        },
        ClientCommand::SetOutputDevice { device_id } => {
            match engine.set_output_device(device_id).await {
                Ok(()) => ServerEvent::OutputDeviceChanged {
                    device_name: engine.mixer.output_device_name.lock().unwrap().clone(),
                    monitor_enabled: engine.mixer.monitor_enabled.load(std::sync::atomic::Ordering::Relaxed),
                },
                Err(message) => ServerEvent::Error { message },
            }
        }
        ClientCommand::SetMonitorEnabled { enabled } => {
            match engine.set_monitor_enabled(enabled).await {
                Ok(()) => ServerEvent::OutputDeviceChanged {
                    device_name: engine.mixer.output_device_name.lock().unwrap().clone(),
                    monitor_enabled: engine.mixer.monitor_enabled.load(std::sync::atomic::Ordering::Relaxed),
                },
                Err(message) => ServerEvent::Error { message },
            }
        }
        ClientCommand::SetDenoise { channel_id, enabled } => {
            match engine.mixer.set_denoise(&channel_id, enabled) {
                Ok(()) => ServerEvent::Channels { channels: engine.mixer.list_channels() },
                Err(message) => ServerEvent::Error { message },
            }
        }
        ClientCommand::SetHpf { channel_id, enabled, freq_hz } => {
            match engine.mixer.set_hpf(&channel_id, enabled, freq_hz) {
                Ok(()) => ServerEvent::Channels { channels: engine.mixer.list_channels() },
                Err(message) => ServerEvent::Error { message },
            }
        }
        ClientCommand::SetEqBand { channel_id, band, enabled, freq_hz, gain_db, q } => {
            match engine.mixer.set_eq_band(&channel_id, band, enabled, freq_hz, gain_db, q) {
                Ok(()) => ServerEvent::Channels { channels: engine.mixer.list_channels() },
                Err(message) => ServerEvent::Error { message },
            }
        }
        ClientCommand::SetGate { channel_id, enabled, threshold_db, attack_ms, hold_ms, release_ms, range_db } => {
            match engine.mixer.set_gate(&channel_id, enabled, threshold_db, attack_ms, hold_ms, release_ms, range_db) {
                Ok(()) => ServerEvent::Channels { channels: engine.mixer.list_channels() },
                Err(message) => ServerEvent::Error { message },
            }
        }
        ClientCommand::SetCompressor { channel_id, enabled, threshold_db, ratio, attack_ms, release_ms, makeup_db } => {
            match engine.mixer.set_compressor(&channel_id, enabled, threshold_db, ratio, attack_ms, release_ms, makeup_db) {
                Ok(()) => ServerEvent::Channels { channels: engine.mixer.list_channels() },
                Err(message) => ServerEvent::Error { message },
            }
        }
        ClientCommand::SetSends { channel_id, reverb, delay, chorus } => {
            match engine.mixer.set_sends(&channel_id, reverb, delay, chorus) {
                Ok(()) => ServerEvent::Channels { channels: engine.mixer.list_channels() },
                Err(message) => ServerEvent::Error { message },
            }
        }
        ClientCommand::GetFxParams => ServerEvent::FxParams { snapshot: engine.mixer.fx_snapshot() },
        ClientCommand::SetReverb { room_size, damping } => {
            engine.mixer.set_reverb(room_size, damping);
            ServerEvent::FxParams { snapshot: engine.mixer.fx_snapshot() }
        }
        ClientCommand::SetDelay { time_ms, feedback, high_cut_hz } => {
            engine.mixer.set_delay(time_ms, feedback, high_cut_hz);
            ServerEvent::FxParams { snapshot: engine.mixer.fx_snapshot() }
        }
        ClientCommand::SetChorus { rate_hz, depth_ms } => {
            engine.mixer.set_chorus(rate_hz, depth_ms);
            ServerEvent::FxParams { snapshot: engine.mixer.fx_snapshot() }
        }
        ClientCommand::SetRecordingsDir { path } => {
            engine.mixer.set_recordings_dir(path);
            status_event(engine)
        }
        ClientCommand::SetVirtualOutputEnabled { enabled } => {
            match engine.set_virtual_output_enabled(enabled).await {
                Ok(()) => ServerEvent::VirtualOutputChanged {
                    device_name: engine.mixer.virtual_output_device_name.lock().unwrap().clone(),
                    enabled: engine.mixer.virtual_output_enabled.load(std::sync::atomic::Ordering::Relaxed),
                },
                Err(message) => ServerEvent::Error { message },
            }
        }
        ClientCommand::StartRecording { name } => match engine.start_recording(name).await {
            Ok(path) => ServerEvent::RecordingStarted { path },
            Err(message) => ServerEvent::Error { message },
        },
        ClientCommand::StopRecording => match engine.stop_recording().await {
            Ok(()) => ServerEvent::RecordingStopped,
            Err(message) => ServerEvent::Error { message },
        },
        ClientCommand::MeasureLatency { channel_id } => match engine.mixer.arm_latency_probe(&channel_id) {
            Ok(()) => ServerEvent::LatencyMeasuring,
            Err(message) => ServerEvent::LatencyFailed { message },
        },
    }
}

async fn handle_connection(
    stream: tokio::net::TcpStream,
    engine: Arc<EngineHandle>,
    mut meter_rx: broadcast::Receiver<String>,
) {
    let ws_stream = match tokio_tungstenite::accept_async(stream).await {
        Ok(s) => s,
        Err(e) => {
            eprintln!("Falha no handshake WebSocket: {e}");
            return;
        }
    };
    let (mut sink, mut stream) = ws_stream.split();

    loop {
        tokio::select! {
            incoming = stream.next() => {
                let Some(Ok(msg)) = incoming else { break; };
                if let Message::Text(text) = msg {
                    let event = match serde_json::from_str::<ClientCommand>(&text) {
                        Ok(cmd) => handle_command(&engine, cmd).await,
                        Err(e) => ServerEvent::Error { message: format!("comando invalido: {e}") },
                    };
                    if let Ok(json) = serde_json::to_string(&event) {
                        if sink.send(Message::Text(json.into())).await.is_err() {
                            break;
                        }
                    }
                }
            }
            meters = meter_rx.recv() => {
                match meters {
                    Ok(json) => {
                        if sink.send(Message::Text(json.into())).await.is_err() {
                            break;
                        }
                    }
                    Err(_) => continue,
                }
            }
        }
    }
}

/// Faz bind com `SO_REUSEADDR` para nao falhar quando a porta ainda esta em
/// TIME_WAIT de uma execucao anterior do engine (comum em dev, ao
/// reiniciar o Electron/engine repetidamente em pouco tempo).
async fn bind_with_reuseaddr(addr: &str) -> std::io::Result<TcpListener> {
    let socket_addr: std::net::SocketAddr = addr
        .parse()
        .map_err(|e| std::io::Error::new(std::io::ErrorKind::InvalidInput, format!("{e}")))?;
    let socket = TcpSocket::new_v4()?;
    socket.set_reuseaddr(true)?;
    socket.bind(socket_addr)?;
    socket.listen(128)
}

pub async fn run_server(engine: Arc<EngineHandle>, meter_tx: broadcast::Sender<String>) {
    let addr = format!("{IPC_HOST}:{IPC_PORT}");
    let listener = match bind_with_reuseaddr(&addr).await {
        Ok(l) => l,
        Err(e) => {
            eprintln!("Nao foi possivel abrir o IPC em {addr}: {e}");
            return;
        }
    };
    println!("IPC do Audio Engine escutando em ws://{addr}");

    loop {
        let (stream, _) = match listener.accept().await {
            Ok(pair) => pair,
            Err(e) => {
                eprintln!("Erro ao aceitar conexao IPC: {e}");
                continue;
            }
        };
        let engine = Arc::clone(&engine);
        let meter_rx = meter_tx.subscribe();
        tokio::spawn(handle_connection(stream, engine, meter_rx));
    }
}

pub async fn run_meter_broadcast(engine: Arc<EngineHandle>, meter_tx: broadcast::Sender<String>) {
    let mut interval = tokio::time::interval(Duration::from_millis(100));
    loop {
        interval.tick().await;
        if meter_tx.receiver_count() == 0 {
            continue;
        }
        let snapshot = engine.mixer.drain_meters();
        let event = ServerEvent::Meters {
            channels: snapshot.channels,
            master_peak: snapshot.master_peak,
            recording_active: engine.recorder.is_active(),
            recording_elapsed_seconds: engine.recorder.elapsed_seconds(),
        };
        if let Ok(json) = serde_json::to_string(&event) {
            let _ = meter_tx.send(json);
        }

        if let Some(result) = engine.mixer.poll_latency_probe() {
            let latency_event = match result {
                Ok(ms) => ServerEvent::LatencyMeasured { ms },
                Err(message) => ServerEvent::LatencyFailed { message },
            };
            if let Ok(json) = serde_json::to_string(&latency_event) {
                let _ = meter_tx.send(json);
            }
        }
    }
}

pub async fn run_rta_broadcast(engine: Arc<EngineHandle>, meter_tx: broadcast::Sender<String>) {
    let mut interval = tokio::time::interval(Duration::from_millis(150));
    let mut analyzer = crate::analyzer::RtaAnalyzer::new(engine.mixer.output_sample_rate());
    loop {
        interval.tick().await;
        if meter_tx.receiver_count() == 0 {
            continue;
        }
        if let Some(bands) = analyzer.compute(&engine.mixer) {
            let event = ServerEvent::Rta { bands };
            if let Ok(json) = serde_json::to_string(&event) {
                let _ = meter_tx.send(json);
            }
        }
    }
}
