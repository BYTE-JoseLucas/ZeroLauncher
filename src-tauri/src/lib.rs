mod catalog;
mod downloader;
mod metadata;
mod models;
mod saves;
mod scanner;
mod workspace;

use models::{
    Catalog, EmulatorStatus, GameEntry, InstalledEmulatorInfo, MetadataSettings,
    ReleaseCheckResult, ScanResult, UpdateGamePayload, WorkspaceStatus,
};
use std::path::PathBuf;
use tauri::AppHandle;

#[tauri::command]
fn validate_workspace(workspace_path: String) -> Result<WorkspaceStatus, String> {
    workspace::validate_workspace(&workspace_path)
}

#[tauri::command]
fn create_workspace(workspace_path: String) -> Result<WorkspaceStatus, String> {
    workspace::create_workspace(&workspace_path)
}

#[tauri::command]
fn load_workspace(workspace_path: String) -> Result<WorkspaceStatus, String> {
    workspace::load_workspace(&workspace_path)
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
            games_dir_exists: games_dir.is_dir(),
            saves_configured: manifest_info.map(|i| i.saves_configured).unwrap_or(false),
            games_count,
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
fn get_cached_games(workspace_path: String) -> Result<Vec<GameEntry>, String> {
    let ws = PathBuf::from(&workspace_path);
    let cache = workspace::load_library_cache(&ws)?;
    Ok(cache.games)
}

#[tauri::command]
async fn scan_games(
    workspace_path: String,
    catalog_url: Option<String>,
) -> Result<ScanResult, String> {
    let ws = PathBuf::from(&workspace_path);
    let cat = catalog::load_catalog(catalog_url.as_deref()).await?;
    scanner::scan_workspace_games(&ws, &cat)
}

#[tauri::command]
async fn launch_game(
    workspace_path: String,
    game_id: String,
    console_id: String,
    catalog_url: Option<String>,
) -> Result<(), String> {
    let ws = PathBuf::from(&workspace_path);
    let cat = catalog::load_catalog(catalog_url.as_deref()).await?;
    let entry = catalog::find_emulator_entry(&cat, &console_id)?;
    downloader::launch_game_process(&ws, &game_id, entry)
}

#[tauri::command]
async fn fetch_game_metadata(
    workspace_path: String,
    game_id: String,
    settings: MetadataSettings,
) -> Result<GameEntry, String> {
    let ws = PathBuf::from(&workspace_path);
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
    workspace_path: String,
    game_id: String,
    source_image_path: String,
) -> Result<GameEntry, String> {
    let ws = PathBuf::from(&workspace_path);
    metadata::set_game_cover_from_local_file(&ws, &game_id, &source_image_path)
}

#[tauri::command]
fn open_path_in_explorer(path: String) -> Result<(), String> {
    let target = PathBuf::from(&path);
    if !target.exists() {
        return Err(format!("Caminho '{}' não existe.", path));
    }
    #[cfg(windows)]
    {
        std::process::Command::new("explorer")
            .arg(&target)
            .spawn()
            .map_err(|e| format!("Erro ao abrir Explorer: {}", e))?;
    }
    Ok(())
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_store::Builder::new().build())
        .plugin(tauri_plugin_fs::init())
        .plugin(tauri_plugin_shell::init())
        .plugin(tauri_plugin_opener::init())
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
            fetch_game_metadata,
            fetch_all_metadata,
            update_game_metadata,
            set_game_cover,
            open_path_in_explorer,
        ])
        .run(tauri::generate_context!())
        .expect("erro ao executar ZeroLauncher");
}
