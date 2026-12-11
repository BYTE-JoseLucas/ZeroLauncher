mod catalog;
mod controls;
mod downloader;
mod embed;
mod metadata;
mod models;
mod saves;
mod scanner;
mod workspace;

use embed::EmbedManager;
use models::{
    ActiveGameSession, Catalog, ConnectedController, ControllerConfig, ControllerLiveState,
    EmulatorStatus, GameAddonsReport, GameEntry, GameSaveInfo, InstalledEmulatorInfo,
    MetadataSettings, ReleaseCheckResult, ScanResult, UpdateGamePayload, WorkspaceStatus,
};
use std::path::{Path, PathBuf};
use tauri::{AppHandle, Manager, State, WindowEvent};

fn allow_workspace_covers(app: &AppHandle, ws: &Path) {
    let dir = workspace::covers_dir(ws);
    let _ = app.asset_protocol_scope().allow_directory(&dir, true);
}

#[tauri::command]
fn validate_workspace(app: AppHandle, workspace_path: String) -> Result<WorkspaceStatus, String> {
    let ws = PathBuf::from(&workspace_path);
    allow_workspace_covers(&app, &ws);
    workspace::validate_workspace(&workspace_path)
}

#[tauri::command]
fn create_workspace(app: AppHandle, workspace_path: String) -> Result<WorkspaceStatus, String> {
    let res = workspace::create_workspace(&workspace_path);
    let ws = PathBuf::from(&workspace_path);
    allow_workspace_covers(&app, &ws);
    res
}

#[tauri::command]
fn load_workspace(app: AppHandle, workspace_path: String) -> Result<WorkspaceStatus, String> {
    let res = workspace::load_workspace(&workspace_path);
    let ws = PathBuf::from(&workspace_path);
    allow_workspace_covers(&app, &ws);
    res
}

#[tauri::command]
async fn get_catalog(catalog_url: Option<String>) -> Result<Catalog, String> {
    catalog::load_catalog(catalog_url.as_deref()).await
}

#[tauri::command]
async fn get_emulators_status(
    workspace_path: String,
    catalog_url: Option<String>,
) -> Result<Vec<EmulatorStatus>, String> {
    let ws = PathBuf::from(&workspace_path);
    let cat = catalog::load_catalog(catalog_url.as_deref()).await?;
    let manifest = workspace::load_manifest(&ws).ok();
    let cache = workspace::load_library_cache(&ws).ok();

    let mut list = Vec::with_capacity(cat.emulators.len());
    for entry in cat.emulators {
        let emu_dir = workspace::emulators_dir(&ws).join(&entry.id);
        let exe_path = downloader::find_emulator_executable(&emu_dir, &entry);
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
            installed_version: manifest_info
                .map(|i| i.version.clone())
                .or_else(|| if installed { Some("local".to_string()) } else { None }),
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

    Ok(list)
}

#[tauri::command]
async fn check_emulator_update(
    workspace_path: String,
    emulator_id: String,
    catalog_url: Option<String>,
    github_token: Option<String>,
) -> Result<ReleaseCheckResult, String> {
    let ws = PathBuf::from(&workspace_path);
    let cat = catalog::load_catalog(catalog_url.as_deref()).await?;
    let entry = catalog::find_emulator_entry(&cat, &emulator_id)?;
    let installed_ver = workspace::load_manifest(&ws)
        .ok()
        .and_then(|m| m.installed_emulators.get(&emulator_id).map(|i| i.version.clone()));

    Ok(downloader::check_emulator_update(
        entry,
        installed_ver.as_deref(),
        github_token.as_deref(),
    )
    .await)
}

#[tauri::command]
async fn install_emulator(
    app: AppHandle,
    workspace_path: String,
    emulator_id: String,
    catalog_url: Option<String>,
    github_token: Option<String>,
) -> Result<InstalledEmulatorInfo, String> {
    let ws = PathBuf::from(&workspace_path);
    let cat = catalog::load_catalog(catalog_url.as_deref()).await?;
    let entry = catalog::find_emulator_entry(&cat, &emulator_id)?;
    downloader::install_or_update_emulator(&app, &ws, entry, github_token.as_deref()).await
}

#[tauri::command]
fn reconfigure_saves(workspace_path: String, emulator_id: String) -> Result<(), String> {
    let ws = PathBuf::from(&workspace_path);
    let emu_dir = workspace::emulators_dir(&ws).join(&emulator_id);
    if !emu_dir.is_dir() {
        return Err("Pasta do emulador não encontrada.".to_string());
    }
    workspace::ensure_console_directories(&ws, &emulator_id)?;
    saves::configure_emulator_saves(&ws, &emulator_id, &emu_dir)
}

#[tauri::command]
fn get_cached_games(app: AppHandle, workspace_path: String) -> Result<Vec<GameEntry>, String> {
    let ws = PathBuf::from(&workspace_path);
    allow_workspace_covers(&app, &ws);
    let cache = workspace::load_library_cache(&ws)?;
    Ok(cache.games)
}

#[tauri::command]
async fn scan_games(
    app: AppHandle,
    workspace_path: String,
    catalog_url: Option<String>,
) -> Result<ScanResult, String> {
    let ws = PathBuf::from(&workspace_path);
    allow_workspace_covers(&app, &ws);
    let cat = catalog::load_catalog(catalog_url.as_deref()).await?;
    scanner::scan_workspace_games(&ws, &cat)
}

#[tauri::command]
async fn launch_game(
    app: AppHandle,
    embed_mgr: State<'_, EmbedManager>,
    workspace_path: String,
    game_id: String,
    console_id: String,
    catalog_url: Option<String>,
    embed: Option<bool>,
    top_bar_height: Option<f64>,
) -> Result<Option<ActiveGameSession>, String> {
    let ws = PathBuf::from(&workspace_path);
    let cat = catalog::load_catalog(catalog_url.as_deref()).await?;
    let entry = catalog::find_emulator_entry(&cat, &console_id)?;
    let (child, game) = downloader::launch_game_process(&ws, &game_id, entry)?;

    if embed.unwrap_or(true) {
        let session = embed_mgr.start_embedded_session(
            &app,
            child,
            ws,
            game.rom_filename,
            game.id,
            game.title,
            game.console_id,
            entry.name.clone(),
            top_bar_height.unwrap_or(48.0),
        )?;
        Ok(Some(session))
    } else {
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
async fn save_embedded_game(
    embed_mgr: State<'_, EmbedManager>,
) -> Result<GameSaveInfo, String> {
    embed_mgr.save_active_game()
}

#[tauri::command]
async fn load_embedded_game(embed_mgr: State<'_, EmbedManager>) -> Result<String, String> {
    embed_mgr.load_active_game()
}

#[tauri::command]
async fn save_and_stop_embedded_game(
    app: AppHandle,
    embed_mgr: State<'_, EmbedManager>,
) -> Result<GameSaveInfo, String> {
    embed_mgr.save_and_stop_active(&app)
}

#[tauri::command]
fn get_game_save_info(
    workspace_path: String,
    console_id: String,
    rom_filename: String,
) -> GameSaveInfo {
    let ws = PathBuf::from(&workspace_path);
    saves::get_game_save_info(&ws, &console_id, &rom_filename)
}

#[tauri::command]
fn get_game_addons(
    workspace_path: String,
    console_id: String,
    game_title: String,
    rom_filename: String,
    rom_full_path: String,
) -> Result<GameAddonsReport, String> {
    let ws = PathBuf::from(&workspace_path);
    if console_id == "switch" {
        saves::sync_switch_mods(&ws);
    }
    Ok(saves::inspect_game_addons(
        &ws,
        &console_id,
        &game_title,
        &rom_filename,
        &rom_full_path,
    ))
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
    workspace_path: String,
    game_id: String,
    settings: MetadataSettings,
) -> Result<GameEntry, String> {
    let ws = PathBuf::from(&workspace_path);
    allow_workspace_covers(&app, &ws);
    let cat = catalog::load_catalog(Some(&settings.catalog_url)).await?;
    metadata::fetch_metadata_for_game(&ws, &cat, &game_id, &settings).await
}

#[tauri::command]
async fn fetch_all_metadata(
    app: AppHandle,
    workspace_path: String,
    settings: MetadataSettings,
    only_missing: bool,
) -> Result<Vec<GameEntry>, String> {
    let ws = PathBuf::from(&workspace_path);
    allow_workspace_covers(&app, &ws);
    let cat = catalog::load_catalog(Some(&settings.catalog_url)).await?;
    metadata::fetch_missing_metadata_batch(&app, &ws, &cat, &settings, only_missing).await
}

#[tauri::command]
fn update_game_metadata(
    workspace_path: String,
    payload: UpdateGamePayload,
) -> Result<GameEntry, String> {
    let ws = PathBuf::from(&workspace_path);
    metadata::update_game_manual(&ws, payload)
}

#[tauri::command]
fn set_game_cover(
    app: AppHandle,
    workspace_path: String,
    game_id: String,
    source_image_path: String,
) -> Result<GameEntry, String> {
    let ws = PathBuf::from(&workspace_path);
    allow_workspace_covers(&app, &ws);
    metadata::set_game_cover_from_local_file(&ws, &game_id, &source_image_path)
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
fn get_controller_config(workspace_path: String) -> ControllerConfig {
    let ws = PathBuf::from(&workspace_path);
    controls::load_controller_config(&ws)
}

#[tauri::command]
fn save_and_apply_controller_config(
    workspace_path: String,
    config: ControllerConfig,
) -> Result<Vec<String>, String> {
    let ws = PathBuf::from(&workspace_path);
    controls::save_controller_config(&ws, &config)?;
    controls::apply_controls_to_all_emulators(&ws, &config)
}

#[tauri::command]
async fn open_emulator_gui(
    workspace_path: String,
    emulator_id: String,
    catalog_url: Option<String>,
) -> Result<(), String> {
    let ws = PathBuf::from(&workspace_path);
    let cat = catalog::load_catalog(catalog_url.as_deref()).await?;
    let entry = catalog::find_emulator_entry(&cat, &emulator_id)?;
    let emu_dir = workspace::emulators_dir(&ws).join(&entry.id);
    let exe_path = downloader::find_emulator_executable(&emu_dir, entry)
        .ok_or_else(|| format!("Emulador {} não está instalado.", entry.name))?;

    // Sync keys/saves right before opening the emulator GUI (crucial for Ryujinx firmware install)
    let _ = workspace::ensure_console_directories(&ws, &entry.id);
    let _ = saves::configure_emulator_saves(&ws, &entry.id, &emu_dir);

    let mut cmd = std::process::Command::new(&exe_path);
    if let Some(parent) = exe_path.parent() {
        cmd.current_dir(parent);
    }
    cmd.spawn()
        .map_err(|e| format!("Falha ao abrir {}: {}", entry.name, e))?;
    Ok(())
}

#[tauri::command]
fn open_path_in_explorer(path: String) -> Result<(), String> {
    let target = PathBuf::from(&path);
    if !target.exists() {
        // If user clicks a managed folder before it exists on disk, create it cleanly
        if target.extension().is_none() {
            let _ = std::fs::create_dir_all(&target);
        }
    }
    if !target.exists() {
        return Err(format!("Caminho '{}' não existe.", path));
    }
    #[cfg(windows)]
    {
        if target.is_file() {
            std::process::Command::new("explorer")
                .arg(format!("/select,{}", target.display()))
                .spawn()
                .map_err(|e| format!("Erro ao abrir Explorer: {}", e))?;
        } else {
            std::process::Command::new("explorer")
                .arg(&target)
                .spawn()
                .map_err(|e| format!("Erro ao abrir Explorer: {}", e))?;
        }
    }
    Ok(())
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .manage(EmbedManager::new())
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_store::Builder::new().build())
        .plugin(tauri_plugin_fs::init())
        .plugin(tauri_plugin_shell::init())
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
            }
            _ => {}
        })
        .invoke_handler(tauri::generate_handler![
            validate_workspace,
            create_workspace,
            load_workspace,
            get_catalog,
            get_emulators_status,
            check_emulator_update,
            install_emulator,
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
        ])
        .run(tauri::generate_context!())
        .expect("erro ao executar ZeroLauncher");
}
