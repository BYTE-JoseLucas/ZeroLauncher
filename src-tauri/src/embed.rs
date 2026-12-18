use crate::models::{ActiveGameSession, GameSaveInfo, GameSessionEvent};
use crate::saves;
use crate::workspace;
use chrono::Utc;
use std::path::{Path, PathBuf};
use std::process::Child;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use tauri::{AppHandle, Emitter, Manager};

#[derive(Debug, Clone)]
struct EmbeddedWindowRecord {
    session: ActiveGameSession,
    workspace: PathBuf,
    rom_filename: String,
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
    started_instant: Instant,
    recorded_seconds: Arc<AtomicU64>,
}

/// Flushes only the unrecorded elapsed seconds of a game session so multiple checkpoints
/// (save, detach, exit) never double-count play time.
fn flush_session_play_time(
    workspace_path: &Path,
    game_id: &str,
    started_instant: Instant,
    recorded_seconds: &AtomicU64,
) {
    let total_elapsed = started_instant.elapsed().as_secs();
    let prev = recorded_seconds.swap(total_elapsed, Ordering::SeqCst);
    let delta = total_elapsed.saturating_sub(prev);
    if delta > 0 {
        let _ = workspace::record_game_play_time(workspace_path, game_id, delta);
    }
}

#[derive(Clone, Default)]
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
            let guard = self
                .active
                .lock()
                .map_err(|_| "Estado interno bloqueado.".to_string())?;
            if let Some(ref rec) = *guard {
                if rec.emu_hwnd != 0 && !rec.detached {
                    win32::focus_window(rec.emu_hwnd);
                }
            }
        }
        Ok(())
    }

    /// Triggers an immediate emulator Save State (when supported) and snapshots the game's
    /// save files into `<workspace>/<console>/saves/<rom_stem>/`.
    pub fn save_active_game(&self) -> Result<GameSaveInfo, String> {
        #[cfg(windows)]
        {
            let (
                emu_hwnd,
                workspace,
                console_id,
                game_id,
                game_title,
                rom_filename,
                started_instant,
                recorded_seconds,
            ) = {
                let guard = self
                    .active
                    .lock()
                    .map_err(|_| "Estado interno bloqueado.".to_string())?;
                let Some(ref rec) = *guard else {
                    return Err("Nenhum jogo embutido em execução.".to_string());
                };
                (
                    rec.emu_hwnd,
                    rec.workspace.clone(),
                    rec.session.console_id.clone(),
                    rec.session.game_id.clone(),
                    rec.session.game_title.clone(),
                    rec.rom_filename.clone(),
                    rec.started_instant,
                    Arc::clone(&rec.recorded_seconds),
                )
            };

            if emu_hwnd != 0 {
                win32::trigger_save_state_hotkey(emu_hwnd, &console_id);
                std::thread::sleep(Duration::from_millis(450));
            }

            saves::sync_emulator_saves_after_session(&workspace, &console_id);
            flush_session_play_time(&workspace, &game_id, started_instant, &recorded_seconds);

            let info = saves::snapshot_game_saves(
                &workspace,
                &console_id,
                &game_id,
                &game_title,
                &rom_filename,
            )?;

            if emu_hwnd != 0 {
                win32::focus_window(emu_hwnd);
            }

            Ok(info)
        }
        #[cfg(not(windows))]
        {
            Err("Recurso disponível apenas no Windows.".to_string())
        }
    }

    /// Restores any portable save files from `<workspace>/<console>/saves/<rom_stem>/`
    /// and triggers the emulator's Load State hotkey so the player resumes immediately.
    pub fn load_active_game(&self) -> Result<String, String> {
        #[cfg(windows)]
        {
            let (emu_hwnd, workspace, console_id, rom_filename) = {
                let guard = self
                    .active
                    .lock()
                    .map_err(|_| "Estado interno bloqueado.".to_string())?;
                let Some(ref rec) = *guard else {
                    return Err("Nenhum jogo embutido em execução.".to_string());
                };
                (
                    rec.emu_hwnd,
                    rec.workspace.clone(),
                    rec.session.console_id.clone(),
                    rec.rom_filename.clone(),
                )
            };

            let _ = saves::restore_game_saves_to_emulator(&workspace, &console_id, &rom_filename);
            if emu_hwnd != 0 {
                if !win32::trigger_load_state_hotkey(emu_hwnd, &console_id) {
                    return Ok(
                        "Este console usa o menu de save interno do próprio jogo.".to_string()
                    );
                }
                std::thread::sleep(Duration::from_millis(120));
                win32::focus_window(emu_hwnd);
            }

            Ok("Save carregado com sucesso!".to_string())
        }
        #[cfg(not(windows))]
        {
            Err("Recurso disponível apenas no Windows.".to_string())
        }
    }

    /// Triggers Save State, gracefully closes the emulator so battery SRAM flushes too,
    /// and snapshots all save files into the game's portable save folder before returning.
    pub fn save_and_stop_active(&self, app: &AppHandle) -> Result<GameSaveInfo, String> {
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

            let Some(rec) = record else {
                return Err("Nenhum jogo embutido em execução.".to_string());
            };

            // 1. Trigger instant Save State before closing
            if rec.emu_hwnd != 0 {
                win32::trigger_save_state_hotkey(rec.emu_hwnd, &rec.session.console_id);
                std::thread::sleep(Duration::from_millis(450));
            }

            // 2. Exit fullscreen on ZeroLauncher if active
            if rec.fullscreen {
                if let Some(win) = app.get_webview_window("main") {
                    let _ = win.set_fullscreen(false);
                }
            }

            // 3. Gracefully close via WM_CLOSE and wait for emulator to flush SRAM / memory cards
            if rec.emu_hwnd != 0 {
                win32::request_close_window(rec.emu_hwnd);
            }
            win32::wait_or_terminate_pid(rec.pid, Duration::from_millis(2200));

            // 4. Mirror saves from emulator internal folder back to `<console>/saves/` (vital on Google Drive G:\)
            saves::sync_emulator_saves_after_session(&rec.workspace, &rec.session.console_id);
            flush_session_play_time(
                &rec.workspace,
                &rec.session.game_id,
                rec.started_instant,
                &rec.recorded_seconds,
            );
            let _ = app.emit("game-playtime-updated", &rec.session.game_id);

            // 5. Snapshot final savestate + SRAM files into `<console>/saves/<rom_stem>/`
            let info = saves::snapshot_game_saves(
                &rec.workspace,
                &rec.session.console_id,
                &rec.session.game_id,
                &rec.session.game_title,
                &rec.rom_filename,
            )?;

            let _ = app.emit(
                "game-session-event",
                GameSessionEvent {
                    game_id: rec.session.game_id,
                    status: "ended".to_string(),
                    fullscreen: false,
                    message: Some("Progresso salvo na pasta do jogo!".to_string()),
                },
            );

            Ok(info)
        }
        #[cfg(not(windows))]
        {
            let _ = app;
            Err("Recurso disponível apenas no Windows.".to_string())
        }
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
                        game_id: rec.session.game_id.clone(),
                        status: "detached".to_string(),
                        fullscreen: false,
                        message: Some("Jogo movido para janela externa.".to_string()),
                    },
                );

                // Keep tracking play time & post-session save sync until the detached emulator exits
                let pid = rec.pid;
                let ws_sync = rec.workspace.clone();
                let cid_sync = rec.session.console_id.clone();
                let gid_sync = rec.session.game_id.clone();
                let started_inst = rec.started_instant;
                let rec_secs = Arc::clone(&rec.recorded_seconds);
                let app_clone = app.clone();
                std::thread::spawn(move || {
                    win32::wait_until_pid_exits(pid);
                    saves::sync_emulator_saves_after_session(&ws_sync, &cid_sync);
                    flush_session_play_time(&ws_sync, &gid_sync, started_inst, &rec_secs);
                    let _ = app_clone.emit("game-playtime-updated", &gid_sync);
                });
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
                let ws_sync = rec.workspace.clone();
                let cid_sync = rec.session.console_id.clone();
                let gid_sync = rec.session.game_id.clone();
                let started_inst = rec.started_instant;
                let rec_secs = Arc::clone(&rec.recorded_seconds);
                let app_clone = app.clone();
                std::thread::spawn(move || {
                    win32::wait_or_terminate_pid(pid, Duration::from_millis(2500));
                    saves::sync_emulator_saves_after_session(&ws_sync, &cid_sync);
                    flush_session_play_time(&ws_sync, &gid_sync, started_inst, &rec_secs);
                    let _ = app_clone.emit("game-playtime-updated", &gid_sync);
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
                saves::sync_emulator_saves_after_session(&rec.workspace, &rec.session.console_id);
                flush_session_play_time(
                    &rec.workspace,
                    &rec.session.game_id,
                    rec.started_instant,
                    &rec.recorded_seconds,
                );
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    pub fn start_embedded_session(
        &self,
        app: &AppHandle,
        mut child: Child,
        workspace: PathBuf,
        rom_filename: String,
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
            let started_instant = Instant::now();
            let recorded_seconds = Arc::new(AtomicU64::new(0));
            let ws_for_thread = workspace.clone();
            let cid_for_thread = session.console_id.clone();
            let rec_secs_for_thread = Arc::clone(&recorded_seconds);
            {
                let mut guard = self
                    .active
                    .lock()
                    .map_err(|_| "Estado interno bloqueado.".to_string())?;
                *guard = Some(EmbeddedWindowRecord {
                    session: session.clone(),
                    workspace,
                    rom_filename,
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
                    started_instant,
                    recorded_seconds,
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
                // Phase 1: Wait up to 25 seconds for the emulator to create its main visible window
                let deadline = Instant::now() + Duration::from_secs(25);
                let mut found_hwnd: isize = 0;

                while Instant::now() < deadline {
                    if stop_flag.load(Ordering::SeqCst) {
                        return;
                    }
                    if let Ok(Some(_)) = child.try_wait() {
                        // Process exited before showing a window
                        let _ = active_arc.lock().map(|mut g| *g = None);
                        saves::sync_emulator_saves_after_session(&ws_for_thread, &cid_for_thread);
                        flush_session_play_time(
                            &ws_for_thread,
                            &game_id,
                            started_instant,
                            &rec_secs_for_thread,
                        );
                        let _ = app_handle.emit("game-playtime-updated", &game_id);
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
                    // Still wait for external process exit to record play time & sync saves
                    let _ = child.wait();
                    saves::sync_emulator_saves_after_session(&ws_for_thread, &cid_for_thread);
                    flush_session_play_time(
                        &ws_for_thread,
                        &game_id,
                        started_instant,
                        &rec_secs_for_thread,
                    );
                    let _ = app_handle.emit("game-playtime-updated", &game_id);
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

                // Phase 3: Monitor window move/resize/minimize, F11 fullscreen hotkey, and process exit
                let mut last_bounds = (0i32, 0i32, 0i32, 0i32, false);
                let mut last_fs = false;
                let mut f11_was_down = false;

                loop {
                    if stop_flag.load(Ordering::SeqCst) {
                        break;
                    }

                    let exited = matches!(child.try_wait(), Ok(Some(_)))
                        || !win32::is_window_valid(found_hwnd);
                    if exited {
                        let popped = active_arc.lock().ok().and_then(|mut g| g.take());
                        let was_fs = popped.as_ref().map(|r| r.fullscreen).unwrap_or(false);
                        if let Some(rec) = popped {
                            saves::sync_emulator_saves_after_session(
                                &rec.workspace,
                                &rec.session.console_id,
                            );
                            flush_session_play_time(
                                &rec.workspace,
                                &rec.session.game_id,
                                rec.started_instant,
                                &rec.recorded_seconds,
                            );
                            let _ = app_handle.emit("game-playtime-updated", &rec.session.game_id);
                        }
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
                    if f11_down
                        && !f11_was_down
                        && win32::is_app_or_child_foreground(main_hwnd, found_hwnd)
                    {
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

                    let viewport_bounds =
                        win32::get_viewport_screen_state(main_hwnd, top_bar_css_px, cur_fs);
                    if viewport_bounds != last_bounds || cur_fs != last_fs {
                        win32::position_embedded_window(
                            main_hwnd,
                            found_hwnd,
                            top_bar_css_px,
                            cur_fs,
                        );
                        last_bounds = viewport_bounds;
                        last_fs = cur_fs;
                    }

                    std::thread::sleep(Duration::from_millis(16));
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
    use windows_sys::Win32::Foundation::{CloseHandle, BOOL, HWND, LPARAM, POINT, RECT};
    use windows_sys::Win32::Graphics::Gdi::ClientToScreen;
    use windows_sys::Win32::System::Threading::{
        AttachThreadInput, GetCurrentThreadId, OpenProcess, TerminateProcess, WaitForSingleObject,
        PROCESS_SYNCHRONIZE, PROCESS_TERMINATE,
    };
    use windows_sys::Win32::UI::HiDpi::GetDpiForWindow;
    use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
        GetAsyncKeyState, MapVirtualKeyW, SendInput, SetFocus, INPUT, INPUT_0, INPUT_KEYBOARD,
        KEYBDINPUT, KEYEVENTF_KEYUP, MAPVK_VK_TO_VSC, VK_F1, VK_F11, VK_F2, VK_F4, VK_F5, VK_F7,
        VK_LSHIFT,
    };
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        BringWindowToTop, DrawMenuBar, EnumWindows, GetClassNameW, GetClientRect,
        GetForegroundWindow, GetMenu, GetWindow, GetWindowLongPtrW, GetWindowRect,
        GetWindowThreadProcessId, IsIconic, IsWindow, IsWindowVisible, PostMessageW,
        SetForegroundWindow, SetMenu, SetWindowLongPtrW, SetWindowPos, ShowWindow, GWLP_HWNDPARENT,
        GWL_EXSTYLE, GWL_STYLE, GW_OWNER, HWND_TOP, SWP_FRAMECHANGED, SWP_NOACTIVATE, SWP_NOZORDER,
        SWP_SHOWWINDOW, SW_HIDE, SW_RESTORE, SW_SHOW, SW_SHOWNOACTIVATE, WM_CLOSE, WS_BORDER,
        WS_CAPTION, WS_CHILD, WS_DLGFRAME, WS_EX_APPWINDOW, WS_EX_CLIENTEDGE, WS_EX_DLGMODALFRAME,
        WS_EX_STATICEDGE, WS_EX_TOOLWINDOW, WS_EX_WINDOWEDGE, WS_MAXIMIZEBOX, WS_MINIMIZEBOX,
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

        // Skip Windows console / terminal windows (e.g. "Ryujinx Console")
        let mut class_buf = [0u16; 128];
        let class_len = GetClassNameW(hwnd, class_buf.as_mut_ptr(), class_buf.len() as i32);
        if class_len > 0 {
            let class_name = String::from_utf16_lossy(&class_buf[..class_len as usize]);
            if class_name.eq_ignore_ascii_case("ConsoleWindowClass")
                || class_name.eq_ignore_ascii_case("CASCADIA_HOSTING_WINDOW_CLASS")
                || class_name.eq_ignore_ascii_case("PseudoConsoleWindow")
            {
                return 1;
            }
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
            EnumWindows(
                Some(enum_windows_proc),
                &mut search as *mut EnumSearch as LPARAM,
            );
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

    pub fn get_viewport_screen_state(
        main_hwnd: isize,
        top_bar_css_px: f64,
        fullscreen: bool,
    ) -> (i32, i32, i32, i32, bool) {
        unsafe {
            let iconic = IsIconic(main_hwnd) != 0;
            let mut client = RECT {
                left: 0,
                top: 0,
                right: 0,
                bottom: 0,
            };
            if GetClientRect(main_hwnd, &mut client) == 0 {
                return (0, 0, 0, 0, iconic);
            }
            let dpi = GetDpiForWindow(main_hwnd);
            let scale = if dpi > 0 { dpi as f64 / 96.0 } else { 1.0 };
            let top_px = if fullscreen {
                0
            } else {
                (top_bar_css_px * scale).round() as i32
            };
            let mut pt = POINT { x: 0, y: top_px };
            ClientToScreen(main_hwnd, &mut pt);
            let w = (client.right - client.left).max(1);
            let h = (client.bottom - client.top - top_px).max(1);
            (pt.x, pt.y, w, h, iconic)
        }
    }

    /// Converts the emulator window into a borderless owned overlay (`GWLP_HWNDPARENT = main_hwnd`)
    /// rather than cross-process `SetParent`. This keeps D3D/Vulkan/OpenGL swapchains working cleanly
    /// and renders strictly ABOVE WebView2 DirectComposition while sharing Z-order and taskbar state.
    pub fn attach_window(
        main_hwnd: isize,
        emu_hwnd: isize,
        top_bar_css_px: f64,
    ) -> SavedWindowState {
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

            let remove_mask = (WS_CAPTION
                | WS_THICKFRAME
                | WS_MINIMIZEBOX
                | WS_MAXIMIZEBOX
                | WS_SYSMENU
                | WS_CHILD
                | WS_BORDER
                | WS_DLGFRAME) as isize;
            let new_style = (orig_style & !remove_mask) | ((WS_POPUP | WS_VISIBLE) as isize);

            let remove_ex_mask = (WS_EX_DLGMODALFRAME
                | WS_EX_CLIENTEDGE
                | WS_EX_STATICEDGE
                | WS_EX_WINDOWEDGE
                | WS_EX_APPWINDOW) as isize;
            let new_ex_style = (orig_ex_style & !remove_ex_mask) | (WS_EX_TOOLWINDOW as isize);

            if orig_menu != 0 {
                SetMenu(emu_hwnd, 0);
            }

            // Hide briefly while applying WS_EX_TOOLWINDOW so the Windows taskbar removes the extra button
            ShowWindow(emu_hwnd, SW_HIDE);
            SetWindowLongPtrW(emu_hwnd, GWL_STYLE, new_style);
            SetWindowLongPtrW(emu_hwnd, GWL_EXSTYLE, new_ex_style);
            SetWindowLongPtrW(emu_hwnd, GWLP_HWNDPARENT, main_hwnd);

            let (x, y, width, height, iconic) =
                get_viewport_screen_state(main_hwnd, top_bar_css_px, false);
            if !iconic {
                SetWindowPos(
                    emu_hwnd,
                    HWND_TOP,
                    x,
                    y,
                    width,
                    height,
                    SWP_FRAMECHANGED | SWP_SHOWWINDOW,
                );
                ShowWindow(emu_hwnd, SW_SHOW);
            }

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
            let (x, y, width, height, iconic) =
                get_viewport_screen_state(main_hwnd, top_bar_css_px, fullscreen);

            if iconic {
                if IsWindowVisible(emu_hwnd) != 0 {
                    ShowWindow(emu_hwnd, SW_HIDE);
                }
                return;
            }

            if IsWindowVisible(emu_hwnd) == 0 {
                ShowWindow(emu_hwnd, SW_SHOWNOACTIVATE);
            }

            SetWindowPos(
                emu_hwnd,
                0,
                x,
                y,
                width,
                height,
                SWP_NOZORDER | SWP_NOACTIVATE | SWP_FRAMECHANGED | SWP_SHOWWINDOW,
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
            ShowWindow(emu_hwnd, SW_HIDE);
            SetWindowLongPtrW(emu_hwnd, GWLP_HWNDPARENT, 0);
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
            // Preserve negative coordinates for left/top secondary monitors on multi-monitor setups
            SetWindowPos(
                emu_hwnd,
                HWND_TOP,
                l,
                t,
                w,
                h,
                SWP_FRAMECHANGED | SWP_SHOWWINDOW,
            );
            ShowWindow(emu_hwnd, SW_SHOW);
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
            let fg_hwnd = GetForegroundWindow();
            let fg_tid = if fg_hwnd != 0 {
                GetWindowThreadProcessId(fg_hwnd, std::ptr::null_mut())
            } else {
                0
            };
            let target_tid = GetWindowThreadProcessId(emu_hwnd, std::ptr::null_mut());

            let attached_fg =
                fg_tid != 0 && fg_tid != cur_tid && AttachThreadInput(cur_tid, fg_tid, 1) != 0;
            let attached_target = target_tid != 0
                && target_tid != cur_tid
                && target_tid != fg_tid
                && AttachThreadInput(cur_tid, target_tid, 1) != 0;

            BringWindowToTop(emu_hwnd);
            SetForegroundWindow(emu_hwnd);
            SetFocus(emu_hwnd);

            if attached_target {
                AttachThreadInput(cur_tid, target_tid, 0);
            }
            if attached_fg {
                AttachThreadInput(cur_tid, fg_tid, 0);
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

    pub fn wait_until_pid_exits(pid: u32) {
        unsafe {
            let handle = OpenProcess(PROCESS_SYNCHRONIZE, 0, pid);
            if handle == 0 {
                return;
            }
            let _ = WaitForSingleObject(handle, 0xFFFF_FFFF);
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

    fn send_key_event(vk: u16, key_up: bool) {
        unsafe {
            let scan = MapVirtualKeyW(vk as u32, MAPVK_VK_TO_VSC) as u16;
            let flags = if key_up { KEYEVENTF_KEYUP } else { 0 };
            let input = INPUT {
                r#type: INPUT_KEYBOARD,
                Anonymous: INPUT_0 {
                    ki: KEYBDINPUT {
                        wVk: vk,
                        wScan: scan,
                        dwFlags: flags,
                        time: 0,
                        dwExtraInfo: 0,
                    },
                },
            };
            SendInput(1, &input, std::mem::size_of::<INPUT>() as i32);
        }
    }

    fn send_hotkey_to_window(emu_hwnd: isize, vk: u16, with_shift: bool) {
        focus_window(emu_hwnd);
        std::thread::sleep(Duration::from_millis(50));
        if with_shift {
            send_key_event(VK_LSHIFT, false);
            std::thread::sleep(Duration::from_millis(25));
        }
        send_key_event(vk, false);
        // Hold ~65ms so 60Hz DirectInput/SDL polling loops always capture the press
        std::thread::sleep(Duration::from_millis(65));
        send_key_event(vk, true);
        if with_shift {
            std::thread::sleep(Duration::from_millis(25));
            send_key_event(VK_LSHIFT, true);
        }
    }

    pub fn trigger_save_state_hotkey(emu_hwnd: isize, console_id: &str) -> bool {
        match console_id {
            "snes" | "gba" | "nes" | "nds" | "n64" | "megadrive" => {
                // RetroArch default Save State hotkey: F2
                send_hotkey_to_window(emu_hwnd, VK_F2, false);
                true
            }
            "gamecube" => {
                send_hotkey_to_window(emu_hwnd, VK_F1, true);
                true
            }
            "ps1" | "ps2" => {
                send_hotkey_to_window(emu_hwnd, VK_F5, false);
                true
            }
            _ => false,
        }
    }

    pub fn trigger_load_state_hotkey(emu_hwnd: isize, console_id: &str) -> bool {
        match console_id {
            "snes" | "gba" | "nes" | "nds" | "n64" | "megadrive" => {
                // RetroArch default Load State hotkey: F4
                send_hotkey_to_window(emu_hwnd, VK_F4, false);
                true
            }
            "gamecube" => {
                send_hotkey_to_window(emu_hwnd, VK_F1, false);
                true
            }
            "ps1" | "ps2" => {
                send_hotkey_to_window(emu_hwnd, VK_F7, false);
                true
            }
            _ => false,
        }
    }
}
