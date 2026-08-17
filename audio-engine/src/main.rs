//! Audio Engine — processo Rust separado da Mesa de Audio Virtual.
//!
//! Responsabilidades: captura de multiplos dispositivos, mixagem em tempo
//! real, e um servidor IPC (WebSocket local) para o Electron enviar
//! comandos e receber telemetria. Ver docs/context/ARCHITECTURE.md.

mod analyzer;
mod device;
mod dsp;
mod effects;
mod engine;
mod ipc;
mod params;
mod recording;

use tokio::sync::broadcast;

#[tokio::main]
async fn main() {
    println!("=== Mesa de Audio Virtual — Audio Engine ===");

    let engine = engine::spawn_engine().await;

    {
        let out_name = engine.mixer.output_device_name.lock().unwrap().clone();
        println!("Saida padrao: {out_name}");
    }

    let (meter_tx, _rx) = broadcast::channel::<String>(32);

    let meter_task = tokio::spawn(ipc::run_meter_broadcast(
        engine.clone(),
        meter_tx.clone(),
    ));
    let rta_task = tokio::spawn(ipc::run_rta_broadcast(engine.clone(), meter_tx.clone()));

    ipc::run_server(engine, meter_tx).await;

    meter_task.abort();
    rta_task.abort();
}
