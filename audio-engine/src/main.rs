//! Audio Engine — Proof of Concept (Etapa 1)
//!
//! Objetivo: provar o pipeline de audio real no Windows antes de qualquer IPC/UI.
//! Fluxo: Microfone -> Gain/Mute -> VU meter (peak/RMS) -> Saida fisica.
//!
//! Comandos via stdin enquanto roda:
//!   gain <dB>   ex: "gain 6"     (intervalo sugerido: -20 a +24 dB)
//!   mute        muta o canal
//!   unmute      desmuta o canal
//!   quit        encerra

use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use cpal::{SampleFormat, StreamConfig};
use ringbuf::traits::{Consumer, Producer, Split};
use ringbuf::HeapRb;
use std::io::{self, BufRead};
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::Arc;
use std::time::Duration;

struct SharedState {
    gain_db: AtomicU32, // f32 bits
    muted: AtomicBool,
    peak: AtomicU32, // f32 bits, amplitude linear 0..1+ (resetado periodicamente pelo leitor)
}

impl SharedState {
    fn gain_linear(&self) -> f32 {
        let db = f32::from_bits(self.gain_db.load(Ordering::Relaxed));
        10f32.powf(db / 20.0)
    }
}

fn db_to_string(peak: f32) -> String {
    if peak <= 0.00001 {
        return "-inf dB".to_string();
    }
    format!("{:.1} dB", 20.0 * peak.log10())
}

fn main() {
    println!("=== Mesa de Audio Virtual — Audio Engine PoC ===\n");

    let host = cpal::default_host();

    println!("Dispositivos de entrada disponiveis:");
    let default_input = host.default_input_device();
    let default_input_name = default_input.as_ref().and_then(|d| d.name().ok());
    if let Ok(devices) = host.input_devices() {
        for device in devices {
            let name = device.name().unwrap_or_else(|_| "?".to_string());
            let marker = if Some(&name) == default_input_name.as_ref() {
                " (padrao)"
            } else {
                ""
            };
            println!("  - {}{}", name, marker);
        }
    }
    println!();

    let input_device = default_input.expect("Nenhum dispositivo de entrada de audio encontrado.");
    let output_device = host
        .default_output_device()
        .expect("Nenhum dispositivo de saida de audio encontrado.");

    println!(
        "Entrada selecionada: {}",
        input_device.name().unwrap_or_default()
    );
    println!(
        "Saida selecionada:   {}\n",
        output_device.name().unwrap_or_default()
    );

    let input_supported = input_device
        .default_input_config()
        .expect("Nao foi possivel obter configuracao padrao de entrada.");
    let output_supported = output_device
        .default_output_config()
        .expect("Nao foi possivel obter configuracao padrao de saida.");

    if input_supported.sample_format() != SampleFormat::F32
        || output_supported.sample_format() != SampleFormat::F32
    {
        eprintln!(
            "Este PoC so suporta amostras F32 por enquanto (entrada: {:?}, saida: {:?}).",
            input_supported.sample_format(),
            output_supported.sample_format()
        );
        std::process::exit(1);
    }

    let input_config: StreamConfig = input_supported.config();
    let output_config: StreamConfig = output_supported.config();

    let in_channels = input_config.channels as usize;
    let out_channels = output_config.channels as usize;

    println!(
        "Entrada: {} Hz, {} canal(is) | Saida: {} Hz, {} canal(is)",
        input_config.sample_rate.0, in_channels, output_config.sample_rate.0, out_channels
    );
    if input_config.sample_rate.0 != output_config.sample_rate.0 {
        println!(
            "AVISO: sample rates diferentes entre entrada e saida. Este PoC nao faz resample \
            ainda — isso sera tratado numa etapa futura do motor de audio."
        );
    }
    println!();

    // Buffer de ~200ms para absorver jitter entre os dois callbacks independentes.
    let ring_capacity = (output_config.sample_rate.0 as usize / 5) * out_channels;
    let ring = HeapRb::<f32>::new(ring_capacity);
    let (mut producer, mut consumer) = ring.split();

    let state = Arc::new(SharedState {
        gain_db: AtomicU32::new(0.0f32.to_bits()),
        muted: AtomicBool::new(false),
        peak: AtomicU32::new(0.0f32.to_bits()),
    });

    let state_input = Arc::clone(&state);
    let input_stream = input_device
        .build_input_stream(
            &input_config,
            move |data: &[f32], _| {
                let gain = state_input.gain_linear();
                let muted = state_input.muted.load(Ordering::Relaxed);

                let mut local_peak: f32 = 0.0;

                // Processa frame a frame, convertendo de in_channels para out_channels
                // (mono->N por duplicacao, N->mono por media simples — suficiente para o PoC).
                for frame in data.chunks(in_channels) {
                    let mono: f32 = frame.iter().sum::<f32>() / in_channels as f32;
                    let processed = if muted { 0.0 } else { mono * gain };
                    local_peak = local_peak.max(processed.abs());

                    for _ in 0..out_channels {
                        let _ = producer.try_push(processed);
                    }
                }

                // Guarda o maior peak observado desde a ultima leitura do medidor.
                let prev = f32::from_bits(state_input.peak.load(Ordering::Relaxed));
                if local_peak > prev {
                    state_input.peak.store(local_peak.to_bits(), Ordering::Relaxed);
                }
            },
            move |err| eprintln!("Erro no stream de entrada: {err}"),
            None,
        )
        .expect("Falha ao abrir stream de entrada.");

    let output_stream = output_device
        .build_output_stream(
            &output_config,
            move |data: &mut [f32], _| {
                for sample in data.iter_mut() {
                    *sample = consumer.try_pop().unwrap_or(0.0);
                }
            },
            move |err| eprintln!("Erro no stream de saida: {err}"),
            None,
        )
        .expect("Falha ao abrir stream de saida.");

    input_stream.play().expect("Falha ao iniciar captura.");
    output_stream.play().expect("Falha ao iniciar reproducao.");

    println!("Pipeline ativo: Microfone -> Gain/Mute -> Saida fisica.");
    println!("Comandos: 'gain <dB>', 'mute', 'unmute', 'quit'\n");

    // Thread de comandos via stdin.
    let state_cmd = Arc::clone(&state);
    std::thread::spawn(move || {
        let stdin = io::stdin();
        for line in stdin.lock().lines() {
            let Ok(line) = line else { break };
            let line = line.trim();
            if line.is_empty() {
                continue;
            }
            let mut parts = line.split_whitespace();
            match parts.next() {
                Some("gain") => {
                    if let Some(v) = parts.next().and_then(|s| s.parse::<f32>().ok()) {
                        state_cmd.gain_db.store(v.to_bits(), Ordering::Relaxed);
                        println!("-> Gain ajustado para {v} dB");
                    } else {
                        println!("-> Uso: gain <dB>");
                    }
                }
                Some("mute") => {
                    state_cmd.muted.store(true, Ordering::Relaxed);
                    println!("-> Canal mutado");
                }
                Some("unmute") => {
                    state_cmd.muted.store(false, Ordering::Relaxed);
                    println!("-> Canal desmutado");
                }
                Some("quit") => {
                    println!("-> Encerrando...");
                    std::process::exit(0);
                }
                _ => println!("-> Comando desconhecido. Use: gain <dB> | mute | unmute | quit"),
            }
        }
    });

    // Loop principal: imprime o VU meter periodicamente sem bloquear o audio.
    loop {
        std::thread::sleep(Duration::from_millis(250));
        let peak = f32::from_bits(state.peak.swap(0.0f32.to_bits(), Ordering::Relaxed));
        let muted = state.muted.load(Ordering::Relaxed);
        let bar_len = (peak.min(1.0) * 40.0) as usize;
        let bar: String = "#".repeat(bar_len);
        print!(
            "\rVU [{:<40}] {:<10}{}   ",
            bar,
            db_to_string(peak),
            if muted { " (MUTED)" } else { "        " }
        );
        use std::io::Write;
        io::stdout().flush().ok();
    }
}
