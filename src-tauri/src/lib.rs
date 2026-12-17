mod platform;

use platform::audio_meter::{spawn_audio_meter, AudioMeterController};
use platform::cbshub_bridge::{spawn_cbshub_bridge, CbsHubBridgeState, CbsHubState};
use platform::clipboard_listener::{
    spawn_clipboard_listener, write_dib_to_clipboard, write_text_to_clipboard, ClipboardItem,
    ClipboardState,
};
use platform::media_gsmtc::{
    fetch_current_media, seek_media_position, send_media_command, spawn_gsmtc_listener, MediaInfo,
};
use platform::system_stats::{SystemStats, SystemStatsState};
use platform::win32_window::{
    configure_island_window, is_fullscreen_app_active, spawn_mouse_hit_tester, IslandHitState,
};
use std::sync::atomic::Ordering;
use std::sync::Arc;
use tauri::{AppHandle, Emitter, Manager, PhysicalPosition, State, WebviewWindow};

#[tauri::command]
fn set_click_through(window: WebviewWindow, ignore: bool) -> Result<(), String> {
    window
        .set_ignore_cursor_events(ignore)
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn set_island_mode(hit: State<'_, Arc<IslandHitState>>, mode: u8) {
    hit.mode.store(mode.min(2), Ordering::Relaxed);
}

#[tauri::command]
fn set_audio_meter_active(meter: State<'_, Arc<AudioMeterController>>, active: bool) {
    meter.set_active(active);
}

#[tauri::command]
fn set_island_top_offset(app: AppHandle, offset_y: i32) -> Result<(), String> {
    let clamped = offset_y.clamp(0, 48);
    if let Some(win) = app.get_webview_window("main") {
        let scale = win.scale_factor().unwrap_or(1.0);
        if let Ok(Some(monitor)) = win.primary_monitor() {
            let monitor_size = monitor.size();
            let monitor_pos = monitor.position();
            if let Ok(win_size) = win.outer_size() {
                let win_x =
                    monitor_pos.x + ((monitor_size.width as i32 - win_size.width as i32) / 2);
                let win_y = monitor_pos.y + (clamped as f64 * scale) as i32;
                win.set_position(PhysicalPosition::new(win_x, win_y))
                    .map_err(|e| e.to_string())?;
            }
        }
    }
    Ok(())
}

#[tauri::command]
fn check_fullscreen() -> bool {
    is_fullscreen_app_active()
}

#[tauri::command]
fn get_clipboard_history(state: State<'_, Arc<ClipboardState>>) -> Vec<ClipboardItem> {
    state.items.lock().unwrap().iter().cloned().collect()
}

#[tauri::command]
fn copy_clipboard_item(state: State<'_, Arc<ClipboardState>>, id: u64) -> Result<(), String> {
    let target = {
        let items = state.items.lock().unwrap();
        items
            .iter()
            .find(|i| i.id == id)
            .cloned()
            .ok_or_else(|| "Item não encontrado".to_string())?
    };

    if target.kind == "image" {
        if let Some(ref dib) = target.dib_bytes {
            return write_dib_to_clipboard(dib);
        }
        return Err("Dados da imagem indisponíveis".into());
    }

    write_text_to_clipboard(&target.content)
}

#[tauri::command]
fn toggle_pin_clipboard_item(state: State<'_, Arc<ClipboardState>>, id: u64) {
    let mut items = state.items.lock().unwrap();
    if let Some(item) = items.iter_mut().find(|i| i.id == id) {
        item.pinned = !item.pinned;
    }
}

#[tauri::command]
fn clear_clipboard_history(app: AppHandle, state: State<'_, Arc<ClipboardState>>) {
    let mut items = state.items.lock().unwrap();
    items.retain(|i| i.pinned);
    let snapshot: Vec<ClipboardItem> = items.iter().cloned().collect();
    drop(items);
    let _ = app.emit("clipboard-updated", snapshot);
}

#[tauri::command]
async fn get_current_media() -> Option<MediaInfo> {
    tauri::async_runtime::spawn_blocking(fetch_current_media)
        .await
        .ok()
        .flatten()
}

#[tauri::command]
async fn media_control(action: String) -> Result<(), String> {
    tauri::async_runtime::spawn_blocking(move || send_media_command(&action))
        .await
        .map_err(|e| e.to_string())?
}

#[tauri::command]
async fn seek_media(position_secs: f64) -> Result<(), String> {
    tauri::async_runtime::spawn_blocking(move || seek_media_position(position_secs))
        .await
        .map_err(|e| e.to_string())?
}

#[tauri::command]
fn get_system_stats(state: State<'_, Arc<SystemStatsState>>) -> SystemStats {
    state.read_now()
}

#[tauri::command]
fn get_cbshub_state(bridge: State<'_, Arc<CbsHubBridgeState>>) -> CbsHubState {
    bridge.snapshot()
}

#[tauri::command]
fn cbshub_command(bridge: State<'_, Arc<CbsHubBridgeState>>, action: String) -> Result<(), String> {
    bridge.send_command(&action)
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let clipboard_state = Arc::new(ClipboardState::new());
    let stats_state = Arc::new(SystemStatsState::new());
    let audio_meter = Arc::new(AudioMeterController::new());
    let cbshub_bridge = Arc::new(CbsHubBridgeState::new());

    tauri::Builder::default()
        .manage(clipboard_state.clone())
        .manage(stats_state)
        .manage(audio_meter.clone())
        .manage(cbshub_bridge.clone())
        .setup(move |app| {
            let main_window = app.get_webview_window("main").unwrap();
            let hit_state = configure_island_window(&main_window);
            app.manage(hit_state.clone());

            spawn_mouse_hit_tester(app.handle().clone(), hit_state);
            spawn_clipboard_listener(app.handle().clone(), clipboard_state.clone());
            spawn_gsmtc_listener(app.handle().clone());
            spawn_audio_meter(app.handle().clone(), audio_meter.clone());
            spawn_cbshub_bridge(app.handle().clone(), cbshub_bridge.clone());

            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            set_click_through,
            set_island_mode,
            set_audio_meter_active,
            set_island_top_offset,
            check_fullscreen,
            get_clipboard_history,
            copy_clipboard_item,
            toggle_pin_clipboard_item,
            clear_clipboard_history,
            get_current_media,
            media_control,
            seek_media,
            get_system_stats,
            get_cbshub_state,
            cbshub_command
        ])
        .run(tauri::generate_context!())
        .expect("Erro ao executar Dynamic Island Win");
}
