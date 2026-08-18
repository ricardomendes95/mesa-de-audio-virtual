//! Parametros de DSP por canal, expostos como atomics (lock-free) para
//! serem lidos a cada bloco de audio pela thread do canal e escritos pelo
//! IPC assincrono sem round-trip pela thread de audio dedicada (ver
//! docs/context/DECISIONS.md). O processamento em si (biquads, envelopes)
//! fica em `dsp.rs`; aqui e so o estado compartilhado + snapshot p/ JSON.

use serde::Serialize;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};

fn f32_atomic(v: f32) -> AtomicU32 {
    AtomicU32::new(v.to_bits())
}
pub fn load_f32(a: &AtomicU32) -> f32 {
    f32::from_bits(a.load(Ordering::Relaxed))
}
fn store_f32(a: &AtomicU32, v: f32) {
    a.store(v.to_bits(), Ordering::Relaxed);
}

pub struct HpfParams {
    pub enabled: AtomicBool,
    pub freq_hz: AtomicU32,
}

impl Default for HpfParams {
    fn default() -> Self {
        HpfParams { enabled: AtomicBool::new(false), freq_hz: f32_atomic(80.0) }
    }
}

pub struct EqBandParams {
    pub enabled: AtomicBool,
    pub freq_hz: AtomicU32,
    pub gain_db: AtomicU32,
    pub q: AtomicU32,
}

impl EqBandParams {
    fn new(freq_hz: f32) -> Self {
        EqBandParams {
            enabled: AtomicBool::new(false),
            freq_hz: f32_atomic(freq_hz),
            gain_db: f32_atomic(0.0),
            q: f32_atomic(1.0),
        }
    }
}

pub struct GateParams {
    pub enabled: AtomicBool,
    pub threshold_db: AtomicU32,
    pub attack_ms: AtomicU32,
    pub hold_ms: AtomicU32,
    pub release_ms: AtomicU32,
    pub range_db: AtomicU32,
}

impl Default for GateParams {
    fn default() -> Self {
        // Valores default espelham o exemplo da secao 11 do doc de requisitos.
        GateParams {
            enabled: AtomicBool::new(false),
            threshold_db: f32_atomic(-45.0),
            attack_ms: f32_atomic(5.0),
            hold_ms: f32_atomic(100.0),
            release_ms: f32_atomic(250.0),
            range_db: f32_atomic(-80.0),
        }
    }
}

pub struct CompressorParams {
    pub enabled: AtomicBool,
    pub threshold_db: AtomicU32,
    pub ratio: AtomicU32,
    pub attack_ms: AtomicU32,
    pub release_ms: AtomicU32,
    pub makeup_db: AtomicU32,
}

impl Default for CompressorParams {
    fn default() -> Self {
        // Valores default espelham o exemplo da secao 12 do doc de requisitos.
        CompressorParams {
            enabled: AtomicBool::new(false),
            threshold_db: f32_atomic(-18.0),
            ratio: f32_atomic(3.0),
            attack_ms: f32_atomic(10.0),
            release_ms: f32_atomic(150.0),
            makeup_db: f32_atomic(3.0),
        }
    }
}

/// Supressao de ruido por IA (RNNoise via crate `nnnoiseless`) -- roda antes
/// do resto do pipeline (gain/HPF/gate/EQ/compressor), sobre o sinal cru do
/// microfone. Ver `engine.rs::create_channel` para o processamento real.
pub struct DenoiseParams {
    pub enabled: AtomicBool,
}

impl Default for DenoiseParams {
    fn default() -> Self {
        DenoiseParams { enabled: AtomicBool::new(false) }
    }
}

/// Quanto do sinal pos-DSP do canal e enviado para cada bus de efeito
/// (0.0 = 0%, 1.0 = 100%) -- seção 13 do doc de requisitos.
pub struct SendsParams {
    pub reverb: AtomicU32,
    pub delay: AtomicU32,
    pub chorus: AtomicU32,
}

impl Default for SendsParams {
    fn default() -> Self {
        SendsParams { reverb: f32_atomic(0.0), delay: f32_atomic(0.0), chorus: f32_atomic(0.0) }
    }
}

pub struct ChannelParams {
    pub denoise: DenoiseParams,
    pub hpf: HpfParams,
    pub eq: [EqBandParams; 4],
    pub gate: GateParams,
    pub compressor: CompressorParams,
    pub sends: SendsParams,
}

impl Default for ChannelParams {
    fn default() -> Self {
        // Frequencias default das 4 bandas espelham o exemplo da secao 8
        // (LOW, LOW MID, HIGH MID, HIGH).
        ChannelParams {
            denoise: DenoiseParams::default(),
            hpf: HpfParams::default(),
            eq: [
                EqBandParams::new(120.0),
                EqBandParams::new(500.0),
                EqBandParams::new(2500.0),
                EqBandParams::new(10_000.0),
            ],
            gate: GateParams::default(),
            compressor: CompressorParams::default(),
            sends: SendsParams::default(),
        }
    }
}

/// Parametros globais dos 3 buses de FX (compartilhados por todos os
/// canais que enviam sinal para eles) -- seção 13 do doc de requisitos.
pub struct ReverbBusParams {
    pub room_size: AtomicU32,
    pub damping: AtomicU32,
}
impl Default for ReverbBusParams {
    fn default() -> Self {
        ReverbBusParams { room_size: f32_atomic(0.5), damping: f32_atomic(0.5) }
    }
}

pub struct DelayBusParams {
    pub time_ms: AtomicU32,
    pub feedback: AtomicU32,
    pub high_cut_hz: AtomicU32,
}
impl Default for DelayBusParams {
    fn default() -> Self {
        DelayBusParams {
            time_ms: f32_atomic(350.0),
            feedback: f32_atomic(0.35),
            high_cut_hz: f32_atomic(5000.0),
        }
    }
}

pub struct ChorusBusParams {
    pub rate_hz: AtomicU32,
    pub depth_ms: AtomicU32,
}
impl Default for ChorusBusParams {
    fn default() -> Self {
        ChorusBusParams { rate_hz: f32_atomic(0.8), depth_ms: f32_atomic(3.0) }
    }
}

#[derive(Default)]
pub struct FxParams {
    pub reverb: ReverbBusParams,
    pub delay: DelayBusParams,
    pub chorus: ChorusBusParams,
}

#[derive(Serialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct SendsSnapshot {
    pub reverb: f32,
    pub delay: f32,
    pub chorus: f32,
}

#[derive(Serialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct FxSnapshot {
    pub reverb_room_size: f32,
    pub reverb_damping: f32,
    pub delay_time_ms: f32,
    pub delay_feedback: f32,
    pub delay_high_cut_hz: f32,
    pub chorus_rate_hz: f32,
    pub chorus_depth_ms: f32,
}

impl FxParams {
    pub fn snapshot(&self) -> FxSnapshot {
        FxSnapshot {
            reverb_room_size: load_f32(&self.reverb.room_size),
            reverb_damping: load_f32(&self.reverb.damping),
            delay_time_ms: load_f32(&self.delay.time_ms),
            delay_feedback: load_f32(&self.delay.feedback),
            delay_high_cut_hz: load_f32(&self.delay.high_cut_hz),
            chorus_rate_hz: load_f32(&self.chorus.rate_hz),
            chorus_depth_ms: load_f32(&self.chorus.depth_ms),
        }
    }

    pub fn set_reverb(&self, room_size: Option<f32>, damping: Option<f32>) {
        if let Some(v) = room_size {
            store_f32(&self.reverb.room_size, v.clamp(0.0, 1.0));
        }
        if let Some(v) = damping {
            store_f32(&self.reverb.damping, v.clamp(0.0, 1.0));
        }
    }

    pub fn set_delay(&self, time_ms: Option<f32>, feedback: Option<f32>, high_cut_hz: Option<f32>) {
        if let Some(v) = time_ms {
            store_f32(&self.delay.time_ms, v.clamp(1.0, 2000.0));
        }
        if let Some(v) = feedback {
            store_f32(&self.delay.feedback, v.clamp(0.0, 0.95));
        }
        if let Some(v) = high_cut_hz {
            store_f32(&self.delay.high_cut_hz, v.clamp(200.0, 20_000.0));
        }
    }

    pub fn set_chorus(&self, rate_hz: Option<f32>, depth_ms: Option<f32>) {
        if let Some(v) = rate_hz {
            store_f32(&self.chorus.rate_hz, v.clamp(0.01, 10.0));
        }
        if let Some(v) = depth_ms {
            store_f32(&self.chorus.depth_ms, v.clamp(0.1, 20.0));
        }
    }
}

#[derive(Serialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct HpfSnapshot {
    pub enabled: bool,
    pub freq_hz: f32,
}

#[derive(Serialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct EqBandSnapshot {
    pub enabled: bool,
    pub freq_hz: f32,
    pub gain_db: f32,
    pub q: f32,
}

#[derive(Serialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct GateSnapshot {
    pub enabled: bool,
    pub threshold_db: f32,
    pub attack_ms: f32,
    pub hold_ms: f32,
    pub release_ms: f32,
    pub range_db: f32,
}

#[derive(Serialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct CompressorSnapshot {
    pub enabled: bool,
    pub threshold_db: f32,
    pub ratio: f32,
    pub attack_ms: f32,
    pub release_ms: f32,
    pub makeup_db: f32,
}

#[derive(Serialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct DenoiseSnapshot {
    pub enabled: bool,
}

#[derive(Serialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct ChannelDspSnapshot {
    pub denoise: DenoiseSnapshot,
    pub hpf: HpfSnapshot,
    pub eq: [EqBandSnapshot; 4],
    pub gate: GateSnapshot,
    pub compressor: CompressorSnapshot,
    pub sends: SendsSnapshot,
}

impl ChannelParams {
    pub fn snapshot(&self) -> ChannelDspSnapshot {
        ChannelDspSnapshot {
            denoise: DenoiseSnapshot {
                enabled: self.denoise.enabled.load(Ordering::Relaxed),
            },
            hpf: HpfSnapshot {
                enabled: self.hpf.enabled.load(Ordering::Relaxed),
                freq_hz: load_f32(&self.hpf.freq_hz),
            },
            eq: std::array::from_fn(|i| {
                let b = &self.eq[i];
                EqBandSnapshot {
                    enabled: b.enabled.load(Ordering::Relaxed),
                    freq_hz: load_f32(&b.freq_hz),
                    gain_db: load_f32(&b.gain_db),
                    q: load_f32(&b.q),
                }
            }),
            gate: GateSnapshot {
                enabled: self.gate.enabled.load(Ordering::Relaxed),
                threshold_db: load_f32(&self.gate.threshold_db),
                attack_ms: load_f32(&self.gate.attack_ms),
                hold_ms: load_f32(&self.gate.hold_ms),
                release_ms: load_f32(&self.gate.release_ms),
                range_db: load_f32(&self.gate.range_db),
            },
            compressor: CompressorSnapshot {
                enabled: self.compressor.enabled.load(Ordering::Relaxed),
                threshold_db: load_f32(&self.compressor.threshold_db),
                ratio: load_f32(&self.compressor.ratio),
                attack_ms: load_f32(&self.compressor.attack_ms),
                release_ms: load_f32(&self.compressor.release_ms),
                makeup_db: load_f32(&self.compressor.makeup_db),
            },
            sends: SendsSnapshot {
                reverb: load_f32(&self.sends.reverb),
                delay: load_f32(&self.sends.delay),
                chorus: load_f32(&self.sends.chorus),
            },
        }
    }

    pub fn set_sends(&self, reverb: Option<f32>, delay: Option<f32>, chorus: Option<f32>) {
        if let Some(v) = reverb {
            store_f32(&self.sends.reverb, v.clamp(0.0, 1.0));
        }
        if let Some(v) = delay {
            store_f32(&self.sends.delay, v.clamp(0.0, 1.0));
        }
        if let Some(v) = chorus {
            store_f32(&self.sends.chorus, v.clamp(0.0, 1.0));
        }
    }

    pub fn set_denoise(&self, enabled: bool) {
        self.denoise.enabled.store(enabled, Ordering::Relaxed);
    }

    pub fn set_hpf(&self, enabled: Option<bool>, freq_hz: Option<f32>) {
        if let Some(e) = enabled {
            self.hpf.enabled.store(e, Ordering::Relaxed);
        }
        if let Some(f) = freq_hz {
            store_f32(&self.hpf.freq_hz, f.clamp(20.0, 300.0));
        }
    }

    pub fn set_eq_band(
        &self,
        band: usize,
        enabled: Option<bool>,
        freq_hz: Option<f32>,
        gain_db: Option<f32>,
        q: Option<f32>,
    ) -> Result<(), String> {
        let b = self.eq.get(band).ok_or("banda de EQ invalida (use 0-3)")?;
        if let Some(e) = enabled {
            b.enabled.store(e, Ordering::Relaxed);
        }
        if let Some(f) = freq_hz {
            store_f32(&b.freq_hz, f.clamp(20.0, 20_000.0));
        }
        if let Some(g) = gain_db {
            store_f32(&b.gain_db, g.clamp(-18.0, 18.0));
        }
        if let Some(q_val) = q {
            store_f32(&b.q, q_val.clamp(0.1, 10.0));
        }
        Ok(())
    }

    #[allow(clippy::too_many_arguments)]
    pub fn set_gate(
        &self,
        enabled: Option<bool>,
        threshold_db: Option<f32>,
        attack_ms: Option<f32>,
        hold_ms: Option<f32>,
        release_ms: Option<f32>,
        range_db: Option<f32>,
    ) {
        let g = &self.gate;
        if let Some(e) = enabled {
            g.enabled.store(e, Ordering::Relaxed);
        }
        if let Some(v) = threshold_db {
            store_f32(&g.threshold_db, v.clamp(-80.0, 0.0));
        }
        if let Some(v) = attack_ms {
            store_f32(&g.attack_ms, v.clamp(0.1, 500.0));
        }
        if let Some(v) = hold_ms {
            store_f32(&g.hold_ms, v.clamp(0.0, 2000.0));
        }
        if let Some(v) = release_ms {
            store_f32(&g.release_ms, v.clamp(1.0, 4000.0));
        }
        if let Some(v) = range_db {
            store_f32(&g.range_db, v.clamp(-96.0, 0.0));
        }
    }

    #[allow(clippy::too_many_arguments)]
    pub fn set_compressor(
        &self,
        enabled: Option<bool>,
        threshold_db: Option<f32>,
        ratio: Option<f32>,
        attack_ms: Option<f32>,
        release_ms: Option<f32>,
        makeup_db: Option<f32>,
    ) {
        let c = &self.compressor;
        if let Some(e) = enabled {
            c.enabled.store(e, Ordering::Relaxed);
        }
        if let Some(v) = threshold_db {
            store_f32(&c.threshold_db, v.clamp(-60.0, 0.0));
        }
        if let Some(v) = ratio {
            store_f32(&c.ratio, v.clamp(1.0, 20.0));
        }
        if let Some(v) = attack_ms {
            store_f32(&c.attack_ms, v.clamp(0.1, 200.0));
        }
        if let Some(v) = release_ms {
            store_f32(&c.release_ms, v.clamp(5.0, 2000.0));
        }
        if let Some(v) = makeup_db {
            store_f32(&c.makeup_db, v.clamp(0.0, 24.0));
        }
    }
}
