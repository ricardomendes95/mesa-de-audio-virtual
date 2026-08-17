//! RTA (Real Time Analyzer): FFT do sinal do Master, agrupado em bandas
//! logaritmicas (20Hz-20kHz) para exibicao na interface. Roda numa task
//! assincrona periodica (nao no callback de audio) -- consome amostras de
//! um ring buffer alimentado pelo stream de saida (ver `engine.rs`).
//!
//! Simplificacao conhecida do MVP: so o Master tem RTA por enquanto (o doc
//! de requisitos tambem previa RTA por canal e no monitor -- fica para
//! quando houver necessidade real, ver docs/context/PROGRESS.md).

use crate::engine::Mixer;
use ringbuf::traits::Consumer;
use rustfft::num_complex::Complex32;
use rustfft::{Fft, FftPlanner};
use std::sync::Arc;

const FFT_SIZE: usize = 1024;
const NUM_BANDS: usize = 24;

pub struct RtaAnalyzer {
    accum: Vec<f32>,
    fft: Arc<dyn Fft<f32>>,
    window: Vec<f32>,
    sample_rate: f32,
}

impl RtaAnalyzer {
    pub fn new(sample_rate: f32) -> Self {
        let mut planner = FftPlanner::new();
        let fft = planner.plan_fft_forward(FFT_SIZE);
        let window = (0..FFT_SIZE)
            .map(|i| {
                0.5 - 0.5 * (2.0 * std::f32::consts::PI * i as f32 / (FFT_SIZE as f32 - 1.0)).cos()
            })
            .collect();
        RtaAnalyzer { accum: Vec::with_capacity(FFT_SIZE * 2), fft, window, sample_rate }
    }

    /// Drena o que estiver disponivel no ring buffer do Master e, se houver
    /// amostras suficientes acumuladas, calcula um novo espectro (dB por
    /// banda). Retorna `None` quando ainda nao ha amostras suficientes.
    pub fn compute(&mut self, mixer: &Mixer) -> Option<Vec<f32>> {
        {
            let mut guard = mixer.rta_consumer.lock().unwrap();
            if let Some(consumer) = guard.as_mut() {
                while let Some(s) = consumer.try_pop() {
                    self.accum.push(s);
                }
            }
        }
        if self.accum.len() < FFT_SIZE {
            return None;
        }

        let start = self.accum.len() - FFT_SIZE;
        let mut buffer: Vec<Complex32> = self.accum[start..]
            .iter()
            .zip(self.window.iter())
            .map(|(s, w)| Complex32::new(s * w, 0.0))
            .collect();
        self.accum.clear();

        self.fft.process(&mut buffer);

        let bin_hz = self.sample_rate / FFT_SIZE as f32;
        let nyquist = self.sample_rate / 2.0;
        let min_freq = 20.0f32;
        let max_freq = nyquist.min(20_000.0);
        let log_min = min_freq.ln();
        let log_max = max_freq.ln();

        let mut bands = vec![0.0f32; NUM_BANDS];
        let mut counts = vec![0u32; NUM_BANDS];
        for bin in 1..(FFT_SIZE / 2) {
            let freq = bin as f32 * bin_hz;
            if freq < min_freq || freq > max_freq {
                continue;
            }
            let t = (freq.ln() - log_min) / (log_max - log_min);
            let band_idx = ((t * NUM_BANDS as f32) as usize).min(NUM_BANDS - 1);
            bands[band_idx] += buffer[bin].norm();
            counts[band_idx] += 1;
        }

        for i in 0..NUM_BANDS {
            let avg = if counts[i] > 0 { bands[i] / counts[i] as f32 } else { 0.0 };
            bands[i] = (20.0 * avg.max(1e-8).log10()).clamp(-90.0, 0.0);
        }
        Some(bands)
    }
}
