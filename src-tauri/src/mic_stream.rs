use crate::session_state::SharedSessionState;
use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use cpal::{Device, SampleFormat, Stream, StreamConfig};
use serde::Serialize;
use std::collections::VecDeque;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Arc, Mutex};
use zeroize::Zeroize;

const TARGET_SAMPLE_RATE: f64 = 16_000.0;
const PREROLL_SAMPLES_16K: usize = 6_400;
const HANGOVER_SECONDS: f64 = 0.70;

#[derive(Clone, Serialize)]
pub struct MicDeviceInfo {
    pub name: String,
    pub is_default: bool,
}

pub struct MicController {
    stream: Mutex<Option<Stream>>,
}

impl MicController {
    pub fn new() -> Self {
        Self {
            stream: Mutex::new(None),
        }
    }

    pub fn stop(&self, session: &SharedSessionState) {
        if let Ok(mut guard) = self.stream.lock() {
            *guard = None;
        }
        if let Ok(mut s) = session.lock() {
            s.is_listening = false;
            s.rms_level = 0.0;
            s.vad_open = false;
        }
    }

    pub fn start(
        &self,
        requested_name: Option<String>,
        session: SharedSessionState,
    ) -> Result<String, String> {
        self.stop(&session);

        let vad_threshold_bits = session
            .lock()
            .map(|s| s.vad_threshold_bits.clone())
            .map_err(|_| "Session state lock poisoned".to_string())?;

        let host = cpal::default_host();
        let device = select_hardware_mic(&host, requested_name.as_deref())?;
        let chosen_name = device_display_name(&device);

        let supported = device
            .default_input_config()
            .map_err(|e| format!("Failed to read mic config: {e}"))?;
        let sample_format = supported.sample_format();
        let config: StreamConfig = supported.into();

        let in_rate = config.sample_rate as f64;
        let channels = config.channels.max(1) as usize;

        let session_for_cb = session.clone();
        let mut resampler = StreamingResampler::new(in_rate, vad_threshold_bits);

        let err_fn = |err| {
            eprintln!("RavenEcho audio stream notice: {err}");
        };

        let stream = match sample_format {
            SampleFormat::F32 => device
                .build_input_stream(
                    config,
                    move |data: &[f32], _| {
                        resampler.ingest_interleaved(data, channels, &session_for_cb);
                    },
                    err_fn,
                    None,
                )
                .map_err(|e| e.to_string())?,
            SampleFormat::I16 => device
                .build_input_stream(
                    config,
                    move |data: &[i16], _| {
                        let mut converted: Vec<f32> =
                            data.iter().map(|&s| s as f32 / 32768.0).collect();
                        resampler.ingest_interleaved(&converted, channels, &session_for_cb);
                        converted.zeroize();
                    },
                    err_fn,
                    None,
                )
                .map_err(|e| e.to_string())?,
            SampleFormat::U16 => device
                .build_input_stream(
                    config,
                    move |data: &[u16], _| {
                        let mut converted: Vec<f32> = data
                            .iter()
                            .map(|&s| (s as f32 - 32768.0) / 32768.0)
                            .collect();
                        resampler.ingest_interleaved(&converted, channels, &session_for_cb);
                        converted.zeroize();
                    },
                    err_fn,
                    None,
                )
                .map_err(|e| e.to_string())?,
            other => {
                return Err(format!("Unsupported microphone sample format: {other:?}"));
            }
        };

        stream
            .play()
            .map_err(|e| format!("Could not start microphone stream: {e}"))?;

        if let Ok(mut guard) = self.stream.lock() {
            *guard = Some(stream);
        }

        if let Ok(mut s) = session.lock() {
            s.is_listening = true;
            s.active_mic = Some(chosen_name.clone());
        }

        Ok(chosen_name)
    }
}

fn downmix_active_channel(interleaved: &[f32], channels: usize) -> (Vec<f32>, f32) {
    let frame_count = interleaved.len() / channels;
    if frame_count == 0 {
        return (Vec::new(), 0.0);
    }

    let mut mono = Vec::with_capacity(frame_count);
    if channels == 1 {
        let mut sum_sq = 0.0_f32;
        for &s in interleaved {
            sum_sq += s * s;
            mono.push(s);
        }
        return (mono, (sum_sq / frame_count as f32).sqrt());
    }

    let mut ch_energy = vec![0.0_f64; channels];
    for frame in interleaved.chunks_exact(channels) {
        for (idx, &s) in frame.iter().enumerate() {
            ch_energy[idx] += (s as f64) * (s as f64);
        }
    }

    let best_ch = ch_energy
        .iter()
        .enumerate()
        .max_by(|a, b| a.1.total_cmp(b.1))
        .map(|(i, _)| i)
        .unwrap_or(0);

    let mut sum_sq = 0.0_f32;
    for frame in interleaved.chunks_exact(channels) {
        let s = frame[best_ch];
        sum_sq += s * s;
        mono.push(s);
    }

    (mono, (sum_sq / frame_count as f32).sqrt())
}

struct StreamingResampler {
    in_rate: f64,
    step: f64,
    pos: f64,
    hangover_samples: usize,
    was_open: bool,
    preroll: VecDeque<f32>,
    vad_threshold_bits: Arc<AtomicU32>,
}

impl StreamingResampler {
    fn new(in_rate: f64, vad_threshold_bits: Arc<AtomicU32>) -> Self {
        Self {
            in_rate,
            step: (in_rate / TARGET_SAMPLE_RATE).max(1.0),
            pos: 0.0,
            hangover_samples: 0,
            was_open: false,
            preroll: VecDeque::with_capacity(PREROLL_SAMPLES_16K + 1024),
            vad_threshold_bits,
        }
    }

    fn ingest_interleaved(
        &mut self,
        interleaved: &[f32],
        channels: usize,
        session: &SharedSessionState,
    ) {
        if interleaved.is_empty() {
            return;
        }

        let (mut mono, rms) = downmix_active_channel(interleaved, channels);
        if mono.is_empty() {
            return;
        }

        let mut resampled_16k = Vec::new();
        while (self.pos as usize) + 1 < mono.len() {
            let idx = self.pos as usize;
            let frac = (self.pos - idx as f64) as f32;
            let interpolated = mono[idx] + frac * (mono[idx + 1] - mono[idx]);
            resampled_16k.push(interpolated.clamp(-1.0, 1.0));
            self.pos += self.step;
        }
        self.pos = (self.pos - mono.len() as f64).max(0.0);

        let threshold = f32::from_bits(self.vad_threshold_bits.load(Ordering::Relaxed));
        let hangover_budget = (self.in_rate * HANGOVER_SECONDS) as usize;

        if rms >= threshold {
            self.hangover_samples = hangover_budget;
        } else {
            self.hangover_samples = self.hangover_samples.saturating_sub(mono.len());
        }

        let vad_open = self.hangover_samples > 0;
        let mut out_16k = Vec::new();

        if vad_open {
            if !self.was_open && !self.preroll.is_empty() {
                out_16k.extend(self.preroll.drain(..));
            }
            out_16k.extend_from_slice(&resampled_16k);
        } else {
            for &s in &resampled_16k {
                if self.preroll.len() >= PREROLL_SAMPLES_16K {
                    self.preroll.pop_front();
                }
                self.preroll.push_back(s);
            }
        }
        self.was_open = vad_open;

        if let Ok(mut guard) = session.lock() {
            guard.push_16k_frame(&out_16k, rms, vad_open);
        }

        mono.zeroize();
        resampled_16k.zeroize();
        out_16k.zeroize();
    }
}

fn is_virtual_loopback(name: &str) -> bool {
    let lower = name.to_lowercase();
    lower.contains("blackhole")
        || lower.contains("soundflower")
        || lower.contains("loopback")
        || lower.contains("vb-cable")
}

fn device_display_name(device: &Device) -> String {
    device
        .description()
        .map(|d| d.name().to_string())
        .unwrap_or_else(|_| "Hardware Microphone".to_string())
}

pub fn list_hardware_mics() -> Result<Vec<MicDeviceInfo>, String> {
    let host = cpal::default_host();
    let default_name = host
        .default_input_device()
        .map(|d| device_display_name(&d));

    let devices = host.input_devices().map_err(|e| e.to_string())?;
    let mut list = Vec::new();

    for dev in devices {
        let name = device_display_name(&dev);
        if !is_virtual_loopback(&name) {
            let is_default = default_name.as_deref() == Some(name.as_str());
            list.push(MicDeviceInfo { name, is_default });
        }
    }

    Ok(list)
}

fn select_hardware_mic(
    host: &cpal::Host,
    requested_name: Option<&str>,
) -> Result<Device, String> {
    if let Some(target) = requested_name {
        if is_virtual_loopback(target) {
            return Err("System-audio loopback devices are blocked to protect client privacy.".into());
        }
        let devices = host.input_devices().map_err(|e| e.to_string())?;
        for dev in devices {
            if device_display_name(&dev) == target {
                return Ok(dev);
            }
        }
    }

    if let Some(default_dev) = host.default_input_device() {
        let name = device_display_name(&default_dev);
        if !is_virtual_loopback(&name) {
            return Ok(default_dev);
        }
    }

    let devices = host.input_devices().map_err(|e| e.to_string())?;
    for dev in devices {
        if !is_virtual_loopback(&device_display_name(&dev)) {
            return Ok(dev);
        }
    }

    Err("No hardware coach microphone detected.".into())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn active_channel_mix_preserves_scarlett_solo_level() {
        let interleaved = vec![0.5_f32, 0.0, -0.5, 0.0, 0.5, 0.0, -0.5, 0.0];
        let (mono, rms) = downmix_active_channel(&interleaved, 2);
        assert_eq!(mono.len(), 4);
        assert!((rms - 0.5).abs() < 1e-5);
    }
}
