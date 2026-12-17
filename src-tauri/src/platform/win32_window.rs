use std::ffi::c_void;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, OnceLock};
use tauri::{AppHandle, Emitter, Manager, PhysicalPosition, WebviewWindow};
use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
use windows::Win32::UI::Shell::{
    SHQueryUserNotificationState, QUNS_BUSY, QUNS_PRESENTATION_MODE,
    QUNS_RUNNING_D3D_FULL_SCREEN,
};
use windows::Win32::UI::WindowsAndMessaging::{
    CallNextHookEx, DispatchMessageW, GetMessageW, GetWindowLongPtrW, SetWindowLongPtrW,
    SetWindowsHookExW, UnhookWindowsHookEx, GWL_EXSTYLE, HHOOK, MSG, MSLLHOOKSTRUCT,
    WH_MOUSE_LL, WM_MOUSEMOVE, WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW,
};

/// Guarda a geometria física da pílula para hit-testing O(1) no hook WH_MOUSE_LL
pub struct IslandHitState {
    pub win_x: i32,
    pub win_y: i32,
    pub scale_factor: f64,
    pub is_expanded: AtomicBool,
    pub is_hovered: AtomicBool,
}

struct HookContext {
    app: AppHandle,
    hit: Arc<IslandHitState>,
}

static HOOK_CTX: OnceLock<HookContext> = OnceLock::new();

pub fn configure_island_window(window: &WebviewWindow) -> Arc<IslandHitState> {
    let mut win_x = 0;
    let mut win_y = 8;
    let scale_factor = window.scale_factor().unwrap_or(1.0);

    // 1. Centraliza no topo do monitor principal
    if let Ok(Some(monitor)) = window.primary_monitor() {
        let monitor_size = monitor.size();
        let monitor_pos = monitor.position();
        if let Ok(win_size) = window.outer_size() {
            win_x = monitor_pos.x + ((monitor_size.width as i32 - win_size.width as i32) / 2);
            win_y = monitor_pos.y + (8.0 * scale_factor) as i32;
            let _ = window.set_position(PhysicalPosition::new(win_x, win_y));
        }
    }

    // 2. Injeta WS_EX_NOACTIVATE e WS_EX_TOOLWINDOW (não rouba foco nem aparece no Alt+Tab)
    if let Ok(raw_hwnd) = window.hwnd() {
        let hwnd = HWND(raw_hwnd.0 as *mut c_void);
        unsafe {
            let ex_style = GetWindowLongPtrW(hwnd, GWL_EXSTYLE);
            let new_style =
                ex_style | WS_EX_NOACTIVATE.0 as isize | WS_EX_TOOLWINDOW.0 as isize;
            SetWindowLongPtrW(hwnd, GWL_EXSTYLE, new_style);
        }
    }

    // 3. Inicia com click pass-through ativo nas áreas transparentes
    let _ = window.set_ignore_cursor_events(true);

    Arc::new(IslandHitState {
        win_x,
        win_y,
        scale_factor,
        is_expanded: AtomicBool::new(false),
        is_hovered: AtomicBool::new(false),
    })
}

/// Retorna true se houver jogo D3D em tela cheia exclusiva ou app em modo apresentação
pub fn is_fullscreen_app_active() -> bool {
    unsafe {
        match SHQueryUserNotificationState() {
            Ok(state) => matches!(
                state,
                QUNS_BUSY | QUNS_RUNNING_D3D_FULL_SCREEN | QUNS_PRESENTATION_MODE
            ),
            Err(_) => false,
        }
    }
}

/// Hook WH_MOUSE_LL orientado a eventos (0% CPU com mouse parado).
/// Detecta entrada/saída do cursor na pílula mesmo quando WS_EX_TRANSPARENT está ativo.
pub fn spawn_mouse_hit_tester(app: AppHandle, hit: Arc<IslandHitState>) {
    std::thread::Builder::new()
        .name("win32-island-hit-test".into())
        .spawn(move || unsafe {
            let _ = HOOK_CTX.set(HookContext { app, hit });

            let hook: HHOOK = SetWindowsHookExW(WH_MOUSE_LL, Some(mouse_ll_proc), None, 0)
                .expect("Falha ao registrar WH_MOUSE_LL");

            let mut msg = MSG::default();
            while GetMessageW(&mut msg, HWND::default(), 0, 0).as_bool() {
                DispatchMessageW(&msg);
            }

            let _ = UnhookWindowsHookEx(hook);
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
            let s = ctx.hit.scale_factor;

            // Coordenadas locais dentro da janela 480x220 (em CSS px)
            let local_x = (mouse.pt.x - ctx.hit.win_x) as f64 / s;
            let local_y = (mouse.pt.y - ctx.hit.win_y) as f64 / s;

            let expanded = ctx.hit.is_expanded.load(Ordering::Relaxed);

            // Retângulo ativo:
            // Recolhido: centralizado (480 - 172)/2 = 154..326, topo 8..44
            // Expandido: centralizado (480 - 440)/2 = 20..460,  topo 8..196
            let inside = if expanded {
                (20.0..=460.0).contains(&local_x) && (8.0..=196.0).contains(&local_y)
            } else {
                (154.0..=326.0).contains(&local_x) && (8.0..=44.0).contains(&local_y)
            };

            let was_hovered = ctx.hit.is_hovered.load(Ordering::Relaxed);

            if inside && !was_hovered {
                if !is_fullscreen_app_active() {
                    ctx.hit.is_hovered.store(true, Ordering::Relaxed);
                    if let Some(win) = ctx.app.get_webview_window("main") {
                        let _ = win.set_ignore_cursor_events(false);
                    }
                    let _ = ctx.app.emit("island-hover", true);
                }
            } else if !inside && was_hovered {
                ctx.hit.is_hovered.store(false, Ordering::Relaxed);
                if let Some(win) = ctx.app.get_webview_window("main") {
                    let _ = win.set_ignore_cursor_events(true);
                }
                let _ = ctx.app.emit("island-hover", false);
            }
        }
    }

    CallNextHookEx(None, n_code, w_param, l_param)
}
