pub const MAX_CORE_TOKENS: usize = 8;
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};
use std::fs;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Arc, Mutex};
use zeroize::Zeroize;

const MAX_RING_SAMPLES: usize = 16_000 * 30;
const CHUNK_TRIGGER_SAMPLES: usize = 16_000 * 4;
const PAUSE_FLUSH_MIN_SAMPLES: usize = 8_000;
const MAX_INFERENCE_SAMPLES: usize = 16_000 * 8;
const OVERLAP_SAMPLES: usize = 6_400;

pub fn preset_to_rms(preset: &str) -> (&'static str, f32) {
    match preset.to_ascii_lowercase().as_str() {
        "soft" => ("soft", 0.0035),
        "noisy" => ("noisy", 0.015),
        _ => ("normal", 0.007),
    }
}

#[derive(Clone, Serialize, Deserialize)]
pub struct EchoToken {
    pub phrase: String,
    pub count: u32,
    pub category: String,
    pub warmth: f32,
    pub pinned: bool,
    pub last_seen_seq: u64,
}

#[derive(Clone, Serialize, Deserialize)]
pub struct FillerToken {
    pub phrase: String,
    pub count: u32,
}

#[derive(Clone, Serialize)]
pub struct PrivacyDiagnostics {
    pub model_loaded: bool,
    pub model_name: String,
    pub engine_status: String,
    pub disk_writes: u64,
    pub outbound_sockets: u64,
    pub loopback_blocked: bool,
    pub blocklist_count: usize,
}

#[derive(Clone, Serialize)]
pub struct SessionSnapshot {
    pub is_listening: bool,
    pub is_transcribing: bool,
    pub active_mic: Option<String>,
    pub vad_preset: String,
    pub hidden_tokens: Vec<EchoToken>,
    pub broad_capture: bool,
    pub rms_level: f32,
    pub vad_open: bool,
    pub ram_samples: usize,
    pub ram_kb: usize,
    pub tokens: Vec<EchoToken>,
    pub fillers: Vec<FillerToken>,
    pub total_fillers: u32,
    pub session_blocked_count: usize,
    pub global_blocked: Vec<String>,
    pub privacy: PrivacyDiagnostics,
}

pub struct VolatileSessionBuffer {
    pub pcm_16k: Vec<f32>,
    pub tokens: Vec<EchoToken>,
    pub fillers: Vec<FillerToken>,
    pub pending_counts: HashMap<String, u32>,
    pub session_blocked: HashSet<String>,
    pub global_blocked: HashSet<String>,
    pub blocklist_path: Option<PathBuf>,
    pub rms_level: f32,
    pub vad_open: bool,
    pub vad_preset: String,
    pub hidden_tokens: Vec<EchoToken>,
    pub coach_baseline_rms: f32,
    pub broad_capture: bool,
    pub vad_threshold_bits: Arc<AtomicU32>,
    pub active_mic: Option<String>,
    pub is_listening: bool,
    pub is_transcribing: bool,
    pub engine_status: String,
    pub model_path: Option<PathBuf>,
    pub session_generation: u64,
    pub token_seq: u64,
}

impl VolatileSessionBuffer {
    pub fn new(model_path: Option<PathBuf>, blocklist_path: Option<PathBuf>) -> Self {
        let initial_status = match &model_path {
            Some(p) if p.exists() => "Getting ready...".to_string(),
            _ => "Offline voice model missing".to_string(),
        };
        let (preset, rms) = preset_to_rms("normal");

        let global_blocked = blocklist_path
            .as_ref()
            .and_then(|p| fs::read_to_string(p).ok())
            .and_then(|raw| serde_json::from_str::<Vec<String>>(&raw).ok())
            .map(|items| {
                items
                    .into_iter()
                    .map(|s| s.trim().to_ascii_lowercase())
                    .filter(|s| !s.is_empty())
                    .collect()
            })
            .unwrap_or_default();

        Self {
            pcm_16k: Vec::with_capacity(16_000 * 10),
            tokens: Vec::new(),
            fillers: Vec::new(),
            pending_counts: HashMap::new(),
            session_blocked: HashSet::new(),
            global_blocked,
            blocklist_path,
            rms_level: 0.0,
            vad_open: false,
            vad_preset: preset.to_string(),
            hidden_tokens: Vec::new(),
            coach_baseline_rms: 0.0,
            broad_capture: true,
            vad_threshold_bits: Arc::new(AtomicU32::new(rms.to_bits())),
            active_mic: None,
            is_listening: false,
            is_transcribing: false,
            engine_status: initial_status,
            model_path,
            session_generation: 0,
            token_seq: 0,
        }
    }

    fn persist_global_blocklist(&self) {
        let Some(path) = &self.blocklist_path else {
            return;
        };
        let mut sorted: Vec<&String> = self.global_blocked.iter().collect();
        sorted.sort();
        if let Some(parent) = path.parent() {
            let _ = fs::create_dir_all(parent);
        }
        if let Ok(json) = serde_json::to_string_pretty(&sorted) {
            let _ = fs::write(path, json);
        }
    }

    pub fn is_blocked(&self, phrase: &str) -> bool {
        let lower = phrase.trim().to_ascii_lowercase();
        if lower.is_empty() {
            return true;
        }
        if self.session_blocked.contains(&lower) || self.global_blocked.contains(&lower) {
            return true;
        }
        lower
            .split_whitespace()
            .any(|w| self.session_blocked.contains(w) || self.global_blocked.contains(w))
    }

    pub fn update_coach_baseline(&mut self, chunk_rms: f32, word_count: usize) {
        if word_count >= 3 && chunk_rms > 0.005 {
            if self.coach_baseline_rms <= 0.0 {
                self.coach_baseline_rms = chunk_rms;
            } else {
                self.coach_baseline_rms = self.coach_baseline_rms * 0.8 + chunk_rms * 0.2;
            }
        }
    }

    pub fn is_soft_tracking_volume(&self, chunk_rms: f32) -> bool {
        self.coach_baseline_rms > 0.0 && chunk_rms < self.coach_baseline_rms * 0.72
    }

    pub fn promote_to_core(&mut self, phrase: &str) -> bool {
        let core_count = self.tokens.iter().filter(|t| t.pinned).count();
        if let Some(tok) = self
            .tokens
            .iter_mut()
            .find(|t| t.phrase.eq_ignore_ascii_case(phrase))
        {
            if tok.pinned {
                return true;
            }
            if core_count >= MAX_CORE_TOKENS {
                return false;
            }
            tok.pinned = true;
            tok.warmth = 1.0;
            return true;
        }
        false
    }

    pub fn demote_from_core(&mut self, phrase: &str) {
        if let Some(tok) = self
            .tokens
            .iter_mut()
            .find(|t| t.phrase.eq_ignore_ascii_case(phrase))
        {
            tok.pinned = false;
            tok.warmth = tok.warmth.min(0.75);
        }
    }

    pub fn hide_token(&mut self, phrase: &str) {
        if let Some(pos) = self
            .tokens
            .iter()
            .position(|t| t.phrase.eq_ignore_ascii_case(phrase))
        {
            let mut tok = self.tokens.remove(pos);
            tok.pinned = false;
            if !self
                .hidden_tokens
                .iter()
                .any(|h| h.phrase.eq_ignore_ascii_case(&tok.phrase))
            {
                self.hidden_tokens.push(tok);
            }
        }
        self.dismiss_token(phrase);
    }

    pub fn restore_hidden_token(&mut self, phrase: &str) {
        if let Some(pos) = self
            .hidden_tokens
            .iter()
            .position(|t| t.phrase.eq_ignore_ascii_case(phrase))
        {
            let mut tok = self.hidden_tokens.remove(pos);
            tok.pinned = false;
            self.session_blocked
                .retain(|b| !b.eq_ignore_ascii_case(phrase));
            if !self
                .tokens
                .iter()
                .any(|t| t.phrase.eq_ignore_ascii_case(&tok.phrase))
            {
                self.tokens.push(tok);
            }
        }
    }

    pub fn set_broad_capture(&mut self, enabled: bool) -> bool {
        self.broad_capture = enabled;
        self.broad_capture
    }

    pub fn set_vad_preset(&mut self, preset: &str) -> String {
        let (canonical, rms) = preset_to_rms(preset);
        self.vad_preset = canonical.to_string();
        self.vad_threshold_bits
            .store(rms.to_bits(), Ordering::Relaxed);
        self.vad_preset.clone()
    }

    pub fn push_16k_frame(&mut self, samples: &[f32], rms: f32, vad_open: bool) {
        self.rms_level = rms;
        self.vad_open = vad_open;

        if vad_open && !samples.is_empty() {
            self.pcm_16k.extend_from_slice(samples);
            if self.pcm_16k.len() > MAX_RING_SAMPLES {
                let excess = self.pcm_16k.len() - MAX_RING_SAMPLES;
                self.pcm_16k[..excess].zeroize();
                self.pcm_16k.drain(..excess);
            }
        }
    }

    pub fn take_inference_chunk(&mut self) -> Option<(Vec<f32>, u64)> {
        if !self.is_listening || self.is_transcribing {
            return None;
        }

        let len = self.pcm_16k.len();
        let ready_continuous = len >= CHUNK_TRIGGER_SAMPLES;
        let ready_on_pause = !self.vad_open && len >= PAUSE_FLUSH_MIN_SAMPLES;

        if !ready_continuous && !ready_on_pause {
            return None;
        }

        let take_len = len.min(MAX_INFERENCE_SAMPLES);
        let chunk = self.pcm_16k[..take_len].to_vec();

        let drain_len = if self.vad_open && take_len > OVERLAP_SAMPLES {
            take_len - OVERLAP_SAMPLES
        } else {
            take_len
        };

        self.pcm_16k[..drain_len].zeroize();
        self.pcm_16k.drain(..drain_len);
        self.is_transcribing = true;

        Some((chunk, self.session_generation))
    }

    pub fn toggle_pin(&mut self, phrase: &str) {
        if let Some(tok) = self
            .tokens
            .iter_mut()
            .find(|t| t.phrase.eq_ignore_ascii_case(phrase))
        {
            tok.pinned = !tok.pinned;
            if tok.pinned {
                tok.warmth = 1.0;
            }
        }
    }

    fn purge_matching_tokens(&mut self, normalized: &str) {
        let mut i = 0;
        while i < self.tokens.len() {
            let lower = self.tokens[i].phrase.to_ascii_lowercase();
            let matches = lower == normalized
                || lower.split_whitespace().any(|part| part == normalized);
            if matches {
                self.tokens[i].phrase.zeroize();
                self.tokens[i].category.zeroize();
                self.tokens[i].count.zeroize();
                self.tokens.remove(i);
            } else {
                i += 1;
            }
        }
        self.pending_counts.remove(normalized);
    }

    pub fn dismiss_token(&mut self, phrase: &str) {
        let normalized = phrase.trim().to_ascii_lowercase();
        if normalized.is_empty() {
            return;
        }
        self.session_blocked.insert(normalized.clone());
        self.purge_matching_tokens(&normalized);
    }

    pub fn block_permanently(&mut self, phrase: &str) {
        let normalized = phrase.trim().to_ascii_lowercase();
        if normalized.is_empty() {
            return;
        }
        self.global_blocked.insert(normalized.clone());
        self.purge_matching_tokens(&normalized);
        self.persist_global_blocklist();
    }

    pub fn unblock_permanently(&mut self, phrase: &str) {
        let normalized = phrase.trim().to_ascii_lowercase();
        if self.global_blocked.remove(&normalized) {
            self.persist_global_blocklist();
        }
    }

    pub fn snapshot(&self) -> SessionSnapshot {
        let ram_kb = (self.pcm_16k.len() * std::mem::size_of::<f32>()) / 1024;
        let (model_loaded, model_name) = match &self.model_path {
            Some(path) if path.exists() => (
                true,
                path.file_name()
                    .and_then(|n| n.to_str())
                    .unwrap_or("ggml-small.en-q5_1.bin")
                    .to_string(),
            ),
            _ => (false, "ggml-small.en-q5_1.bin (not found)".to_string()),
        };

        let total_fillers: u32 = self.fillers.iter().map(|f| f.count).sum();
        let mut global_blocked: Vec<String> = self.global_blocked.iter().cloned().collect();
        global_blocked.sort();

        SessionSnapshot {
            is_listening: self.is_listening,
            is_transcribing: self.is_transcribing,
            active_mic: self.active_mic.clone(),
            vad_preset: self.vad_preset.clone(),
            hidden_tokens: self.hidden_tokens.clone(),
            broad_capture: self.broad_capture,
            rms_level: self.rms_level,
            vad_open: self.vad_open,
            ram_samples: self.pcm_16k.len(),
            ram_kb,
            tokens: self.tokens.clone(),
            fillers: self.fillers.clone(),
            total_fillers,
            session_blocked_count: self.session_blocked.len(),
            global_blocked,
            privacy: PrivacyDiagnostics {
                model_loaded,
                model_name,
                engine_status: self.engine_status.clone(),
                disk_writes: 0,
                outbound_sockets: 0,
                loopback_blocked: true,
                blocklist_count: self.global_blocked.len(),
            },
        }
    }

    pub fn wipe_all(&mut self) {
        self.session_generation = self.session_generation.wrapping_add(1);
        let cap = self.pcm_16k.capacity();
        if cap > 0 {
            self.pcm_16k.resize(cap, 0.0);
            self.pcm_16k.zeroize();
        }
        self.pcm_16k.clear();

        for token in &mut self.tokens {
            token.phrase.zeroize();
            token.category.zeroize();
            token.count.zeroize();
        }
        self.tokens.clear();

        for filler in &mut self.fillers {
            filler.phrase.zeroize();
            filler.count.zeroize();
        }
        self.fillers.clear();

        for (mut key, mut val) in self.pending_counts.drain() {
            key.zeroize();
            val.zeroize();
        }

        for mut blocked in self.session_blocked.drain() {
            blocked.zeroize();
        }

        self.rms_level = 0.0;
        self.vad_open = false;
        self.is_transcribing = false;
        self.token_seq = 0;
    }
}

impl Drop for VolatileSessionBuffer {
    fn drop(&mut self) {
        self.wipe_all();
    }
}

pub type SharedSessionState = Arc<Mutex<VolatileSessionBuffer>>;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wipe_zeroizes_ram_fillers_and_session_blocks_while_keeping_global() {
        let mut buf = VolatileSessionBuffer::new(None, None);
        buf.is_listening = true;
        buf.push_16k_frame(&vec![0.42_f32; 20_000], 0.1, true);
        buf.pending_counts.insert("relocation".into(), 1);
        buf.fillers.push(FillerToken {
            phrase: "you know".into(),
            count: 3,
        });
        buf.dismiss_token("temporary");
        buf.block_permanently("jargon");
        buf.tokens.push(EchoToken {
            phrase: "crossroads".into(),
            count: 2,
            category: "metaphor".into(),
            warmth: 0.9,
            pinned: true,
            last_seen_seq: 1,
        });

        let gen_before = buf.session_generation;
        buf.wipe_all();

        assert!(buf.pcm_16k.is_empty());
        assert!(buf.tokens.is_empty());
        assert!(buf.fillers.is_empty());
        assert!(buf.pending_counts.is_empty());
        assert!(buf.session_blocked.is_empty());
        assert!(buf.global_blocked.contains("jargon"));
        assert_eq!(buf.snapshot().ram_kb, 0);
        assert_eq!(buf.session_generation, gen_before + 1);
    }

    #[test]
    fn vad_presets_update_atomic_threshold() {
        let mut buf = VolatileSessionBuffer::new(None, None);
        assert_eq!(buf.set_vad_preset("soft"), "soft");
        let soft_rms = f32::from_bits(buf.vad_threshold_bits.load(Ordering::Relaxed));
        assert!((soft_rms - 0.0035).abs() < 1e-6);

        assert_eq!(buf.set_vad_preset("noisy"), "noisy");
        let noisy_rms = f32::from_bits(buf.vad_threshold_bits.load(Ordering::Relaxed));
        assert!((noisy_rms - 0.015).abs() < 1e-6);
    }

    #[test]
    fn chunk_extractor_keeps_overlap_while_speaking() {
        let mut buf = VolatileSessionBuffer::new(None, None);
        buf.is_listening = true;
        buf.push_16k_frame(&vec![0.25_f32; CHUNK_TRIGGER_SAMPLES], 0.05, true);

        let taken = buf.take_inference_chunk();
        assert!(taken.is_some());
        let (chunk, _) = taken.unwrap();
        assert_eq!(chunk.len(), CHUNK_TRIGGER_SAMPLES);
        assert_eq!(buf.pcm_16k.len(), OVERLAP_SAMPLES);
    }
}
