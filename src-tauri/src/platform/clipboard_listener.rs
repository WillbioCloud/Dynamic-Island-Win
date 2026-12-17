use base64::Engine;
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
use windows::Win32::System::Memory::{
    GlobalAlloc, GlobalLock, GlobalSize, GlobalUnlock, GMEM_MOVEABLE,
};
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DispatchMessageW, GetMessageW, RegisterClassW,
    HWND_MESSAGE, MSG, WM_CLIPBOARDUPDATE, WNDCLASSW,
};

const CF_DIB: u32 = 8;
const CF_UNICODETEXT: u32 = 13;
const MAX_ITEMS: usize = 20;
const MAX_IMAGE_ITEMS: usize = 4;
const MAX_IMAGE_DIB_BYTES: usize = 16 * 1024 * 1024; // 16 MB (comporta prints 1080p ~8.3 MB)

#[derive(Debug, Clone, Serialize)]
pub struct ClipboardItem {
    pub id: u64,
    /// "text" | "image"
    pub kind: String,
    pub content: String,
    pub image_data_url: Option<String>,
    pub width: Option<u32>,
    pub height: Option<u32>,
    pub pinned: bool,
    #[serde(skip_serializing)]
    pub dib_bytes: Option<Vec<u8>>,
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

pub fn write_dib_to_clipboard(dib: &[u8]) -> Result<(), String> {
    if dib.is_empty() {
        return Err("Imagem vazia".into());
    }
    unsafe {
        OpenClipboard(HWND::default()).map_err(|e| e.to_string())?;
        let _ = EmptyClipboard();

        let hglobal = GlobalAlloc(GMEM_MOVEABLE, dib.len()).map_err(|e| {
            let _ = CloseClipboard();
            e.to_string()
        })?;

        let ptr = GlobalLock(hglobal) as *mut u8;
        if !ptr.is_null() {
            std::ptr::copy_nonoverlapping(dib.as_ptr(), ptr, dib.len());
            let _ = GlobalUnlock(hglobal);
            let _ = SetClipboardData(CF_DIB, HANDLE(hglobal.0));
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

enum CapturedClipboard {
    Text(String),
    Image {
        dib: Vec<u8>,
        data_url: String,
        width: u32,
        height: u32,
    },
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

    let captured = if !is_history_allowed(ctx.fmt_can_include_history) {
        None
    } else if let Some(text) = read_clipboard_text() {
        if text.trim().is_empty() {
            None
        } else {
            Some(CapturedClipboard::Text(text))
        }
    } else {
        read_clipboard_image()
    };

    let _ = CloseClipboard();

    let Some(captured) = captured else {
        return;
    };

    let mut items = ctx.state.items.lock().unwrap();

    match captured {
        CapturedClipboard::Text(content) => {
            if items
                .front()
                .is_some_and(|last| last.kind == "text" && last.content == content)
            {
                return;
            }

            let mut id_guard = ctx.state.next_id.lock().unwrap();
            let id = *id_guard;
            *id_guard += 1;

            items.push_front(ClipboardItem {
                id,
                kind: "text".into(),
                content,
                image_data_url: None,
                width: None,
                height: None,
                pinned: false,
                dib_bytes: None,
            });
        }
        CapturedClipboard::Image {
            dib,
            data_url,
            width,
            height,
        } => {
            if items
                .front()
                .is_some_and(|last| last.kind == "image" && last.dib_bytes.as_deref() == Some(dib.as_slice()))
            {
                return;
            }

            let mut id_guard = ctx.state.next_id.lock().unwrap();
            let id = *id_guard;
            *id_guard += 1;

            items.push_front(ClipboardItem {
                id,
                kind: "image".into(),
                content: format!("Imagem {width}×{height}"),
                image_data_url: Some(data_url),
                width: Some(width),
                height: Some(height),
                pinned: false,
                dib_bytes: Some(dib),
            });

            // Mantém no máximo MAX_IMAGE_ITEMS imagens em RAM para consumo mínimo
            while items.iter().filter(|i| i.kind == "image").count() > MAX_IMAGE_ITEMS {
                if let Some(pos) = items
                    .iter()
                    .rposition(|i| i.kind == "image" && !i.pinned)
                {
                    items.remove(pos);
                } else {
                    break;
                }
            }
        }
    }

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

unsafe fn is_history_allowed(fmt_can_include: u32) -> bool {
    if fmt_can_include != 0 && IsClipboardFormatAvailable(fmt_can_include).is_ok() {
        if let Ok(handle) = GetClipboardData(fmt_can_include) {
            let hglobal = HGLOBAL(handle.0);
            let ptr = GlobalLock(hglobal) as *const u32;
            if !ptr.is_null() {
                let allowed = *ptr != 0;
                let _ = GlobalUnlock(hglobal);
                if !allowed {
                    return false;
                }
            }
        }
    }
    true
}

unsafe fn read_clipboard_text() -> Option<String> {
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

unsafe fn read_clipboard_image() -> Option<CapturedClipboard> {
    if IsClipboardFormatAvailable(CF_DIB).is_err() {
        return None;
    }

    let handle = GetClipboardData(CF_DIB).ok()?;
    let hglobal = HGLOBAL(handle.0);
    let byte_len = GlobalSize(hglobal);
    if byte_len < 40 || byte_len > MAX_IMAGE_DIB_BYTES {
        return None;
    }

    let ptr = GlobalLock(hglobal) as *const u8;
    if ptr.is_null() {
        return None;
    }
    let dib = std::slice::from_raw_parts(ptr, byte_len).to_vec();
    let _ = GlobalUnlock(hglobal);

    let header_size = u32::from_le_bytes([dib[0], dib[1], dib[2], dib[3]]);
    if header_size < 40 || (header_size as usize) > dib.len() {
        return None;
    }

    let width = i32::from_le_bytes([dib[4], dib[5], dib[6], dib[7]]).unsigned_abs();
    let height = i32::from_le_bytes([dib[8], dib[9], dib[10], dib[11]]).unsigned_abs();
    if width == 0 || height == 0 {
        return None;
    }

    let bit_count = u16::from_le_bytes([dib[14], dib[15]]);
    let compression = u32::from_le_bytes([dib[16], dib[17], dib[18], dib[19]]);
    let clr_used = u32::from_le_bytes([dib[32], dib[33], dib[34], dib[35]]);

    let color_table_bytes: u32 = if clr_used > 0 {
        clr_used.saturating_mul(4)
    } else if bit_count <= 8 {
        (1u32 << bit_count).saturating_mul(4)
    } else if compression == 3 && header_size == 40 {
        // BI_BITFIELDS adiciona 3 máscaras DWORD logo após o BITMAPINFOHEADER de 40 bytes
        12
    } else {
        0
    };

    let bf_off_bits = 14u32
        .saturating_add(header_size)
        .saturating_add(color_table_bytes);
    let bf_size = 14u32.saturating_add(dib.len() as u32);

    let mut bmp = Vec::with_capacity(14 + dib.len());
    bmp.extend_from_slice(b"BM");
    bmp.extend_from_slice(&bf_size.to_le_bytes());
    bmp.extend_from_slice(&[0u8; 4]);
    bmp.extend_from_slice(&bf_off_bits.to_le_bytes());
    bmp.extend_from_slice(&dib);

    let b64 = base64::engine::general_purpose::STANDARD.encode(&bmp);
    let data_url = format!("data:image/bmp;base64,{b64}");

    Some(CapturedClipboard::Image {
        dib,
        data_url,
        width,
        height,
    })
}
