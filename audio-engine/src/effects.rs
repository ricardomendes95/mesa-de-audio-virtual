//! Processadores de efeito compartilhados (buses globais): Reverb, Delay,
//! Chorus. Cada canal envia uma quantidade (0..1) do seu sinal pos-DSP para
//! cada bus (ver `params::SendsParams`); o Master soma o retorno *wet* de
//! cada processador ao mix seco dos canais. Nenhum destes processa o sinal
//! seco -- devolvem so o sinal processado, o "dry" ja esta no mix via cada
//! canal (evita duplicar o sinal original e simplifica os parametros).
//!
//! Simplificacoes conhecidas do MVP (ver docs/context/DECISIONS.md):
//! - Reverb sem pre-delay ajustavel (fixo em zero).
//! - Delay so tem high-cut no loop de feedback, sem low-cut.
//! - Chorus de voz unica (a Ui16 real tem multiplas vozes).

use std::f32::consts::PI;

struct Comb {
    buffer: Vec<f32>,
    pos: usize,
    feedback: f32,
    damp: f32,
    filter_store: f32,
}

impl Comb {
    fn new(size: usize) -> Self {
        Comb { buffer: vec![0.0; size.max(1)], pos: 0, feedback: 0.5, damp: 0.5, filter_store: 0.0 }
    }
    fn process(&mut self, x: f32) -> f32 {
        let output = self.buffer[self.pos];
        self.filter_store = output * (1.0 - self.damp) + self.filter_store * self.damp;
        self.buffer[self.pos] = x + self.filter_store * self.feedback;
        self.pos = (self.pos + 1) % self.buffer.len();
        output
    }
}

struct AllPass {
    buffer: Vec<f32>,
    pos: usize,
}

impl AllPass {
    const FEEDBACK: f32 = 0.5;

    fn process(&mut self, x: f32) -> f32 {
        let buffered = self.buffer[self.pos];
        let output = -x + buffered;
        self.buffer[self.pos] = x + buffered * Self::FEEDBACK;
        self.pos = (self.pos + 1) % self.buffer.len();
        output
    }
}

/// Reverb algoritmico estilo Schroeder/Freeverb: 4 combs em paralelo + 2
/// allpass em serie. `room_size` e `damping` vao de 0.0 a 1.0.
pub struct Reverb {
    combs: [Comb; 4],
    allpasses: [AllPass; 2],
}

impl Reverb {
    pub fn new(sample_rate: f32) -> Self {
        let scale = sample_rate / 44100.0;
        let comb_lengths = [1116usize, 1188, 1277, 1356].map(|l| ((l as f32) * scale) as usize);
        let allpass_lengths = [556usize, 441].map(|l| ((l as f32) * scale) as usize);
        Reverb {
            combs: comb_lengths.map(Comb::new),
            allpasses: allpass_lengths.map(|len| AllPass { buffer: vec![0.0; len.max(1)], pos: 0 }),
        }
    }

    pub fn process(&mut self, x: f32, room_size: f32, damping: f32) -> f32 {
        let feedback = 0.28 + room_size.clamp(0.0, 1.0) * 0.7;
        for c in self.combs.iter_mut() {
            c.feedback = feedback;
            c.damp = damping.clamp(0.0, 1.0);
        }
        let mut wet = 0.0;
        for c in self.combs.iter_mut() {
            wet += c.process(x);
        }
        wet *= 0.25;
        for ap in self.allpasses.iter_mut() {
            wet = ap.process(wet);
        }
        wet
    }
}

/// Delay simples com feedback e high-cut (one-pole lowpass) no loop.
pub struct Delay {
    buffer: Vec<f32>,
    write_pos: usize,
    lp_state: f32,
}

impl Delay {
    pub fn new(sample_rate: f32) -> Self {
        let max_samples = (sample_rate * 2.5) as usize;
        Delay { buffer: vec![0.0; max_samples.max(1)], write_pos: 0, lp_state: 0.0 }
    }

    pub fn process(&mut self, x: f32, sample_rate: f32, time_ms: f32, feedback: f32, high_cut_hz: f32) -> f32 {
        let len = self.buffer.len();
        let delay_samples = ((time_ms * 0.001 * sample_rate) as usize).clamp(1, len - 1);
        let read_pos = (self.write_pos + len - delay_samples) % len;
        let delayed = self.buffer[read_pos];

        let alpha = (-2.0 * PI * high_cut_hz.max(20.0) / sample_rate).exp();
        self.lp_state = delayed * (1.0 - alpha) + self.lp_state * alpha;

        self.buffer[self.write_pos] = x + self.lp_state * feedback.clamp(0.0, 0.97);
        self.write_pos = (self.write_pos + 1) % len;

        delayed
    }
}

/// Chorus de voz unica: delay curto modulado por um LFO senoidal.
pub struct Chorus {
    buffer: Vec<f32>,
    write_pos: usize,
    phase: f32,
}

impl Chorus {
    pub fn new(sample_rate: f32) -> Self {
        let max_samples = (sample_rate * 0.05) as usize + 8;
        Chorus { buffer: vec![0.0; max_samples.max(8)], write_pos: 0, phase: 0.0 }
    }

    pub fn process(&mut self, x: f32, sample_rate: f32, rate_hz: f32, depth_ms: f32) -> f32 {
        let len = self.buffer.len();
        self.buffer[self.write_pos] = x;

        self.phase += rate_hz.max(0.01) / sample_rate;
        if self.phase >= 1.0 {
            self.phase -= 1.0;
        }
        let lfo = (self.phase * 2.0 * PI).sin();
        let base_delay = (depth_ms.max(0.1) * 0.001 * sample_rate).max(1.0);
        let delay_samples = base_delay * (0.5 + 0.5 * lfo);

        let mut read_pos_f = self.write_pos as f32 - delay_samples;
        if read_pos_f < 0.0 {
            read_pos_f += len as f32;
        }
        let idx0 = read_pos_f as usize % len;
        let idx1 = (idx0 + 1) % len;
        let frac = read_pos_f.fract();
        let sample = self.buffer[idx0] * (1.0 - frac) + self.buffer[idx1] * frac;

        self.write_pos = (self.write_pos + 1) % len;
        sample
    }
}
