use crate::echo_nlp::{extract_all_with_volume, merge_batch};
use crate::session_state::SharedSessionState;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::thread::{self, JoinHandle};
use std::time::Duration;
use whisper_rs::{FullParams, SamplingStrategy, WhisperContext, WhisperContextParameters};
use zeroize::Zeroize;

const LEAD_SILENCE_SAMPLES: usize = 3_200;

fn optimal_threads() -> i32 {
    let logical = std::thread::available_parallelism()
        .map(|n| n.get())
        .unwrap_or(4);
    let target = (logical / 2).clamp(2, 6);
    target as i32
}
const TAIL_SILENCE_SAMPLES: usize = 6_400;

fn normalize_and_pad(chunk: &mut Vec<f32>) {
    let peak = chunk
        .iter()
        .fold(0.0_f32, |acc, &s| acc.max(s.abs()));
    if peak > 0.002 {
        let gain = (0.78 / peak).min(12.0);
        for s in chunk.iter_mut() {
            *s = (*s * gain).clamp(-1.0, 1.0);
        }
    }

    let mut padded = Vec::with_capacity(LEAD_SILENCE_SAMPLES + chunk.len() + TAIL_SILENCE_SAMPLES);
    padded.resize(LEAD_SILENCE_SAMPLES, 0.0);
    padded.extend_from_slice(chunk);
    padded.resize(padded.len() + TAIL_SILENCE_SAMPLES, 0.0);

    chunk.zeroize();
    *chunk = padded;
}

pub struct WhisperWorkerHandle {
    shutdown: Arc<AtomicBool>,
    handle: Mutex<Option<JoinHandle<()>>>,
}

impl WhisperWorkerHandle {
    pub fn shutdown_and_join(&self) {
        self.shutdown.store(true, Ordering::SeqCst);
        if let Ok(mut guard) = self.handle.lock() {
            if let Some(join_handle) = guard.take() {
                let _ = join_handle.join();
            }
        }
    }
}

pub fn spawn_whisper_worker(
    session: SharedSessionState,
    model_path: Option<PathBuf>,
) -> WhisperWorkerHandle {
    let shutdown = Arc::new(AtomicBool::new(false));
    let shutdown_worker = shutdown.clone();

    let handle = thread::spawn(move || {
        let Some(path) = model_path.filter(|p| p.exists()) else {
            if let Ok(mut guard) = session.lock() {
                guard.engine_status = "Model Missing (src-tauri/models)".to_string();
            }
            return;
        };

        let path_str = match path.to_str() {
            Some(s) => s,
            None => {
                if let Ok(mut guard) = session.lock() {
                    guard.engine_status = "Invalid Model Path".to_string();
                }
                return;
            }
        };

        if shutdown_worker.load(Ordering::Relaxed) {
            return;
        }

        let ctx_params = WhisperContextParameters::default();
        let ctx = match WhisperContext::new_with_params(path_str, ctx_params) {
            Ok(c) => c,
            Err(err) => {
                if let Ok(mut guard) = session.lock() {
                    guard.engine_status = format!("Voice Engine Error: {err}");
                }
                return;
            }
        };

        let mut whisper_state = match ctx.create_state() {
            Ok(s) => s,
            Err(err) => {
                if let Ok(mut guard) = session.lock() {
                    guard.engine_status = format!("State Error: {err}");
                }
                drop(ctx);
                return;
            }
        };

        if let Ok(mut guard) = session.lock() {
            guard.engine_status = "Ready · 100% Offline".to_string();
        }

        while !shutdown_worker.load(Ordering::Relaxed) {
            thread::sleep(Duration::from_millis(120));

            if shutdown_worker.load(Ordering::Relaxed) {
                break;
            }

            let next_job = {
                match session.lock() {
                    Ok(mut guard) => guard.take_inference_chunk(),
                    Err(_) => break,
                }
            };

            let Some((mut audio_chunk, job_generation)) = next_job else {
                continue;
            };

            normalize_and_pad(&mut audio_chunk);

            let mut params = FullParams::new(SamplingStrategy::Greedy { best_of: 1 });
            params.set_language(Some("en"));
            params.set_translate(false);
            params.set_no_context(true);
            params.set_single_segment(true);
            params.set_no_timestamps(true);
            params.set_debug_mode(false);
            params.set_print_special(false);
            params.set_print_progress(false);
            params.set_print_realtime(false);
            params.set_print_timestamps(false);
            params.set_suppress_blank(true);
            params.set_n_threads(optimal_threads());

            let mut raw_text = String::new();
            if whisper_state.full(params, &audio_chunk).is_ok() {
                for segment in whisper_state.as_iter() {
                    if let Ok(text) = segment.to_str_lossy() {
                        raw_text.push_str(&text);
                        raw_text.push(' ');
                    }
                }
            }

            let speech_slice = if audio_chunk.len() > LEAD_SILENCE_SAMPLES {
                &audio_chunk[LEAD_SILENCE_SAMPLES..]
            } else {
                &audio_chunk[..]
            };
            let chunk_rms = (speech_slice.iter().map(|s| s * s).sum::<f32>()
                / speech_slice.len().max(1) as f32)
                .sqrt();
            audio_chunk.zeroize();

            let word_count = raw_text.split_whitespace().count();
            let suppress_tone = if let Ok(mut guard) = session.lock() {
                guard.update_coach_baseline(chunk_rms, word_count);
                guard.is_soft_tracking_volume(chunk_rms)
            } else {
                false
            };

            let mut batch = extract_all_with_volume(&mut raw_text, suppress_tone);
            raw_text.zeroize();

            if let Ok(mut guard) = session.lock() {
                if !shutdown_worker.load(Ordering::Relaxed)
                    && guard.session_generation == job_generation
                {
                    merge_batch(&mut guard, batch);
                } else {
                    for mut c in batch.candidates.drain(..) {
                        c.phrase.zeroize();
                    }
                    for mut f in batch.fillers.drain(..) {
                        f.zeroize();
                    }
                }
                guard.is_transcribing = false;
            }
        }

        drop(whisper_state);
        drop(ctx);
    });

    WhisperWorkerHandle {
        shutdown,
        handle: Mutex::new(Some(handle)),
    }
}
