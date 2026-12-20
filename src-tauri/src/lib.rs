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
use platform::notifications_winrt::{
    spawn_notification_listener, IslandNotification, NotificationListenerStatus, NotificationState,
};
use platform::system_stats::{SystemStats, SystemStatsState};
use platform::win32_window::{
    configure_island_window, focus_external_app, is_fullscreen_app_active, spawn_mouse_hit_tester,
    sync_island_mode, IslandHitState,
};
use std::sync::Arc;
use tauri::{AppHandle, Emitter, Manager, PhysicalPosition, State, WebviewWindow};

#[tauri::command]
fn set_click_through(window: WebviewWindow, ignore: bool) -> Result<(), String> {
    window
        .set_ignore_cursor_events(ignore)
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn set_island_mode(app: AppHandle, hit: State<'_, Arc<IslandHitState>>, mode: u8) {
    sync_island_mode(&app, &hit, mode);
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

#[tauri::command]
fn get_notifications(state: State<'_, Arc<NotificationState>>) -> Vec<IslandNotification> {
    state.snapshot()
}

#[tauri::command]
fn get_notification_listener_status(
    state: State<'_, Arc<NotificationState>>,
) -> NotificationListenerStatus {
    state.status_snapshot()
}

#[tauri::command]
fn dismiss_notification(app: AppHandle, state: State<'_, Arc<NotificationState>>, id: String) {
    let _ = state.remove_by_id(&app, &id);
}

#[tauri::command]
fn clear_notifications(app: AppHandle, state: State<'_, Arc<NotificationState>>) {
    state.clear_all(&app);
}

#[tauri::command]
async fn focus_notification(
    app: AppHandle,
    notifications: State<'_, Arc<NotificationState>>,
    bridge: State<'_, Arc<CbsHubBridgeState>>,
    hit: State<'_, Arc<IslandHitState>>,
    id: String,
) -> Result<(), String> {
    let item = notifications
        .find_by_id(&id)
        .ok_or_else(|| "Notificação não encontrada".to_string())?;

    let is_cbshub = item.source == "cbshub"
        || item.aumid.to_lowercase().contains("cbshub")
        || item.app_name.to_lowercase().starts_with("cbshub");

    if is_cbshub && bridge.is_connected() {
        let _ = notifications.remove_by_id(&app, &id);
        return bridge.send_command("focus_window");
    }

    let notif_arc = (*notifications).clone();
    let id_clone = id.clone();
    let aumid = item.aumid.clone();
    let app_name = item.app_name.clone();
    let self_hwnd = hit.hwnd_raw;

    let res = tauri::async_runtime::spawn_blocking(move || {
        // Se o Toast ainda estiver aberto na tela, tenta ativá-lo diretamente via UIA primeiro
        if let Ok(true) = notif_arc.invoke_uia_action(&id_clone, "activate") {
            return Ok(());
        }
        focus_external_app(&aumid, &app_name, self_hwnd)
    })
    .await
    .map_err(|e| e.to_string())?;

    let _ = notifications.remove_by_id(&app, &id);
    res
}

#[tauri::command]
async fn trigger_notification_action(
    app: AppHandle,
    notifications: State<'_, Arc<NotificationState>>,
    hit: State<'_, Arc<IslandHitState>>,
    id: String,
    action: String,
) -> Result<(), String> {
    if action != "accept" && action != "decline" {
        return Err("Ação inválida".into());
    }

    let item = notifications
        .find_by_id(&id)
        .ok_or_else(|| "Notificação não encontrada".to_string())?;

    let notif_arc = (*notifications).clone();
    let id_clone = id.clone();
    let action_clone = action.clone();
    let aumid = item.aumid.clone();
    let app_name = item.app_name.clone();
    let self_hwnd = hit.hwnd_raw;

    let invoked = tauri::async_runtime::spawn_blocking(move || -> Result<bool, String> {
        if let Ok(true) = notif_arc.invoke_uia_action(&id_clone, &action_clone) {
            return Ok(true);
        }
        if action_clone == "accept" {
            focus_external_app(&aumid, &app_name, self_hwnd)?;
            return Ok(true);
        }
        Ok(false)
    })
    .await
    .map_err(|e| e.to_string())??;

    let _ = notifications.remove_by_id(&app, &id);
    if !invoked && action == "accept" {
        return Err("Não foi possível acionar o aplicativo da chamada".into());
    }
    Ok(())
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let clipboard_state = Arc::new(ClipboardState::new());
    let stats_state = Arc::new(SystemStatsState::new());
    let audio_meter = Arc::new(AudioMeterController::new());
    let cbshub_bridge = Arc::new(CbsHubBridgeState::new());
    let notification_state = Arc::new(NotificationState::new());

    tauri::Builder::default()
        .manage(clipboard_state.clone())
        .manage(stats_state)
        .manage(audio_meter.clone())
        .manage(cbshub_bridge.clone())
        .manage(notification_state.clone())
        .setup(move |app| {
            let main_window = app.get_webview_window("main").unwrap();
            let hit_state = configure_island_window(&main_window);
            app.manage(hit_state.clone());

            spawn_mouse_hit_tester(app.handle().clone(), hit_state);
            spawn_clipboard_listener(app.handle().clone(), clipboard_state.clone());
            spawn_gsmtc_listener(app.handle().clone());
            spawn_audio_meter(app.handle().clone(), audio_meter.clone());
            spawn_cbshub_bridge(
                app.handle().clone(),
                cbshub_bridge.clone(),
                notification_state.clone(),
            );
            spawn_notification_listener(
                app.handle().clone(),
                notification_state.clone(),
                cbshub_bridge.clone(),
            );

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
            cbshub_command,
            get_notifications,
            get_notification_listener_status,
            dismiss_notification,
            clear_notifications,
            focus_notification,
            trigger_notification_action
        ])
        .run(tauri::generate_context!())
        .expect("Erro ao executar Dynamic Island Win");
}
