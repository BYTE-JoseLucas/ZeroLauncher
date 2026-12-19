use crate::catalog::load_embedded_catalog;
use crate::downloader::find_emulator_executable;
use crate::models::{
    GameEntry, InstalledEmulatorInfo, LibraryCache, LibraryManifest, PortableUiPrefs,
    WorkspaceStatus,
};
use crate::saves::configure_emulator_saves;
use chrono::Utc;
use std::collections::HashMap;
use std::fs::{self, File};
use std::io::Write;
use std::path::{Path, PathBuf};

/// Writes `content` atomically to `path` using a sibling temporary file + `sync_all` + rename,
/// with a safe swap fallback for Windows / cloud virtual filesystems (e.g. Google Drive `G:\`).
pub fn write_file_atomic(path: &Path, content: &[u8]) -> Result<(), String> {
    let parent = path
        .parent()
        .ok_or_else(|| format!("Caminho inválido sem diretório pai: '{}'", path.display()))?;
    fs::create_dir_all(parent)
        .map_err(|e| format!("Erro ao criar pasta '{}': {}", parent.display(), e))?;

    let fname = path.file_name().and_then(|n| n.to_str()).unwrap_or("file");
    let nanos = Utc::now().timestamp_nanos_opt().unwrap_or(0);
    let tmp_path = parent.join(format!(".{}.tmp.{}.{}", fname, std::process::id(), nanos));

    {
        let mut f = File::create(&tmp_path).map_err(|e| {
            format!(
                "Erro ao criar arquivo temporário '{}': {}",
                tmp_path.display(),
                e
            )
        })?;
        f.write_all(content)
            .map_err(|e| format!("Erro ao gravar '{}': {}", tmp_path.display(), e))?;
        let _ = f.sync_all();
    }

    if fs::rename(&tmp_path, path).is_ok() {
        return Ok(());
    }

    // Windows / virtual drive fallback: move existing target aside briefly, swap in tmp, then delete old
    if path.exists() {
        let prev_path = parent.join(format!(".{}.prev.{}.{}", fname, std::process::id(), nanos));
        if fs::rename(path, &prev_path).is_ok() {
            if fs::rename(&tmp_path, path).is_ok() {
                let _ = fs::remove_file(&prev_path);
                return Ok(());
            }
            let _ = fs::rename(&prev_path, path);
        }
    }

    let copy_res = fs::copy(&tmp_path, path)
        .map(|_| ())
        .map_err(|e| format!("Erro ao gravar '{}': {}", path.display(), e));
    let _ = fs::remove_file(&tmp_path);
    copy_res
}

/// Moves a corrupted JSON/config file aside to `<filename>.corrupt.<timestamp>` so
/// user data is preserved for recovery instead of crashing or being overwritten silently.
pub fn backup_corrupt_file(path: &Path) -> Option<PathBuf> {
    if !path.is_file() {
        return None;
    }
    let parent = path.parent()?;
    let fname = path.file_name()?.to_str()?;
    let backup = parent.join(format!(
        "{}.corrupt.{}",
        fname,
        Utc::now().timestamp_millis()
    ));
    if fs::rename(path, &backup).is_ok() || fs::copy(path, &backup).is_ok() {
        log::warn!(
            "Arquivo JSON corrompido movido para backup: '{}'",
            backup.file_name().and_then(|n| n.to_str()).unwrap_or("?")
        );
        Some(backup)
    } else {
        log::warn!(
            "Falha ao criar backup de arquivo JSON corrompido: '{}'",
            fname
        );
        None
    }
}

pub const MANIFEST_FILENAME: &str = "zerolauncher-library.json";
pub const EMULATORS_DIR: &str = ".emulators";
pub const TOOLS_DIR: &str = ".tools";
pub const METADATA_DIR: &str = ".metadata";
pub const COVERS_DIR: &str = "covers";
pub const CACHE_FILENAME: &str = "library-cache.json";
pub const PLAYTIME_FILENAME: &str = "playtime.json";
pub const UI_PREFS_FILENAME: &str = "ui-prefs.json";

pub fn ui_prefs_path(workspace: &Path) -> PathBuf {
    metadata_dir(workspace).join(UI_PREFS_FILENAME)
}

pub fn load_ui_prefs(workspace: &Path) -> PortableUiPrefs {
    let path = ui_prefs_path(workspace);
    let Ok(raw) = fs::read_to_string(&path) else {
        return PortableUiPrefs::default();
    };
    match serde_json::from_str::<PortableUiPrefs>(&raw) {
        Ok(prefs) => prefs,
        Err(e) => {
            log::warn!("ui-prefs.json corrompido ({}); recriando.", e);
            let _ = backup_corrupt_file(&path);
            PortableUiPrefs::default()
        }
    }
}

pub fn save_ui_prefs(workspace: &Path, prefs: &PortableUiPrefs) -> Result<(), String> {
    let path = ui_prefs_path(workspace);
    let content = serde_json::to_string_pretty(prefs)
        .map_err(|e| format!("Erro ao serializar {}: {}", UI_PREFS_FILENAME, e))?;
    write_file_atomic(&path, content.as_bytes())
}

pub fn manifest_path(workspace: &Path) -> PathBuf {
    workspace.join(MANIFEST_FILENAME)
}

/// Checks standard portable layouts relative to `exe_path` for an existing
/// `zerolauncher-library.json` manifest (same folder, `./ZeroLauncher/`, or parent folder).
pub fn find_portable_workspace_from_exe(exe_path: &Path) -> Option<PathBuf> {
    let exe_dir = exe_path.parent()?;
    let mut candidates = vec![exe_dir.to_path_buf(), exe_dir.join("ZeroLauncher")];
    if let Some(parent) = exe_dir.parent() {
        candidates.push(parent.to_path_buf());
    }
    candidates
        .into_iter()
        .find(|dir| manifest_path(dir).is_file())
}

/// Detects a portable ZeroLauncher library sitting alongside the running executable.
pub fn detect_portable_workspace() -> Option<String> {
    let exe = std::env::current_exe().ok()?;
    let found = find_portable_workspace_from_exe(&exe)?;
    Some(found.to_string_lossy().to_string())
}

pub fn emulators_dir(workspace: &Path) -> PathBuf {
    workspace.join(EMULATORS_DIR)
}

pub fn tools_dir(workspace: &Path) -> PathBuf {
    workspace.join(TOOLS_DIR)
}

pub fn sunshine_dir(workspace: &Path) -> PathBuf {
    tools_dir(workspace).join("sunshine")
}

pub fn retroarch_dir(workspace: &Path) -> PathBuf {
    tools_dir(workspace).join("retroarch")
}

pub fn metadata_dir(workspace: &Path) -> PathBuf {
    workspace.join(METADATA_DIR)
}

pub fn covers_dir(workspace: &Path) -> PathBuf {
    metadata_dir(workspace).join(COVERS_DIR)
}

pub fn ra_config_path(workspace: &Path) -> PathBuf {
    metadata_dir(workspace).join("retroachievements.json")
}

pub fn ra_cache_dir(workspace: &Path) -> PathBuf {
    metadata_dir(workspace).join("ra-cache")
}

pub fn ra_badges_dir(workspace: &Path) -> PathBuf {
    ra_cache_dir(workspace).join("badges")
}

pub fn cache_path(workspace: &Path) -> PathBuf {
    metadata_dir(workspace).join(CACHE_FILENAME)
}

pub fn playtime_path(workspace: &Path) -> PathBuf {
    metadata_dir(workspace).join(PLAYTIME_FILENAME)
}

pub fn console_dir(workspace: &Path, console_id: &str) -> PathBuf {
    workspace.join(console_id)
}

/// Validates that a `console_id` / `emulator_id` received from IPC or a remote catalog
/// is a safe single-segment identifier (`^[a-z0-9_]{1,32}$`) with zero path traversal risk.
pub fn validate_console_id(id: &str) -> Result<(), String> {
    if id.is_empty()
        || id.len() > 32
        || !id
            .chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_')
    {
        return Err(format!("Identificador de console inválido: '{}'.", id));
    }
    Ok(())
}

/// Verifies that `candidate` stays strictly within `workspace` (resolving symlinks on
/// existing ancestors and rejecting any `..` traversal components).
pub fn is_path_within_workspace(workspace: &Path, candidate: &Path) -> bool {
    use std::path::Component;

    let ws_canon = match fs::canonicalize(workspace) {
        Ok(p) => p,
        Err(_) => return false,
    };

    // Walk up candidate until we hit an existing ancestor we can canonicalize,
    // collecting trailing non-existent components and rejecting any `..`.
    let mut existing = candidate.to_path_buf();
    let mut pending_parts: Vec<std::ffi::OsString> = Vec::new();
    while !existing.exists() {
        let Some(name) = existing.file_name().map(|n| n.to_os_string()) else {
            return false;
        };
        pending_parts.push(name);
        if !existing.pop() {
            return false;
        }
    }

    for comp in candidate.components() {
        if matches!(comp, Component::ParentDir) {
            return false;
        }
    }

    let Ok(anc_canon) = fs::canonicalize(&existing) else {
        return false;
    };
    let mut reconstructed = anc_canon;
    for part in pending_parts.into_iter().rev() {
        reconstructed.push(part);
    }

    let norm_ws = ws_canon
        .to_string_lossy()
        .trim_start_matches(r"\\?\")
        .to_lowercase();
    let norm_cand = reconstructed
        .to_string_lossy()
        .trim_start_matches(r"\\?\")
        .to_lowercase();

    if norm_cand == norm_ws {
        return true;
    }
    let prefix = if norm_ws.ends_with('\\') || norm_ws.ends_with('/') {
        norm_ws
    } else {
        format!("{}\\", norm_ws)
    };
    norm_cand.starts_with(&prefix)
}

pub fn console_games_dir(workspace: &Path, console_id: &str) -> PathBuf {
    console_dir(workspace, console_id).join("games")
}

pub fn console_saves_dir(workspace: &Path, console_id: &str) -> PathBuf {
    console_dir(workspace, console_id).join("saves")
}

pub fn console_bios_dir(workspace: &Path, console_id: &str) -> PathBuf {
    console_dir(workspace, console_id).join("bios")
}

pub fn console_keys_dir(workspace: &Path, console_id: &str) -> PathBuf {
    console_dir(workspace, console_id).join("keys")
}

pub fn console_firmware_dir(workspace: &Path, console_id: &str) -> PathBuf {
    console_dir(workspace, console_id).join("firmware")
}

pub fn console_mods_dir(workspace: &Path, console_id: &str) -> PathBuf {
    console_dir(workspace, console_id).join("mods")
}

pub fn console_supports_mods(console_id: &str) -> bool {
    matches!(
        console_id,
        "switch" | "switch_eden" | "wiiu" | "3ds" | "gamecube" | "psp" | "ps3"
    )
}

/// Idempotently creates `<console>/games/`, `<console>/saves/`, and console-specific
/// system folders (`bios/` for PS1/PS2/NDS/Xbox/Mega Drive; `keys/` and `firmware/` for Switch) on demand.
/// Never overwrites existing files or saves.
pub fn ensure_console_directories(
    workspace: &Path,
    console_id: &str,
) -> Result<(PathBuf, PathBuf), String> {
    let games = console_games_dir(workspace, console_id);
    let saves = console_saves_dir(workspace, console_id);

    fs::create_dir_all(&games)
        .map_err(|e| format!("Erro ao criar pasta de jogos '{}': {}", games.display(), e))?;
    fs::create_dir_all(&saves)
        .map_err(|e| format!("Erro ao criar pasta de saves '{}': {}", saves.display(), e))?;

    match console_id {
        "ps1" | "ps2" | "nds" | "xbox" | "megadrive" => {
            let bios = console_bios_dir(workspace, console_id);
            fs::create_dir_all(&bios)
                .map_err(|e| format!("Erro ao criar pasta de BIOS '{}': {}", bios.display(), e))?;
        }
        "switch" | "switch_eden" => {
            let keys = console_keys_dir(workspace, console_id);
            let fw = console_firmware_dir(workspace, console_id);
            fs::create_dir_all(&keys)
                .map_err(|e| format!("Erro ao criar pasta de keys '{}': {}", keys.display(), e))?;
            fs::create_dir_all(&fw).map_err(|e| {
                format!("Erro ao criar pasta de firmware '{}': {}", fw.display(), e)
            })?;
        }
        "ps3" | "psvita" => {
            let fw = console_firmware_dir(workspace, console_id);
            fs::create_dir_all(&fw).map_err(|e| {
                format!("Erro ao criar pasta de firmware '{}': {}", fw.display(), e)
            })?;
        }
        _ => {}
    }

    if console_supports_mods(console_id) {
        let mods = console_mods_dir(workspace, console_id);
        fs::create_dir_all(&mods)
            .map_err(|e| format!("Erro ao criar pasta de mods '{}': {}", mods.display(), e))?;
    }

    Ok((games, saves))
}

pub fn load_manifest(workspace: &Path) -> Result<LibraryManifest, String> {
    let path = manifest_path(workspace);
    let raw = fs::read_to_string(&path)
        .map_err(|e| format!("Não foi possível ler {}: {}", path.display(), e))?;
    serde_json::from_str::<LibraryManifest>(&raw)
        .map_err(|e| format!("Arquivo {} inválido: {}", MANIFEST_FILENAME, e))
}

pub fn save_manifest(workspace: &Path, manifest: &LibraryManifest) -> Result<(), String> {
    let path = manifest_path(workspace);
    let content = serde_json::to_string_pretty(manifest)
        .map_err(|e| format!("Erro ao serializar manifesto: {}", e))?;
    write_file_atomic(&path, content.as_bytes())
        .map_err(|e| format!("Erro ao gravar {}: {}", path.display(), e))
}

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
struct PlayTimeRecord {
    title: String,
    console_id: String,
    play_time_seconds: u64,
    #[serde(default)]
    play_count: u32,
    last_played: Option<String>,
    updated_at: String,
}

fn load_playtime_map(workspace: &Path) -> HashMap<String, PlayTimeRecord> {
    fs::read_to_string(playtime_path(workspace))
        .ok()
        .and_then(|raw| serde_json::from_str::<HashMap<String, PlayTimeRecord>>(&raw).ok())
        .unwrap_or_default()
}

fn save_playtime_map(
    workspace: &Path,
    map: &HashMap<String, PlayTimeRecord>,
) -> Result<(), String> {
    let meta = metadata_dir(workspace);
    fs::create_dir_all(&meta).map_err(|e| format!("Erro ao criar .metadata: {}", e))?;
    let serialized = serde_json::to_string_pretty(map)
        .map_err(|e| format!("Erro ao serializar {}: {}", PLAYTIME_FILENAME, e))?;
    write_file_atomic(&playtime_path(workspace), serialized.as_bytes())
        .map_err(|e| format!("Erro ao gravar {}: {}", PLAYTIME_FILENAME, e))
}

/// Adds `elapsed_seconds` to a game's total play time inside both `library-cache.json`
/// and the portable `.metadata/playtime.json` ledger so opening the library folder on
/// any PC always restores every game's accumulated play time.
pub fn record_game_play_time(
    workspace: &Path,
    game_id: &str,
    elapsed_seconds: u64,
) -> Result<u64, String> {
    if elapsed_seconds == 0 {
        return Ok(0);
    }

    let now_iso = Utc::now().to_rfc3339();
    let mut cache = load_library_cache(workspace)?;
    let mut pt_map = load_playtime_map(workspace);

    let mut new_total = elapsed_seconds;
    if let Some(game) = cache.games.iter_mut().find(|g| g.id == game_id) {
        let base = pt_map
            .get(game_id)
            .map(|r| r.play_time_seconds.max(game.play_time_seconds))
            .unwrap_or(game.play_time_seconds);
        new_total = base.saturating_add(elapsed_seconds);
        game.play_time_seconds = new_total;
        game.last_played = Some(now_iso.clone());

        pt_map.insert(
            game_id.to_string(),
            PlayTimeRecord {
                title: game.title.clone(),
                console_id: game.console_id.clone(),
                play_time_seconds: new_total,
                play_count: game.play_count,
                last_played: game.last_played.clone(),
                updated_at: now_iso.clone(),
            },
        );

        cache.updated_at = now_iso;
        save_library_cache(workspace, &cache)?;
        let _ = save_playtime_map(workspace, &pt_map);
    } else if let Some(rec) = pt_map.get_mut(game_id) {
        new_total = rec.play_time_seconds.saturating_add(elapsed_seconds);
        rec.play_time_seconds = new_total;
        rec.last_played = Some(now_iso.clone());
        rec.updated_at = now_iso;
        let _ = save_playtime_map(workspace, &pt_map);
    }

    Ok(new_total)
}

pub fn hydrate_game_paths(workspace: &Path, games: &mut [GameEntry]) {
    let covers = covers_dir(workspace);
    let pt_map = load_playtime_map(workspace);
    for game in games.iter_mut() {
        let rom_abs = workspace.join(&game.rom_rel_path);
        game.rom_full_path = rom_abs.to_string_lossy().to_string();

        if let Some(ref cover_file) = game.cover_file {
            let cover_abs = covers.join(cover_file);
            if cover_abs.exists() {
                game.cover_full_path = Some(cover_abs.to_string_lossy().to_string());
            } else {
                game.cover_full_path = None;
            }
        } else {
            game.cover_full_path = None;
        }

        if let Some(rec) = pt_map.get(&game.id) {
            if rec.play_time_seconds > game.play_time_seconds {
                game.play_time_seconds = rec.play_time_seconds;
            }
            if rec.play_count > game.play_count {
                game.play_count = rec.play_count;
            }
            if game.last_played.is_none() && rec.last_played.is_some() {
                game.last_played = rec.last_played.clone();
            }
        }
    }
}

pub fn load_library_cache(workspace: &Path) -> Result<LibraryCache, String> {
    let path = cache_path(workspace);
    if !path.exists() {
        return Ok(LibraryCache {
            schema_version: 1,
            updated_at: Utc::now().to_rfc3339(),
            games: Vec::new(),
        });
    }

    let raw =
        fs::read_to_string(&path).map_err(|e| format!("Erro ao ler {}: {}", CACHE_FILENAME, e))?;
    let mut cache = match serde_json::from_str::<LibraryCache>(&raw) {
        Ok(c) => c,
        Err(e) => {
            log::warn!("library-cache.json corrompido ({}); recriando cache.", e);
            let _ = backup_corrupt_file(&path);
            LibraryCache {
                schema_version: 1,
                updated_at: Utc::now().to_rfc3339(),
                games: Vec::new(),
            }
        }
    };
    hydrate_game_paths(workspace, &mut cache.games);
    Ok(cache)
}

pub fn save_library_cache(workspace: &Path, cache: &LibraryCache) -> Result<(), String> {
    let meta = metadata_dir(workspace);
    fs::create_dir_all(&meta).map_err(|e| format!("Erro ao criar .metadata: {}", e))?;

    let path = cache_path(workspace);
    let content = serde_json::to_string_pretty(cache)
        .map_err(|e| format!("Erro ao serializar cache da biblioteca: {}", e))?;
    write_file_atomic(&path, content.as_bytes())
        .map_err(|e| format!("Erro ao gravar {}: {}", CACHE_FILENAME, e))
}

pub fn detect_existing_consoles(workspace: &Path) -> Vec<String> {
    let Ok(catalog) = load_embedded_catalog() else {
        return Vec::new();
    };

    catalog
        .emulators
        .iter()
        .filter(|emu| console_games_dir(workspace, &emu.id).is_dir())
        .map(|emu| emu.id.clone())
        .collect()
}

/// Initializes a brand new portable ZeroLauncher library at `workspace`.
/// Strictly creates only base folders (.emulators/, .metadata/, .metadata/covers/)
/// and zerolauncher-library.json. Console folders are created on demand.
pub fn create_workspace(workspace_path: &str) -> Result<WorkspaceStatus, String> {
    let workspace = PathBuf::from(workspace_path);
    fs::create_dir_all(&workspace)
        .map_err(|e| format!("Não foi possível criar a pasta da biblioteca: {}", e))?;
    fs::create_dir_all(emulators_dir(&workspace))
        .map_err(|e| format!("Erro ao criar .emulators/: {}", e))?;
    fs::create_dir_all(covers_dir(&workspace))
        .map_err(|e| format!("Erro ao criar .metadata/covers/: {}", e))?;

    let now = Utc::now().to_rfc3339();
    if manifest_path(&workspace).exists() {
        let _ = load_manifest(&workspace)?;
    } else {
        let m = LibraryManifest {
            app: "ZeroLauncher".to_string(),
            schema_version: 1,
            created_at: now.clone(),
            updated_at: now.clone(),
            installed_emulators: HashMap::new(),
        };
        save_manifest(&workspace, &m)?;
    }

    if !cache_path(&workspace).exists() {
        let cache = LibraryCache {
            schema_version: 1,
            updated_at: now,
            games: Vec::new(),
        };
        save_library_cache(&workspace, &cache)?;
    }

    validate_workspace(workspace_path)
}

/// Loads an existing ZeroLauncher library (e.g. from backup/USB/cloud drive).
/// Automatically detects installed emulators, repairs save redirection paths
/// if the folder was moved, and preserves all existing ROMs, saves, and metadata.
pub fn load_workspace(workspace_path: &str) -> Result<WorkspaceStatus, String> {
    let workspace = PathBuf::from(workspace_path);
    if !workspace.is_dir() {
        return Err(format!("A pasta '{}' não existe.", workspace.display()));
    }

    // Ensure base folders exist without touching existing contents
    fs::create_dir_all(emulators_dir(&workspace))
        .map_err(|e| format!("Erro ao garantir .emulators/: {}", e))?;
    fs::create_dir_all(covers_dir(&workspace))
        .map_err(|e| format!("Erro ao garantir .metadata/covers/: {}", e))?;

    let now = Utc::now().to_rfc3339();
    let mut manifest = if manifest_path(&workspace).exists() {
        load_manifest(&workspace)?
    } else {
        LibraryManifest {
            app: "ZeroLauncher".to_string(),
            schema_version: 1,
            created_at: now.clone(),
            updated_at: now.clone(),
            installed_emulators: HashMap::new(),
        }
    };

    // Auto-discover any emulators already present in .emulators/<id>/
    if let Ok(catalog) = load_embedded_catalog() {
        let mut changed = false;
        for emu in &catalog.emulators {
            let emu_dir = emulators_dir(&workspace).join(&emu.id);
            if emu_dir.is_dir() {
                if let Some(exe_path) = find_emulator_executable(&emu_dir, emu) {
                    let rel_exe = exe_path
                        .strip_prefix(&workspace)
                        .ok()
                        .map(|p| p.to_string_lossy().to_string());

                    // Re-apply portable save redirection in case the library was moved to a new drive
                    let _ = ensure_console_directories(&workspace, &emu.id);
                    let saves_ok = configure_emulator_saves(&workspace, &emu.id, &emu_dir).is_ok();

                    let entry = manifest
                        .installed_emulators
                        .entry(emu.id.clone())
                        .or_insert_with(|| InstalledEmulatorInfo {
                            id: emu.id.clone(),
                            version: "local".to_string(),
                            installed_at: now.clone(),
                            executable_rel_path: rel_exe.clone(),
                            saves_configured: saves_ok,
                        });
                    entry.executable_rel_path = rel_exe;
                    entry.saves_configured = saves_ok;
                    changed = true;
                }
            }
        }
        if changed || !manifest_path(&workspace).exists() {
            manifest.updated_at = Utc::now().to_rfc3339();
            save_manifest(&workspace, &manifest)?;
        }
    }

    if !cache_path(&workspace).exists() {
        let cache = LibraryCache {
            schema_version: 1,
            updated_at: Utc::now().to_rfc3339(),
            games: Vec::new(),
        };
        save_library_cache(&workspace, &cache)?;
    }

    validate_workspace(workspace_path)
}

pub fn validate_workspace(workspace_path: &str) -> Result<WorkspaceStatus, String> {
    let workspace = PathBuf::from(workspace_path);
    if !workspace.is_dir() {
        return Ok(WorkspaceStatus {
            valid: false,
            path: workspace_path.to_string(),
            manifest: None,
            existing_consoles: Vec::new(),
            game_count: 0,
            error: Some("Pasta da biblioteca não encontrada ou movida.".to_string()),
        });
    }

    if !manifest_path(&workspace).is_file() {
        return Ok(WorkspaceStatus {
            valid: false,
            path: workspace_path.to_string(),
            manifest: None,
            existing_consoles: detect_existing_consoles(&workspace),
            game_count: 0,
            error: Some(format!(
                "Arquivo identificador '{}' não encontrado nesta pasta.",
                MANIFEST_FILENAME
            )),
        });
    }

    match load_manifest(&workspace) {
        Ok(manifest) => {
            let cache = load_library_cache(&workspace).unwrap_or(LibraryCache {
                schema_version: 1,
                updated_at: Utc::now().to_rfc3339(),
                games: Vec::new(),
            });
            Ok(WorkspaceStatus {
                valid: true,
                path: workspace_path.to_string(),
                manifest: Some(manifest),
                existing_consoles: detect_existing_consoles(&workspace),
                game_count: cache.games.len(),
                error: None,
            })
        }
        Err(err) => Ok(WorkspaceStatus {
            valid: false,
            path: workspace_path.to_string(),
            manifest: None,
            existing_consoles: Vec::new(),
            game_count: 0,
            error: Some(err),
        }),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_playtime_persists_portably_across_cache_rebuild() {
        let tmp = std::env::temp_dir().join(format!(
            "zl_test_playtime_{}",
            Utc::now().timestamp_nanos_opt().unwrap_or(0)
        ));
        fs::create_dir_all(console_games_dir(&tmp, "snes")).unwrap();
        let rom_path = console_games_dir(&tmp, "snes").join("Chrono Trigger.sfc");
        fs::write(&rom_path, b"rom").unwrap();

        let game_id = crate::scanner::compute_game_id("snes", "snes/games/Chrono Trigger.sfc");
        let cache = LibraryCache {
            schema_version: 1,
            updated_at: Utc::now().to_rfc3339(),
            games: vec![GameEntry {
                id: game_id.clone(),
                console_id: "snes".to_string(),
                rom_rel_path: "snes/games/Chrono Trigger.sfc".to_string(),
                rom_full_path: rom_path.to_string_lossy().to_string(),
                rom_filename: "Chrono Trigger.sfc".to_string(),
                file_size_bytes: 3,
                clean_title: "Chrono Trigger".to_string(),
                title: "Chrono Trigger".to_string(),
                description: None,
                cover_file: None,
                cover_full_path: None,
                release_year: None,
                developer: None,
                genre: None,
                play_count: 1,
                play_time_seconds: 0,
                last_played: None,
                favorite: false,
                custom_edited: false,
                metadata_source: None,
            }],
        };
        save_library_cache(&tmp, &cache).unwrap();

        let t1 = record_game_play_time(&tmp, &game_id, 125).unwrap();
        assert_eq!(t1, 125);
        let t2 = record_game_play_time(&tmp, &game_id, 300).unwrap();
        assert_eq!(t2, 425);
        assert!(playtime_path(&tmp).is_file());

        // Simulate opening the workspace folder on another PC after rebuilding library-cache.json
        let _ = fs::remove_file(cache_path(&tmp));
        let cat = load_embedded_catalog().unwrap();
        let scanned = crate::scanner::scan_workspace_games(&tmp, &cat).unwrap();
        let restored = scanned.games.iter().find(|g| g.id == game_id).unwrap();
        assert_eq!(restored.play_time_seconds, 425);
        assert_eq!(restored.play_count, 1);

        let _ = fs::remove_dir_all(&tmp);
    }

    #[test]
    fn test_validate_console_id_rejects_traversal() {
        assert!(validate_console_id("snes").is_ok());
        assert!(validate_console_id("switch_eden").is_ok());
        assert!(validate_console_id("3ds").is_ok());
        assert!(validate_console_id("").is_err());
        assert!(validate_console_id("../etc").is_err());
        assert!(validate_console_id("a/b").is_err());
        assert!(validate_console_id("a\\b").is_err());
        assert!(validate_console_id("Switch").is_err());
        assert!(validate_console_id(".hidden").is_err());
    }

    #[test]
    fn test_is_path_within_workspace_blocks_escape() {
        let tmp = std::env::temp_dir().join(format!(
            "zl_test_scope_{}",
            Utc::now().timestamp_nanos_opt().unwrap_or(0)
        ));
        let inside_existing = tmp.join("snes").join("saves");
        fs::create_dir_all(&inside_existing).unwrap();

        assert!(is_path_within_workspace(&tmp, &tmp));
        assert!(is_path_within_workspace(&tmp, &inside_existing));
        assert!(is_path_within_workspace(
            &tmp,
            &tmp.join("switch").join("mods")
        ));
        assert!(!is_path_within_workspace(
            &tmp,
            &tmp.join("..").join("Windows")
        ));
        assert!(!is_path_within_workspace(&tmp, Path::new(r"C:\Windows")));

        let _ = fs::remove_dir_all(&tmp);
    }

    #[test]
    fn test_write_file_atomic_and_corrupt_cache_recovery() {
        let tmp = std::env::temp_dir().join(format!(
            "zl_test_atomic_{}",
            Utc::now().timestamp_nanos_opt().unwrap_or(0)
        ));
        let target = tmp.join(".metadata").join("sample.json");
        write_file_atomic(&target, br#"{"v":1}"#).unwrap();
        assert_eq!(fs::read_to_string(&target).unwrap(), r#"{"v":1}"#);
        write_file_atomic(&target, br#"{"v":2}"#).unwrap();
        assert_eq!(fs::read_to_string(&target).unwrap(), r#"{"v":2}"#);

        // Corrupt library-cache.json must be backed up and recovered without error
        let cache_file = cache_path(&tmp);
        write_file_atomic(&cache_file, b"{corrupt-json").unwrap();
        let recovered = load_library_cache(&tmp).unwrap();
        assert!(recovered.games.is_empty());
        let has_backup = fs::read_dir(metadata_dir(&tmp))
            .unwrap()
            .flatten()
            .any(|e| {
                e.file_name()
                    .to_string_lossy()
                    .starts_with("library-cache.json.corrupt.")
            });
        assert!(has_backup);

        let _ = fs::remove_dir_all(&tmp);
    }

    #[test]
    fn test_find_portable_workspace_from_exe() {
        let tmp = std::env::temp_dir().join(format!(
            "zl_test_portable_{}",
            Utc::now().timestamp_nanos_opt().unwrap_or(0)
        ));
        let exe_dir = tmp.join("app");
        let exe_path = exe_dir.join("ZeroLauncher.exe");
        fs::create_dir_all(&exe_dir).unwrap();

        // None when no manifest exists
        assert!(find_portable_workspace_from_exe(&exe_path).is_none());

        // Parent layout: <library>/app/ZeroLauncher.exe
        fs::write(manifest_path(&tmp), b"{}").unwrap();
        assert_eq!(
            find_portable_workspace_from_exe(&exe_path),
            Some(tmp.clone())
        );

        // Subfolder layout takes priority over parent: <exe_dir>/ZeroLauncher/
        let sub = exe_dir.join("ZeroLauncher");
        fs::create_dir_all(&sub).unwrap();
        fs::write(manifest_path(&sub), b"{}").unwrap();
        assert_eq!(find_portable_workspace_from_exe(&exe_path), Some(sub));

        // Same-folder layout has highest priority: <exe_dir>/
        fs::write(manifest_path(&exe_dir), b"{}").unwrap();
        assert_eq!(find_portable_workspace_from_exe(&exe_path), Some(exe_dir));

        let _ = fs::remove_dir_all(&tmp);
    }

    #[test]
    fn test_ui_prefs_roundtrip_and_corrupt_recovery() {
        let tmp = std::env::temp_dir().join(format!(
            "zl_ui_prefs_{}",
            Utc::now().timestamp_nanos_opt().unwrap_or(0)
        ));
        fs::create_dir_all(metadata_dir(&tmp)).unwrap();

        let prefs = PortableUiPrefs {
            view_mode: Some("grid".to_string()),
            list_density: Some("compact".to_string()),
            visible_columns: None,
            sidebar_collapsed: Some(true),
            sidebar_width: Some(260),
            locale: Some("pt-BR".to_string()),
        };
        save_ui_prefs(&tmp, &prefs).unwrap();
        let loaded = load_ui_prefs(&tmp);
        assert_eq!(loaded.view_mode.as_deref(), Some("grid"));
        assert_eq!(loaded.list_density.as_deref(), Some("compact"));
        assert_eq!(loaded.sidebar_collapsed, Some(true));
        assert_eq!(loaded.sidebar_width, Some(260));

        // Corrupt JSON must be backed up and recovered cleanly
        fs::write(ui_prefs_path(&tmp), b"{not-json").unwrap();
        let recovered = load_ui_prefs(&tmp);
        assert!(recovered.view_mode.is_none());
        let has_backup = fs::read_dir(metadata_dir(&tmp))
            .unwrap()
            .flatten()
            .any(|e| {
                e.file_name()
                    .to_string_lossy()
                    .starts_with("ui-prefs.json.corrupt.")
            });
        assert!(has_backup);

        let _ = fs::remove_dir_all(&tmp);
    }

    #[test]
    fn test_ensure_console_dirs_creates_megadrive_bios() {
        let tmp = std::env::temp_dir().join(format!(
            "zl_md_bios_{}",
            Utc::now().timestamp_nanos_opt().unwrap_or(0)
        ));
        let (games, saves) = ensure_console_directories(&tmp, "megadrive").unwrap();
        let bios = console_bios_dir(&tmp, "megadrive");

        assert!(games.is_dir());
        assert!(saves.is_dir());
        assert!(bios.is_dir());

        let _ = fs::remove_dir_all(&tmp);
    }
}
