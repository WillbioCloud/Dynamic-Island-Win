use std::ffi::c_void;
use std::sync::atomic::{AtomicBool, AtomicU8, Ordering};
use std::sync::mpsc;
use std::sync::{Arc, OnceLock};
use tauri::{AppHandle, Emitter, Manager, PhysicalPosition, WebviewWindow};
use windows::core::PCWSTR;
use windows::Win32::Foundation::{HINSTANCE, HWND, LPARAM, LRESULT, RECT, WPARAM};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Shell::{
    SHQueryUserNotificationState, QUNS_PRESENTATION_MODE, QUNS_RUNNING_D3D_FULL_SCREEN,
};
use windows::Win32::UI::WindowsAndMessaging::{
    CallNextHookEx, DispatchMessageW, GetMessageW, GetWindowLongPtrW, GetWindowRect,
    SetWindowLongPtrW, SetWindowsHookExW, UnhookWindowsHookEx, GWL_EXSTYLE, MSG,
    MSLLHOOKSTRUCT, WH_MOUSE_LL, WM_MOUSEMOVE, WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW,
};

pub const MODE_COLLAPSED: u8 = 0;
pub const MODE_EXPANDED: u8 = 1;
pub const MODE_SETTINGS: u8 = 2;

/// Estado compartilhado entre o hook WH_MOUSE_LL e a thread do Tauri
pub struct IslandHitState {
    pub hwnd_raw: isize,
    pub scale_factor: f64,
    /// 0 = collapsed, 1 = expanded, 2 = settings
    pub mode: AtomicU8,
    pub is_hovered: AtomicBool,
}

struct HookContext {
    hit: Arc<IslandHitState>,
    tx: mpsc::Sender<bool>,
}

static HOOK_CTX: OnceLock<HookContext> = OnceLock::new();

pub fn configure_island_window(window: &WebviewWindow) -> Arc<IslandHitState> {
    let scale_factor = window.scale_factor().unwrap_or(1.0);

    // 1. Centraliza no topo do monitor principal
    if let Ok(Some(monitor)) = window.primary_monitor() {
        let monitor_size = monitor.size();
        let monitor_pos = monitor.position();
        if let Ok(win_size) = window.outer_size() {
            let win_x = monitor_pos.x + ((monitor_size.width as i32 - win_size.width as i32) / 2);
            let win_y = monitor_pos.y + (8.0 * scale_factor) as i32;
            let _ = window.set_position(PhysicalPosition::new(win_x, win_y));
        }
    }

    // 2. Injeta WS_EX_NOACTIVATE e WS_EX_TOOLWINDOW (não rouba foco nem aparece no Alt+Tab)
    let mut hwnd_raw: isize = 0;
    if let Ok(raw_hwnd) = window.hwnd() {
        hwnd_raw = raw_hwnd.0 as isize;
        let hwnd = HWND(raw_hwnd.0 as *mut c_void);
        unsafe {
            let ex_style = GetWindowLongPtrW(hwnd, GWL_EXSTYLE);
            let new_style =
                ex_style | WS_EX_NOACTIVATE.0 as isize | WS_EX_TOOLWINDOW.0 as isize;
            SetWindowLongPtrW(hwnd, GWL_EXSTYLE, new_style);

            #[cfg(debug_assertions)]
            {
                let mut r = RECT::default();
                let _ = GetWindowRect(hwnd, &mut r);
                eprintln!(
                    "[Island] HWND={hwnd_raw} scale={scale_factor} rect=({}, {}, {}, {})",
                    r.left, r.top, r.right, r.bottom
                );
            }
        }
    }

    // 3. Inicia com click pass-through ativo nas áreas transparentes
    let _ = window.set_ignore_cursor_events(true);

    Arc::new(IslandHitState {
        hwnd_raw,
        scale_factor,
        mode: AtomicU8::new(MODE_COLLAPSED),
        is_hovered: AtomicBool::new(false),
    })
}

/// Retorna true apenas para tela cheia exclusiva (jogos D3D) ou modo apresentação.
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

/// Hook WH_MOUSE_LL não-bloqueante:
/// - Callback faz apenas cálculo geométrico com GetWindowRect (< 2µs) e envia bool no canal.
/// - Worker despacha set_ignore_cursor_events na main thread (run_on_main_thread) e emite evento.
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
                    hit_worker.mode.store(MODE_COLLAPSED, Ordering::Relaxed);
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
                    #[cfg(debug_assertions)]
                    eprintln!("[Island] WH_MOUSE_LL registrado com sucesso");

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
            let hwnd = HWND(ctx.hit.hwnd_raw as *mut c_void);
            let mut rect = RECT::default();

            if GetWindowRect(hwnd, &mut rect).is_ok() {
                let s = ctx.hit.scale_factor;
                let center_x = (rect.left + rect.right) / 2;
                let top_y = rect.top;

                let mode = ctx.hit.mode.load(Ordering::Relaxed);

                // Retângulo ativo proporcional ao estado atual da pílula
                let (half_w, height) = match mode {
                    MODE_SETTINGS => ((226.0 * s) as i32, (374.0 * s) as i32),
                    MODE_EXPANDED => ((226.0 * s) as i32, (206.0 * s) as i32),
                    _ => ((98.0 * s) as i32, (52.0 * s) as i32),
                };

                let inside = mouse.pt.x >= (center_x - half_w)
                    && mouse.pt.x <= (center_x + half_w)
                    && mouse.pt.y >= top_y
                    && mouse.pt.y <= (top_y + height);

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
    }

    CallNextHookEx(None, n_code, w_param, l_param)
}
