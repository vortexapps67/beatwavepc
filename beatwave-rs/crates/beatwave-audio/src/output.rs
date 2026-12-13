//! Audio output management

use cpal::traits::{DeviceTrait, HostTrait};
use cpal::{Device, SampleFormat, StreamConfig, SupportedStreamConfig};

/// Audio output device info
#[derive(Debug, Clone)]
pub struct OutputDeviceInfo {
    pub name: String,
    pub is_default: bool,
    pub supported_configs: Vec<SupportedConfig>,
}

#[derive(Debug, Clone)]
pub struct SupportedConfig {
    pub sample_rate: u32,
    pub channels: u16,
    pub sample_format: SampleFormat,
    pub buffer_size: BufferSize,
}

#[derive(Debug, Clone)]
pub enum BufferSize {
    Fixed(u32),
    Range { min: u32, max: u32 },
    Unknown,
}

/// Get all available output devices
pub fn list_output_devices() -> Vec<OutputDeviceInfo> {
    let host = cpal::default_host();
    let devices = match host.output_devices() {
        Ok(d) => d,
        Err(_) => return vec![],
    };

    let default_device = host.default_output_device();

    devices
        .filter_map(|device| {
            let name = device.name().ok()?;
            let is_default = default_device.as_ref().map(|d| d.name().ok() == Some(name.clone())).unwrap_or(false);

            let supported_configs = device.supported_output_configs().ok()?
                .map(|c| SupportedConfig {
                    sample_rate: c.min_sample_rate().0.max(c.max_sample_rate().0),
                    channels: c.channels(),
                    sample_format: c.sample_format(),
                    buffer_size: match c.buffer_size() {
                        cpal::SupportedBufferSize::Range { min, max } => BufferSize::Range { min, max },
                        cpal::SupportedBufferSize::Fixed(size) => BufferSize::Fixed(size),
                        cpal::SupportedBufferSize::Unknown => BufferSize::Unknown,
                    },
                })
                .collect();

            Some(OutputDeviceInfo {
                name,
                is_default,
                supported_configs,
            })
        })
        .collect()
}

/// Get default output device
pub fn default_output_device() -> Option<Device> {
    cpal::default_host().default_output_device()
}

/// Build optimal stream config for a device
pub fn build_output_config(device: &Device) -> Option<StreamConfig> {
    let configs = device.supported_output_configs().ok()?;

    // Prefer 48kHz, stereo, F32
    let mut best: Option<SupportedStreamConfig> = None;

    for config in configs {
        if config.channels() >= 2 && config.sample_format() == SampleFormat::F32 {
            let rate = config.max_sample_rate().0;
            if rate >= 44100 && rate <= 96000 {
                best = Some(config);
                break;
            }
        }
    }

    // Fallback to any config
    best.or_else(|| configs.max_by_key(|c| c.max_sample_rate().0))
        .map(|c| c.with_max_sample_rate().config())
}