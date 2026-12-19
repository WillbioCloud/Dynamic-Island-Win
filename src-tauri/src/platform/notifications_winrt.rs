use crate::platform::cbshub_bridge::CbsHubBridgeState;
use base64::Engine;
use serde::Serialize;
use std::collections::{HashMap, VecDeque};
use std::ffi::c_void;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{mpsc, Arc, Mutex, OnceLock};
use std::time::{Duration, SystemTime, UNIX_EPOCH};
use tauri::{AppHandle, Emitter};
use windows::ApplicationModel::AppInfo;
use windows::Foundation::{Size, TypedEventHandler};
use windows::Storage::Streams::{Buffer, DataReader, InputStreamOptions};
use windows::UI::Notifications::Management::{
    UserNotificationListener, UserNotificationListenerAccessStatus,
};
use windows::UI::Notifications::{
    KnownNotificationBindings, NotificationKinds, UserNotification,
    UserNotificationChangedEventArgs, UserNotificationChangedKind,
};
use windows::Win32::Foundation::{HMODULE, HWND};
use windows::Win32::System::Com::{
    CoCreateInstance, CoInitializeEx, CLSCTX_ALL, COINIT_MULTITHREADED,
};
use windows::Win32::UI::Accessibility::{
    CUIAutomation, IUIAutomation, IUIAutomationElement, IUIAutomationInvokePattern,
    SetWinEventHook, TreeScope_Descendants, UnhookWinEvent, HWINEVENTHOOK, UIA_ButtonControlTypeId,
    UIA_InvokePatternId, UIA_TextControlTypeId,
};
use windows::Win32::UI::WindowsAndMessaging::{
    DispatchMessageW, GetClassNameW, GetMessageW, IsWindowVisible, MSG,
};

const MAX_NOTIFICATIONS: usize = 25;
const EVENT_OBJECT_SHOW_ID: u32 = 0x8002;
const WINEVENT_OUTOFCONTEXT_SKIPOWN: u32 = 0x0002;
const OBJID_WINDOW_RAW: i32 = 0;

#[derive(Debug, Clone, Serialize)]
pub struct IslandNotification {
    pub id: String,
    pub winrt_id: Option<u32>,
    /// "windows" | "cbshub"
    pub source: String,
    /// "notification" | "call"
    pub kind: String,
    pub app_name: String,
    pub aumid: String,
    pub title: String,
    pub body: String,
    pub icon_base64: Option<String>,
    pub timestamp: u64,
    pub can_accept_decline: bool,
    pub accept_label: Option<String>,
    pub decline_label: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct NotificationListenerStatus {
    pub engine: String,
    pub winrt_access: String,
    pub uia_active: bool,
}

#[derive(Debug, Clone)]
struct ToastButtonRef {
    label: String,
    automation_id: String,
}

#[derive(Debug, Clone)]
struct ToastActionEntry {
    hwnd_raw: isize,
    accept_btn: Option<ToastButtonRef>,
    decline_btn: Option<ToastButtonRef>,
}

enum UiaWorkerMsg {
    InspectToast(isize),
    TriggerAction {
        notif_id: String,
        action: String,
        reply: mpsc::SyncSender<Result<bool, String>>,
    },
}

static TOAST_HOOK_TX: OnceLock<mpsc::Sender<UiaWorkerMsg>> = OnceLock::new();

pub struct NotificationState {
    items: Mutex<VecDeque<IslandNotification>>,
    toast_actions: Mutex<HashMap<String, ToastActionEntry>>,
    status: Mutex<NotificationListenerStatus>,
    winrt_active: AtomicBool,
    uia_tx: Mutex<Option<mpsc::Sender<UiaWorkerMsg>>>,
    seq: AtomicU64,
}

impl NotificationState {
    pub fn new() -> Self {
        Self {
            items: Mutex::new(VecDeque::with_capacity(MAX_NOTIFICATIONS)),
            toast_actions: Mutex::new(HashMap::new()),
            status: Mutex::new(NotificationListenerStatus {
                engine: "initializing".into(),
                winrt_access: "unspecified".into(),
                uia_active: false,
            }),
            winrt_active: AtomicBool::new(false),
            uia_tx: Mutex::new(None),
            seq: AtomicU64::new(1),
        }
    }

    pub fn snapshot(&self) -> Vec<IslandNotification> {
        self.items.lock().unwrap().iter().cloned().collect()
    }

    pub fn status_snapshot(&self) -> NotificationListenerStatus {
        self.status.lock().unwrap().clone()
    }

    pub fn find_by_id(&self, id: &str) -> Option<IslandNotification> {
        self.items
            .lock()
            .unwrap()
            .iter()
            .find(|n| n.id == id)
            .cloned()
    }

    pub fn next_seq(&self) -> u64 {
        self.seq.fetch_add(1, Ordering::Relaxed)
    }

    pub fn push_and_emit(&self, app: &AppHandle, item: IslandNotification) {
        let snapshot = {
            let mut list = self.items.lock().unwrap();

            // Deduplica notificações idênticas recebidas em janela curta (< 4s)
            if let Some(existing) = list.iter_mut().find(|existing| {
                (item.winrt_id.is_some() && existing.winrt_id == item.winrt_id)
                    || (existing.title == item.title
                        && existing.body == item.body
                        && item.timestamp.saturating_sub(existing.timestamp) <= 4)
            }) {
                if item.can_accept_decline && !existing.can_accept_decline {
                    existing.can_accept_decline = true;
                    existing.kind = item.kind.clone();
                    existing.accept_label = item.accept_label.clone();
                    existing.decline_label = item.decline_label.clone();
                    let updated = existing.clone();
                    let snap: Vec<IslandNotification> = list.iter().cloned().collect();
                    drop(list);
                    let _ = app.emit("notification-received", updated);
                    let _ = app.emit("notifications-updated", snap);
                }
                return;
            }

            list.push_front(item.clone());
            while list.len() > MAX_NOTIFICATIONS {
                if let Some(removed) = list.pop_back() {
                    self.toast_actions.lock().unwrap().remove(&removed.id);
                }
            }
            list.iter().cloned().collect::<Vec<_>>()
        };

        let _ = app.emit("notification-received", item);
        let _ = app.emit("notifications-updated", snapshot);
    }

    pub fn enrich_recent_with_uia(
        &self,
        app: &AppHandle,
        title: &str,
        body: &str,
        entry: ToastActionEntry,
    ) -> Option<String> {
        let mut list = self.items.lock().unwrap();
        let now = unix_now();
        let target = list.iter_mut().find(|n| {
            now.saturating_sub(n.timestamp) <= 5
                && ((!title.is_empty() && n.title == title)
                    || (!body.is_empty() && n.body == body))
        })?;

        let id = target.id.clone();
        let mut upgraded = false;
        if entry.accept_btn.is_some() && entry.decline_btn.is_some() && !target.can_accept_decline {
            target.kind = "call".to_string();
            target.can_accept_decline = true;
            target.accept_label = entry.accept_btn.as_ref().map(|b| b.label.clone());
            target.decline_label = entry.decline_btn.as_ref().map(|b| b.label.clone());
            upgraded = true;
        }
        let updated_item = target.clone();
        let snapshot: Vec<IslandNotification> = list.iter().cloned().collect();
        drop(list);

        self.register_toast_action(id.clone(), entry);

        if upgraded {
            let _ = app.emit("notification-received", updated_item);
            let _ = app.emit("notifications-updated", snapshot);
        }
        Some(id)
    }

    pub fn register_toast_action(&self, notif_id: String, entry: ToastActionEntry) {
        let mut map = self.toast_actions.lock().unwrap();
        if map.len() >= 40 {
            if let Some(first_key) = map.keys().next().cloned() {
                map.remove(&first_key);
            }
        }
        map.insert(notif_id, entry);
    }

    pub fn remove_by_id(&self, app: &AppHandle, id: &str) -> Option<IslandNotification> {
        let mut removed_item = None;
        let snapshot = {
            let mut list = self.items.lock().unwrap();
            if let Some(pos) = list.iter().position(|n| n.id == id) {
                removed_item = list.remove(pos);
            }
            list.iter().cloned().collect::<Vec<_>>()
        };
        self.toast_actions.lock().unwrap().remove(id);

        if let Some(ref item) = removed_item {
            if let Some(winrt_id) = item.winrt_id {
                if self.winrt_active.load(Ordering::Relaxed) {
                    remove_winrt_notification(winrt_id);
                }
            }
            let _ = app.emit("notification-removed", id.to_string());
            let _ = app.emit("notifications-updated", snapshot);
        }
        removed_item
    }

    pub fn remove_by_winrt_id(&self, app: &AppHandle, winrt_id: u32) {
        let mut removed_id = None;
        let snapshot = {
            let mut list = self.items.lock().unwrap();
            if let Some(pos) = list.iter().position(|n| n.winrt_id == Some(winrt_id)) {
                if let Some(item) = list.remove(pos) {
                    removed_id = Some(item.id);
                }
            }
            list.iter().cloned().collect::<Vec<_>>()
        };
        if let Some(id) = removed_id {
            self.toast_actions.lock().unwrap().remove(&id);
            let _ = app.emit("notification-removed", id);
            let _ = app.emit("notifications-updated", snapshot);
        }
    }

    pub fn clear_all(&self, app: &AppHandle) {
        self.items.lock().unwrap().clear();
        self.toast_actions.lock().unwrap().clear();
        let _ = app.emit("notifications-updated", Vec::<IslandNotification>::new());
    }

    pub fn invoke_uia_action(&self, notif_id: &str, action: &str) -> Result<bool, String> {
        let tx = self
            .uia_tx
            .lock()
            .unwrap()
            .clone()
            .ok_or_else(|| "Motor UI Automation indisponível".to_string())?;
        let (reply_tx, reply_rx) = mpsc::sync_channel(1);
        tx.send(UiaWorkerMsg::TriggerAction {
            notif_id: notif_id.to_string(),
            action: action.to_string(),
            reply: reply_tx,
        })
        .map_err(|_| "Worker UI Automation encerrado".to_string())?;

        reply_rx
            .recv_timeout(Duration::from_millis(1500))
            .map_err(|_| "Tempo esgotado ao acionar botão da notificação".to_string())?
    }
}

fn unix_now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

fn ensure_mta() {
    unsafe {
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
    }
}

fn remove_winrt_notification(winrt_id: u32) {
    ensure_mta();
    if let Ok(listener) = UserNotificationListener::Current() {
        let _ = listener.RemoveNotification(winrt_id);
    }
}

fn should_skip_cbshub_duplicate(
    cbshub_bridge: &CbsHubBridgeState,
    aumid: &str,
    app_name: &str,
    title: &str,
) -> bool {
    if !cbshub_bridge.is_connected() {
        return false;
    }
    let a = aumid.to_lowercase();
    let n = app_name.to_lowercase();
    let t = title.to_lowercase();
    a.contains("cbshub") || n == "cbshub" || t.contains("cbshub")
}

fn looks_like_call_text(title: &str, body: &str) -> bool {
    let combined = format!("{} {}", title.to_lowercase(), body.to_lowercase());
    let call_phrases = [
        "chamada recebida",
        "está ligando",
        "esta ligando",
        "ligando para você",
        "chamada de voz",
        "chamada de vídeo",
        "chamada de video",
        "incoming call",
        "is calling",
        "voice call",
        "video call",
    ];
    call_phrases.iter().any(|p| combined.contains(p))
}

fn is_system_chrome_button(name_lower: &str, auto_lower: &str) -> bool {
    if auto_lower.contains("dismissbutton")
        || auto_lower.contains("closebutton")
        || auto_lower.contains("morebutton")
        || auto_lower.contains("snooze")
    {
        return true;
    }
    matches!(
        name_lower,
        "fechar"
            | "dispensar"
            | "close"
            | "dismiss"
            | "mais opções"
            | "more options"
            | "configurações"
            | "settings"
            | "adiar"
            | "snooze"
    )
}

fn is_accept_button(name_lower: &str, auto_lower: &str) -> bool {
    let keywords = [
        "atender",
        "aceitar",
        "accept",
        "answer",
        "entrar na chamada",
        "join call",
        "pick up",
    ];
    keywords
        .iter()
        .any(|k| name_lower.contains(k) || auto_lower.contains(k))
}

fn is_decline_button(name_lower: &str, auto_lower: &str) -> bool {
    let keywords = [
        "recusar",
        "rejeitar",
        "ignorar",
        "desligar",
        "decline",
        "reject",
        "ignore",
        "hang up",
        "end call",
    ];
    keywords
        .iter()
        .any(|k| name_lower.contains(k) || auto_lower.contains(k))
}

fn extract_app_logo_base64(app_info: &AppInfo) -> Option<String> {
    let disp = app_info.DisplayInfo().ok()?;
    let stream_ref = disp.GetLogo(Size {
        Width: 64.0,
        Height: 64.0,
    }).ok()?;
    let stream = stream_ref.OpenReadAsync().ok()?.get().ok()?;
    let size = stream.Size().ok()? as u32;
    if size == 0 || size > 512_000 {
        return None;
    }
    let buffer = Buffer::Create(size).ok()?;
    let read_buf = stream
        .ReadAsync(&buffer, size, InputStreamOptions::ReadAhead)
        .ok()?
        .get()
        .ok()?;
    let reader = DataReader::FromBuffer(&read_buf).ok()?;
    let mut bytes = vec![0u8; read_buf.Length().ok()? as usize];
    reader.ReadBytes(&mut bytes).ok()?;
    Some(base64::engine::general_purpose::STANDARD.encode(bytes))
}

fn extract_winrt_notification(un: &UserNotification) -> Option<IslandNotification> {
    let notif_id = un.Id().ok()?;
    let visual = un.Notification().ok()?.Visual().ok()?;

    let binding = KnownNotificationBindings::ToastGeneric()
        .ok()
        .and_then(|k| visual.GetBinding(&k).ok())
        .or_else(|| visual.Bindings().ok().and_then(|b| b.GetAt(0).ok()))?;

    let text_elements = binding.GetTextElements().ok()?;
    let count = text_elements.Size().unwrap_or(0);
    let mut lines = Vec::new();
    for i in 0..count {
        if let Ok(el) = text_elements.GetAt(i) {
            if let Ok(t) = el.Text() {
                let s = t.to_string();
                let trimmed = s.trim();
                if !trimmed.is_empty() {
                    lines.push(trimmed.to_string());
                }
            }
        }
    }

    if lines.is_empty() {
        return None;
    }

    let title = lines[0].clone();
    let body = if lines.len() > 1 {
        lines[1..].join(" — ")
    } else {
        String::new()
    };

    let (aumid, app_name, icon_base64) = match un.AppInfo() {
        Ok(info) => {
            let aumid = info
                .AppUserModelId()
                .ok()
                .map(|s| s.to_string())
                .unwrap_or_default();
            let name = info
                .DisplayInfo()
                .ok()
                .and_then(|d| d.DisplayName().ok())
                .map(|s| s.to_string())
                .filter(|s| !s.trim().is_empty())
                .unwrap_or_else(|| fallback_name_from_aumid(&aumid));
            let logo = extract_app_logo_base64(&info);
            (aumid, name, logo)
        }
        Err(_) => (String::new(), "Windows".to_string(), None),
    };

    let is_call = looks_like_call_text(&title, &body);

    Some(IslandNotification {
        id: format!("winrt-{notif_id}"),
        winrt_id: Some(notif_id),
        source: "windows".to_string(),
        kind: if is_call {
            "call".to_string()
        } else {
            "notification".to_string()
        },
        app_name,
        aumid,
        title,
        body,
        icon_base64,
        timestamp: unix_now(),
        can_accept_decline: false,
        accept_label: None,
        decline_label: None,
    })
}

fn fallback_name_from_aumid(aumid: &str) -> String {
    if aumid.is_empty() {
        return "Windows".to_string();
    }
    let cleaned = aumid.split('!').next().unwrap_or(aumid);
    cleaned
        .rsplit(|c| c == '.' || c == '\\' || c == '/')
        .find(|seg| !seg.is_empty() && !seg.eq_ignore_ascii_case("exe"))
        .unwrap_or("Aplicativo")
        .to_string()
}

/// Inicia o motor híbrido (Opção A):
/// 1. `UserNotificationListener` oficial do WinRT (quando o pacote possui identidade MSIX/Sparse Package).
/// 2. `SetWinEventHook` + `IUIAutomation` (zero polling, funciona imediatamente em `tauri dev` sem MSIX
///    e permite clicar nos botões nativos `Atender`/`Recusar` de toasts do WhatsApp, Teams, Discord, etc.).
pub fn spawn_notification_listener(
    app: AppHandle,
    state: Arc<NotificationState>,
    cbshub_bridge: Arc<CbsHubBridgeState>,
) {
    let (uia_tx, uia_rx) = mpsc::channel::<UiaWorkerMsg>();
    *state.uia_tx.lock().unwrap() = Some(uia_tx.clone());
    let _ = TOAST_HOOK_TX.set(uia_tx);

    // Camada 1: WinRT UserNotificationListener
    let app_winrt = app.clone();
    let state_winrt = state.clone();
    let bridge_winrt = cbshub_bridge.clone();
    std::thread::Builder::new()
        .name("winrt-notification-listener".into())
        .spawn(move || {
            ensure_mta();

            let listener = match UserNotificationListener::Current() {
                Ok(l) => l,
                Err(e) => {
                    update_winrt_status(&state_winrt, false, format!("unavailable ({e})"));
                    return;
                }
            };

            let access = match listener.RequestAccessAsync().and_then(|op| op.get()) {
                Ok(status) => status,
                Err(e) => {
                    // Em modo dev sem Sparse Package registrado, retorna HRESULT 0x80070490 (Element not found)
                    update_winrt_status(&state_winrt, false, format!("no-package-identity ({e})"));
                    return;
                }
            };

            if access != UserNotificationListenerAccessStatus::Allowed {
                let label = if access == UserNotificationListenerAccessStatus::Denied {
                    "denied"
                } else {
                    "unspecified"
                };
                update_winrt_status(&state_winrt, false, label.to_string());
                return;
            }

            state_winrt.winrt_active.store(true, Ordering::Relaxed);
            update_winrt_status(&state_winrt, true, "allowed".to_string());

            // Carrega histórico recente já presente na Central de Ações (sem disparar popup expandido)
            if let Ok(existing_list) = listener
                .GetNotificationsAsync(NotificationKinds::Toast)
                .and_then(|op| op.get())
            {
                let total = existing_list.Size().unwrap_or(0);
                let start = total.saturating_sub(10);
                let mut initial_items = VecDeque::new();
                for idx in start..total {
                    if let Ok(un) = existing_list.GetAt(idx) {
                        if let Some(item) = extract_winrt_notification(&un) {
                            if !should_skip_cbshub_duplicate(
                                &bridge_winrt,
                                &item.aumid,
                                &item.app_name,
                                &item.title,
                            ) {
                                initial_items.push_front(item);
                            }
                        }
                    }
                }
                if !initial_items.is_empty() {
                    let snap: Vec<IslandNotification> = {
                        let mut guard = state_winrt.items.lock().unwrap();
                        for it in initial_items.into_iter().rev() {
                            if guard.len() < MAX_NOTIFICATIONS {
                                guard.push_front(it);
                            }
                        }
                        guard.iter().cloned().collect()
                    };
                    let _ = app_winrt.emit("notifications-updated", snap);
                }
            }

            let app_cb = app_winrt.clone();
            let state_cb = state_winrt.clone();
            let bridge_cb = bridge_winrt.clone();
            let _token = listener.NotificationChanged(&TypedEventHandler::new(
                move |sender: &Option<UserNotificationListener>,
                      args: &Option<UserNotificationChangedEventArgs>| {
                    if let (Some(l), Some(ev)) = (sender, args) {
                        let kind = ev.ChangeKind()?;
                        let notif_id = ev.UserNotificationId()?;
                        if kind == UserNotificationChangedKind::Added {
                            if let Ok(un) = l.GetNotification(notif_id) {
                                if let Some(item) = extract_winrt_notification(&un) {
                                    if !should_skip_cbshub_duplicate(
                                        &bridge_cb,
                                        &item.aumid,
                                        &item.app_name,
                                        &item.title,
                                    ) {
                                        state_cb.push_and_emit(&app_cb, item);
                                    }
                                }
                            }
                        } else if kind == UserNotificationChangedKind::Removed {
                            state_cb.remove_by_winrt_id(&app_cb, notif_id);
                        }
                    }
                    Ok(())
                },
            ));

            // Mantém `listener` vivo na thread MTA com 0.0% CPU em repouso
            loop {
                std::thread::park();
            }
        })
        .expect("Falha ao iniciar listener WinRT de notificações");

    // Camada 2A: Hook leve de evento Win32 (EVENT_OBJECT_SHOW) para detectar janelas de Toast sem polling
    let state_hook = state.clone();
    std::thread::Builder::new()
        .name("win32-toast-event-hook".into())
        .spawn(move || unsafe {
            let hook: HWINEVENTHOOK = SetWinEventHook(
                EVENT_OBJECT_SHOW_ID,
                EVENT_OBJECT_SHOW_ID,
                HMODULE::default(),
                Some(toast_win_event_proc),
                0,
                0,
                WINEVENT_OUTOFCONTEXT_SKIPOWN,
            );

            if !hook.is_invalid() {
                {
                    let mut st = state_hook.status.lock().unwrap();
                    st.uia_active = true;
                    if !state_hook.winrt_active.load(Ordering::Relaxed) {
                        st.engine = "uia-fallback".into();
                    }
                }
                let mut msg = MSG::default();
                while GetMessageW(&mut msg, HWND::default(), 0, 0).as_bool() {
                    DispatchMessageW(&msg);
                }
                let _ = UnhookWinEvent(hook);
            }
        })
        .expect("Falha ao iniciar hook de eventos de Toast");

    // Camada 2B: Worker COM de UI Automation (inspeciona textos/botões e invoca Atender/Recusar)
    std::thread::Builder::new()
        .name("win32-uia-toast-worker".into())
        .spawn(move || unsafe {
            ensure_mta();
            let uia = match CoCreateInstance::<_, IUIAutomation>(&CUIAutomation, None, CLSCTX_ALL) {
                Ok(instance) => instance,
                Err(e) => {
                    eprintln!("[Notifications UIA] Falha ao iniciar IUIAutomation: {e}");
                    return;
                }
            };

            while let Ok(msg) = uia_rx.recv() {
                match msg {
                    UiaWorkerMsg::InspectToast(hwnd_raw) => {
                        // Aguarda a árvore XAML do Toast renderizar textos e botões de ação
                        std::thread::sleep(Duration::from_millis(130));
                        inspect_toast_window(&uia, hwnd_raw, &app, &state, &cbshub_bridge);
                    }
                    UiaWorkerMsg::TriggerAction {
                        notif_id,
                        action,
                        reply,
                    } => {
                        let res = execute_toast_button_invoke(&uia, &state, &notif_id, &action);
                        let _ = reply.send(res);
                    }
                }
            }
        })
        .expect("Falha ao iniciar worker UIA de notificações");
}

fn update_winrt_status(state: &NotificationState, allowed: bool, access_desc: String) {
    let mut st = state.status.lock().unwrap();
    st.winrt_access = access_desc;
    st.engine = if allowed {
        "winrt+uia".into()
    } else if st.uia_active {
        "uia-fallback".into()
    } else {
        "initializing".into()
    };
}

unsafe extern "system" fn toast_win_event_proc(
    _hook: HWINEVENTHOOK,
    event: u32,
    hwnd: HWND,
    id_object: i32,
    _id_child: i32,
    _id_event_thread: u32,
    _dwms_event_time: u32,
) {
    if event != EVENT_OBJECT_SHOW_ID || id_object != OBJID_WINDOW_RAW || hwnd.0.is_null() {
        return;
    }

    let mut class_buf = [0u16; 96];
    let len = GetClassNameW(hwnd, &mut class_buf);
    if len <= 0 {
        return;
    }
    let class_name = String::from_utf16_lossy(&class_buf[..len as usize]);
    if class_name == "Windows.UI.Core.CoreWindow" {
        if let Some(tx) = TOAST_HOOK_TX.get() {
            let _ = tx.send(UiaWorkerMsg::InspectToast(hwnd.0 as isize));
        }
    }
}

unsafe fn inspect_toast_window(
    uia: &IUIAutomation,
    hwnd_raw: isize,
    app: &AppHandle,
    state: &NotificationState,
    cbshub_bridge: &CbsHubBridgeState,
) {
    let hwnd = HWND(hwnd_raw as *mut c_void);
    if !IsWindowVisible(hwnd).as_bool() {
        return;
    }

    let root = match uia.ElementFromHandle(hwnd) {
        Ok(el) => el,
        Err(_) => return,
    };

    let root_name = root
        .CurrentName()
        .map(|b| b.to_string())
        .unwrap_or_default();
    let root_auto_id = root
        .CurrentAutomationId()
        .map(|b| b.to_string())
        .unwrap_or_default();

    let cond = match uia.CreateTrueCondition() {
        Ok(c) => c,
        Err(_) => return,
    };
    let all = match root.FindAll(TreeScope_Descendants, &cond) {
        Ok(arr) => arr,
        Err(_) => return,
    };

    let count = all.Length().unwrap_or(0);
    if count == 0 {
        return;
    }

    let mut is_toast_surface = root_name.to_lowercase().contains("notifica")
        || root_name.to_lowercase().contains("toast")
        || root_auto_id.to_lowercase().contains("toast");

    let mut texts: Vec<String> = Vec::new();
    let mut accept_btn: Option<ToastButtonRef> = None;
    let mut decline_btn: Option<ToastButtonRef> = None;

    for i in 0..count.min(120) {
        let Ok(el) = all.GetElement(i) else {
            continue;
        };

        let auto_id = el
            .CurrentAutomationId()
            .map(|b| b.to_string())
            .unwrap_or_default();
        let cls_name = el
            .CurrentClassName()
            .map(|b| b.to_string())
            .unwrap_or_default();
        let auto_lower = auto_id.to_lowercase();
        let cls_lower = cls_name.to_lowercase();

        if auto_lower.contains("toast")
            || auto_lower.contains("verbbutton")
            || cls_lower.contains("toast")
        {
            is_toast_surface = true;
        }

        let Ok(ctrl_type) = el.CurrentControlType() else {
            continue;
        };

        if ctrl_type == UIA_TextControlTypeId {
            let text = el.CurrentName().map(|b| b.to_string()).unwrap_or_default();
            let trimmed = text.trim();
            if !trimmed.is_empty() && !texts.iter().any(|t| t == trimmed) {
                texts.push(trimmed.to_string());
            }
        } else if ctrl_type == UIA_ButtonControlTypeId {
            let label = el.CurrentName().map(|b| b.to_string()).unwrap_or_default();
            let trimmed_label = label.trim();
            let label_lower = trimmed_label.to_lowercase();

            if is_system_chrome_button(&label_lower, &auto_lower) {
                continue;
            }

            if accept_btn.is_none() && is_accept_button(&label_lower, &auto_lower) {
                accept_btn = Some(ToastButtonRef {
                    label: if trimmed_label.is_empty() {
                        "Atender".into()
                    } else {
                        trimmed_label.to_string()
                    },
                    automation_id: auto_id.clone(),
                });
            } else if decline_btn.is_none() && is_decline_button(&label_lower, &auto_lower) {
                decline_btn = Some(ToastButtonRef {
                    label: if trimmed_label.is_empty() {
                        "Recusar".into()
                    } else {
                        trimmed_label.to_string()
                    },
                    automation_id: auto_id,
                });
            }
        }
    }

    if !is_toast_surface || texts.is_empty() {
        return;
    }

    // Em Toasts padrão do Windows 10/11:
    // texts[0] costuma ser o nome do App no cabeçalho, texts[1] o Título e texts[2..] o Corpo.
    let (app_name, title, body) = if texts.len() >= 3 {
        (texts[0].clone(), texts[1].clone(), texts[2..].join(" — "))
    } else if texts.len() == 2 {
        (texts[0].clone(), texts[1].clone(), String::new())
    } else {
        ("Windows".to_string(), texts[0].clone(), String::new())
    };

    if should_skip_cbshub_duplicate(cbshub_bridge, "", &app_name, &title) {
        return;
    }

    let action_entry = ToastActionEntry {
        hwnd_raw,
        accept_btn: accept_btn.clone(),
        decline_btn: decline_btn.clone(),
    };

    if state.winrt_active.load(Ordering::Relaxed) {
        if state
            .enrich_recent_with_uia(app, &title, &body, action_entry.clone())
            .is_some()
        {
            return;
        }
        // Pequena janela extra caso o callback WinRT chegue alguns ms depois
        std::thread::sleep(Duration::from_millis(160));
        if state
            .enrich_recent_with_uia(app, &title, &body, action_entry.clone())
            .is_some()
        {
            return;
        }
    }

    let has_call_buttons = accept_btn.is_some() && decline_btn.is_some();
    let is_call = has_call_buttons || looks_like_call_text(&title, &body);
    let seq = state.next_seq();
    let notif_id = format!("uia-{}-{seq}", unix_now());

    state.register_toast_action(notif_id.clone(), action_entry);

    let notif = IslandNotification {
        id: notif_id,
        winrt_id: None,
        source: "windows".to_string(),
        kind: if is_call {
            "call".to_string()
        } else {
            "notification".to_string()
        },
        app_name,
        aumid: String::new(),
        title,
        body,
        icon_base64: None,
        timestamp: unix_now(),
        can_accept_decline: has_call_buttons,
        accept_label: accept_btn.map(|b| b.label),
        decline_label: decline_btn.map(|b| b.label),
    };

    state.push_and_emit(app, notif);
}

unsafe fn execute_toast_button_invoke(
    uia: &IUIAutomation,
    state: &NotificationState,
    notif_id: &str,
    action: &str,
) -> Result<bool, String> {
    let entry = match state.toast_actions.lock().unwrap().get(notif_id).cloned() {
        Some(e) => e,
        None => return Ok(false),
    };

    let hwnd = HWND(entry.hwnd_raw as *mut c_void);
    if !IsWindowVisible(hwnd).as_bool() {
        return Ok(false);
    }

    let root = match uia.ElementFromHandle(hwnd) {
        Ok(r) => r,
        Err(_) => return Ok(false),
    };

    if action == "activate" {
        if let Ok(pattern) = root.GetCurrentPatternAs::<IUIAutomationInvokePattern>(UIA_InvokePatternId) {
            if pattern.Invoke().is_ok() {
                return Ok(true);
            }
        }
    }

    let target_ref = match action {
        "accept" => entry.accept_btn,
        "decline" => entry.decline_btn,
        _ => None,
    };

    let cond = uia.CreateTrueCondition().map_err(|e| e.to_string())?;
    let all = root
        .FindAll(TreeScope_Descendants, &cond)
        .map_err(|e| e.to_string())?;
    let count = all.Length().unwrap_or(0);

    for i in 0..count.min(120) {
        let Ok(el) = all.GetElement(i) else {
            continue;
        };

        if action == "activate" {
            let auto_id = el
                .CurrentAutomationId()
                .map(|b| b.to_string())
                .unwrap_or_default()
                .to_lowercase();
            if auto_id.contains("toastcenter") || auto_id.contains("normaltoastview") {
                if invoke_element(&el) {
                    return Ok(true);
                }
            }
            continue;
        }

        let Ok(ctrl_type) = el.CurrentControlType() else {
            continue;
        };
        if ctrl_type != UIA_ButtonControlTypeId {
            continue;
        }

        let name = el.CurrentName().map(|b| b.to_string()).unwrap_or_default();
        let auto_id = el
            .CurrentAutomationId()
            .map(|b| b.to_string())
            .unwrap_or_default();

        let matched = if let Some(ref target) = target_ref {
            (!target.automation_id.is_empty() && auto_id == target.automation_id)
                || (!target.label.is_empty() && name.trim() == target.label)
        } else if action == "accept" {
            is_accept_button(&name.to_lowercase(), &auto_id.to_lowercase())
        } else {
            is_decline_button(&name.to_lowercase(), &auto_id.to_lowercase())
        };

        if matched && invoke_element(&el) {
            return Ok(true);
        }
    }

    Ok(false)
}

unsafe fn invoke_element(el: &IUIAutomationElement) -> bool {
    if let Ok(pattern) = el.GetCurrentPatternAs::<IUIAutomationInvokePattern>(UIA_InvokePatternId) {
        return pattern.Invoke().is_ok();
    }
    false
}
