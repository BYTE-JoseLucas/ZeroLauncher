mod catalog;
mod controls;
mod downloader;
mod embed;
mod error;
mod logging;
mod md5;
mod metadata;
mod models;
mod retroachievements;
mod retroarch;
mod saves;
mod scanner;
mod sunshine;
mod trophies;
mod workspace;

use embed::EmbedManager;
use error::{AppError, AppResult};
use models::{
    ActiveGameSession, Catalog, ConnectedController, ControllerConfig, ControllerLiveState,
    EmulatorStatus, GameAchievementsDetail, GameAchievementsSummary, GameAddonsReport, GameEntry,
    GameSaveInfo, InstalledEmulatorInfo, MetadataSettings, PortableUiPrefs, ReleaseCheckResult,
    RetroAchievementsSettingsUpdate, RetroAchievementsStatus, RetroArchStatus, ScanResult,
    SunshinePairedClient, SunshineSettings, SunshineStatus, UpdateGamePayload, WorkspaceStatus,
};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use sunshine::SunshineManager;
use tauri::{AppHandle, Emitter, Manager, State, WindowEvent};
use tauri_plugin_opener::OpenerExt;

#[derive(Default)]
struct ActiveWorkspace(Mutex<Option<PathBuf>>);

impl ActiveWorkspace {
    fn set(&self, path: PathBuf) {
        logging::set_workspace_log_dir(&path);
        if let Ok(mut guard) = self.0.lock() {
            *guard = Some(path);
        }
        log::info!("Workspace ativo selecionado.");
    }

    fn get(&self) -> Option<PathBuf> {
        self.0.lock().ok().and_then(|g| g.clone())
    }
}

fn normalize_workspace_key(path: &Path) -> String {
    let resolved = std::fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf());
    resolved
        .to_string_lossy()
        .trim_start_matches(r"\\?\")
        .replace('/', "\\")
        .trim_end_matches('\\')
        .to_lowercase()
}

fn resolve_active_workspace(
    active_ws: &ActiveWorkspace,
    requested: &str,
) -> Result<PathBuf, String> {
    let active = active_ws
        .get()
        .ok_or_else(|| "Nenhum workspace ativo selecionado.".to_string())?;
    let trimmed = requested.trim();
    if trimmed.is_empty()
        || normalize_workspace_key(&active) != normalize_workspace_key(Path::new(trimmed))
    {
        return Err("Caminho de workspace não corresponde ao workspace ativo.".to_string());
    }
    Ok(active)
}

fn validate_external_http_url(raw: &str) -> AppResult<String> {
    let trimmed = raw.trim();
    let parsed = url::Url::parse(trimmed).map_err(|_| AppError::InvalidUrl)?;
    match parsed.scheme() {
        "https" | "http" => Ok(parsed.to_string()),
        scheme => Err(AppError::DisallowedUrlScheme(scheme.to_string())),
    }
}

#[cfg(windows)]
fn system_windows_binary(relative: &str) -> PathBuf {
    let root =
        std::env::var_os("SystemRoot").unwrap_or_else(|| std::ffi::OsString::from(r"C:\Windows"));
    PathBuf::from(root).join(relative)
}

fn allow_workspace_covers(app: &AppHandle, ws: &Path) {
    let scope = app.asset_protocol_scope();
    let _ = scope.allow_directory(workspace::covers_dir(ws), true);
    let _ = scope.allow_directory(workspace::ra_badges_dir(ws), true);
    for trophy_dir in trophies::local_trophy_icon_dirs(ws) {
        let _ = scope.allow_directory(trophy_dir, true);
    }
}

#[tauri::command]
fn detect_portable_workspace() -> Option<String> {
    workspace::detect_portable_workspace()
}

#[tauri::command]
fn validate_workspace(
    app: AppHandle,
    active_ws: State<'_, ActiveWorkspace>,
    workspace_path: String,
) -> AppResult<WorkspaceStatus> {
    let res = workspace::validate_workspace(&workspace_path)?;
    if res.valid {
        let ws = PathBuf::from(&workspace_path);
        allow_workspace_covers(&app, &ws);
        active_ws.set(ws);
    }
    Ok(res)
}

#[tauri::command]
fn create_workspace(
    app: AppHandle,
    active_ws: State<'_, ActiveWorkspace>,
    workspace_path: String,
) -> AppResult<WorkspaceStatus> {
    let res = workspace::create_workspace(&workspace_path)?;
    if res.valid {
        let ws = PathBuf::from(&workspace_path);
        allow_workspace_covers(&app, &ws);
        active_ws.set(ws);
    }
    Ok(res)
}

#[tauri::command]
fn load_workspace(
    app: AppHandle,
    active_ws: State<'_, ActiveWorkspace>,
    workspace_path: String,
) -> AppResult<WorkspaceStatus> {
    let res = workspace::load_workspace(&workspace_path)?;
    if res.valid {
        let ws = PathBuf::from(&workspace_path);
        allow_workspace_covers(&app, &ws);
        active_ws.set(ws);
    }
    Ok(res)
}

#[tauri::command]
async fn get_catalog(catalog_url: Option<String>) -> Result<Catalog, String> {
    catalog::load_catalog(catalog_url.as_deref()).await
}

#[tauri::command]
async fn get_emulators_status(
    active_ws: State<'_, ActiveWorkspace>,
    workspace_path: String,
    catalog_url: Option<String>,
) -> Result<Vec<EmulatorStatus>, String> {
    let ws = resolve_active_workspace(&active_ws, &workspace_path)?;
    let cat = catalog::load_catalog(catalog_url.as_deref()).await?;
    tokio::task::spawn_blocking(move || {
        let manifest = workspace::load_manifest(&ws).ok();
        let cache = workspace::load_library_cache(&ws).ok();

        let mut list = Vec::with_capacity(cat.emulators.len());
        for entry in cat.emulators {
            let exe_path = if entry.source_type == "retroarch_core" {
                retroarch::retroarch_exe_path(&ws)
                    .and_then(|_| retroarch::core_dll_path(&ws, &entry.id))
            } else {
                let emu_dir = workspace::emulators_dir(&ws).join(&entry.id);
                downloader::find_emulator_executable(&emu_dir, &entry)
            };
            let manifest_info = manifest
                .as_ref()
                .and_then(|m| m.installed_emulators.get(&entry.id));

            let installed = exe_path.is_some();
            let games_dir = workspace::console_games_dir(&ws, &entry.id);
            let saves_dir = workspace::console_saves_dir(&ws, &entry.id);
            let games_dir_exists = games_dir.is_dir();
            let sys_files =
                saves::inspect_console_system_files(&ws, &entry.id, installed || games_dir_exists);
            let games_count = cache
                .as_ref()
                .map(|c| c.games.iter().filter(|g| g.console_id == entry.id).count())
                .unwrap_or(0);

            list.push(EmulatorStatus {
                installed,
                installed_version: manifest_info.map(|i| i.version.clone()).or_else(|| {
                    if installed {
                        Some("local".to_string())
                    } else {
                        None
                    }
                }),
                executable_found: exe_path.is_some(),
                executable_path: exe_path.map(|p| p.to_string_lossy().to_string()),
                games_dir: games_dir.to_string_lossy().to_string(),
                saves_dir: saves_dir.to_string_lossy().to_string(),
                games_dir_exists,
                saves_configured: manifest_info.map(|i| i.saves_configured).unwrap_or(false),
                games_count,
                bios_dir: sys_files.bios_dir,
                bios_label: sys_files.bios_label,
                bios_ready: sys_files.bios_ready,
                bios_files_count: sys_files.bios_files_count,
                firmware_dir: sys_files.firmware_dir,
                firmware_ready: sys_files.firmware_ready,
                firmware_files_count: sys_files.firmware_files_count,
                mods_dir: sys_files.mods_dir,
                mods_count: sys_files.mods_count,
                entry,
            });
        }

        list
    })
    .await
    .map_err(|e| format!("Erro interno ao consultar status dos emuladores: {}", e))
}

#[tauri::command]
async fn check_emulator_update(
    active_ws: State<'_, ActiveWorkspace>,
    workspace_path: String,
    emulator_id: String,
    catalog_url: Option<String>,
    github_token: Option<String>,
) -> Result<ReleaseCheckResult, String> {
    let ws = resolve_active_workspace(&active_ws, &workspace_path)?;
    let cat = catalog::load_catalog(catalog_url.as_deref()).await?;
    let entry = catalog::find_emulator_entry(&cat, &emulator_id)?;
    let installed_ver = workspace::load_manifest(&ws).ok().and_then(|m| {
        m.installed_emulators
            .get(&emulator_id)
            .map(|i| i.version.clone())
    });

    Ok(
        downloader::check_emulator_update(entry, installed_ver.as_deref(), github_token.as_deref())
            .await,
    )
}

#[tauri::command]
async fn install_emulator(
    app: AppHandle,
    active_ws: State<'_, ActiveWorkspace>,
    workspace_path: String,
    emulator_id: String,
    catalog_url: Option<String>,
    github_token: Option<String>,
) -> Result<InstalledEmulatorInfo, String> {
    let ws = resolve_active_workspace(&active_ws, &workspace_path)?;
    let cat = catalog::load_catalog(catalog_url.as_deref()).await?;
    let entry = catalog::find_emulator_entry(&cat, &emulator_id)?;
    downloader::install_or_update_emulator(&app, &ws, entry, github_token.as_deref()).await
}

#[tauri::command]
async fn uninstall_emulator(
    active_ws: State<'_, ActiveWorkspace>,
    embed_mgr: State<'_, EmbedManager>,
    workspace_path: String,
    emulator_id: String,
) -> Result<(), String> {
    workspace::validate_console_id(&emulator_id)?;
    let ws = resolve_active_workspace(&active_ws, &workspace_path)?;
    if let Some(session) = embed_mgr.get_active_session() {
        if session.console_id == emulator_id {
            return Err(
                "Encerre o jogo em execução antes de desinstalar este emulador.".to_string(),
            );
        }
    }
    tokio::task::spawn_blocking(move || downloader::uninstall_emulator(&ws, &emulator_id))
        .await
        .map_err(|e| format!("Erro interno ao desinstalar emulador: {}", e))?
}

#[tauri::command]
async fn reconfigure_saves(
    active_ws: State<'_, ActiveWorkspace>,
    workspace_path: String,
    emulator_id: String,
) -> Result<(), String> {
    workspace::validate_console_id(&emulator_id)?;
    let ws = resolve_active_workspace(&active_ws, &workspace_path)?;
    tokio::task::spawn_blocking(move || {
        if retroarch::core_for_console(&emulator_id).is_some() {
            if retroarch::retroarch_exe_path(&ws).is_none()
                || retroarch::core_dll_path(&ws, &emulator_id).is_none()
            {
                return Err("Core RetroArch não encontrado. Instale-o primeiro.".to_string());
            }
            workspace::ensure_console_directories(&ws, &emulator_id)?;
            let ra_cfg = retroachievements::load_ra_config(&ws);
            retroarch::apply_retroarch_config(&ws, &ra_cfg, Some(&emulator_id))?;
            return Ok(());
        }
        let emu_dir = workspace::emulators_dir(&ws).join(&emulator_id);
        if !emu_dir.is_dir() {
            return Err("Pasta do emulador não encontrada.".to_string());
        }
        workspace::ensure_console_directories(&ws, &emulator_id)?;
        saves::configure_emulator_saves(&ws, &emulator_id, &emu_dir)
    })
    .await
    .map_err(|e| format!("Erro interno ao reconfigurar saves: {}", e))?
}

#[tauri::command]
async fn get_cached_games(
    app: AppHandle,
    active_ws: State<'_, ActiveWorkspace>,
    workspace_path: String,
) -> Result<Vec<GameEntry>, String> {
    let ws = resolve_active_workspace(&active_ws, &workspace_path)?;
    allow_workspace_covers(&app, &ws);
    tokio::task::spawn_blocking(move || {
        let cache = workspace::load_library_cache(&ws)?;
        Ok::<_, String>(cache.games)
    })
    .await
    .map_err(|e| format!("Erro interno ao carregar jogos em cache: {}", e))?
}

#[tauri::command]
async fn scan_games(
    app: AppHandle,
    active_ws: State<'_, ActiveWorkspace>,
    workspace_path: String,
    catalog_url: Option<String>,
) -> Result<ScanResult, String> {
    let ws = resolve_active_workspace(&active_ws, &workspace_path)?;
    allow_workspace_covers(&app, &ws);
    let cat = catalog::load_catalog(catalog_url.as_deref()).await?;
    tokio::task::spawn_blocking(move || scanner::scan_workspace_games(&ws, &cat))
        .await
        .map_err(|e| format!("Erro interno ao escanear jogos: {}", e))?
}

#[tauri::command]
#[allow(clippy::too_many_arguments)]
async fn launch_game(
    app: AppHandle,
    active_ws: State<'_, ActiveWorkspace>,
    embed_mgr: State<'_, EmbedManager>,
    workspace_path: String,
    game_id: String,
    console_id: String,
    catalog_url: Option<String>,
    embed: Option<bool>,
    top_bar_height: Option<f64>,
) -> Result<Option<ActiveGameSession>, String> {
    let ws = resolve_active_workspace(&active_ws, &workspace_path)?;
    let cat = catalog::load_catalog(catalog_url.as_deref()).await?;
    let entry = catalog::find_emulator_entry(&cat, &console_id)?.clone();
    let ws_spawn = ws.clone();
    let gid_spawn = game_id.clone();
    let entry_spawn = entry.clone();
    let (child, game, effective_emu_name) = tokio::task::spawn_blocking(move || {
        downloader::launch_game_process(&ws_spawn, &gid_spawn, &entry_spawn)
    })
    .await
    .map_err(|e| format!("Erro interno ao iniciar jogo: {}", e))??;

    if embed.unwrap_or(true) {
        let session = embed_mgr.start_embedded_session(
            &app,
            child,
            ws,
            game.rom_filename,
            game.id,
            game.title,
            game.console_id,
            effective_emu_name,
            top_bar_height.unwrap_or(48.0),
        )?;
        Ok(Some(session))
    } else {
        // Track play time & post-session save sync even when launched in an external window
        let mut child = child;
        let ws_watch = ws.clone();
        let gid_watch = game.id.clone();
        let cid_watch = game.console_id.clone();
        let app_watch = app.clone();
        let started = std::time::Instant::now();
        std::thread::spawn(move || {
            let _ = child.wait();
            saves::sync_emulator_saves_after_session(&ws_watch, &cid_watch);
            let elapsed = started.elapsed().as_secs();
            if elapsed > 0 {
                let _ = workspace::record_game_play_time(&ws_watch, &gid_watch, elapsed);
            }
            let _ = app_watch.emit("game-playtime-updated", &gid_watch);
        });
        Ok(None)
    }
}

#[tauri::command]
fn get_active_game_session(embed_mgr: State<'_, EmbedManager>) -> Option<ActiveGameSession> {
    embed_mgr.get_active_session()
}

#[tauri::command]
fn stop_embedded_game(app: AppHandle, embed_mgr: State<'_, EmbedManager>) -> Result<(), String> {
    embed_mgr.stop_active(&app)
}

#[tauri::command]
async fn save_embedded_game(embed_mgr: State<'_, EmbedManager>) -> Result<GameSaveInfo, String> {
    let mgr = embed_mgr.inner().clone();
    tokio::task::spawn_blocking(move || mgr.save_active_game())
        .await
        .map_err(|e| format!("Erro interno ao salvar estado do jogo: {}", e))?
}

#[tauri::command]
async fn load_embedded_game(embed_mgr: State<'_, EmbedManager>) -> Result<String, String> {
    let mgr = embed_mgr.inner().clone();
    tokio::task::spawn_blocking(move || mgr.load_active_game())
        .await
        .map_err(|e| format!("Erro interno ao carregar estado do jogo: {}", e))?
}

#[tauri::command]
async fn save_and_stop_embedded_game(
    app: AppHandle,
    embed_mgr: State<'_, EmbedManager>,
) -> Result<GameSaveInfo, String> {
    let mgr = embed_mgr.inner().clone();
    tokio::task::spawn_blocking(move || mgr.save_and_stop_active(&app))
        .await
        .map_err(|e| format!("Erro interno ao salvar e encerrar jogo: {}", e))?
}

#[tauri::command]
async fn get_game_save_info(
    active_ws: State<'_, ActiveWorkspace>,
    workspace_path: String,
    console_id: String,
    rom_filename: String,
) -> Result<GameSaveInfo, String> {
    workspace::validate_console_id(&console_id)?;
    let ws = resolve_active_workspace(&active_ws, &workspace_path)?;
    tokio::task::spawn_blocking(move || saves::get_game_save_info(&ws, &console_id, &rom_filename))
        .await
        .map_err(|e| format!("Erro interno ao consultar saves do jogo: {}", e))
}

#[tauri::command]
async fn get_game_addons(
    active_ws: State<'_, ActiveWorkspace>,
    workspace_path: String,
    console_id: String,
    game_title: String,
    rom_filename: String,
    rom_full_path: String,
) -> Result<GameAddonsReport, String> {
    workspace::validate_console_id(&console_id)?;
    let ws = resolve_active_workspace(&active_ws, &workspace_path)?;
    tokio::task::spawn_blocking(move || {
        if console_id == "switch" {
            saves::sync_switch_mods(&ws);
        }
        saves::inspect_game_addons(&ws, &console_id, &game_title, &rom_filename, &rom_full_path)
    })
    .await
    .map_err(|e| format!("Erro interno ao consultar DLCs/mods do jogo: {}", e))
}

#[tauri::command]
fn detach_embedded_game(app: AppHandle, embed_mgr: State<'_, EmbedManager>) -> Result<(), String> {
    embed_mgr.detach_active(&app)
}

#[tauri::command]
fn toggle_embedded_fullscreen(
    app: AppHandle,
    embed_mgr: State<'_, EmbedManager>,
) -> Result<bool, String> {
    embed_mgr.toggle_fullscreen(&app)
}

#[tauri::command]
fn focus_embedded_game(embed_mgr: State<'_, EmbedManager>) -> Result<(), String> {
    embed_mgr.focus_active()
}

#[tauri::command]
async fn fetch_game_metadata(
    app: AppHandle,
    active_ws: State<'_, ActiveWorkspace>,
    workspace_path: String,
    game_id: String,
    settings: MetadataSettings,
) -> Result<GameEntry, String> {
    let ws = resolve_active_workspace(&active_ws, &workspace_path)?;
    allow_workspace_covers(&app, &ws);
    let cat = catalog::load_catalog(Some(&settings.catalog_url)).await?;
    metadata::fetch_metadata_for_game(&ws, &cat, &game_id, &settings).await
}

#[tauri::command]
async fn fetch_all_metadata(
    app: AppHandle,
    active_ws: State<'_, ActiveWorkspace>,
    workspace_path: String,
    settings: MetadataSettings,
    only_missing: bool,
) -> Result<Vec<GameEntry>, String> {
    let ws = resolve_active_workspace(&active_ws, &workspace_path)?;
    allow_workspace_covers(&app, &ws);
    let cat = catalog::load_catalog(Some(&settings.catalog_url)).await?;
    metadata::fetch_missing_metadata_batch(&app, &ws, &cat, &settings, only_missing).await
}

#[tauri::command]
async fn update_game_metadata(
    active_ws: State<'_, ActiveWorkspace>,
    workspace_path: String,
    payload: UpdateGamePayload,
) -> Result<GameEntry, String> {
    let ws = resolve_active_workspace(&active_ws, &workspace_path)?;
    tokio::task::spawn_blocking(move || metadata::update_game_manual(&ws, payload))
        .await
        .map_err(|e| format!("Erro interno ao atualizar metadados do jogo: {}", e))?
}

#[tauri::command]
async fn set_game_cover(
    app: AppHandle,
    active_ws: State<'_, ActiveWorkspace>,
    workspace_path: String,
    game_id: String,
    source_image_path: String,
) -> Result<GameEntry, String> {
    let ws = resolve_active_workspace(&active_ws, &workspace_path)?;
    allow_workspace_covers(&app, &ws);
    tokio::task::spawn_blocking(move || {
        metadata::set_game_cover_from_local_file(&ws, &game_id, &source_image_path)
    })
    .await
    .map_err(|e| format!("Erro interno ao atualizar capa do jogo: {}", e))?
}

#[tauri::command]
fn list_connected_controllers() -> Vec<ConnectedController> {
    controls::detect_connected_controllers()
}

#[tauri::command]
fn poll_controller_state(joystick_index: Option<u32>) -> ControllerLiveState {
    controls::poll_controller_live_state(joystick_index)
}

#[tauri::command]
fn get_controller_config(
    active_ws: State<'_, ActiveWorkspace>,
    workspace_path: String,
) -> ControllerConfig {
    let Ok(ws) = resolve_active_workspace(&active_ws, &workspace_path) else {
        return ControllerConfig::default();
    };
    controls::load_controller_config(&ws)
}

#[tauri::command]
async fn save_and_apply_controller_config(
    active_ws: State<'_, ActiveWorkspace>,
    workspace_path: String,
    config: ControllerConfig,
) -> Result<Vec<String>, String> {
    let ws = resolve_active_workspace(&active_ws, &workspace_path)?;
    tokio::task::spawn_blocking(move || {
        controls::save_controller_config(&ws, &config)?;
        controls::apply_controls_to_all_emulators(&ws, &config)
    })
    .await
    .map_err(|e| format!("Erro interno ao salvar configuração de controles: {}", e))?
}

#[tauri::command]
async fn open_emulator_gui(
    active_ws: State<'_, ActiveWorkspace>,
    workspace_path: String,
    emulator_id: String,
    catalog_url: Option<String>,
) -> Result<(), String> {
    let ws = resolve_active_workspace(&active_ws, &workspace_path)?;
    let cat = catalog::load_catalog(catalog_url.as_deref()).await?;
    let entry = catalog::find_emulator_entry(&cat, &emulator_id)?;
    let is_retroarch = entry.source_type == "retroarch_core";
    let emu_dir = workspace::emulators_dir(&ws).join(&entry.id);
    let exe_path = if is_retroarch {
        if retroarch::core_dll_path(&ws, &entry.id).is_none() {
            return Err(format!("Emulador {} não está instalado.", entry.name));
        }
        retroarch::retroarch_exe_path(&ws)
            .ok_or_else(|| format!("Emulador {} não está instalado.", entry.name))?
    } else {
        downloader::find_emulator_executable(&emu_dir, entry)
            .ok_or_else(|| format!("Emulador {} não está instalado.", entry.name))?
    };

    // Sync keys/saves right before opening the emulator GUI (crucial for Ryujinx firmware install)
    let ws_clone = ws.clone();
    let cid = entry.id.clone();
    let emu_name = entry.name.clone();
    tokio::task::spawn_blocking(move || {
        let _ = workspace::ensure_console_directories(&ws_clone, &cid);
        if is_retroarch {
            let ra_cfg = retroachievements::load_ra_config(&ws_clone);
            let _ = retroarch::apply_retroarch_config(&ws_clone, &ra_cfg, Some(&cid));
        } else {
            let _ = saves::configure_emulator_saves(&ws_clone, &cid, &emu_dir);
        }

        let mut cmd = std::process::Command::new(&exe_path);
        cmd.stdin(std::process::Stdio::null())
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null());
        if let Some(parent) = exe_path.parent() {
            cmd.current_dir(parent);
        }
        let mut child = cmd
            .spawn()
            .map_err(|e| format!("Falha ao abrir {}: {}", emu_name, e))?;

        // Sync saves back into `<console>/saves/` when the standalone emulator GUI closes
        std::thread::spawn(move || {
            let _ = child.wait();
            saves::sync_emulator_saves_after_session(&ws_clone, &cid);
        });
        Ok::<(), String>(())
    })
    .await
    .map_err(|e| format!("Erro interno ao abrir emulador: {}", e))??;
    Ok(())
}

#[tauri::command]
fn open_path_in_explorer(active_ws: State<'_, ActiveWorkspace>, path: String) -> AppResult<()> {
    let ws = active_ws.get().ok_or(AppError::NoActiveWorkspace)?;
    let target = PathBuf::from(&path);
    if !workspace::is_path_within_workspace(&ws, &target) {
        return Err(AppError::PathOutOfScope);
    }
    if !target.exists() {
        // If user clicks a managed folder inside the workspace before it exists on disk, create it cleanly
        if target.extension().is_none() {
            let _ = std::fs::create_dir_all(&target);
        }
    }
    if !target.exists() {
        return Err(AppError::PathNotFound(path));
    }
    #[cfg(windows)]
    {
        let explorer = system_windows_binary("explorer.exe");
        if target.is_file() {
            std::process::Command::new(&explorer)
                .arg(format!("/select,{}", target.display()))
                .spawn()
                .map_err(|e| AppError::io("Erro ao abrir Explorer", e))?;
        } else {
            std::process::Command::new(&explorer)
                .arg(&target)
                .spawn()
                .map_err(|e| AppError::io("Erro ao abrir Explorer", e))?;
        }
    }
    Ok(())
}

#[tauri::command]
async fn get_sunshine_status(
    active_ws: State<'_, ActiveWorkspace>,
    sunshine_mgr: State<'_, SunshineManager>,
    workspace_path: String,
    include_network_probes: Option<bool>,
) -> Result<SunshineStatus, String> {
    let ws = resolve_active_workspace(&active_ws, &workspace_path)?;
    let mgr = sunshine_mgr.inner().clone();
    let probes = include_network_probes.unwrap_or(true);
    tokio::task::spawn_blocking(move || {
        sunshine::get_sunshine_status_with_probes(&ws, &mgr, probes)
    })
    .await
    .map_err(|e| format!("Erro interno ao consultar Sunshine: {}", e))
}

#[tauri::command]
async fn install_sunshine(
    app: AppHandle,
    active_ws: State<'_, ActiveWorkspace>,
    sunshine_mgr: State<'_, SunshineManager>,
    workspace_path: String,
    github_token: Option<String>,
) -> Result<SunshineStatus, String> {
    let ws = resolve_active_workspace(&active_ws, &workspace_path)?;
    sunshine::install_portable_sunshine(&app, &ws, &sunshine_mgr, github_token.as_deref()).await
}

#[tauri::command]
async fn start_sunshine(
    active_ws: State<'_, ActiveWorkspace>,
    sunshine_mgr: State<'_, SunshineManager>,
    workspace_path: String,
) -> Result<SunshineStatus, String> {
    let ws = resolve_active_workspace(&active_ws, &workspace_path)?;
    let mgr = sunshine_mgr.inner().clone();
    tokio::task::spawn_blocking(move || {
        let settings = sunshine::load_sunshine_settings(&ws);
        mgr.start_managed(&ws, &settings)?;
        Ok(sunshine::get_sunshine_status(&ws, &mgr))
    })
    .await
    .map_err(|e| format!("Erro interno ao iniciar Sunshine: {}", e))?
}

#[tauri::command]
async fn stop_sunshine(
    active_ws: State<'_, ActiveWorkspace>,
    sunshine_mgr: State<'_, SunshineManager>,
    workspace_path: String,
) -> Result<SunshineStatus, String> {
    let ws = resolve_active_workspace(&active_ws, &workspace_path)?;
    let mgr = sunshine_mgr.inner().clone();
    tokio::task::spawn_blocking(move || {
        let _ = mgr.stop_managed()?;
        Ok(sunshine::get_sunshine_status(&ws, &mgr))
    })
    .await
    .map_err(|e| format!("Erro interno ao parar Sunshine: {}", e))?
}

#[tauri::command]
async fn save_sunshine_settings(
    active_ws: State<'_, ActiveWorkspace>,
    sunshine_mgr: State<'_, SunshineManager>,
    workspace_path: String,
    settings: SunshineSettings,
) -> Result<SunshineStatus, String> {
    let ws = resolve_active_workspace(&active_ws, &workspace_path)?;
    let mgr = sunshine_mgr.inner().clone();
    tokio::task::spawn_blocking(move || {
        let saved = sunshine::ensure_sunshine_config_files(&ws, &settings)?;
        mgr.update_stop_on_exit(saved.stop_on_exit);
        Ok(sunshine::get_sunshine_status(&ws, &mgr))
    })
    .await
    .map_err(|e| format!("Erro interno ao salvar configurações do Sunshine: {}", e))?
}

#[tauri::command]
async fn sync_sunshine_apps(
    active_ws: State<'_, ActiveWorkspace>,
    sunshine_mgr: State<'_, SunshineManager>,
    workspace_path: String,
) -> Result<SunshineStatus, String> {
    let ws = resolve_active_workspace(&active_ws, &workspace_path)?;
    let mgr = sunshine_mgr.inner().clone();
    tokio::task::spawn_blocking(move || {
        let settings = sunshine::load_sunshine_settings(&ws);
        sunshine::sync_sunshine_apps_json(&ws, settings.sync_favorites_to_moonlight)?;
        Ok(sunshine::get_sunshine_status(&ws, &mgr))
    })
    .await
    .map_err(|e| format!("Erro interno ao sincronizar apps do Sunshine: {}", e))?
}

#[tauri::command]
async fn pair_sunshine_pin(
    active_ws: State<'_, ActiveWorkspace>,
    workspace_path: String,
    pin: String,
    client_name: Option<String>,
) -> Result<String, String> {
    let ws = resolve_active_workspace(&active_ws, &workspace_path)?;
    sunshine::pair_moonlight_pin(&ws, &pin, client_name.as_deref()).await
}

#[tauri::command]
async fn list_sunshine_clients(
    active_ws: State<'_, ActiveWorkspace>,
    workspace_path: String,
) -> Result<Vec<SunshinePairedClient>, String> {
    let ws = resolve_active_workspace(&active_ws, &workspace_path)?;
    sunshine::list_paired_clients(&ws).await
}

#[tauri::command]
async fn unpair_sunshine_client(
    active_ws: State<'_, ActiveWorkspace>,
    workspace_path: String,
    uuid: String,
) -> Result<(), String> {
    let ws = resolve_active_workspace(&active_ws, &workspace_path)?;
    sunshine::unpair_moonlight_client(&ws, &uuid).await
}

#[tauri::command]
async fn install_vigembus(app: AppHandle, github_token: Option<String>) -> Result<String, String> {
    sunshine::download_and_launch_vigembus(&app, github_token.as_deref()).await
}

#[tauri::command]
async fn get_ra_status(
    active_ws: State<'_, ActiveWorkspace>,
    workspace_path: String,
) -> Result<RetroAchievementsStatus, String> {
    let ws = resolve_active_workspace(&active_ws, &workspace_path)?;
    tokio::task::spawn_blocking(move || retroachievements::get_ra_status(&ws))
        .await
        .map_err(|e| format!("Erro interno ao consultar RetroAchievements: {}", e))
}

#[tauri::command]
async fn ra_login(
    app: AppHandle,
    active_ws: State<'_, ActiveWorkspace>,
    workspace_path: String,
    username: String,
    password: String,
    web_api_key: Option<String>,
) -> Result<RetroAchievementsStatus, String> {
    let ws = resolve_active_workspace(&active_ws, &workspace_path)?;
    allow_workspace_covers(&app, &ws);
    retroachievements::login_retroachievements(&ws, &username, &password, web_api_key.as_deref())
        .await
}

#[tauri::command]
async fn ra_logout(
    active_ws: State<'_, ActiveWorkspace>,
    workspace_path: String,
    clear_emulators: Option<bool>,
) -> Result<RetroAchievementsStatus, String> {
    let ws = resolve_active_workspace(&active_ws, &workspace_path)?;
    let clear = clear_emulators.unwrap_or(true);
    tokio::task::spawn_blocking(move || retroachievements::logout_retroachievements(&ws, clear))
        .await
        .map_err(|e| format!("Erro interno ao desconectar RetroAchievements: {}", e))?
}

#[tauri::command]
async fn save_ra_settings(
    active_ws: State<'_, ActiveWorkspace>,
    workspace_path: String,
    update: RetroAchievementsSettingsUpdate,
) -> Result<RetroAchievementsStatus, String> {
    let ws = resolve_active_workspace(&active_ws, &workspace_path)?;
    retroachievements::update_ra_settings(&ws, update).await
}

#[tauri::command]
async fn apply_ra_to_emulators(
    active_ws: State<'_, ActiveWorkspace>,
    workspace_path: String,
) -> Result<Vec<String>, String> {
    let ws = resolve_active_workspace(&active_ws, &workspace_path)?;
    tokio::task::spawn_blocking(move || {
        let cfg = retroachievements::load_ra_config(&ws);
        retroachievements::apply_ra_to_all_emulators(&ws, &cfg)
    })
    .await
    .map_err(|e| {
        format!(
            "Erro interno ao aplicar RetroAchievements nos emuladores: {}",
            e
        )
    })?
}

#[tauri::command]
async fn install_portable_retroarch(
    app: AppHandle,
    active_ws: State<'_, ActiveWorkspace>,
    workspace_path: String,
) -> Result<RetroArchStatus, String> {
    let ws = resolve_active_workspace(&active_ws, &workspace_path)?;
    let cfg = retroachievements::load_ra_config(&ws);
    retroarch::install_portable_retroarch(&app, &ws, &cfg).await
}

#[tauri::command]
async fn get_cached_achievements_summaries(
    app: AppHandle,
    active_ws: State<'_, ActiveWorkspace>,
    workspace_path: String,
) -> Result<HashMap<String, GameAchievementsSummary>, String> {
    let ws = resolve_active_workspace(&active_ws, &workspace_path)?;
    allow_workspace_covers(&app, &ws);
    tokio::task::spawn_blocking(move || retroachievements::get_all_cached_summaries(&ws))
        .await
        .map_err(|e| format!("Erro interno ao carregar conquistas em cache: {}", e))
}

#[tauri::command]
async fn sync_all_achievements(
    app: AppHandle,
    active_ws: State<'_, ActiveWorkspace>,
    workspace_path: String,
) -> Result<
    (
        RetroAchievementsStatus,
        HashMap<String, GameAchievementsSummary>,
    ),
    String,
> {
    let ws = resolve_active_workspace(&active_ws, &workspace_path)?;
    allow_workspace_covers(&app, &ws);
    retroachievements::sync_all_achievements(&ws).await
}

#[tauri::command]
async fn get_game_achievements_detail(
    app: AppHandle,
    active_ws: State<'_, ActiveWorkspace>,
    workspace_path: String,
    game_id: String,
) -> Result<Option<GameAchievementsDetail>, String> {
    let ws = resolve_active_workspace(&active_ws, &workspace_path)?;
    allow_workspace_covers(&app, &ws);
    retroachievements::get_game_achievements_detail(&ws, &game_id).await
}

#[tauri::command]
async fn get_ui_prefs(
    active_ws: State<'_, ActiveWorkspace>,
    workspace_path: String,
) -> Result<PortableUiPrefs, String> {
    let ws = resolve_active_workspace(&active_ws, &workspace_path)?;
    tokio::task::spawn_blocking(move || workspace::load_ui_prefs(&ws))
        .await
        .map_err(|e| format!("Erro interno ao ler preferências de UI: {}", e))
}

#[tauri::command]
async fn save_ui_prefs(
    active_ws: State<'_, ActiveWorkspace>,
    workspace_path: String,
    prefs: PortableUiPrefs,
) -> Result<(), String> {
    let ws = resolve_active_workspace(&active_ws, &workspace_path)?;
    tokio::task::spawn_blocking(move || workspace::save_ui_prefs(&ws, &prefs))
        .await
        .map_err(|e| format!("Erro interno ao salvar preferências de UI: {}", e))?
}

#[tauri::command]
fn open_external_url(app: AppHandle, url: String) -> AppResult<()> {
    let safe_url = validate_external_http_url(&url)?;
    app.opener()
        .open_url(&safe_url, None::<&str>)
        .map_err(|e| AppError::Message(format!("Erro ao abrir URL '{}': {}", safe_url, e)))
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    logging::init();
    log::info!("Iniciando ZeroLauncher v{}", env!("CARGO_PKG_VERSION"));
    tauri::Builder::default()
        .manage(ActiveWorkspace::default())
        .manage(EmbedManager::new())
        .manage(SunshineManager::new())
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_store::Builder::new().build())
        .plugin(tauri_plugin_opener::init())
        .on_window_event(|window, event| match event {
            WindowEvent::Resized(_) | WindowEvent::Moved(_) => {
                if let Some(mgr) = window.app_handle().try_state::<EmbedManager>() {
                    mgr.resize_active();
                }
            }
            WindowEvent::CloseRequested { .. } => {
                if let Some(mgr) = window.app_handle().try_state::<EmbedManager>() {
                    mgr.shutdown_on_app_exit();
                }
                if let Some(sun) = window.app_handle().try_state::<SunshineManager>() {
                    sun.shutdown_on_app_exit();
                }
            }
            _ => {}
        })
        .invoke_handler(tauri::generate_handler![
            detect_portable_workspace,
            validate_workspace,
            create_workspace,
            load_workspace,
            get_catalog,
            get_emulators_status,
            check_emulator_update,
            install_emulator,
            uninstall_emulator,
            reconfigure_saves,
            get_cached_games,
            scan_games,
            launch_game,
            get_active_game_session,
            stop_embedded_game,
            save_embedded_game,
            load_embedded_game,
            save_and_stop_embedded_game,
            get_game_save_info,
            get_game_addons,
            detach_embedded_game,
            toggle_embedded_fullscreen,
            focus_embedded_game,
            fetch_game_metadata,
            fetch_all_metadata,
            update_game_metadata,
            set_game_cover,
            list_connected_controllers,
            poll_controller_state,
            get_controller_config,
            save_and_apply_controller_config,
            open_emulator_gui,
            open_path_in_explorer,
            get_sunshine_status,
            install_sunshine,
            start_sunshine,
            stop_sunshine,
            save_sunshine_settings,
            sync_sunshine_apps,
            pair_sunshine_pin,
            list_sunshine_clients,
            unpair_sunshine_client,
            install_vigembus,
            get_ra_status,
            ra_login,
            ra_logout,
            save_ra_settings,
            apply_ra_to_emulators,
            install_portable_retroarch,
            get_cached_achievements_summaries,
            sync_all_achievements,
            get_game_achievements_detail,
            get_ui_prefs,
            save_ui_prefs,
            open_external_url,
        ])
        .run(tauri::generate_context!())
        .expect("erro ao executar ZeroLauncher");
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_validate_external_http_url_blocks_unsafe_schemes() {
        assert!(validate_external_http_url("https://localhost:47990").is_ok());
        assert!(validate_external_http_url("http://127.0.0.1:47990").is_ok());
        assert!(validate_external_http_url("file:///C:/Windows/System32/calc.exe").is_err());
        assert!(validate_external_http_url("javascript:alert(1)").is_err());
        assert!(validate_external_http_url("ms-msdt:/id").is_err());
        assert!(validate_external_http_url(r"\\attacker\share\payload.exe").is_err());
    }

    #[test]
    fn test_resolve_active_workspace_blocks_mismatched_path() {
        let state = ActiveWorkspace::default();
        assert!(resolve_active_workspace(&state, r"D:\Games\ZeroLauncher").is_err());

        state.set(PathBuf::from(r"D:\Games\ZeroLauncher"));
        assert!(resolve_active_workspace(&state, r"D:\Games\ZeroLauncher").is_ok());
        assert!(resolve_active_workspace(&state, "d:/games/zerolauncher/").is_ok());
        assert!(resolve_active_workspace(&state, "").is_err());
        assert!(resolve_active_workspace(&state, r"C:\Windows\System32").is_err());
    }
}
