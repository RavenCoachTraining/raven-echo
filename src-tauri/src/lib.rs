mod echo_nlp;
mod mic_stream;
mod session_state;
mod transcriber;

use mic_stream::{list_hardware_mics, MicController, MicDeviceInfo};
use session_state::{SessionSnapshot, SharedSessionState, VolatileSessionBuffer};
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use tauri::{Manager, State};
use transcriber::{spawn_whisper_worker, WhisperWorkerHandle};

fn resolve_offline_model(app: &tauri::AppHandle) -> Option<PathBuf> {
    let candidates = [
        PathBuf::from("models/ggml-small.en-q5_1.bin"),
        PathBuf::from("src-tauri/models/ggml-small.en-q5_1.bin"),
    ];
    for candidate in candidates {
        if candidate.exists() {
            return Some(candidate);
        }
    }
    if let Ok(res_dir) = app.path().resource_dir() {
        let bundled = res_dir.join("models/ggml-small.en-q5_1.bin");
        if bundled.exists() {
            return Some(bundled);
        }
    }
    None
}

fn resolve_blocklist_path(app: &tauri::AppHandle) -> Option<PathBuf> {
    app.path()
        .app_config_dir()
        .ok()
        .map(|dir| dir.join("blocked_words.json"))
}

#[tauri::command]
fn list_microphones() -> Result<Vec<MicDeviceInfo>, String> {
    list_hardware_mics()
}

#[tauri::command]
fn start_listening(
    mic_name: Option<String>,
    mic: State<'_, MicController>,
    session: State<'_, SharedSessionState>,
) -> Result<String, String> {
    mic.start(mic_name, session.inner().clone())
}

#[tauri::command]
fn stop_listening(
    mic: State<'_, MicController>,
    session: State<'_, SharedSessionState>,
) -> Result<(), String> {
    mic.stop(session.inner());
    Ok(())
}

#[tauri::command]
fn promote_to_core(
    phrase: String,
    session: State<'_, SharedSessionState>,
) -> Result<bool, String> {
    let mut guard = session.lock().map_err(|_| "Session state lock poisoned")?;
    Ok(guard.promote_to_core(&phrase))
}

#[tauri::command]
fn demote_from_core(
    phrase: String,
    session: State<'_, SharedSessionState>,
) -> Result<(), String> {
    let mut guard = session.lock().map_err(|_| "Session state lock poisoned")?;
    guard.demote_from_core(&phrase);
    Ok(())
}

#[tauri::command]
fn hide_token(
    phrase: String,
    session: State<'_, SharedSessionState>,
) -> Result<(), String> {
    let mut guard = session.lock().map_err(|_| "Session state lock poisoned")?;
    guard.hide_token(&phrase);
    Ok(())
}

#[tauri::command]
fn restore_hidden_token(
    phrase: String,
    session: State<'_, SharedSessionState>,
) -> Result<(), String> {
    let mut guard = session.lock().map_err(|_| "Session state lock poisoned")?;
    guard.restore_hidden_token(&phrase);
    Ok(())
}

#[tauri::command]
fn set_broad_capture(
    enabled: bool,
    session: State<'_, SharedSessionState>,
) -> Result<bool, String> {
    let mut guard = session.lock().map_err(|_| "Session state lock poisoned")?;
    Ok(guard.set_broad_capture(enabled))
}

#[tauri::command]
fn set_vad_preset(
    preset: String,
    session: State<'_, SharedSessionState>,
) -> Result<String, String> {
    let mut guard = session.lock().map_err(|_| "Session state lock poisoned")?;
    Ok(guard.set_vad_preset(&preset))
}

#[tauri::command]
fn get_session_snapshot(session: State<'_, SharedSessionState>) -> Result<SessionSnapshot, String> {
    let guard = session.lock().map_err(|_| "Session state lock poisoned")?;
    Ok(guard.snapshot())
}

#[tauri::command]
fn toggle_pin_token(
    phrase: String,
    session: State<'_, SharedSessionState>,
) -> Result<(), String> {
    let mut guard = session.lock().map_err(|_| "Session state lock poisoned")?;
    guard.toggle_pin(&phrase);
    Ok(())
}

#[tauri::command]
fn dismiss_token(phrase: String, session: State<'_, SharedSessionState>) -> Result<(), String> {
    let mut guard = session.lock().map_err(|_| "Session state lock poisoned")?;
    guard.dismiss_token(&phrase);
    Ok(())
}

#[tauri::command]
fn block_word_permanently(
    phrase: String,
    session: State<'_, SharedSessionState>,
) -> Result<(), String> {
    let mut guard = session.lock().map_err(|_| "Session state lock poisoned")?;
    guard.block_permanently(&phrase);
    Ok(())
}

#[tauri::command]
fn unblock_word_permanently(
    phrase: String,
    session: State<'_, SharedSessionState>,
) -> Result<(), String> {
    let mut guard = session.lock().map_err(|_| "Session state lock poisoned")?;
    guard.unblock_permanently(&phrase);
    Ok(())
}

#[tauri::command]
fn wipe_session_ram(
    mic: State<'_, MicController>,
    session: State<'_, SharedSessionState>,
) -> Result<(), String> {
    mic.stop(session.inner());
    let mut guard = session.lock().map_err(|_| "Session state lock poisoned")?;
    guard.wipe_all();
    Ok(())
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let app = tauri::Builder::default()
        .setup(|app| {
            let model_path = resolve_offline_model(app.handle());
            let blocklist_path = resolve_blocklist_path(app.handle());
            let shared_state: SharedSessionState = Arc::new(Mutex::new(
                VolatileSessionBuffer::new(model_path.clone(), blocklist_path),
            ));
            let worker_handle = spawn_whisper_worker(shared_state.clone(), model_path);
            app.manage(shared_state);
            app.manage(MicController::new());
            app.manage(worker_handle);
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            list_microphones,
            start_listening,
            stop_listening,
            set_vad_preset,
            set_broad_capture,
            promote_to_core,
            demote_from_core,
            hide_token,
            restore_hidden_token,
            get_session_snapshot,
            toggle_pin_token,
            dismiss_token,
            block_word_permanently,
            unblock_word_permanently,
            wipe_session_ram
        ])
        .build(tauri::generate_context!())
        .expect("error while building RavenEcho");

    app.run(|app_handle, event| {
        if let tauri::RunEvent::Exit = event {
            let session = app_handle.state::<SharedSessionState>();
            let mic = app_handle.state::<MicController>();
            mic.stop(session.inner());
            if let Ok(mut guard) = session.lock() {
                guard.wipe_all();
            }
            let worker = app_handle.state::<WhisperWorkerHandle>();
            worker.shutdown_and_join();
        }
    });
}
