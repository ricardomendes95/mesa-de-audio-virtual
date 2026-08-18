//! Enumeracao de dispositivos de audio (Windows/WASAPI via CPAL).

use cpal::traits::{DeviceTrait, HostTrait};
use serde::Serialize;

#[derive(Serialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct DeviceInfo {
    /// Nome do dispositivo usado como identificador.
    /// Limitacao conhecida (ver docs/context/DECISIONS.md): nomes nao sao
    /// garantidamente unicos/estaveis entre reinicializacoes do Windows;
    /// identificacao persistente robusta (secao 42 do doc de requisitos)
    /// fica para a Etapa 6 (persistencia).
    pub id: String,
    pub name: String,
    pub channels: u16,
    pub default_sample_rate: u32,
    pub is_default: bool,
}

pub fn list_input_devices() -> Vec<DeviceInfo> {
    let host = cpal::default_host();
    let default_name = host.default_input_device().and_then(|d| d.name().ok());

    let Ok(devices) = host.input_devices() else {
        return Vec::new();
    };

    devices
        .filter_map(|device| {
            let name = device.name().ok()?;
            let config = device.default_input_config().ok()?;
            Some(DeviceInfo {
                id: name.clone(),
                is_default: Some(&name) == default_name.as_ref(),
                name,
                channels: config.channels(),
                default_sample_rate: config.sample_rate().0,
            })
        })
        .collect()
}

pub fn list_output_devices() -> Vec<DeviceInfo> {
    let host = cpal::default_host();
    let default_name = host.default_output_device().and_then(|d| d.name().ok());

    let Ok(devices) = host.output_devices() else {
        return Vec::new();
    };

    devices
        .filter_map(|device| {
            let name = device.name().ok()?;
            let config = device.default_output_config().ok()?;
            Some(DeviceInfo {
                id: name.clone(),
                is_default: Some(&name) == default_name.as_ref(),
                name,
                channels: config.channels(),
                default_sample_rate: config.sample_rate().0,
            })
        })
        .collect()
}

pub fn find_input_device(id: &str) -> Option<cpal::Device> {
    let host = cpal::default_host();
    host.input_devices()
        .ok()?
        .find(|d| d.name().map(|n| n == id).unwrap_or(false))
}

pub fn find_output_device(id: &str) -> Option<cpal::Device> {
    let host = cpal::default_host();
    host.output_devices()
        .ok()?
        .find(|d| d.name().map(|n| n == id).unwrap_or(false))
}

/// Localiza o dispositivo de saida do VB-CABLE ("CABLE Input (VB-Audio
/// Virtual Cable)") para a saida virtual (Mic Virtual) -- nao exige
/// selecao manual do usuario, so precisa do driver instalado.
pub fn find_vbcable_output_device() -> Option<cpal::Device> {
    let host = cpal::default_host();
    host.output_devices().ok()?.find(|d| {
        d.name()
            .map(|n| {
                let n = n.to_lowercase();
                n.contains("cable") || n.contains("vb-audio")
            })
            .unwrap_or(false)
    })
}
