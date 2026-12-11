use crate::models::GameSaveInfo;
use crate::workspace::{console_games_dir, console_saves_dir, emulators_dir};
use chrono::Utc;
use ini::Ini;
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Serialize, Deserialize)]
struct GameSaveMetadata {
    game_id: String,
    game_title: String,
    console_id: String,
    rom_stem: String,
    saved_at: String,
    files: Vec<String>,
}

pub fn sanitize_folder_name(name: &str) -> String {
    let cleaned: String = name
        .chars()
        .map(|c| match c {
            '<' | '>' | ':' | '"' | '/' | '\\' | '|' | '?' | '*' => '_',
            _ => c,
        })
        .collect();
    let trimmed = cleaned.trim().trim_end_matches('.');
    if trimmed.is_empty() {
        "game".to_string()
    } else {
        trimmed.to_string()
    }
}

/// Returns the dedicated portable save folder for a specific game:
/// `<workspace>/<console>/saves/<rom_stem>/`
pub fn game_portable_save_dir(workspace: &Path, console_id: &str, rom_filename: &str) -> PathBuf {
    let stem = Path::new(rom_filename)
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or(rom_filename);
    console_saves_dir(workspace, console_id).join(sanitize_folder_name(stem))
}

fn emulator_save_search_dirs(workspace: &Path, console_id: &str) -> Vec<PathBuf> {
    let saves_root = console_saves_dir(workspace, console_id);
    let emu_dir = emulators_dir(workspace).join(console_id);
    match console_id {
        "snes" => vec![saves_root, emu_dir.join("Saves")],
        "ps1" => vec![
            saves_root.join("savestates"),
            saves_root.join("memcards"),
            emu_dir.join("savestates"),
            emu_dir.join("memcards"),
        ],
        "ps2" => vec![
            saves_root.join("sstates"),
            saves_root.join("memcards"),
            emu_dir.join("sstates"),
            emu_dir.join("memcards"),
        ],
        "gamecube" => vec![
            saves_root.join("StateSaves"),
            saves_root.join("GC"),
            emu_dir.join("User").join("StateSaves"),
            emu_dir.join("User").join("GC"),
        ],
        "switch" => vec![
            saves_root.join("user_save"),
            emu_dir.join("portable").join("bis").join("user").join("save"),
        ],
        _ => vec![saves_root],
    }
}

fn is_savestate_file(name_lower: &str) -> bool {
    name_lower.ends_with(".000")
        || name_lower.ends_with(".001")
        || name_lower.ends_with(".sav")
        || name_lower.ends_with(".p2s")
        || name_lower.ends_with(".s01")
        || name_lower.ends_with(".s02")
        || name_lower.ends_with(".state")
}

/// Snapshots the active emulator's save & savestate files for `rom_filename`
/// into `<workspace>/<console>/saves/<rom_stem>/` so they stay neatly grouped
/// and portable across PCs.
pub fn snapshot_game_saves(
    workspace: &Path,
    console_id: &str,
    game_id: &str,
    game_title: &str,
    rom_filename: &str,
) -> Result<GameSaveInfo, String> {
    let stem = Path::new(rom_filename)
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or(rom_filename);
    let stem_lower = stem.to_lowercase();

    let dest_dir = game_portable_save_dir(workspace, console_id, rom_filename);
    fs::create_dir_all(&dest_dir)
        .map_err(|e| format!("Erro ao criar pasta de save do jogo: {}", e))?;

    let mut copied_files: Vec<String> = Vec::new();
    let mut has_savestate = false;

    for dir in emulator_save_search_dirs(workspace, console_id) {
        if !dir.is_dir() {
            continue;
        }
        let Ok(entries) = fs::read_dir(&dir) else {
            continue;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            if !path.is_file() {
                continue;
            }
            let Some(fname) = path.file_name().and_then(|n| n.to_str()) else {
                continue;
            };
            let fname_lower = fname.to_lowercase();

            // Match files belonging to this ROM (e.g. `<rom_stem>.srm`, `<rom_stem>.000`, etc.)
            // or very recently modified savestates in PS1/PS2/GameCube savestate folders.
            let matches_rom = fname_lower.starts_with(&stem_lower);
            let is_recent_state = !matches_rom
                && matches!(console_id, "ps1" | "ps2" | "gamecube")
                && is_savestate_file(&fname_lower)
                && fs::metadata(&path)
                    .and_then(|m| m.modified())
                    .ok()
                    .and_then(|t| t.elapsed().ok())
                    .map_or(false, |age| age.as_secs() <= 15);

            if !matches_rom && !is_recent_state {
                continue;
            }

            let dst = dest_dir.join(fname);
            let should_copy = match (
                fs::metadata(&path).and_then(|m| m.modified()).ok(),
                fs::metadata(&dst).and_then(|m| m.modified()).ok(),
            ) {
                (Some(src_t), Some(dst_t)) => src_t >= dst_t,
                _ => true,
            };

            if should_copy {
                let _ = fs::copy(&path, &dst);
            }
            if is_savestate_file(&fname_lower) {
                has_savestate = true;
            }
            if !copied_files.iter().any(|f| f.eq_ignore_ascii_case(fname)) {
                copied_files.push(fname.to_string());
            }
        }
    }

    let saved_at = Utc::now().to_rfc3339();
    let meta = GameSaveMetadata {
        game_id: game_id.to_string(),
        game_title: game_title.to_string(),
        console_id: console_id.to_string(),
        rom_stem: stem.to_string(),
        saved_at: saved_at.clone(),
        files: copied_files.clone(),
    };
    if let Ok(serialized) = serde_json::to_string_pretty(&meta) {
        let _ = fs::write(dest_dir.join("save-info.json"), serialized);
    }

    Ok(GameSaveInfo {
        has_save: !copied_files.is_empty(),
        has_savestate,
        save_dir: dest_dir.to_string_lossy().to_string(),
        saved_at: Some(saved_at),
        files_count: copied_files.len(),
    })
}

/// Restores portable save files from `<workspace>/<console>/saves/<rom_stem>/`
/// back into the active emulator save directory before launching or loading state
/// (ensuring seamless cross-PC portability even when moved via cloud/USB).
pub fn restore_game_saves_to_emulator(
    workspace: &Path,
    console_id: &str,
    rom_filename: &str,
) -> Result<usize, String> {
    let src_dir = game_portable_save_dir(workspace, console_id, rom_filename);
    if !src_dir.is_dir() {
        return Ok(0);
    }

    let saves_root = console_saves_dir(workspace, console_id);
    let target_state_dir = match console_id {
        "snes" => saves_root.clone(),
        "ps1" => saves_root.join("savestates"),
        "ps2" => saves_root.join("sstates"),
        "gamecube" => saves_root.join("StateSaves"),
        _ => saves_root.clone(),
    };
    let _ = fs::create_dir_all(&target_state_dir);

    let mut restored = 0usize;
    let Ok(entries) = fs::read_dir(&src_dir) else {
        return Ok(0);
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if !path.is_file() {
            continue;
        }
        let Some(fname) = path.file_name().and_then(|n| n.to_str()) else {
            continue;
        };
        if fname.eq_ignore_ascii_case("save-info.json") {
            continue;
        }
        let dst = target_state_dir.join(fname);
        let should_copy = match (
            fs::metadata(&path).and_then(|m| m.modified()).ok(),
            fs::metadata(&dst).and_then(|m| m.modified()).ok(),
        ) {
            (Some(src_t), Some(dst_t)) => src_t > dst_t,
            (Some(_), None) => true,
            _ => false,
        };
        if should_copy && fs::copy(&path, &dst).is_ok() {
            restored += 1;
        }
    }

    Ok(restored)
}

/// Inspects whether a game currently has portable saves or save states stored in the library.
pub fn get_game_save_info(
    workspace: &Path,
    console_id: &str,
    rom_filename: &str,
) -> GameSaveInfo {
    let stem = Path::new(rom_filename)
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or(rom_filename);
    let stem_lower = stem.to_lowercase();
    let per_game_dir = game_portable_save_dir(workspace, console_id, rom_filename);

    let mut saved_at: Option<String> = None;
    let mut files_count = 0usize;
    let mut has_savestate = false;

    if per_game_dir.is_dir() {
        if let Ok(raw) = fs::read_to_string(per_game_dir.join("save-info.json")) {
            if let Ok(meta) = serde_json::from_str::<GameSaveMetadata>(&raw) {
                saved_at = Some(meta.saved_at);
            }
        }
        if let Ok(entries) = fs::read_dir(&per_game_dir) {
            for entry in entries.flatten() {
                let p = entry.path();
                if !p.is_file() {
                    continue;
                }
                let Some(fname) = p.file_name().and_then(|n| n.to_str()) else {
                    continue;
                };
                if fname.eq_ignore_ascii_case("save-info.json") {
                    continue;
                }
                files_count += 1;
                if is_savestate_file(&fname.to_lowercase()) {
                    has_savestate = true;
                }
            }
        }
    }

    // Also detect direct battery/savestate files in `<console>/saves/`
    if files_count == 0 {
        let saves_root = console_saves_dir(workspace, console_id);
        if let Ok(entries) = fs::read_dir(&saves_root) {
            for entry in entries.flatten() {
                let p = entry.path();
                if !p.is_file() {
                    continue;
                }
                let Some(fname) = p.file_name().and_then(|n| n.to_str()) else {
                    continue;
                };
                let lower = fname.to_lowercase();
                if lower.starts_with(&stem_lower) {
                    files_count += 1;
                    if is_savestate_file(&lower) {
                        has_savestate = true;
                    }
                }
            }
        }
    }

    let display_dir = if per_game_dir.is_dir() {
        per_game_dir
    } else {
        console_saves_dir(workspace, console_id)
    };

    GameSaveInfo {
        has_save: files_count > 0,
        has_savestate,
        save_dir: display_dir.to_string_lossy().to_string(),
        saved_at,
        files_count,
    }
}

/// Copies non-conflicting files from `src_dir` into `dst_dir` so existing saves
/// are never lost before replacing `src_dir` with a directory junction.
fn migrate_existing_files(src_dir: &Path, dst_dir: &Path) -> Result<(), String> {
    fs::create_dir_all(dst_dir)
        .map_err(|e| format!("Erro ao criar destino '{}': {}", dst_dir.display(), e))?;

    let entries = fs::read_dir(src_dir)
        .map_err(|e| format!("Erro ao ler '{}': {}", src_dir.display(), e))?;

    for entry in entries.flatten() {
        let src_path = entry.path();
        let dst_path = dst_dir.join(entry.file_name());
        if src_path.is_dir() {
            migrate_existing_files(&src_path, &dst_path)?;
        } else if !dst_path.exists() {
            fs::copy(&src_path, &dst_path).map_err(|e| {
                format!(
                    "Erro ao migrar save '{}' para '{}': {}",
                    src_path.display(),
                    dst_path.display(),
                    e
                )
            })?;
        }
    }
    Ok(())
}

/// Creates or repairs a Windows Directory Junction (`link_path` -> `target_path`)
/// without requiring Administrator privileges.
pub fn ensure_directory_junction(link_path: &Path, target_path: &Path) -> Result<(), String> {
    fs::create_dir_all(target_path)
        .map_err(|e| format!("Erro ao criar pasta alvo '{}': {}", target_path.display(), e))?;

    if let Some(parent) = link_path.parent() {
        fs::create_dir_all(parent).map_err(|e| {
            format!(
                "Erro ao criar pasta pai '{}': {}",
                parent.display(),
                e
            )
        })?;
    }

    #[cfg(windows)]
    {
        if junction::exists(link_path).unwrap_or(false) {
            if let Ok(existing_target) = junction::get_target(link_path) {
                let norm_existing = existing_target
                    .to_string_lossy()
                    .trim_start_matches(r"\\?\")
                    .to_lowercase();
                let norm_target = target_path
                    .to_string_lossy()
                    .trim_start_matches(r"\\?\")
                    .to_lowercase();
                if norm_existing == norm_target {
                    return Ok(());
                }
            }
            // Junction points to an old location (e.g. library was moved to another drive)
            let _ = junction::delete(link_path);
            let _ = fs::remove_dir(link_path);
        } else if link_path.is_dir() {
            // Migrate any pre-existing files safely before replacing with junction
            migrate_existing_files(link_path, target_path)?;
            fs::remove_dir_all(link_path).map_err(|e| {
                format!(
                    "Erro ao substituir diretório '{}' por junction: {}",
                    link_path.display(),
                    e
                )
            })?;
        }

        // Note: on virtual filesystems that do not support NTFS junctions (e.g. Google Drive G:),
        // fall back gracefully instead of failing emulator installation, because .ini/.cfg paths
        // are also injected directly.
        if let Err(err) = junction::create(target_path, link_path) {
            // Ensure directory exists so emulator still works with ini-injected paths
            let _ = fs::create_dir_all(link_path);
            eprintln!(
                "Aviso: não foi possível criar junction '{}' -> '{}': {} (usando redirecionamento via .ini/portable)",
                link_path.display(),
                target_path.display(),
                err
            );
        }
    }

    #[cfg(not(windows))]
    {
        let _ = link_path;
    }

    Ok(())
}

fn ensure_marker_file(path: &Path, content: &str) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    if !path.exists() {
        fs::write(path, content)
            .map_err(|e| format!("Erro ao criar '{}': {}", path.display(), e))?;
    }
    Ok(())
}

/// Applies portable mode markers, `.ini`/`.cfg` config injection, and Directory Junctions
/// so every emulator stores saves inside `<workspace>/<console>/saves/` and sees ROMs in
/// `<workspace>/<console>/games/`.
pub fn configure_emulator_saves(
    workspace: &Path,
    console_id: &str,
    emu_dir: &Path,
) -> Result<(), String> {
    let games_dir = console_games_dir(workspace, console_id);
    let saves_dir = console_saves_dir(workspace, console_id);

    fs::create_dir_all(&games_dir).map_err(|e| e.to_string())?;
    fs::create_dir_all(&saves_dir).map_err(|e| e.to_string())?;

    let games_str = games_dir.to_string_lossy().to_string();
    let saves_str = saves_dir.to_string_lossy().to_string();

    match console_id {
        "snes" => {
            let conf_path = emu_dir.join("snes9x.conf");
            let existing = fs::read_to_string(&conf_path).unwrap_or_default();
            let updated = crate::controls::upsert_ini_entries(
                &existing,
                "Settings\\Win\\Files",
                &[
                    ("Dir:Roms", games_str.clone()),
                    ("Dir:SRAM", saves_str.clone()),
                    ("Dir:Savestates", saves_str.clone()),
                    ("Dir:Snapshots", saves_str.clone()),
                    ("Dir:Cheats", saves_str.clone()),
                    ("Dir:Lock", "TRUE".to_string()),
                ],
            );
            fs::write(&conf_path, updated)
                .map_err(|e| format!("Erro ao configurar snes9x.conf: {}", e))?;

            ensure_directory_junction(&emu_dir.join("Saves"), &saves_dir)?;
        }
        "ps1" => {
            ensure_marker_file(&emu_dir.join("portable.txt"), "")?;
            fs::create_dir_all(emu_dir.join("bios")).map_err(|e| e.to_string())?;

            let memcards_target = saves_dir.join("memcards");
            let states_target = saves_dir.join("savestates");
            ensure_directory_junction(&emu_dir.join("memcards"), &memcards_target)?;
            ensure_directory_junction(&emu_dir.join("savestates"), &states_target)?;

            let ini_path = emu_dir.join("settings.ini");
            let mut conf = Ini::load_from_file(&ini_path).unwrap_or_else(|_| Ini::new());
            conf.with_section(Some("Folders"))
                .set("MemoryCards", memcards_target.to_string_lossy().as_ref())
                .set("SaveStates", states_target.to_string_lossy().as_ref())
                .set("Bios", emu_dir.join("bios").to_string_lossy().as_ref());
            conf.with_section(Some("GameList"))
                .set("Paths", &games_str);
            conf.write_to_file(&ini_path)
                .map_err(|e| format!("Erro ao configurar DuckStation settings.ini: {}", e))?;
        }
        "ps2" => {
            ensure_marker_file(&emu_dir.join("portable.ini"), "")?;
            ensure_marker_file(&emu_dir.join("portable.txt"), "")?;
            fs::create_dir_all(emu_dir.join("bios")).map_err(|e| e.to_string())?;
            fs::create_dir_all(emu_dir.join("inis")).map_err(|e| e.to_string())?;

            let memcards_target = saves_dir.join("memcards");
            let states_target = saves_dir.join("sstates");
            ensure_directory_junction(&emu_dir.join("memcards"), &memcards_target)?;
            ensure_directory_junction(&emu_dir.join("sstates"), &states_target)?;

            let ini_path = emu_dir.join("inis").join("PCSX2.ini");
            let mut conf = Ini::load_from_file(&ini_path).unwrap_or_else(|_| Ini::new());
            conf.with_section(Some("Folders"))
                .set("MemoryCards", memcards_target.to_string_lossy().as_ref())
                .set("Savestates", states_target.to_string_lossy().as_ref())
                .set("Bios", emu_dir.join("bios").to_string_lossy().as_ref());
            conf.with_section(Some("GameList"))
                .set("Paths", &games_str);
            conf.write_to_file(&ini_path)
                .map_err(|e| format!("Erro ao configurar PCSX2.ini: {}", e))?;
        }
        "gamecube" => {
            ensure_marker_file(&emu_dir.join("portable.txt"), "")?;
            let user_dir = emu_dir.join("User");
            let config_dir = user_dir.join("Config");
            fs::create_dir_all(&config_dir).map_err(|e| e.to_string())?;

            let gc_target = saves_dir.join("GC");
            let states_target = saves_dir.join("StateSaves");
            ensure_directory_junction(&user_dir.join("GC"), &gc_target)?;
            ensure_directory_junction(&user_dir.join("StateSaves"), &states_target)?;

            let ini_path = config_dir.join("Dolphin.ini");
            let mut conf = Ini::load_from_file(&ini_path).unwrap_or_else(|_| Ini::new());
            conf.with_section(Some("General"))
                .set("ISOPath0", &games_str)
                .set("ISOPaths", "1");
            conf.write_to_file(&ini_path)
                .map_err(|e| format!("Erro ao configurar Dolphin.ini: {}", e))?;
        }
        "switch" => {
            let portable_dir = emu_dir.join("portable");
            fs::create_dir_all(portable_dir.join("system")).map_err(|e| e.to_string())?;

            let user_save_target = saves_dir.join("user_save");
            let user_meta_target = saves_dir.join("user_saveMeta");
            ensure_directory_junction(
                &portable_dir.join("bis").join("user").join("save"),
                &user_save_target,
            )?;
            ensure_directory_junction(
                &portable_dir.join("bis").join("user").join("saveMeta"),
                &user_meta_target,
            )?;

            // Inject game_dirs into portable/Config.json if absent or updating
            let config_path = portable_dir.join("Config.json");
            let mut json_val: serde_json::Value = if config_path.exists() {
                fs::read_to_string(&config_path)
                    .ok()
                    .and_then(|s| serde_json::from_str(&s).ok())
                    .unwrap_or_else(|| serde_json::json!({}))
            } else {
                serde_json::json!({})
            };

            if let Some(obj) = json_val.as_object_mut() {
                let dirs = obj
                    .entry("game_dirs")
                    .or_insert_with(|| serde_json::json!([]));
                if let Some(arr) = dirs.as_array_mut() {
                    let already = arr.iter().any(|v| v.as_str() == Some(&games_str));
                    if !already {
                        arr.push(serde_json::Value::String(games_str));
                    }
                }
            }

            if let Ok(serialized) = serde_json::to_string_pretty(&json_val) {
                let _ = fs::write(&config_path, serialized);
            }
        }
        _ => {
            ensure_marker_file(&emu_dir.join("portable.txt"), "")?;
            ensure_directory_junction(&emu_dir.join("saves"), &saves_dir)?;
        }
    }

    Ok(())
}
