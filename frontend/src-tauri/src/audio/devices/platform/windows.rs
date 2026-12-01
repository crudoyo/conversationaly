use anyhow::{anyhow, Context, Result};
use cpal::traits::{DeviceTrait, HostTrait};
use log::{debug, info, warn};

use crate::audio::devices::configuration::{device_name, AudioDevice, DeviceType};

/// Configure Windows audio devices using WASAPI
pub fn configure_windows_audio(host: &cpal::Host) -> Result<Vec<AudioDevice>> {
    let mut devices = Vec::new();

    // Get WASAPI devices
    if let Ok(wasapi_host) = cpal::host_from_id(cpal::HostId::Wasapi) {
        debug!("Using WASAPI host for Windows audio device enumeration");

        // Add output devices (including loopback)
        if let Ok(output_devices) = wasapi_host.output_devices() {
            for device in output_devices {
                if let Ok(name) = device_name(&device) {
                    // For Windows, we need to mark output devices specifically for loopback
                    // info!("Found Windows output device: {}", name);
                    devices.push(AudioDevice::new(name.clone(), DeviceType::Output));
                }
            }
        } else {
            warn!("Failed to enumerate WASAPI output devices");
        }

        // Add input devices from WASAPI
        if let Ok(input_devices) = wasapi_host.input_devices() {
            for device in input_devices {
                if let Ok(name) = device_name(&device) {
                    // info!("Found Windows input device: {}", name);
                    devices.push(AudioDevice::new(name.clone(), DeviceType::Input));
                }
            }
        } else {
            warn!("Failed to enumerate WASAPI input devices");
        }
    } else {
        warn!("Failed to create WASAPI host, falling back to default host");
    }

    // If WASAPI failed or returned no devices, try default host as fallback
    if devices.is_empty() {
        debug!("WASAPI device enumeration failed or returned no devices, falling back to default host");
        // Add regular input devices
        if let Ok(input_devices) = host.input_devices() {
            for device in input_devices {
                if let Ok(name) = device_name(&device) {
                    // info!("Found fallback input device: {}", name);
                    devices.push(AudioDevice::new(name.clone(), DeviceType::Input));
                }
            }
        } else {
            warn!("Failed to enumerate input devices from default host");
        }

        // Add output devices
        if let Ok(output_devices) = host.output_devices() {
            for device in output_devices {
                if let Ok(name) = device_name(&device) {
                    // info!("Found fallback output device: {}", name);
                    devices.push(AudioDevice::new(name.clone(), DeviceType::Output));
                }
            }
        } else {
            warn!("Failed to enumerate output devices from default host");
        }
    }

    // If we still have no devices, add default devices
    if devices.is_empty() {
        warn!("No audio devices found, adding default devices only");

        // Try to add default input device
        if let Some(device) = host.default_input_device() {
            if let Ok(name) = device_name(&device) {
                // info!("Adding default input device: {}", name);
                devices.push(AudioDevice::new(name, DeviceType::Input));
            }
        }

        // Try to add default output device
        if let Some(device) = host.default_output_device() {
            if let Ok(name) = device_name(&device) {
                // info!("Adding default output device: {}", name);
                devices.push(AudioDevice::new(name, DeviceType::Output));
            }
        }
    }

    debug!("Found {} Windows audio devices", devices.len());
    Ok(devices)
}

/// Resolve a render endpoint. Keep saved names compatible with the device picker.
pub(crate) fn get_windows_render_device(audio_device: &AudioDevice) -> Result<cpal::Device> {
    let host = cpal::host_from_id(cpal::HostId::Wasapi)
        .context("Failed to create WASAPI host")?;
    let name = audio_device.name.trim_end_matches(" (output)");
    host.output_devices()?
        .find(|device| device_name(device).is_ok_and(|candidate| candidate == name))
        .ok_or_else(|| anyhow!("Windows playback endpoint is unavailable: {name}"))
}

/// Try the native mix format before querying the playback formats. The actual
/// shared-mode capture attempt is authoritative for every fallback format.
pub(crate) fn try_loopback_configs<T>(
    native: Option<cpal::SupportedStreamConfig>,
    alternatives: impl FnOnce() -> Result<Vec<cpal::SupportedStreamConfig>>,
    mut open: impl FnMut(&cpal::SupportedStreamConfig, bool) -> Result<T>,
) -> Result<T> {
    let mut last_error = anyhow!("No loopback configurations available");
    if let Some(config) = &native {
        match open(config, false) {
            Ok(stream) => return Ok(stream),
            Err(error) => last_error = error,
        }
    }

    let mut configs = alternatives().with_context(|| {
        format!("Failed to enumerate playback formats after loopback attempt: {last_error:#}")
    })?;
    let rate = native.as_ref().map_or(48000, |config| config.sample_rate());
    let channels = native.as_ref().map_or(2, |config| config.channels());
    configs.sort_by_key(|config| {
        (
            config.channels().abs_diff(channels),
            config.sample_rate().abs_diff(rate),
            config.sample_format() != cpal::SampleFormat::F32,
        )
    });

    let key = |config: &cpal::SupportedStreamConfig| {
        (config.channels(), config.sample_rate(), config.sample_format())
    };
    let mut attempted = std::collections::HashSet::new();
    if let Some(config) = &native {
        attempted.insert(key(config));
    }
    for config in configs {
        if attempted.insert(key(&config)) {
            match open(&config, true) {
                Ok(stream) => return Ok(stream),
                Err(error) => last_error = error,
            }
        }
    }
    Err(last_error)
}

/// Get Windows device and configuration using WASAPI
pub fn get_windows_device(audio_device: &AudioDevice) -> Result<(cpal::Device, cpal::SupportedStreamConfig)> {
    if audio_device.device_type == DeviceType::Output {
        let device = get_windows_render_device(audio_device)?;
        let config = device.default_output_config().context("Could not read the WASAPI mix format")?;
        return Ok((device, config));
    }
    let wasapi_host = cpal::host_from_id(cpal::HostId::Wasapi)
        .map_err(|e| anyhow!("Failed to create WASAPI host: {}", e))?;

    // Extract the base device name without the (input) or (output) suffix
    let base_name = if audio_device.name.ends_with(" (input)") {
        audio_device.name.trim_end_matches(" (input)")
    } else if audio_device.name.ends_with(" (output)") {
        audio_device.name.trim_end_matches(" (output)")
    } else {
        &audio_device.name
    };

    info!("Looking for Windows device with base name: {}", base_name);

    match audio_device.device_type {
        DeviceType::Input => {
            for device in wasapi_host.input_devices()? {
                if let Ok(name) = device_name(&device) {
                    info!("Checking input device: {}", name);
                    // Check if the device name contains our base name
                    if name == base_name || name.contains(base_name) {
                        // info!("Found matching input device: {}", name);

                        // Try to get default input config with better error logging
                        match device.default_input_config() {
                            Ok(default_config) => {
                                // info!("Using default input config: {:?}", default_config);
                                return Ok((device, default_config));
                            },
                            Err(e) => {
                                warn!("Failed to get default input config: {}. Trying supported configs...", e);

                                // Try to find a supported configuration
                                if let Ok(supported_configs) = device.supported_input_configs() {
                                    let configs: Vec<_> = supported_configs.collect();
                                    if configs.is_empty() {
                                        warn!("No supported input configurations found for device: {}", name);
                                    } else {
                                        // info!("Found {} supported input configurations", configs.len());

                                        // First try to find F32 format with 2 channels (stereo)
                                        for config in &configs {
                                            if config.sample_format() == cpal::SampleFormat::F32 && config.channels() == 2 {
                                                let config = config.with_max_sample_rate();
                                                // info!("Using stereo F32 input config: {:?}", config);
                                                return Ok((device, config));
                                            }
                                        }

                                        // Then try any F32 format
                                        for config in &configs {
                                            if config.sample_format() == cpal::SampleFormat::F32 {
                                                let config = config.with_max_sample_rate();
                                                // info!("Using F32 input config: {:?}", config);
                                                return Ok((device, config));
                                            }
                                        }

                                        // Finally, use the first available config
                                        let config = configs[0].with_max_sample_rate();
                                        info!("Using fallback input config: {:?}", config);
                                        return Ok((device, config));
                                    }
                                } else {
                                    warn!("Could not enumerate supported configurations for device: {}", name);
                                }

                                return Err(anyhow!("No compatible input configuration found for device: {}", name));
                            }
                        }
                    }
                }
            }

            // If we didn't find a matching device, try the default input device as fallback
            info!("No matching input device found, trying default input device");
            if let Some(default_device) = wasapi_host.default_input_device() {
                if let Ok(_name) = device_name(&default_device) {
                    // info!("Using default input device: {}", _name);
                    if let Ok(config) = default_device.default_input_config() {
                        return Ok((default_device, config));
                    } else if let Ok(supported_configs) = default_device.supported_input_configs() {
                        if let Some(config) = supported_configs.into_iter().next() {
                            return Ok((default_device, config.with_max_sample_rate()));
                        }
                    }
                }
            }
        }
        DeviceType::Output => unreachable!(),
    }

    Err(anyhow!("Device not found or no compatible configuration available: {}", audio_device.name))
}

#[cfg(test)]
mod tests {
    use super::*;
    use cpal::{SampleFormat, SupportedBufferSize, SupportedStreamConfig};

    fn config(rate: u32, channels: u16, format: SampleFormat) -> SupportedStreamConfig {
        SupportedStreamConfig::new(channels, rate, SupportedBufferSize::Unknown, format)
    }

    #[test]
    fn wasapi_loopback_prefers_native_even_for_mono_headset() {
        let native = config(16000, 1, SampleFormat::I16);
        let selected = try_loopback_configs(
            Some(native),
            || panic!("native success should not enumerate playback formats"),
            |candidate, fallback| {
                assert!(!fallback);
                Ok(*candidate)
            },
        )
        .unwrap();
        assert_eq!(selected, native);
    }

    #[test]
    fn wasapi_loopback_retries_formats_after_capture_rejects_native() {
        let native = config(48000, 2, SampleFormat::F32);
        let alternative = config(48000, 2, SampleFormat::I16);
        let mut attempts = Vec::new();
        let selected = try_loopback_configs(
            Some(native),
            || Ok(vec![config(8000, 2, SampleFormat::F32), native, alternative]),
            |candidate, fallback| {
                attempts.push((*candidate, fallback));
                anyhow::ensure!(fallback, "shared-mode capture rejected native format");
                Ok(*candidate)
            },
        )
        .unwrap();
        assert_eq!(attempts, vec![(native, false), (alternative, true)]);
        assert_eq!(selected, alternative);
    }

    #[test]
    fn wasapi_loopback_rejects_an_unavailable_endpoint() {
        let result = try_loopback_configs::<()>(
            None,
            || Err(anyhow!("endpoint disconnected")),
            |_, _| panic!("no configuration can be attempted"),
        );
        assert!(format!("{:#}", result.unwrap_err()).contains("endpoint disconnected"));
    }
}
