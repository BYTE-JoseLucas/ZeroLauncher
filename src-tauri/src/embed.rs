use crate::models::{ActiveGameSession, GameSessionEvent};
use chrono::Utc;
use std::process::Child;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use tauri::{AppHandle, Emitter, Manager};

#[derive(Debug, Clone)]
struct EmbeddedWindowRecord {
    session: ActiveGameSession,
    pid: u32,
    main_hwnd: isize,
    emu_hwnd: isize,
    original_style: isize,
    original_ex_style: isize,
    original_menu: isize,
    original_rect: (i32, i32, i32, i32),
    top_bar_css_px: f64,
    fullscreen: bool,
    detached: bool,
    stop_requested: Arc<AtomicBool>,
}

#[derive(Default)]
pub struct EmbedManager {
    active: Arc<Mutex<Option<EmbeddedWindowRecord>>>,
}

impl EmbedManager {
    pub fn new() -> Self {
        Self {
            active: Arc::new(Mutex::new(None)),
        }
    }

    pub fn get_active_session(&self) -> Option<ActiveGameSession> {
        let guard = self.active.lock().ok()?;
        guard.as_ref().map(|r| {
            let mut s = r.session.clone();
            s.fullscreen = r.fullscreen;
            s
        })
    }

    pub fn resize_active(&self) {
        #[cfg(windows)]
        {
            if let Ok(guard) = self.active.lock() {
                if let Some(ref rec) = *guard {
                    if rec.emu_hwnd != 0 && !rec.detached {
                        win32::position_embedded_window(
                            rec.main_hwnd,
                            rec.emu_hwnd,
                            rec.top_bar_css_px,
                            rec.fullscreen,
                        );
                    }
                }
            }
        }
    }

    pub fn focus_active(&self) -> Result<(), String> {
        #[cfg(windows)]
        {
            let guard = self.active.lock().map_err(|_| "Estado interno bloqueado.".to_string())?;
            if let Some(ref rec) = *guard {
                if rec.emu_hwnd != 0 && !rec.detached {
                    win32::focus_window(rec.emu_hwnd);
                }
            }
        }
        Ok(())
    }

    pub fn toggle_fullscreen(&self, app: &AppHandle) -> Result<bool, String> {
        #[cfg(windows)]
        {
            let (new_fs, main_hwnd, emu_hwnd, top_bar_css_px, game_id) = {
                let mut guard = self
                    .active
                    .lock()
                    .map_err(|_| "Estado interno bloqueado.".to_string())?;
                let Some(ref mut rec) = *guard else {
                    return Ok(false);
                };
                rec.fullscreen = !rec.fullscreen;
                rec.session.fullscreen = rec.fullscreen;
                (
                    rec.fullscreen,
                    rec.main_hwnd,
                    rec.emu_hwnd,
                    rec.top_bar_css_px,
                    rec.session.game_id.clone(),
                )
            };

            if let Some(win) = app.get_webview_window("main") {
                let _ = win.set_fullscreen(new_fs);
            }

            // Reposition immediately and again shortly after OS finishes fullscreen transition
            if emu_hwnd != 0 {
                win32::position_embedded_window(main_hwnd, emu_hwnd, top_bar_css_px, new_fs);
                let active_clone = Arc::clone(&self.active);
                std::thread::spawn(move || {
                    std::thread::sleep(Duration::from_millis(80));
                    if let Ok(guard) = active_clone.lock() {
                        if let Some(ref rec) = *guard {
                            if rec.emu_hwnd != 0 && !rec.detached {
                                win32::position_embedded_window(
                                    rec.main_hwnd,
                                    rec.emu_hwnd,
                                    rec.top_bar_css_px,
                                    rec.fullscreen,
                                );
                                win32::focus_window(rec.emu_hwnd);
                            }
                        }
                    }
                });
            }

            let _ = app.emit(
                "game-session-event",
                GameSessionEvent {
                    game_id,
                    status: "embedded".to_string(),
                    fullscreen: new_fs,
                    message: None,
                },
            );

            Ok(new_fs)
        }
        #[cfg(not(windows))]
        {
            let _ = app;
            Ok(false)
        }
    }

    pub fn detach_active(&self, app: &AppHandle) -> Result<(), String> {
        #[cfg(windows)]
        {
            let record = {
                let mut guard = self
                    .active
                    .lock()
                    .map_err(|_| "Estado interno bloqueado.".to_string())?;
                if let Some(ref mut rec) = *guard {
                    rec.detached = true;
                    rec.stop_requested.store(true, Ordering::SeqCst);
                }
                guard.take()
            };

            if let Some(rec) = record {
                if rec.fullscreen {
                    if let Some(win) = app.get_webview_window("main") {
                        let _ = win.set_fullscreen(false);
                    }
                }
                if rec.emu_hwnd != 0 {
                    win32::detach_window(
                        rec.emu_hwnd,
                        rec.original_style,
                        rec.original_ex_style,
                        rec.original_menu,
                        rec.original_rect,
                    );
                }
                let _ = app.emit(
                    "game-session-event",
                    GameSessionEvent {
                        game_id: rec.session.game_id,
                        status: "detached".to_string(),
                        fullscreen: false,
                        message: Some("Jogo movido para janela externa.".to_string()),
                    },
                );
            }
            Ok(())
        }
        #[cfg(not(windows))]
        {
            let _ = app;
            Ok(())
        }
    }

    pub fn stop_active(&self, app: &AppHandle) -> Result<(), String> {
        #[cfg(windows)]
        {
            let record = {
                let mut guard = self
                    .active
                    .lock()
                    .map_err(|_| "Estado interno bloqueado.".to_string())?;
                if let Some(ref mut rec) = *guard {
                    rec.stop_requested.store(true, Ordering::SeqCst);
                }
                guard.take()
            };

            if let Some(rec) = record {
                if rec.fullscreen {
                    if let Some(win) = app.get_webview_window("main") {
                        let _ = win.set_fullscreen(false);
                    }
                }

                // Gracefully close via WM_CLOSE so emulators flush SRAM / memory-card saves
                if rec.emu_hwnd != 0 {
                    win32::request_close_window(rec.emu_hwnd);
                }

                let pid = rec.pid;
                std::thread::spawn(move || {
                    win32::wait_or_terminate_pid(pid, Duration::from_millis(2500));
                });

                let _ = app.emit(
                    "game-session-event",
                    GameSessionEvent {
                        game_id: rec.session.game_id,
                        status: "ended".to_string(),
                        fullscreen: false,
                        message: None,
                    },
                );
            }
            Ok(())
        }
        #[cfg(not(windows))]
        {
            let _ = app;
            Ok(())
        }
    }

    /// Gracefully stops any running embedded game when the ZeroLauncher window itself is closed.
    pub fn shutdown_on_app_exit(&self) {
        #[cfg(windows)]
        {
            let record = self.active.lock().ok().and_then(|mut g| {
                if let Some(ref rec) = *g {
                    rec.stop_requested.store(true, Ordering::SeqCst);
                }
                g.take()
            });

            if let Some(rec) = record {
                if rec.emu_hwnd != 0 {
                    win32::request_close_window(rec.emu_hwnd);
                }
                win32::wait_or_terminate_pid(rec.pid, Duration::from_millis(1800));
            }
        }
    }

    pub fn start_embedded_session(
        &self,
        app: &AppHandle,
        mut child: Child,
        game_id: String,
        game_title: String,
        console_id: String,
        emulator_name: String,
        top_bar_css_px: f64,
    ) -> Result<ActiveGameSession, String> {
        // If another embedded session is already active, stop it cleanly first
        let _ = self.stop_active(app);

        let pid = child.id();
        let session = ActiveGameSession {
            game_id: game_id.clone(),
            game_title,
            console_id,
            emulator_name: emulator_name.clone(),
            embedded: true,
            fullscreen: false,
            started_at: Utc::now().to_rfc3339(),
        };

        #[cfg(windows)]
        {
            let main_win = app
                .get_webview_window("main")
                .ok_or_else(|| "Janela principal do ZeroLauncher não encontrada.".to_string())?;
            let main_hwnd = main_win
                .hwnd()
                .map_err(|e| format!("Falha ao obter HWND da janela principal: {}", e))?
                .0 as isize;

            let stop_flag = Arc::new(AtomicBool::new(false));
            {
                let mut guard = self
                    .active
                    .lock()
                    .map_err(|_| "Estado interno bloqueado.".to_string())?;
                *guard = Some(EmbeddedWindowRecord {
                    session: session.clone(),
                    pid,
                    main_hwnd,
                    emu_hwnd: 0,
                    original_style: 0,
                    original_ex_style: 0,
                    original_menu: 0,
                    original_rect: (100, 100, 960, 720),
                    top_bar_css_px,
                    fullscreen: false,
                    detached: false,
                    stop_requested: Arc::clone(&stop_flag),
                });
            }

            let active_arc = Arc::clone(&self.active);
            let app_handle = app.clone();

            let _ = app_handle.emit(
                "game-session-event",
                GameSessionEvent {
                    game_id: game_id.clone(),
                    status: "launching".to_string(),
                    fullscreen: false,
                    message: Some(format!("Aguardando janela do {}...", emulator_name)),
                },
            );

            std::thread::spawn(move || {
                // Phase 1: Wait up to 12 seconds for the emulator to create its main visible window
                let deadline = Instant::now() + Duration::from_secs(12);
                let mut found_hwnd: isize = 0;

                while Instant::now() < deadline {
                    if stop_flag.load(Ordering::SeqCst) {
                        return;
                    }
                    if let Ok(Some(_)) = child.try_wait() {
                        // Process exited before showing a window
                        let _ = active_arc.lock().map(|mut g| *g = None);
                        let _ = app_handle.emit(
                            "game-session-event",
                            GameSessionEvent {
                                game_id: game_id.clone(),
                                status: "ended".to_string(),
                                fullscreen: false,
                                message: None,
                            },
                        );
                        return;
                    }

                    if let Some(hwnd) = win32::find_main_window_for_pid(pid) {
                        found_hwnd = hwnd;
                        break;
                    }
                    std::thread::sleep(Duration::from_millis(80));
                }

                if found_hwnd == 0 {
                    // Could not find a dockable window: fall back gracefully so game stays running externally
                    let _ = active_arc.lock().map(|mut g| *g = None);
                    let _ = app_handle.emit(
                        "game-session-event",
                        GameSessionEvent {
                            game_id: game_id.clone(),
                            status: "fallback".to_string(),
                            fullscreen: false,
                            message: Some(format!(
                                "Não foi possível embutir o {}; o jogo continuará em janela própria.",
                                emulator_name
                            )),
                        },
                    );
                    return;
                }

                // Short grace period for emulator render context initialization before reparenting
                std::thread::sleep(Duration::from_millis(120));
                if stop_flag.load(Ordering::SeqCst) || !win32::is_window_valid(found_hwnd) {
                    return;
                }

                // Phase 2: Attach emulator HWND inside ZeroLauncher main HWND
                let saved = win32::attach_window(main_hwnd, found_hwnd, top_bar_css_px);
                {
                    if let Ok(mut guard) = active_arc.lock() {
                        if let Some(ref mut rec) = *guard {
                            rec.emu_hwnd = found_hwnd;
                            rec.original_style = saved.style;
                            rec.original_ex_style = saved.ex_style;
                            rec.original_menu = saved.menu;
                            rec.original_rect = saved.rect;
                        } else {
                            // Cancelled while attaching
                            win32::detach_window(
                                found_hwnd,
                                saved.style,
                                saved.ex_style,
                                saved.menu,
                                saved.rect,
                            );
                            return;
                        }
                    }
                }

                win32::focus_window(found_hwnd);

                let _ = app_handle.emit(
                    "game-session-event",
                    GameSessionEvent {
                        game_id: game_id.clone(),
                        status: "embedded".to_string(),
                        fullscreen: false,
                        message: None,
                    },
                );

                // Phase 3: Monitor size changes, F11 fullscreen hotkey, and process exit
                let mut last_rect = (0i32, 0i32, 0i32, 0i32);
                let mut last_fs = false;
                let mut f11_was_down = false;

                loop {
                    if stop_flag.load(Ordering::SeqCst) {
                        break;
                    }

                    let exited = matches!(child.try_wait(), Ok(Some(_)))
                        || !win32::is_window_valid(found_hwnd);
                    if exited {
                        let was_fs = active_arc
                            .lock()
                            .ok()
                            .and_then(|mut g| g.take())
                            .map(|r| r.fullscreen)
                            .unwrap_or(false);
                        if was_fs {
                            if let Some(win) = app_handle.get_webview_window("main") {
                                let _ = win.set_fullscreen(false);
                            }
                        }
                        let _ = app_handle.emit(
                            "game-session-event",
                            GameSessionEvent {
                                game_id: game_id.clone(),
                                status: "ended".to_string(),
                                fullscreen: false,
                                message: None,
                            },
                        );
                        break;
                    }

                    // F11 hotkey works even while the embedded emulator owns keyboard focus
                    let f11_down = win32::is_f11_pressed();
                    if f11_down && !f11_was_down && win32::is_app_or_child_foreground(main_hwnd, found_hwnd) {
                        if let Some(mgr) = app_handle.try_state::<EmbedManager>() {
                            let _ = mgr.toggle_fullscreen(&app_handle);
                        }
                    }
                    f11_was_down = f11_down;

                    let (cur_fs, detached) = active_arc
                        .lock()
                        .ok()
                        .and_then(|g| g.as_ref().map(|r| (r.fullscreen, r.detached)))
                        .unwrap_or((false, true));
                    if detached {
                        break;
                    }

                    let client_rect = win32::get_client_rect_tuple(main_hwnd);
                    if client_rect != last_rect || cur_fs != last_fs {
                        win32::position_embedded_window(
                            main_hwnd,
                            found_hwnd,
                            top_bar_css_px,
                            cur_fs,
                        );
                        last_rect = client_rect;
                        last_fs = cur_fs;
                    }

                    std::thread::sleep(Duration::from_millis(50));
                }
            });

            Ok(session)
        }

        #[cfg(not(windows))]
        {
            let _ = (app, child, top_bar_css_px);
            Ok(session)
        }
    }
}

#[cfg(windows)]
mod win32 {
    use std::time::{Duration, Instant};
    use windows_sys::Win32::Foundation::{CloseHandle, BOOL, HWND, LPARAM, RECT};
    use windows_sys::Win32::System::Threading::{
        AttachThreadInput, GetCurrentThreadId, OpenProcess, TerminateProcess, WaitForSingleObject,
        PROCESS_SYNCHRONIZE, PROCESS_TERMINATE,
    };
    use windows_sys::Win32::UI::HiDpi::GetDpiForWindow;
    use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
        GetAsyncKeyState, SetFocus, VK_F11,
    };
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        BringWindowToTop, DrawMenuBar, EnumWindows, GetClientRect,
        GetForegroundWindow, GetMenu, GetWindow, GetWindowLongPtrW, GetWindowRect,
        GetWindowThreadProcessId, IsWindow, IsWindowVisible, PostMessageW, SetMenu, SetParent,
        SetWindowLongPtrW, SetWindowPos, ShowWindow, GWL_EXSTYLE, GWL_STYLE, GW_OWNER, HWND_TOP,
        SWP_FRAMECHANGED, SWP_NOACTIVATE, SWP_SHOWWINDOW, SW_RESTORE, WM_CLOSE, WS_CAPTION,
        WS_CHILD, WS_CLIPCHILDREN, WS_CLIPSIBLINGS, WS_EX_APPWINDOW, WS_EX_CLIENTEDGE,
        WS_EX_DLGMODALFRAME, WS_EX_STATICEDGE, WS_EX_WINDOWEDGE, WS_MAXIMIZEBOX, WS_MINIMIZEBOX,
        WS_POPUP, WS_SYSMENU, WS_THICKFRAME, WS_VISIBLE,
    };

    pub struct SavedWindowState {
        pub style: isize,
        pub ex_style: isize,
        pub menu: isize,
        pub rect: (i32, i32, i32, i32),
    }

    struct EnumSearch {
        target_pid: u32,
        best_hwnd: HWND,
        best_area: i64,
    }

    unsafe extern "system" fn enum_windows_proc(hwnd: HWND, lparam: LPARAM) -> BOOL {
        let search = &mut *(lparam as *mut EnumSearch);
        let mut pid: u32 = 0;
        GetWindowThreadProcessId(hwnd, &mut pid);
        if pid != search.target_pid {
            return 1;
        }
        if IsWindowVisible(hwnd) == 0 {
            return 1;
        }
        // Skip owned popups/tooltips/dialogs
        if GetWindow(hwnd, GW_OWNER) != 0 {
            return 1;
        }

        let mut rect = RECT {
            left: 0,
            top: 0,
            right: 0,
            bottom: 0,
        };
        if GetWindowRect(hwnd, &mut rect) == 0 {
            return 1;
        }
        let w = (rect.right - rect.left) as i64;
        let h = (rect.bottom - rect.top) as i64;
        if w < 180 || h < 120 {
            return 1;
        }

        let area = w * h;
        if area > search.best_area {
            search.best_area = area;
            search.best_hwnd = hwnd;
        }
        1
    }

    pub fn find_main_window_for_pid(pid: u32) -> Option<isize> {
        let mut search = EnumSearch {
            target_pid: pid,
            best_hwnd: 0,
            best_area: 0,
        };
        unsafe {
            EnumWindows(Some(enum_windows_proc), &mut search as *mut EnumSearch as LPARAM);
        }
        if search.best_hwnd != 0 {
            Some(search.best_hwnd)
        } else {
            None
        }
    }

    pub fn is_window_valid(hwnd: isize) -> bool {
        unsafe { IsWindow(hwnd) != 0 }
    }

    pub fn get_client_rect_tuple(hwnd: isize) -> (i32, i32, i32, i32) {
        let mut rect = RECT {
            left: 0,
            top: 0,
            right: 0,
            bottom: 0,
        };
        unsafe {
            GetClientRect(hwnd, &mut rect);
        }
        (rect.left, rect.top, rect.right, rect.bottom)
    }

    pub fn attach_window(main_hwnd: isize, emu_hwnd: isize, top_bar_css_px: f64) -> SavedWindowState {
        unsafe {
            let mut rect = RECT {
                left: 100,
                top: 100,
                right: 1060,
                bottom: 820,
            };
            GetWindowRect(emu_hwnd, &mut rect);

            let orig_style = GetWindowLongPtrW(emu_hwnd, GWL_STYLE);
            let orig_ex_style = GetWindowLongPtrW(emu_hwnd, GWL_EXSTYLE);
            let orig_menu = GetMenu(emu_hwnd);

            // Ensure parent clips children so WebView2 doesn't paint over the embedded emulator
            let parent_style = GetWindowLongPtrW(main_hwnd, GWL_STYLE);
            SetWindowLongPtrW(main_hwnd, GWL_STYLE, parent_style | (WS_CLIPCHILDREN as isize));

            // Remove top-level window chrome and turn into borderless child viewport
            let remove_mask = (WS_CAPTION
                | WS_THICKFRAME
                | WS_MINIMIZEBOX
                | WS_MAXIMIZEBOX
                | WS_SYSMENU
                | WS_POPUP) as isize;
            let new_style =
                (orig_style & !remove_mask) | ((WS_CHILD | WS_VISIBLE | WS_CLIPSIBLINGS) as isize);

            let remove_ex_mask = (WS_EX_DLGMODALFRAME
                | WS_EX_CLIENTEDGE
                | WS_EX_STATICEDGE
                | WS_EX_WINDOWEDGE
                | WS_EX_APPWINDOW) as isize;
            let new_ex_style = orig_ex_style & !remove_ex_mask;

            if orig_menu != 0 {
                SetMenu(emu_hwnd, 0);
            }

            SetWindowLongPtrW(emu_hwnd, GWL_STYLE, new_style);
            SetWindowLongPtrW(emu_hwnd, GWL_EXSTYLE, new_ex_style);
            SetParent(emu_hwnd, main_hwnd);

            position_embedded_window(main_hwnd, emu_hwnd, top_bar_css_px, false);

            SavedWindowState {
                style: orig_style,
                ex_style: orig_ex_style,
                menu: orig_menu,
                rect: (rect.left, rect.top, rect.right, rect.bottom),
            }
        }
    }

    pub fn position_embedded_window(
        main_hwnd: isize,
        emu_hwnd: isize,
        top_bar_css_px: f64,
        fullscreen: bool,
    ) {
        unsafe {
            if IsWindow(main_hwnd) == 0 || IsWindow(emu_hwnd) == 0 {
                return;
            }
            let mut client = RECT {
                left: 0,
                top: 0,
                right: 0,
                bottom: 0,
            };
            if GetClientRect(main_hwnd, &mut client) == 0 {
                return;
            }

            let dpi = GetDpiForWindow(main_hwnd);
            let scale = if dpi > 0 { dpi as f64 / 96.0 } else { 1.0 };
            let top_px = if fullscreen {
                0
            } else {
                (top_bar_css_px * scale).round() as i32
            };

            let width = (client.right - client.left).max(1);
            let height = (client.bottom - client.top - top_px).max(1);

            SetWindowPos(
                emu_hwnd,
                HWND_TOP,
                0,
                top_px,
                width,
                height,
                SWP_FRAMECHANGED | SWP_SHOWWINDOW | SWP_NOACTIVATE,
            );
        }
    }

    pub fn detach_window(
        emu_hwnd: isize,
        orig_style: isize,
        orig_ex_style: isize,
        orig_menu: isize,
        orig_rect: (i32, i32, i32, i32),
    ) {
        unsafe {
            if IsWindow(emu_hwnd) == 0 {
                return;
            }
            SetParent(emu_hwnd, 0);
            let restored_style = (orig_style & !(WS_CHILD as isize)) | (WS_VISIBLE as isize);
            SetWindowLongPtrW(emu_hwnd, GWL_STYLE, restored_style);
            SetWindowLongPtrW(emu_hwnd, GWL_EXSTYLE, orig_ex_style);
            if orig_menu != 0 {
                SetMenu(emu_hwnd, orig_menu);
                DrawMenuBar(emu_hwnd);
            }
            let (l, t, r, b) = orig_rect;
            let w = (r - l).max(640);
            let h = (b - t).max(480);
            SetWindowPos(
                emu_hwnd,
                HWND_TOP,
                l.max(40),
                t.max(40),
                w,
                h,
                SWP_FRAMECHANGED | SWP_SHOWWINDOW,
            );
            ShowWindow(emu_hwnd, SW_RESTORE);
            BringWindowToTop(emu_hwnd);
        }
    }

    pub fn focus_window(emu_hwnd: isize) {
        unsafe {
            if IsWindow(emu_hwnd) == 0 {
                return;
            }
            let cur_tid = GetCurrentThreadId();
            let target_tid = GetWindowThreadProcessId(emu_hwnd, std::ptr::null_mut());
            let attached = target_tid != 0 && target_tid != cur_tid && AttachThreadInput(cur_tid, target_tid, 1) != 0;
            BringWindowToTop(emu_hwnd);
            SetFocus(emu_hwnd);
            if attached {
                AttachThreadInput(cur_tid, target_tid, 0);
            }
        }
    }

    pub fn request_close_window(emu_hwnd: isize) {
        unsafe {
            if IsWindow(emu_hwnd) != 0 {
                PostMessageW(emu_hwnd, WM_CLOSE, 0, 0);
            }
        }
    }

    pub fn wait_or_terminate_pid(pid: u32, timeout: Duration) {
        unsafe {
            let handle = OpenProcess(PROCESS_SYNCHRONIZE | PROCESS_TERMINATE, 0, pid);
            if handle == 0 {
                return;
            }
            let start = Instant::now();
            let ms = timeout.as_millis().min(5000) as u32;
            let wait_res = WaitForSingleObject(handle, ms);
            if wait_res != 0 && start.elapsed() >= timeout {
                TerminateProcess(handle, 0);
            }
            CloseHandle(handle);
        }
    }

    pub fn is_f11_pressed() -> bool {
        unsafe { (GetAsyncKeyState(VK_F11 as i32) as u16 & 0x8000) != 0 }
    }

    pub fn is_app_or_child_foreground(main_hwnd: isize, emu_hwnd: isize) -> bool {
        unsafe {
            let fg = GetForegroundWindow();
            fg == main_hwnd || fg == emu_hwnd
        }
    }
}
