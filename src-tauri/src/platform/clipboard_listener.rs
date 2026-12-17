use serde::Serialize;
use std::collections::VecDeque;
use std::sync::{Arc, Mutex, OnceLock};
use tauri::{AppHandle, Emitter};
use windows::core::{w, PCWSTR};
use windows::Win32::Foundation::{HANDLE, HGLOBAL, HWND, LPARAM, LRESULT, WPARAM};
use windows::Win32::System::DataExchange::{
    AddClipboardFormatListener, CloseClipboard, EmptyClipboard, GetClipboardData,
    IsClipboardFormatAvailable, OpenClipboard, RegisterClipboardFormatW, SetClipboardData,
};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::Memory::{GlobalAlloc, GlobalLock, GlobalUnlock, GMEM_MOVEABLE};
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DispatchMessageW, GetMessageW, RegisterClassW,
    HWND_MESSAGE, MSG, WM_CLIPBOARDUPDATE, WNDCLASSW,
};

const CF_UNICODETEXT: u32 = 13;
const MAX_ITEMS: usize = 20;

#[derive(Debug, Clone, Serialize)]
pub struct ClipboardItem {
    pub id: u64,
    pub content: String,
    pub pinned: bool,
}

pub struct ClipboardState {
    pub items: Mutex<VecDeque<ClipboardItem>>,
    pub next_id: Mutex<u64>,
}

impl ClipboardState {
    pub fn new() -> Self {
        Self {
            items: Mutex::new(VecDeque::with_capacity(MAX_ITEMS)),
            next_id: Mutex::new(1),
        }
    }
}

struct ListenerContext {
    app: AppHandle,
    state: Arc<ClipboardState>,
    fmt_exclude_monitor: u32,
    fmt_can_include_history: u32,
}

static LISTENER_CTX: OnceLock<ListenerContext> = OnceLock::new();

pub fn spawn_clipboard_listener(app: AppHandle, state: Arc<ClipboardState>) {
    std::thread::Builder::new()
        .name("win32-clipboard-listener".into())
        .spawn(move || unsafe {
            let fmt_exclude_monitor =
                RegisterClipboardFormatW(w!("ExcludeClipboardContentFromMonitorProcessing"));
            let fmt_can_include_history =
                RegisterClipboardFormatW(w!("CanIncludeInClipboardHistory"));

            let _ = LISTENER_CTX.set(ListenerContext {
                app,
                state,
                fmt_exclude_monitor,
                fmt_can_include_history,
            });

            let hinstance = GetModuleHandleW(PCWSTR::null()).unwrap_or_default();
            let class_name = w!("DynamicIslandClipboardSink");

            let wc = WNDCLASSW {
                lpfnWndProc: Some(clipboard_wnd_proc),
                hInstance: hinstance.into(),
                lpszClassName: class_name,
                ..Default::default()
            };
            RegisterClassW(&wc);

            let hwnd = CreateWindowExW(
                Default::default(),
                class_name,
                w!(""),
                Default::default(),
                0,
                0,
                0,
                0,
                HWND_MESSAGE,
                None,
                hinstance,
                None,
            )
            .expect("Falha ao criar HWND_MESSAGE para clipboard");

            let _ = AddClipboardFormatListener(hwnd);

            let mut msg = MSG::default();
            while GetMessageW(&mut msg, HWND::default(), 0, 0).as_bool() {
                DispatchMessageW(&msg);
            }
        })
        .expect("Falha ao iniciar thread do clipboard");
}

pub fn write_text_to_clipboard(text: &str) -> Result<(), String> {
    unsafe {
        OpenClipboard(HWND::default()).map_err(|e| e.to_string())?;
        let _ = EmptyClipboard();

        let utf16: Vec<u16> = text.encode_utf16().chain(std::iter::once(0)).collect();
        let byte_len = utf16.len() * std::mem::size_of::<u16>();

        let hglobal = GlobalAlloc(GMEM_MOVEABLE, byte_len).map_err(|e| {
            let _ = CloseClipboard();
            e.to_string()
        })?;

        let ptr = GlobalLock(hglobal) as *mut u16;
        if !ptr.is_null() {
            std::ptr::copy_nonoverlapping(utf16.as_ptr(), ptr, utf16.len());
            let _ = GlobalUnlock(hglobal);
            let _ = SetClipboardData(CF_UNICODETEXT, HANDLE(hglobal.0));
        }

        let _ = CloseClipboard();
        Ok(())
    }
}

unsafe extern "system" fn clipboard_wnd_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    if msg == WM_CLIPBOARDUPDATE {
        handle_clipboard_update();
        return LRESULT(0);
    }
    DefWindowProcW(hwnd, msg, wparam, lparam)
}

unsafe fn handle_clipboard_update() {
    let Some(ctx) = LISTENER_CTX.get() else {
        return;
    };

    // Respeita flag de exclusão de gerenciadores de senha (Bitwarden, 1Password, KeePass)
    if ctx.fmt_exclude_monitor != 0 && IsClipboardFormatAvailable(ctx.fmt_exclude_monitor).is_ok() {
        return;
    }

    if OpenClipboard(HWND::default()).is_err() {
        return;
    }

    let text = read_clipboard_text(ctx.fmt_can_include_history);
    let _ = CloseClipboard();

    let Some(content) = text else {
        return;
    };
    if content.trim().is_empty() {
        return;
    }

    let mut items = ctx.state.items.lock().unwrap();

    // Ignora duplicados consecutivos
    if items.front().is_some_and(|last| last.content == content) {
        return;
    }

    let mut id_guard = ctx.state.next_id.lock().unwrap();
    let id = *id_guard;
    *id_guard += 1;

    items.push_front(ClipboardItem {
        id,
        content,
        pinned: false,
    });

    while items.len() > MAX_ITEMS {
        if let Some(pos) = items.iter().rposition(|i| !i.pinned) {
            items.remove(pos);
        } else {
            break;
        }
    }

    let snapshot: Vec<ClipboardItem> = items.iter().cloned().collect();
    drop(items);

    let _ = ctx.app.emit("clipboard-updated", snapshot);
}

unsafe fn read_clipboard_text(fmt_can_include: u32) -> Option<String> {
    if fmt_can_include != 0 && IsClipboardFormatAvailable(fmt_can_include).is_ok() {
        if let Ok(handle) = GetClipboardData(fmt_can_include) {
            let hglobal = HGLOBAL(handle.0);
            let ptr = GlobalLock(hglobal) as *const u32;
            if !ptr.is_null() {
                let allowed = *ptr != 0;
                let _ = GlobalUnlock(hglobal);
                if !allowed {
                    return None;
                }
            }
        }
    }

    if IsClipboardFormatAvailable(CF_UNICODETEXT).is_err() {
        return None;
    }

    let handle = GetClipboardData(CF_UNICODETEXT).ok()?;
    let hglobal = HGLOBAL(handle.0);
    let ptr = GlobalLock(hglobal) as *const u16;
    if ptr.is_null() {
        return None;
    }

    let mut len = 0;
    while *ptr.add(len) != 0 {
        len += 1;
    }
    let slice = std::slice::from_raw_parts(ptr, len);
    let result = String::from_utf16_lossy(slice);
    let _ = GlobalUnlock(hglobal);
    Some(result)
}
