//! Gravador do Master: grava o sinal pos-limiter (mono) em WAV. Roda numa
//! thread dedicada (I/O de arquivo nunca pode entrar no callback de audio
//! -- ver "Regra inegociavel" em docs/context/ARCHITECTURE.md). A thread
//! drena continuamente o ring buffer de gravacao do Master (sempre
//! alimentado pelo callback de saida, ver engine.rs) e so escreve no
//! arquivo quando ha uma gravacao ativa; caso contrario descarta, evitando
//! que o buffer encha se ninguem estiver gravando.
//!
//! Simplificacao conhecida do MVP: grava mono 16-bit (nao estereo, nao
//! 24-bit/32-bit) e apenas WAV (sem MP3/FLAC) -- ver seção 21 do doc de
//! requisitos e docs/context/DECISIONS.md.

use crate::engine::Mixer;
use ringbuf::traits::Consumer;
use std::io::BufWriter;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::Arc;
use tokio::sync::oneshot;

enum RecorderCommand {
    Start {
        path: String,
        reply: oneshot::Sender<Result<(), String>>,
    },
    Stop {
        reply: oneshot::Sender<Result<String, String>>,
    },
}

pub struct RecorderHandle {
    tx: std::sync::mpsc::Sender<RecorderCommand>,
    active: Arc<AtomicBool>,
    elapsed_seconds: Arc<AtomicU32>,
}

impl RecorderHandle {
    pub async fn start(&self, path: String) -> Result<(), String> {
        let (tx, rx) = oneshot::channel();
        self.tx
            .send(RecorderCommand::Start { path, reply: tx })
            .map_err(|_| "thread de gravacao indisponivel".to_string())?;
        rx.await.map_err(|_| "thread de gravacao nao respondeu".to_string())?
    }

    pub async fn stop(&self) -> Result<String, String> {
        let (tx, rx) = oneshot::channel();
        self.tx
            .send(RecorderCommand::Stop { reply: tx })
            .map_err(|_| "thread de gravacao indisponivel".to_string())?;
        rx.await.map_err(|_| "thread de gravacao nao respondeu".to_string())?
    }

    pub fn is_active(&self) -> bool {
        self.active.load(Ordering::Relaxed)
    }

    pub fn elapsed_seconds(&self) -> u32 {
        self.elapsed_seconds.load(Ordering::Relaxed)
    }
}

pub fn spawn_recorder(mixer: Arc<Mixer>, sample_rate: u32) -> RecorderHandle {
    let (tx, rx) = std::sync::mpsc::channel::<RecorderCommand>();
    let active = Arc::new(AtomicBool::new(false));
    let elapsed_seconds = Arc::new(AtomicU32::new(0));

    let active_thread = Arc::clone(&active);
    let elapsed_thread = Arc::clone(&elapsed_seconds);
    std::thread::Builder::new()
        .name("recorder-thread".into())
        .spawn(move || recorder_thread_main(mixer, sample_rate, rx, active_thread, elapsed_thread))
        .expect("falha ao iniciar a thread de gravacao");

    RecorderHandle { tx, active, elapsed_seconds }
}

fn recorder_thread_main(
    mixer: Arc<Mixer>,
    sample_rate: u32,
    rx: std::sync::mpsc::Receiver<RecorderCommand>,
    active: Arc<AtomicBool>,
    elapsed_seconds: Arc<AtomicU32>,
) {
    let mut writer: Option<hound::WavWriter<BufWriter<std::fs::File>>> = None;
    let mut samples_written: u64 = 0;

    loop {
        while let Ok(cmd) = rx.try_recv() {
            match cmd {
                RecorderCommand::Start { path, reply } => {
                    let spec = hound::WavSpec {
                        channels: 1,
                        sample_rate,
                        bits_per_sample: 16,
                        sample_format: hound::SampleFormat::Int,
                    };
                    match hound::WavWriter::create(&path, spec) {
                        Ok(w) => {
                            writer = Some(w);
                            samples_written = 0;
                            elapsed_seconds.store(0, Ordering::Relaxed);
                            active.store(true, Ordering::Relaxed);
                            let _ = reply.send(Ok(()));
                        }
                        Err(e) => {
                            let _ = reply.send(Err(format!("falha ao criar arquivo WAV: {e}")));
                        }
                    }
                }
                RecorderCommand::Stop { reply } => {
                    active.store(false, Ordering::Relaxed);
                    match writer.take() {
                        Some(w) => match w.finalize() {
                            Ok(()) => {
                                let _ = reply.send(Ok(String::new()));
                            }
                            Err(e) => {
                                let _ = reply.send(Err(format!("falha ao finalizar WAV: {e}")));
                            }
                        },
                        None => {
                            let _ = reply.send(Err("nenhuma gravacao em andamento".to_string()));
                        }
                    }
                }
            }
        }

        {
            let mut guard = mixer.recording_consumer.lock().unwrap();
            if let Some(consumer) = guard.as_mut() {
                while let Some(sample) = consumer.try_pop() {
                    if let Some(w) = writer.as_mut() {
                        let clamped = sample.clamp(-1.0, 1.0);
                        let i16_sample = (clamped * i16::MAX as f32) as i16;
                        let _ = w.write_sample(i16_sample);
                        samples_written += 1;
                    }
                }
            }
        }

        if active.load(Ordering::Relaxed) && sample_rate > 0 {
            elapsed_seconds.store((samples_written / sample_rate as u64) as u32, Ordering::Relaxed);
        }

        std::thread::sleep(std::time::Duration::from_millis(50));
    }
}
