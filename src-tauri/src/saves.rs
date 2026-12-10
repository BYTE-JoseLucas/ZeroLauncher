use crate::workspace::{console_games_dir, console_saves_dir};
use ini::Ini;
use std::fs;
use std::path::Path;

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
            let mut conf = Ini::load_from_file(&conf_path).unwrap_or_else(|_| Ini::new());
            conf.with_section(Some("Settings\\Win\\Files"))
                .set("Dir:Roms", &games_str)
                .set("Dir:SRAM", &saves_str)
                .set("Dir:Snapshots", &saves_str)
                .set("Dir:Cheats", &saves_str);
            conf.write_to_file(&conf_path)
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
