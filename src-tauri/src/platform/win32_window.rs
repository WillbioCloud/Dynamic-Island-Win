use std::ffi::c_void;
use std::path::Path;
use std::sync::atomic::{AtomicBool, AtomicU8, Ordering};
use std::sync::mpsc;
use std::sync::{Arc, OnceLock};
use tauri::{AppHandle, Emitter, Manager, PhysicalPosition, WebviewWindow};
use windows::core::{w, HSTRING, PCWSTR, PWSTR};
use windows::Win32::Foundation::{
    CloseHandle, BOOL, HINSTANCE, HWND, LPARAM, LRESULT, POINT, RECT, WPARAM,
};
use windows::Win32::System::Com::{
    CoCreateInstance, CoInitializeEx, CLSCTX_ALL, COINIT_MULTITHREADED,
};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::Threading::{
    AttachThreadInput, GetCurrentThreadId, OpenProcess, QueryFullProcessImageNameW,
    PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION,
};
use windows::Win32::UI::Shell::{
    ApplicationActivationManager, IApplicationActivationManager, SHQueryUserNotificationState,
    ACTIVATEOPTIONS, QUNS_PRESENTATION_MODE, QUNS_RUNNING_D3D_FULL_SCREEN,
};
use windows::Win32::UI::WindowsAndMessaging::{
    BringWindowToTop, CallNextHookEx, DispatchMessageW, EnumWindows, GetClassNameW, GetCursorPos,
    GetForegroundWindow, GetMessageW, GetWindowLongPtrW, GetWindowRect, GetWindowTextW,
    GetWindowThreadProcessId, IsIconic, IsWindowVisible, SetForegroundWindow, SetWindowLongPtrW,
    SetWindowsHookExW, ShowWindow, UnhookWindowsHookEx, GWL_EXSTYLE, MSG, MSLLHOOKSTRUCT,
    SW_RESTORE, WH_MOUSE_LL, WM_MOUSEMOVE, WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW,
};

pub const MODE_COLLAPSED: u8 = 0;
pub const MODE_EXPANDED: u8 = 1;
pub const MODE_SETTINGS: u8 = 2;

pub struct IslandHitState {
    pub hwnd_raw: isize,
    pub scale_factor: f64,
    pub mode: AtomicU8,
    pub is_hovered: AtomicBool,
}

struct HookContext {
    hit: Arc<IslandHitState>,
    tx: mpsc::Sender<bool>,
}

static HOOK_CTX: OnceLock<HookContext> = OnceLock::new();

fn mode_bounds(mode: u8, scale: f64) -> (i32, i32) {
    match mode {
        MODE_SETTINGS => ((226.0 * scale) as i32, (392.0 * scale) as i32),
        MODE_EXPANDED => ((226.0 * scale) as i32, (220.0 * scale) as i32),
        _ => ((100.0 * scale) as i32, (52.0 * scale) as i32),
    }
}

fn is_point_inside_island(hit: &IslandHitState, pt: POINT, mode: u8) -> bool {
    let hwnd = HWND(hit.hwnd_raw as *mut c_void);
    let mut rect = RECT::default();
    if unsafe { GetWindowRect(hwnd, &mut rect).is_err() } {
        return false;
    }
    let center_x = (rect.left + rect.right) / 2;
    let top_y = rect.top;
    let (half_w, height) = mode_bounds(mode, hit.scale_factor);

    pt.x >= (center_x - half_w)
        && pt.x <= (center_x + half_w)
        && pt.y >= top_y
        && pt.y <= (top_y + height)
}

/// Sincroniza o modo atual da Ilha vindo do React e recalcula o click-through imediatamente
/// caso o cursor já esteja posicionado sobre a área recém-expandida (ex.: chamada ou alerta).
pub fn sync_island_mode(app: &AppHandle, hit: &Arc<IslandHitState>, mode: u8) {
    let clamped = mode.min(MODE_SETTINGS);
    hit.mode.store(clamped, Ordering::Relaxed);

    let mut pt = POINT::default();
    if unsafe { GetCursorPos(&mut pt).is_ok() } {
        let inside = !is_fullscreen_app_active() && is_point_inside_island(hit, pt, clamped);
        hit.is_hovered.store(inside, Ordering::Relaxed);
        let app_main = app.clone();
        let _ = app.run_on_main_thread(move || {
            if let Some(win) = app_main.get_webview_window("main") {
                let _ = win.set_ignore_cursor_events(!inside);
            }
        });
    }
}

pub fn configure_island_window(window: &WebviewWindow) -> Arc<IslandHitState> {
    let scale_factor = window.scale_factor().unwrap_or(1.0);

    if let Ok(Some(monitor)) = window.primary_monitor() {
        let monitor_size = monitor.size();
        let monitor_pos = monitor.position();
        if let Ok(win_size) = window.outer_size() {
            let win_x = monitor_pos.x + ((monitor_size.width as i32 - win_size.width as i32) / 2);
            let win_y = monitor_pos.y + (8.0 * scale_factor) as i32;
            let _ = window.set_position(PhysicalPosition::new(win_x, win_y));
        }
    }

    let mut hwnd_raw: isize = 0;
    if let Ok(raw_hwnd) = window.hwnd() {
        hwnd_raw = raw_hwnd.0 as isize;
        let hwnd = HWND(raw_hwnd.0 as *mut c_void);
        unsafe {
            let ex_style = GetWindowLongPtrW(hwnd, GWL_EXSTYLE);
            let new_style =
                ex_style | WS_EX_NOACTIVATE.0 as isize | WS_EX_TOOLWINDOW.0 as isize;
            SetWindowLongPtrW(hwnd, GWL_EXSTYLE, new_style);
        }
    }

    let _ = window.set_ignore_cursor_events(true);

    Arc::new(IslandHitState {
        hwnd_raw,
        scale_factor,
        mode: AtomicU8::new(MODE_COLLAPSED),
        is_hovered: AtomicBool::new(false),
    })
}

pub fn is_fullscreen_app_active() -> bool {
    unsafe {
        match SHQueryUserNotificationState() {
            Ok(state) => matches!(
                state,
                QUNS_RUNNING_D3D_FULL_SCREEN | QUNS_PRESENTATION_MODE
            ),
            Err(_) => false,
        }
    }
}

pub fn spawn_mouse_hit_tester(app: AppHandle, hit: Arc<IslandHitState>) {
    let (tx, rx) = mpsc::channel::<bool>();

    let app_worker = app.clone();
    let hit_worker = hit.clone();
    std::thread::Builder::new()
        .name("win32-island-hover-worker".into())
        .spawn(move || {
            while let Ok(entered) = rx.recv() {
                if entered {
                    if is_fullscreen_app_active() {
                        hit_worker.is_hovered.store(false, Ordering::Relaxed);
                        continue;
                    }
                    if hit_worker.mode.load(Ordering::Relaxed) == MODE_COLLAPSED {
                        hit_worker.mode.store(MODE_EXPANDED, Ordering::Relaxed);
                    }
                    let app_main = app_worker.clone();
                    let _ = app_worker.run_on_main_thread(move || {
                        if let Some(win) = app_main.get_webview_window("main") {
                            let _ = win.set_ignore_cursor_events(false);
                        }
                    });
                    let _ = app_worker.emit("island-hover", true);
                } else {
                    // Mantém hit_worker.mode controlado pelo estado React (ex.: chamada ou alerta expandido)
                    // mas reativa imediatamente o click-through fora da Ilha.
                    let app_main = app_worker.clone();
                    let _ = app_worker.run_on_main_thread(move || {
                        if let Some(win) = app_main.get_webview_window("main") {
                            let _ = win.set_ignore_cursor_events(true);
                        }
                    });
                    let _ = app_worker.emit("island-hover", false);
                }
            }
        })
        .expect("Falha ao iniciar worker de hover");

    std::thread::Builder::new()
        .name("win32-island-hit-test".into())
        .spawn(move || unsafe {
            let _ = HOOK_CTX.set(HookContext { hit, tx });

            let hmod: HINSTANCE = GetModuleHandleW(PCWSTR::null()).unwrap_or_default().into();
            match SetWindowsHookExW(WH_MOUSE_LL, Some(mouse_ll_proc), hmod, 0) {
                Ok(hook) => {
                    let mut msg = MSG::default();
                    while GetMessageW(&mut msg, HWND::default(), 0, 0).as_bool() {
                        DispatchMessageW(&msg);
                    }
                    let _ = UnhookWindowsHookEx(hook);
                }
                Err(e) => {
                    eprintln!("[Island] ERRO ao registrar WH_MOUSE_LL: {e}");
                }
            }
        })
        .expect("Falha ao iniciar thread de hit-test");
}

unsafe extern "system" fn mouse_ll_proc(
    n_code: i32,
    w_param: WPARAM,
    l_param: LPARAM,
) -> LRESULT {
    if n_code >= 0 && w_param.0 as u32 == WM_MOUSEMOVE {
        if let Some(ctx) = HOOK_CTX.get() {
            let mouse = *(l_param.0 as *const MSLLHOOKSTRUCT);
            let mode = ctx.hit.mode.load(Ordering::Relaxed);
            let inside = is_point_inside_island(&ctx.hit, mouse.pt, mode);
            let was_hovered = ctx.hit.is_hovered.load(Ordering::Relaxed);

            if inside && !was_hovered {
                ctx.hit.is_hovered.store(true, Ordering::Relaxed);
                let _ = ctx.tx.send(true);
            } else if !inside && was_hovered {
                ctx.hit.is_hovered.store(false, Ordering::Relaxed);
                let _ = ctx.tx.send(false);
            }
        }
    }

    CallNextHookEx(None, n_code, w_param, l_param)
}

struct WindowSearchCtx {
    self_hwnd_raw: isize,
    tokens: Vec<String>,
    best_hwnd: isize,
    best_score: u32,
}

fn build_search_tokens(aumid: &str, app_name: &str) -> Vec<String> {
    let mut out = Vec::new();
    let push_clean = |s: &str, vec: &mut Vec<String>| {
        let trimmed = s.trim().to_lowercase();
        if trimmed.len() >= 3 && !vec.contains(&trimmed) {
            vec.push(trimmed);
        }
    };

    push_clean(app_name, &mut out);

    if !aumid.is_empty() {
        let lower_aumid = aumid.to_lowercase();
        if lower_aumid.ends_with(".exe") {
            if let Some(stem) = Path::new(&lower_aumid)
                .file_stem()
                .and_then(|s| s.to_str())
            {
                push_clean(stem, &mut out);
            }
        }
        for part in lower_aumid.split(|c: char| !c.is_alphanumeric() && c != '-') {
            if matches!(
                part,
                "com" | "org" | "net" | "app" | "microsoft" | "windows" | "desktop" | "exe" | "uwp"
            ) {
                continue;
            }
            if part.len() >= 4 {
                push_clean(part, &mut out);
            }
        }
    }

    out
}

fn read_process_stem(pid: u32) -> Option<String> {
    if pid == 0 {
        return None;
    }
    unsafe {
        let handle = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid).ok()?;
        let mut buf = [0u16; 512];
        let mut size = buf.len() as u32;
        let ok = QueryFullProcessImageNameW(
            handle,
            PROCESS_NAME_WIN32,
            PWSTR(buf.as_mut_ptr()),
            &mut size,
        )
        .is_ok();
        let _ = CloseHandle(handle);
        if !ok || size == 0 {
            return None;
        }
        let full = String::from_utf16_lossy(&buf[..size as usize]);
        Path::new(&full)
            .file_stem()
            .and_then(|s| s.to_str())
            .map(|s| s.to_lowercase())
    }
}

unsafe extern "system" fn enum_windows_proc(hwnd: HWND, lparam: LPARAM) -> BOOL {
    let ctx = &mut *(lparam.0 as *mut WindowSearchCtx);
    let raw = hwnd.0 as isize;
    if raw == 0 || raw == ctx.self_hwnd_raw || !IsWindowVisible(hwnd).as_bool() {
        return BOOL(1);
    }

    let mut class_buf = [0u16; 128];
    let class_len = GetClassNameW(hwnd, &mut class_buf);
    if class_len > 0 {
        let class_name = String::from_utf16_lossy(&class_buf[..class_len as usize]);
        if matches!(
            class_name.as_str(),
            "Shell_TrayWnd"
                | "Shell_SecondaryTrayWnd"
                | "Progman"
                | "WorkerW"
                | "Windows.UI.Core.CoreWindow"
        ) {
            return BOOL(1);
        }
    }

    let mut title_buf = [0u16; 256];
    let title_len = GetWindowTextW(hwnd, &mut title_buf);
    if title_len <= 0 {
        return BOOL(1);
    }
    let title = String::from_utf16_lossy(&title_buf[..title_len as usize]).to_lowercase();

    let mut pid: u32 = 0;
    let _ = GetWindowThreadProcessId(hwnd, Some(&mut pid));
    let proc_stem = read_process_stem(pid).unwrap_or_default();

    let mut score = 0u32;
    for token in &ctx.tokens {
        if !proc_stem.is_empty() && proc_stem == *token {
            score = score.max(100);
        } else if !proc_stem.is_empty() && (proc_stem.contains(token) || token.contains(&proc_stem))
        {
            score = score.max(80);
        } else if title == *token {
            score = score.max(70);
        } else if title.contains(token) {
            score = score.max(55);
        }
    }

    if score > ctx.best_score {
        ctx.best_score = score;
        ctx.best_hwnd = raw;
        if score >= 100 {
            return BOOL(0);
        }
    }

    BOOL(1)
}

unsafe fn force_foreground_window(hwnd: HWND) {
    if IsIconic(hwnd).as_bool() {
        let _ = ShowWindow(hwnd, SW_RESTORE);
    }

    let fg_hwnd = GetForegroundWindow();
    let fg_tid = if fg_hwnd.0.is_null() {
        0
    } else {
        GetWindowThreadProcessId(fg_hwnd, None)
    };
    let cur_tid = GetCurrentThreadId();
    let target_tid = GetWindowThreadProcessId(hwnd, None);

    let attached_fg =
        fg_tid != 0 && fg_tid != cur_tid && AttachThreadInput(cur_tid, fg_tid, true).as_bool();
    let attached_target = target_tid != 0
        && target_tid != cur_tid
        && target_tid != fg_tid
        && AttachThreadInput(cur_tid, target_tid, true).as_bool();

    let _ = BringWindowToTop(hwnd);
    let _ = SetForegroundWindow(hwnd);

    if attached_target {
        let _ = AttachThreadInput(cur_tid, target_tid, false);
    }
    if attached_fg {
        let _ = AttachThreadInput(cur_tid, fg_tid, false);
    }
}

/// Foca a janela aberta de um aplicativo pelo AUMID ou nome de exibição, ou ativa o app via
/// `IApplicationActivationManager` para pacotes UWP/MSIX registrados no Windows.
pub fn focus_external_app(
    aumid: &str,
    app_name: &str,
    self_hwnd_raw: isize,
) -> Result<(), String> {
    let tokens = build_search_tokens(aumid, app_name);
    if !tokens.is_empty() {
        let mut search_ctx = WindowSearchCtx {
            self_hwnd_raw,
            tokens,
            best_hwnd: 0,
            best_score: 0,
        };
        unsafe {
            let ptr = &mut search_ctx as *mut WindowSearchCtx as isize;
            let _ = EnumWindows(Some(enum_windows_proc), LPARAM(ptr));
            if search_ctx.best_hwnd != 0 {
                force_foreground_window(HWND(search_ctx.best_hwnd as *mut c_void));
                return Ok(());
            }
        }
    }

    let trimmed_aumid = aumid.trim();
    if !trimmed_aumid.is_empty() && !trimmed_aumid.to_lowercase().ends_with(".exe") {
        unsafe {
            let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
            if let Ok(mgr) = CoCreateInstance::<_, IApplicationActivationManager>(
                &ApplicationActivationManager,
                None,
                CLSCTX_ALL,
            ) {
                let h_aumid = HSTRING::from(trimmed_aumid);
                if mgr
                    .ActivateApplication(&h_aumid, w!(""), ACTIVATEOPTIONS::default())
                    .is_ok()
                {
                    return Ok(());
                }
            }
        }
    }

    Err(format!(
        "Não foi possível localizar janela ativa para '{}'",
        if !app_name.is_empty() {
            app_name
        } else {
            trimmed_aumid
        }
    ))
}
