//! Primitivas de DSP: biquad (RBJ Audio Cookbook), noise gate e compressor
//! por envelope follower. Tudo aqui roda dentro do callback de audio (thread
//! dedicada de cada stream) -- nenhuma alocacao, nenhum lock. Os parametros
//! (frequencia, threshold, etc.) chegam via atomics compartilhados com o
//! `Mixer`; o estado interno do filtro (coeficientes, memoria z1/z2,
//! envelope) fica em variaveis locais capturadas pela closure do stream e so
//! e recalculado quando os atomics mudam de valor (comparando com o ultimo
//! valor usado), para nao gastar cos/sin a cada amostra.

use std::f32::consts::PI;

#[derive(Clone, Copy, Default)]
pub struct Biquad {
    b0: f32,
    b1: f32,
    b2: f32,
    a1: f32,
    a2: f32,
    z1: f32,
    z2: f32,
}

impl Biquad {
    pub fn process(&mut self, x: f32) -> f32 {
        let y = self.b0 * x + self.z1;
        self.z1 = self.b1 * x - self.a1 * y + self.z2;
        self.z2 = self.b2 * x - self.a2 * y;
        y
    }

    pub fn highpass(sample_rate: f32, freq: f32, q: f32) -> Biquad {
        let w0 = 2.0 * PI * freq.max(1.0) / sample_rate;
        let (sin_w0, cos_w0) = w0.sin_cos();
        let alpha = sin_w0 / (2.0 * q.max(0.01));

        let b0 = (1.0 + cos_w0) / 2.0;
        let b1 = -(1.0 + cos_w0);
        let b2 = (1.0 + cos_w0) / 2.0;
        let a0 = 1.0 + alpha;
        let a1 = -2.0 * cos_w0;
        let a2 = 1.0 - alpha;

        Biquad {
            b0: b0 / a0,
            b1: b1 / a0,
            b2: b2 / a0,
            a1: a1 / a0,
            a2: a2 / a0,
            z1: 0.0,
            z2: 0.0,
        }
    }

    pub fn peaking(sample_rate: f32, freq: f32, gain_db: f32, q: f32) -> Biquad {
        let a = 10f32.powf(gain_db / 40.0);
        let w0 = 2.0 * PI * freq.max(1.0) / sample_rate;
        let (sin_w0, cos_w0) = w0.sin_cos();
        let alpha = sin_w0 / (2.0 * q.max(0.01));

        let b0 = 1.0 + alpha * a;
        let b1 = -2.0 * cos_w0;
        let b2 = 1.0 - alpha * a;
        let a0 = 1.0 + alpha / a;
        let a1 = -2.0 * cos_w0;
        let a2 = 1.0 - alpha / a;

        Biquad {
            b0: b0 / a0,
            b1: b1 / a0,
            b2: b2 / a0,
            a1: a1 / a0,
            a2: a2 / a0,
            z1: 0.0,
            z2: 0.0,
        }
    }
}

fn ms_to_coeff(ms: f32, sample_rate: f32) -> f32 {
    if ms <= 0.0 {
        return 0.0;
    }
    (-1.0 / (ms * 0.001 * sample_rate)).exp()
}

/// Noise gate com envelope follower (attack/hold/release) e range (atenuacao
/// maxima quando fechado, em vez de silencio total -- seção 11 do doc).
pub struct Gate {
    envelope_db: f32,
    hold_counter: u32,
}

impl Gate {
    pub fn new() -> Self {
        Gate { envelope_db: -120.0, hold_counter: 0 }
    }

    #[allow(clippy::too_many_arguments)]
    pub fn process(
        &mut self,
        x: f32,
        sample_rate: f32,
        threshold_db: f32,
        attack_ms: f32,
        hold_ms: f32,
        release_ms: f32,
        range_db: f32,
    ) -> f32 {
        let input_db = 20.0 * x.abs().max(1e-8).log10();

        if input_db > self.envelope_db {
            let a = ms_to_coeff(attack_ms, sample_rate);
            self.envelope_db = a * self.envelope_db + (1.0 - a) * input_db;
            self.hold_counter = (hold_ms * 0.001 * sample_rate) as u32;
        } else if self.hold_counter > 0 {
            self.hold_counter -= 1;
        } else {
            let r = ms_to_coeff(release_ms, sample_rate);
            self.envelope_db = r * self.envelope_db + (1.0 - r) * input_db;
        }

        let gain_db = if self.envelope_db < threshold_db {
            let below = threshold_db - self.envelope_db;
            (-below).max(range_db)
        } else {
            0.0
        };

        x * 10f32.powf(gain_db / 20.0)
    }
}

/// Compressor feed-forward classico: threshold/ratio/attack/release/makeup.
pub struct Compressor {
    envelope_db: f32,
}

impl Compressor {
    pub fn new() -> Self {
        Compressor { envelope_db: -120.0 }
    }

    /// Retorna a amostra processada e a reducao de ganho aplicada nesse
    /// instante (em dB, sempre >= 0) -- usada pelo medidor COMP da UI
    /// (ver `docs/imagens/dyn.png`, coluna IN/OUT/COMP ao lado do grafico).
    #[allow(clippy::too_many_arguments)]
    pub fn process(
        &mut self,
        x: f32,
        sample_rate: f32,
        threshold_db: f32,
        ratio: f32,
        attack_ms: f32,
        release_ms: f32,
        makeup_db: f32,
    ) -> (f32, f32) {
        let input_db = 20.0 * x.abs().max(1e-8).log10();

        let coeff = if input_db > self.envelope_db {
            ms_to_coeff(attack_ms, sample_rate)
        } else {
            ms_to_coeff(release_ms, sample_rate)
        };
        self.envelope_db = coeff * self.envelope_db + (1.0 - coeff) * input_db;

        let gain_reduction_db = if self.envelope_db > threshold_db {
            let over = self.envelope_db - threshold_db;
            over - over / ratio.max(1.0)
        } else {
            0.0
        };

        (x * 10f32.powf((makeup_db - gain_reduction_db) / 20.0), gain_reduction_db)
    }
}

/// Limiter simples (brick-wall) por envelope follower rapido, usado no
/// Master. Nao e lookahead -- pode deixar picos muito curtos passarem;
/// suficiente para o MVP, revisar se necessario (ver DECISIONS.md).
pub struct Limiter {
    envelope: f32,
}

impl Limiter {
    pub fn new() -> Self {
        Limiter { envelope: 0.0 }
    }

    pub fn process(&mut self, x: f32, sample_rate: f32, ceiling_db: f32) -> f32 {
        let ceiling = 10f32.powf(ceiling_db / 20.0);
        let input_abs = x.abs();

        let coeff = if input_abs > self.envelope {
            ms_to_coeff(1.0, sample_rate)
        } else {
            ms_to_coeff(50.0, sample_rate)
        };
        self.envelope = coeff * self.envelope + (1.0 - coeff) * input_abs;

        if self.envelope > ceiling {
            x * (ceiling / self.envelope)
        } else {
            x
        }
    }
}
