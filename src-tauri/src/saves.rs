use crate::models::{GameAddonItem, GameAddonsReport, GameSaveInfo};
use crate::workspace::{
    console_bios_dir, console_firmware_dir, console_games_dir, console_keys_dir, console_mods_dir,
    console_saves_dir, console_supports_mods, emulators_dir,
};
use chrono::Utc;
use ini::Ini;
use regex::Regex;
use serde::{Deserialize, Serialize};
use std::collections::HashSet;
use std::fs;
use std::path::{Path, PathBuf};
use walkdir::WalkDir;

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

fn ensure_readme_if_empty(dir: &Path, text: &str) {
    let _ = fs::create_dir_all(dir);
    let has_any = fs::read_dir(dir)
        .ok()
        .and_then(|mut it| it.next())
        .is_some();
    if !has_any {
        let _ = fs::write(dir.join("LEIA-ME.txt"), text);
    }
}

fn is_user_system_file(path: &Path) -> bool {
    if !path.is_file() {
        return false;
    }
    let Some(name) = path.file_name().and_then(|n| n.to_str()) else {
        return false;
    };
    let lower = name.to_lowercase();
    if lower.starts_with('.') || lower == "leia-me.txt" || lower == "readme.txt" || lower == "desktop.ini" || lower == "thumbs.db" {
        return false;
    }
    true
}

/// Synchronizes Switch `.keys` files (`prod.keys`, `title.keys`) bidirectionally between
/// `<workspace>/switch/keys/` and `.emulators/switch/portable/system/` (works even on
/// virtual cloud drives like Google Drive G:\ where NTFS junctions are unavailable).
pub fn sync_switch_keys(workspace: &Path) {
    let keys_dir = console_keys_dir(workspace, "switch");
    let emu_sys_dir = emulators_dir(workspace)
        .join("switch")
        .join("portable")
        .join("system");

    let _ = fs::create_dir_all(&keys_dir);
    if !emulators_dir(workspace).join("switch").is_dir() {
        return;
    }
    let _ = fs::create_dir_all(&emu_sys_dir);

    let copy_newer = |src_dir: &Path, dst_dir: &Path| {
        let Ok(entries) = fs::read_dir(src_dir) else {
            return;
        };
        for entry in entries.flatten() {
            let src = entry.path();
            if !src.is_file() {
                continue;
            }
            let Some(name) = src.file_name().and_then(|n| n.to_str()) else {
                continue;
            };
            if !name.to_lowercase().ends_with(".keys") {
                continue;
            }
            let dst = dst_dir.join(name);
            let should_copy = match (
                fs::metadata(&src).and_then(|m| m.modified()).ok(),
                fs::metadata(&dst).and_then(|m| m.modified()).ok(),
            ) {
                (Some(st), Some(dt)) => st > dt,
                (Some(_), None) => true,
                _ => false,
            };
            if should_copy {
                let _ = fs::copy(&src, &dst);
            }
        }
    };

    copy_newer(&keys_dir, &emu_sys_dir);
    copy_newer(&emu_sys_dir, &keys_dir);
}

#[derive(Debug, Default)]
pub struct ConsoleSystemFilesStatus {
    pub bios_dir: Option<String>,
    pub bios_label: Option<String>,
    pub bios_ready: bool,
    pub bios_files_count: usize,
    pub firmware_dir: Option<String>,
    pub firmware_ready: bool,
    pub firmware_files_count: usize,
    pub mods_dir: Option<String>,
    pub mods_count: usize,
}

fn mods_readme_for_console(console_id: &str) -> &'static str {
    match console_id {
        "switch" => "Pasta dedicada de Mods, DLCs e Updates do Nintendo Switch (Ryujinx).\r\n\r\n- Updates e DLCs (.nsp / .xci): coloque diretamente aqui (ou em subpastas por jogo). Esta pasta é adicionada automaticamente em 'autoload_dirs' no Ryujinx!\r\n- Mods (traduções PT-BR, 60 FPS, etc. com pastas romfs/exefs/cheats): coloque em <NomeDoJogo>/<NomeDoMod>/ ou <TitleID>/<NomeDoMod>/ e o ZeroLauncher sincroniza automaticamente para o Ryujinx.\r\n",
        "switch_eden" => "Pasta dedicada de Mods, DLCs e Updates do Nintendo Switch (Eden).\r\nColoque aqui pastas de mods (load/) ou pacotes de DLCs e Updates organizados por jogo.\r\n",
        "wiiu" => "Pasta dedicada de Graphic Packs / Mods do Wii U (Cemu).\r\n",
        "3ds" => "Pasta dedicada de Mods / Texturas do Nintendo 3DS (Azahar).\r\n",
        "gamecube" => "Pasta dedicada de Texturas HD / Mods do GameCube & Wii (Dolphin).\r\n",
        "psp" => "Pasta dedicada de Texturas HD / Mods do PSP (PPSSPP).\r\n",
        _ => "Pasta dedicada de Mods, DLCs e Updates deste emulador.\r\n",
    }
}

/// Inspects BIOS / Keys / Firmware / Mods folders and readiness for consoles.
pub fn inspect_console_system_files(
    workspace: &Path,
    console_id: &str,
    ensure_dirs: bool,
) -> ConsoleSystemFilesStatus {
    let mut status = match console_id {
        "ps1" | "ps2" | "nds" | "xbox" => {
            let bios_dir = console_bios_dir(workspace, console_id);
            if ensure_dirs {
                let note = match console_id {
                    "ps1" => "Coloque aqui seus arquivos de BIOS do PlayStation 1 (ex.: scph1001.bin, scph5501.bin).\r\nO DuckStation já está configurado para ler esta pasta automaticamente.\r\n",
                    "ps2" => "Coloque aqui seus arquivos de BIOS do PlayStation 2 (ex.: scph39001.bin).\r\nO PCSX2 já está configurado para ler esta pasta automaticamente.\r\n",
                    "nds" => "Coloque aqui opcionalmente os arquivos de BIOS/firmware do Nintendo DS (bios7.bin, bios9.bin, firmware.bin).\r\n",
                    _ => "Coloque aqui os arquivos de BIOS do Xbox Clássico (mcpx_1.0.bin, BIOS Complex e imagem de HDD).\r\n",
                };
                ensure_readme_if_empty(&bios_dir, note);
            }
            let count = fs::read_dir(&bios_dir)
                .ok()
                .map(|rd| {
                    rd.flatten()
                        .filter(|e| is_user_system_file(&e.path()))
                        .count()
                })
                .unwrap_or(0);
            ConsoleSystemFilesStatus {
                bios_dir: Some(bios_dir.to_string_lossy().to_string()),
                bios_label: Some("Pasta bios/".to_string()),
                bios_ready: count > 0,
                bios_files_count: count,
                firmware_dir: None,
                firmware_ready: true,
                firmware_files_count: 0,
                ..Default::default()
            }
        }
        "ps3" | "psvita" => {
            let fw_dir = console_firmware_dir(workspace, console_id);
            if ensure_dirs {
                let note = if console_id == "ps3" {
                    "Coloque aqui o firmware oficial do PlayStation 3 (PS3UPDAT.PUP).\r\nPara instalar: clique em 'Abrir Emulador' -> File -> Install Firmware e selecione PS3UPDAT.PUP.\r\n"
                } else {
                    "Coloque aqui os arquivos de firmware oficial do PS Vita (PSVUPDAT.PUP / PSP2UPDAT.PUP).\r\nPara instalar: clique em 'Abrir Emulador' -> File -> Install Firmware.\r\n"
                };
                ensure_readme_if_empty(&fw_dir, note);
            }
            let fw_files_count = fs::read_dir(&fw_dir)
                .ok()
                .map(|rd| {
                    rd.flatten()
                        .filter(|e| is_user_system_file(&e.path()))
                        .count()
                })
                .unwrap_or(0);
            let fw_installed = if console_id == "ps3" {
                emulators_dir(workspace)
                    .join("ps3")
                    .join("dev_flash")
                    .is_dir()
            } else {
                fw_files_count > 0
            };
            ConsoleSystemFilesStatus {
                bios_dir: None,
                bios_label: None,
                bios_ready: true,
                bios_files_count: 0,
                firmware_dir: Some(fw_dir.to_string_lossy().to_string()),
                firmware_ready: fw_installed,
                firmware_files_count: fw_files_count,
                ..Default::default()
            }
        }
        "switch" | "switch_eden" => {
            let keys_dir = console_keys_dir(workspace, console_id);
            let fw_dir = console_firmware_dir(workspace, console_id);
            let is_eden = console_id == "switch_eden";
            if ensure_dirs {
                let keys_note = if is_eden {
                    "Coloque aqui seus arquivos prod.keys (e title.keys, se possuir) para o Eden.\r\n"
                } else {
                    "Coloque aqui seus arquivos prod.keys (e title.keys, se possuir).\r\nO ZeroLauncher sincroniza automaticamente para o Ryujinx antes de abrir qualquer jogo.\r\n"
                };
                let fw_note = if is_eden {
                    "Coloque aqui o arquivo .zip do firmware do Nintendo Switch para instalar no Eden (Tools -> Install Firmware).\r\n"
                } else {
                    "Coloque aqui o arquivo .zip do firmware do Nintendo Switch.\r\nPara instalar no Ryujinx: clique em 'Abrir Emulador' no ZeroLauncher -> Tools -> Install Firmware -> Install a firmware from XCI or ZIP e selecione o arquivo desta pasta.\r\n"
                };
                ensure_readme_if_empty(&keys_dir, keys_note);
                ensure_readme_if_empty(&fw_dir, fw_note);
                if !is_eden {
                    sync_switch_keys(workspace);
                } else {
                    // Sync prod.keys into Eden's portable user/keys folder
                    let eden_keys = emulators_dir(workspace)
                        .join("switch_eden")
                        .join("user")
                        .join("keys");
                    if emulators_dir(workspace).join("switch_eden").is_dir() {
                        let _ = fs::create_dir_all(&eden_keys);
                        if let Ok(entries) = fs::read_dir(&keys_dir) {
                            for entry in entries.flatten() {
                                let p = entry.path();
                                if p.is_file()
                                    && p.file_name()
                                        .map(|n| n.to_string_lossy().to_lowercase().ends_with(".keys"))
                                        .unwrap_or(false)
                                {
                                    let _ = fs::copy(&p, eden_keys.join(entry.file_name()));
                                }
                            }
                        }
                    }
                }
            }

            let keys_count = fs::read_dir(&keys_dir)
                .ok()
                .map(|rd| {
                    rd.flatten()
                        .filter(|e| {
                            e.path().is_file()
                                && e.file_name()
                                    .to_string_lossy()
                                    .to_lowercase()
                                    .ends_with(".keys")
                        })
                        .count()
                })
                .unwrap_or(0);
            let has_prod_keys = keys_dir.join("prod.keys").is_file()
                || if is_eden {
                    emulators_dir(workspace)
                        .join("switch_eden")
                        .join("user")
                        .join("keys")
                        .join("prod.keys")
                        .is_file()
                } else {
                    emulators_dir(workspace)
                        .join("switch")
                        .join("portable")
                        .join("system")
                        .join("prod.keys")
                        .is_file()
                };

            let fw_files_count = fs::read_dir(&fw_dir)
                .ok()
                .map(|rd| {
                    rd.flatten()
                        .filter(|e| is_user_system_file(&e.path()))
                        .count()
                })
                .unwrap_or(0);

            let registered_dir = if is_eden {
                emulators_dir(workspace)
                    .join("switch_eden")
                    .join("user")
                    .join("nand")
                    .join("system")
                    .join("Contents")
                    .join("registered")
            } else {
                emulators_dir(workspace)
                    .join("switch")
                    .join("portable")
                    .join("bis")
                    .join("system")
                    .join("Contents")
                    .join("registered")
            };
            let fw_installed = fs::read_dir(&registered_dir)
                .ok()
                .map(|rd| rd.flatten().count() >= 5)
                .unwrap_or(false);

            ConsoleSystemFilesStatus {
                bios_dir: Some(keys_dir.to_string_lossy().to_string()),
                bios_label: Some("Pasta keys/".to_string()),
                bios_ready: has_prod_keys,
                bios_files_count: keys_count,
                firmware_dir: Some(fw_dir.to_string_lossy().to_string()),
                firmware_ready: fw_installed,
                firmware_files_count: fw_files_count,
                ..Default::default()
            }
        }
        _ => ConsoleSystemFilesStatus::default(),
    };

    if console_supports_mods(console_id) {
        let mods_dir = console_mods_dir(workspace, console_id);
        if ensure_dirs {
            ensure_readme_if_empty(&mods_dir, mods_readme_for_console(console_id));
        }
        let mods_count = fs::read_dir(&mods_dir)
            .ok()
            .map(|rd| {
                rd.flatten()
                    .filter(|e| {
                        let p = e.path();
                        p.is_dir() || is_user_system_file(&p)
                    })
                    .count()
            })
            .unwrap_or(0);
        status.mods_dir = Some(mods_dir.to_string_lossy().to_string());
        status.mods_count = mods_count;
    }

    status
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
            let bios_target = console_bios_dir(workspace, "ps1");
            ensure_directory_junction(&emu_dir.join("bios"), &bios_target)?;
            ensure_readme_if_empty(
                &bios_target,
                "Coloque aqui seus arquivos de BIOS do PlayStation 1 (ex.: scph1001.bin, scph5501.bin).\r\nO DuckStation já está configurado para ler esta pasta automaticamente.\r\n",
            );

            let memcards_target = saves_dir.join("memcards");
            let states_target = saves_dir.join("savestates");
            ensure_directory_junction(&emu_dir.join("memcards"), &memcards_target)?;
            ensure_directory_junction(&emu_dir.join("savestates"), &states_target)?;

            let ini_path = emu_dir.join("settings.ini");
            let mut conf = Ini::load_from_file(&ini_path).unwrap_or_else(|_| Ini::new());
            conf.with_section(Some("Folders"))
                .set("MemoryCards", memcards_target.to_string_lossy().as_ref())
                .set("SaveStates", states_target.to_string_lossy().as_ref())
                .set("Bios", bios_target.to_string_lossy().as_ref());
            conf.with_section(Some("GameList"))
                .set("Paths", &games_str);
            conf.write_to_file(&ini_path)
                .map_err(|e| format!("Erro ao configurar DuckStation settings.ini: {}", e))?;
        }
        "ps2" => {
            ensure_marker_file(&emu_dir.join("portable.ini"), "")?;
            ensure_marker_file(&emu_dir.join("portable.txt"), "")?;
            let bios_target = console_bios_dir(workspace, "ps2");
            ensure_directory_junction(&emu_dir.join("bios"), &bios_target)?;
            ensure_readme_if_empty(
                &bios_target,
                "Coloque aqui seus arquivos de BIOS do PlayStation 2 (ex.: scph39001.bin).\r\nO PCSX2 já está configurado para ler esta pasta automaticamente.\r\n",
            );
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
                .set("Bios", bios_target.to_string_lossy().as_ref());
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

            let mods_target = console_mods_dir(workspace, "gamecube");
            ensure_readme_if_empty(&mods_target, mods_readme_for_console("gamecube"));
            ensure_directory_junction(&user_dir.join("Load"), &mods_target)?;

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

            let keys_dir = console_keys_dir(workspace, "switch");
            let fw_dir = console_firmware_dir(workspace, "switch");
            let mods_dir = console_mods_dir(workspace, "switch");
            ensure_readme_if_empty(
                &keys_dir,
                "Coloque aqui seus arquivos prod.keys (e title.keys, se possuir).\r\nO ZeroLauncher sincroniza automaticamente para o Ryujinx antes de abrir qualquer jogo.\r\n",
            );
            ensure_readme_if_empty(
                &fw_dir,
                "Coloque aqui o arquivo .zip do firmware do Nintendo Switch.\r\nPara instalar no Ryujinx: clique em 'Abrir Emulador' no ZeroLauncher -> Tools -> Install Firmware -> Install a firmware from XCI or ZIP e selecione o arquivo desta pasta.\r\n",
            );
            ensure_readme_if_empty(&mods_dir, mods_readme_for_console("switch"));
            sync_switch_keys(workspace);
            sync_switch_mods(workspace);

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

            // Inject game_dirs AND autoload_dirs (switch/mods) into portable/Config.json
            let mods_str = mods_dir.to_string_lossy().to_string();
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

                let autoload = obj
                    .entry("autoload_dirs")
                    .or_insert_with(|| serde_json::json!([]));
                if let Some(arr) = autoload.as_array_mut() {
                    let already = arr
                        .iter()
                        .any(|v| v.as_str().map_or(false, |s| s.eq_ignore_ascii_case(&mods_str)));
                    if !already {
                        arr.push(serde_json::Value::String(mods_str));
                    }
                }
            }

            if let Ok(serialized) = serde_json::to_string_pretty(&json_val) {
                let _ = fs::write(&config_path, serialized);
            }
        }
        "psp" => {
            let memstick = emu_dir.join("memstick").join("PSP");
            ensure_directory_junction(&memstick.join("SAVEDATA"), &saves_dir.join("SAVEDATA"))?;
            ensure_directory_junction(
                &memstick.join("PPSSPP_STATE"),
                &saves_dir.join("PPSSPP_STATE"),
            )?;
            let mods_target = console_mods_dir(workspace, "psp");
            ensure_readme_if_empty(&mods_target, mods_readme_for_console("psp"));
            ensure_directory_junction(&memstick.join("TEXTURES"), &mods_target)?;
        }
        "gba" => {
            ensure_marker_file(&emu_dir.join("portable.ini"), "")?;
            ensure_directory_junction(&emu_dir.join("saves"), &saves_dir)?;
        }
        "nes" => {
            ensure_marker_file(&emu_dir.join("portable.txt"), "")?;
            ensure_directory_junction(&emu_dir.join("Saves"), &saves_dir)?;
            ensure_directory_junction(&emu_dir.join("SaveStates"), &saves_dir.join("SaveStates"))?;
        }
        "wiiu" => {
            fs::create_dir_all(emu_dir.join("portable")).map_err(|e| e.to_string())?;
            ensure_directory_junction(
                &emu_dir.join("portable").join("mlc01").join("usr").join("save"),
                &saves_dir,
            )?;
            let mods_target = console_mods_dir(workspace, "wiiu");
            ensure_readme_if_empty(&mods_target, mods_readme_for_console("wiiu"));
            ensure_directory_junction(
                &emu_dir.join("portable").join("graphicPacks"),
                &mods_target,
            )?;
        }
        "ps3" => {
            let fw_dir = console_firmware_dir(workspace, "ps3");
            ensure_readme_if_empty(
                &fw_dir,
                "Coloque aqui o firmware oficial do PlayStation 3 (PS3UPDAT.PUP).\r\nPara instalar: clique em 'Abrir Emulador' -> File -> Install Firmware.\r\n",
            );
            ensure_directory_junction(
                &emu_dir.join("dev_hdd0").join("home").join("00000001").join("savedata"),
                &saves_dir,
            )?;
        }
        "nds" => {
            let bios_target = console_bios_dir(workspace, "nds");
            ensure_readme_if_empty(
                &bios_target,
                "Coloque aqui opcionalmente os arquivos de BIOS/firmware do Nintendo DS (bios7.bin, bios9.bin, firmware.bin).\r\n",
            );
            ensure_directory_junction(&emu_dir.join("saves"), &saves_dir)?;
        }
        "3ds" => {
            fs::create_dir_all(emu_dir.join("user")).map_err(|e| e.to_string())?;
            ensure_directory_junction(&emu_dir.join("user").join("sdmc"), &saves_dir.join("sdmc"))?;
            let mods_target = console_mods_dir(workspace, "3ds");
            ensure_readme_if_empty(&mods_target, mods_readme_for_console("3ds"));
            ensure_directory_junction(
                &emu_dir.join("user").join("load").join("mods"),
                &mods_target,
            )?;
        }
        "switch_eden" => {
            let user_dir = emu_dir.join("user");
            fs::create_dir_all(user_dir.join("keys")).map_err(|e| e.to_string())?;
            let keys_dir = console_keys_dir(workspace, "switch_eden");
            let fw_dir = console_firmware_dir(workspace, "switch_eden");
            let mods_target = console_mods_dir(workspace, "switch_eden");
            ensure_readme_if_empty(
                &keys_dir,
                "Coloque aqui seus arquivos prod.keys (e title.keys, se possuir) para o Eden.\r\n",
            );
            ensure_readme_if_empty(
                &fw_dir,
                "Coloque aqui o arquivo .zip do firmware do Nintendo Switch para instalar no Eden.\r\n",
            );
            ensure_readme_if_empty(&mods_target, mods_readme_for_console("switch_eden"));
            let _ = inspect_console_system_files(workspace, "switch_eden", true);
            ensure_directory_junction(
                &user_dir.join("nand").join("user").join("save"),
                &saves_dir,
            )?;
            ensure_directory_junction(&user_dir.join("load"), &mods_target)?;
        }
        "xbox" => {
            let bios_target = console_bios_dir(workspace, "xbox");
            ensure_readme_if_empty(
                &bios_target,
                "Coloque aqui os arquivos de BIOS do Xbox Clássico (mcpx_1.0.bin, BIOS Complex e imagem de HDD).\r\n",
            );
            ensure_marker_file(&emu_dir.join("portable.txt"), "")?;
            ensure_directory_junction(&emu_dir.join("saves"), &saves_dir)?;
        }
        "psvita" => {
            let fw_dir = console_firmware_dir(workspace, "psvita");
            ensure_readme_if_empty(
                &fw_dir,
                "Coloque aqui os arquivos de firmware oficial do PS Vita (PSVUPDAT.PUP / PSP2UPDAT.PUP).\r\n",
            );
            ensure_directory_junction(&emu_dir.join("saves"), &saves_dir)?;
        }
        _ => {
            ensure_marker_file(&emu_dir.join("portable.txt"), "")?;
            ensure_directory_junction(&emu_dir.join("saves"), &saves_dir)?;
        }
    }

    Ok(())
}


// =============================================================================
// Dedicated Mods / DLCs / Updates Synchronization & Per-Game Inspector
// =============================================================================

fn normalize_title_tokens(raw: &str) -> Vec<String> {
    let lower = raw.to_lowercase();
    let mut cleaned = String::with_capacity(lower.len());
    for ch in lower.chars() {
        if ch.is_ascii_alphanumeric() {
            cleaned.push(ch);
        } else if ch == '\'' || ch == '’' {
            // drop apostrophes ("luigi's" -> "luigis")
        } else {
            cleaned.push(' ');
        }
    }
    cleaned
        .split_whitespace()
        .filter(|w| {
            w.len() >= 2
                && !matches!(
                    *w,
                    "the" | "of" | "and" | "for" | "base" | "update" | "dlc" | "dlcs"
                        | "mod" | "mods" | "usa" | "eur" | "jpn" | "nsp" | "xci"
                )
        })
        .map(|s| s.to_string())
        .collect()
}

fn titles_match_loose(game_title: &str, candidate: &str) -> bool {
    let g_tokens = normalize_title_tokens(game_title);
    let c_tokens = normalize_title_tokens(candidate);
    if g_tokens.is_empty() || c_tokens.is_empty() {
        return false;
    }
    let matched = g_tokens
        .iter()
        .filter(|gt| c_tokens.iter().any(|ct| ct == *gt))
        .count();
    let ratio = matched as f64 / g_tokens.len() as f64;
    // Require strong overlap on the game's distinguishing words
    ratio >= 0.75 && matched >= g_tokens.len().min(2)
}

fn is_hex_title_id(name: &str) -> bool {
    name.len() == 16 && name.chars().all(|c| c.is_ascii_hexdigit())
}

fn extract_title_id_from_text(text: &str) -> Option<String> {
    let re = Regex::new(r"(?i)\b(0100[0-9a-f]{12})\b").ok()?;
    re.captures(text)
        .and_then(|c| c.get(1))
        .map(|m| m.as_str().to_lowercase())
}

fn extract_version_tag(text: &str) -> Option<String> {
    let re = Regex::new(r"(?i)\b(v\d+(?:\.\d+)+|v\d{4,})\b").ok()?;
    re.captures(text)
        .and_then(|c| c.get(1))
        .map(|m| m.as_str().to_string())
}

fn dir_size_bytes(path: &Path) -> u64 {
    if path.is_file() {
        return fs::metadata(path).map(|m| m.len()).unwrap_or(0);
    }
    WalkDir::new(path)
        .max_depth(6)
        .into_iter()
        .filter_map(|e| e.ok())
        .filter(|e| e.file_type().is_file())
        .filter_map(|e| fs::metadata(e.path()).ok())
        .map(|m| m.len())
        .sum()
}

fn has_switch_mod_payload(dir: &Path) -> bool {
    if !dir.is_dir() {
        return false;
    }
    for sub in ["romfs", "exefs", "cheats", "atmosphere"] {
        if dir.join(sub).is_dir() {
            return true;
        }
    }
    if let Ok(entries) = fs::read_dir(dir) {
        for entry in entries.flatten() {
            let p = entry.path();
            if p.is_file() {
                if let Some(ext) = p.extension().and_then(|e| e.to_str()) {
                    if matches!(ext.to_lowercase().as_str(), "pchtxt" | "ips") {
                        return true;
                    }
                }
            }
        }
    }
    false
}

/// Reads `<portable>/games/<title_id>/gui/metadata.json` across Ryujinx portable games
/// to map known Switch TitleIDs -> official game titles.
fn load_ryujinx_title_id_map(workspace: &Path) -> Vec<(String, String)> {
    let games_meta_root = emulators_dir(workspace)
        .join("switch")
        .join("portable")
        .join("games");
    let mut out = Vec::new();
    let Ok(entries) = fs::read_dir(&games_meta_root) else {
        return out;
    };
    for entry in entries.flatten() {
        let tid_dir = entry.path();
        if !tid_dir.is_dir() {
            continue;
        }
        let Some(tid) = tid_dir.file_name().and_then(|n| n.to_str()) else {
            continue;
        };
        if !is_hex_title_id(tid) {
            continue;
        }
        let meta_path = tid_dir.join("gui").join("metadata.json");
        if let Ok(raw) = fs::read_to_string(&meta_path) {
            if let Ok(json) = serde_json::from_str::<serde_json::Value>(&raw) {
                if let Some(title) = json.get("title").and_then(|t| t.as_str()) {
                    out.push((tid.to_lowercase(), title.to_string()));
                }
            }
        }
    }
    out
}

fn resolve_switch_title_id(
    workspace: &Path,
    game_title: &str,
    rom_filename: &str,
    rom_full_path: &str,
) -> Option<String> {
    if let Some(tid) = extract_title_id_from_text(rom_filename) {
        return Some(tid);
    }

    let tid_map = load_ryujinx_title_id_map(workspace);
    for (tid, meta_title) in &tid_map {
        if titles_match_loose(game_title, meta_title) {
            return Some(tid.clone());
        }
    }

    // Fallback: match rom_full_path inside Ryujinx updates.json / dlc.json
    let games_meta_root = emulators_dir(workspace)
        .join("switch")
        .join("portable")
        .join("games");
    let rom_lower = rom_full_path.to_lowercase();
    if let Ok(entries) = fs::read_dir(&games_meta_root) {
        for entry in entries.flatten() {
            let tid_dir = entry.path();
            let Some(tid) = tid_dir.file_name().and_then(|n| n.to_str()) else {
                continue;
            };
            if !is_hex_title_id(tid) {
                continue;
            }
            for fname in ["updates.json", "dlc.json"] {
                if let Ok(raw) = fs::read_to_string(tid_dir.join(fname)) {
                    if raw.to_lowercase().contains(&rom_lower) {
                        return Some(tid.to_lowercase());
                    }
                }
            }
        }
    }

    None
}

fn copy_dir_newer(src: &Path, dst: &Path) {
    let _ = fs::create_dir_all(dst);
    let Ok(entries) = fs::read_dir(src) else {
        return;
    };
    for entry in entries.flatten() {
        let sp = entry.path();
        let dp = dst.join(entry.file_name());
        if sp.is_dir() {
            copy_dir_newer(&sp, &dp);
        } else if sp.is_file() {
            let should_copy = match (
                fs::metadata(&sp).and_then(|m| m.modified()).ok(),
                fs::metadata(&dp).and_then(|m| m.modified()).ok(),
            ) {
                (Some(st), Some(dt)) => st > dt,
                (Some(_), None) => true,
                _ => false,
            };
            if should_copy {
                let _ = fs::copy(&sp, &dp);
            }
        }
    }
}

/// Synchronizes Switch mod folders from `<workspace>/switch/mods/` into
/// `.emulators/switch/portable/mods/contents/<TitleID>/<ModName>/` so Ryujinx loads
/// them automatically even on virtual cloud drives (Google Drive G:\) without NTFS junctions.
/// Supports both `<mods>/<TitleID>/<ModName>/` AND `<mods>/<GameName>/<ModName>/`.
pub fn sync_switch_mods(workspace: &Path) {
    let mods_root = console_mods_dir(workspace, "switch");
    let emu_root = emulators_dir(workspace).join("switch");
    if !mods_root.is_dir() || !emu_root.is_dir() {
        return;
    }

    let ryu_contents = emu_root.join("portable").join("mods").join("contents");
    let _ = fs::create_dir_all(&ryu_contents);

    let tid_map = load_ryujinx_title_id_map(workspace);

    let Ok(top_entries) = fs::read_dir(&mods_root) else {
        return;
    };
    for entry in top_entries.flatten() {
        let p = entry.path();
        if !p.is_dir() {
            continue;
        }
        let Some(folder_name) = p.file_name().and_then(|n| n.to_str()) else {
            continue;
        };

        // Case A: `<mods>/contents/<TitleID>/<ModName>/`
        if folder_name.eq_ignore_ascii_case("contents") {
            if let Ok(sub_tids) = fs::read_dir(&p) {
                for tid_entry in sub_tids.flatten() {
                    let tp = tid_entry.path();
                    if tp.is_dir() {
                        if let Some(tid) = tp.file_name().and_then(|n| n.to_str()) {
                            if is_hex_title_id(tid) {
                                copy_dir_newer(&tp, &ryu_contents.join(tid.to_lowercase()));
                            }
                        }
                    }
                }
            }
            continue;
        }

        // Case B: `<mods>/<TitleID>/<ModName>/`
        let resolved_tid = if is_hex_title_id(folder_name) {
            Some(folder_name.to_lowercase())
        } else {
            // Case C: `<mods>/<GameName>/<ModName>/` matched via Ryujinx metadata.json
            tid_map
                .iter()
                .find(|(_, title)| titles_match_loose(title, folder_name))
                .map(|(tid, _)| tid.clone())
        };

        let Some(tid) = resolved_tid else {
            continue;
        };

        // Direct mod payload inside `<mods>/<GameOrTid>/romfs|exefs`
        if has_switch_mod_payload(&p) {
            let mod_folder = sanitize_folder_name(folder_name);
            copy_dir_newer(&p, &ryu_contents.join(&tid).join(mod_folder));
            continue;
        }

        // Named mod subfolders inside `<mods>/<GameOrTid>/<ModName>/`
        if let Ok(sub_entries) = fs::read_dir(&p) {
            for sub in sub_entries.flatten() {
                let sp = sub.path();
                if sp.is_dir() && has_switch_mod_payload(&sp) {
                    if let Some(mod_name) = sp.file_name().and_then(|n| n.to_str()) {
                        copy_dir_newer(&sp, &ryu_contents.join(&tid).join(mod_name));
                    }
                }
            }
        }
    }
}

fn classify_addon_file_kind(rel_or_name: &str) -> String {
    let lower = rel_or_name.to_lowercase();
    if lower.contains("dlc")
        || lower.contains("expansion")
        || lower.contains("booster")
        || lower.contains("addon")
        || lower.contains("season pass")
        || lower.contains("master trials")
        || lower.contains("champion's ballad")
    {
        "dlc".to_string()
    } else if lower.contains("update")
        || lower.contains("upd")
        || lower.contains("patch")
        || extract_version_tag(&lower).is_some()
    {
        "update".to_string()
    } else {
        "mod".to_string()
    }
}

/// Inspects all Mods, DLCs, and Updates installed or detected for a specific game.
pub fn inspect_game_addons(
    workspace: &Path,
    console_id: &str,
    game_title: &str,
    rom_filename: &str,
    rom_full_path: &str,
) -> GameAddonsReport {
    let mods_dir_path = if console_supports_mods(console_id) {
        Some(console_mods_dir(workspace, console_id))
    } else {
        None
    };

    let mut items: Vec<GameAddonItem> = Vec::new();
    let mut seen_paths: HashSet<String> = HashSet::new();
    let mut has_update_entry = false;
    let mut has_dlc_entry = false;

    let title_id = if console_id == "switch" || console_id == "switch_eden" {
        resolve_switch_title_id(workspace, game_title, rom_filename, rom_full_path)
    } else {
        None
    };

    // 1. Ryujinx active Updates, DLCs, and Mods (from portable/games/<tid>/ & portable/mods/contents/<tid>/)
    if console_id == "switch" {
        if let Some(ref tid) = title_id {
            let ryu_portable = emulators_dir(workspace).join("switch").join("portable");
            let game_cfg_dir = ryu_portable.join("games").join(tid);

            // 1a. Active Updates (updates.json)
            if let Ok(raw) = fs::read_to_string(game_cfg_dir.join("updates.json")) {
                if let Ok(json) = serde_json::from_str::<serde_json::Value>(&raw) {
                    let selected = json
                        .get("selected")
                        .and_then(|s| s.as_str())
                        .unwrap_or("");
                    if let Some(paths) = json.get("paths").and_then(|p| p.as_array()) {
                        for pval in paths {
                            let Some(pstr) = pval.as_str() else {
                                continue;
                            };
                            let p = Path::new(pstr);
                            let name = p
                                .file_name()
                                .and_then(|n| n.to_str())
                                .unwrap_or(pstr)
                                .to_string();
                            let is_sel = selected.eq_ignore_ascii_case(pstr);
                            let is_bundled = pstr.eq_ignore_ascii_case(rom_full_path);
                            seen_paths.insert(pstr.to_lowercase());
                            has_update_entry = true;
                            items.push(GameAddonItem {
                                name: if is_bundled {
                                    format!(
                                        "Update embutido ({})",
                                        extract_version_tag(&name).unwrap_or_else(|| name.clone())
                                    )
                                } else {
                                    name.clone()
                                },
                                kind: "update".to_string(),
                                status: if is_bundled {
                                    "bundled".to_string()
                                } else if is_sel {
                                    "active".to_string()
                                } else {
                                    "detected".to_string()
                                },
                                source: "Ryujinx (updates.json)".to_string(),
                                path: pstr.to_string(),
                                size_bytes: fs::metadata(p).map(|m| m.len()).unwrap_or(0),
                                version: extract_version_tag(&name),
                                enabled: is_sel,
                            });
                        }
                    }
                }
            }

            // 1b. Active DLCs (dlc.json)
            if let Ok(raw) = fs::read_to_string(game_cfg_dir.join("dlc.json")) {
                if let Ok(arr) = serde_json::from_str::<Vec<serde_json::Value>>(&raw) {
                    for entry in arr {
                        let Some(pstr) = entry.get("path").and_then(|p| p.as_str()) else {
                            continue;
                        };
                        let p = Path::new(pstr);
                        let fname = p
                            .file_name()
                            .and_then(|n| n.to_str())
                            .unwrap_or(pstr)
                            .to_string();
                        let nca_list = entry.get("dlc_nca_list").and_then(|l| l.as_array());
                        let total_dlcs = nca_list.map(|l| l.len()).unwrap_or(1);
                        let enabled_dlcs = nca_list
                            .map(|l| {
                                l.iter()
                                    .filter(|i| {
                                        i.get("is_enabled")
                                            .and_then(|b| b.as_bool())
                                            .unwrap_or(true)
                                    })
                                    .count()
                            })
                            .unwrap_or(1);
                        let is_bundled = pstr.eq_ignore_ascii_case(rom_full_path);
                        seen_paths.insert(pstr.to_lowercase());
                        has_dlc_entry = true;
                        items.push(GameAddonItem {
                            name: if is_bundled && total_dlcs > 1 {
                                format!("{} DLCs embutidas na ROM", total_dlcs)
                            } else if total_dlcs > 1 {
                                format!("{} ({} DLCs)", fname, total_dlcs)
                            } else {
                                fname.clone()
                            },
                            kind: "dlc".to_string(),
                            status: if is_bundled {
                                "bundled".to_string()
                            } else if enabled_dlcs > 0 {
                                "active".to_string()
                            } else {
                                "detected".to_string()
                            },
                            source: "Ryujinx (dlc.json)".to_string(),
                            path: pstr.to_string(),
                            size_bytes: fs::metadata(p).map(|m| m.len()).unwrap_or(0),
                            version: None,
                            enabled: enabled_dlcs > 0,
                        });
                    }
                }
            }

            // 1c. Active Mods in Ryujinx portable/mods/contents/<tid>/ and sdcard/atmosphere/contents/<tid>/
            for (mods_sub, label) in [
                (
                    ryu_portable.join("mods").join("contents").join(tid),
                    "Ryujinx (mods/contents)",
                ),
                (
                    ryu_portable
                        .join("sdcard")
                        .join("atmosphere")
                        .join("contents")
                        .join(tid),
                    "Ryujinx (atmosphere)",
                ),
            ] {
                if !mods_sub.is_dir() {
                    continue;
                }
                if has_switch_mod_payload(&mods_sub) {
                    let pstr = mods_sub.to_string_lossy().to_string();
                    seen_paths.insert(pstr.to_lowercase());
                    items.push(GameAddonItem {
                        name: format!("Mod Atmosphere ({})", tid),
                        kind: "mod".to_string(),
                        status: "active".to_string(),
                        source: label.to_string(),
                        path: pstr,
                        size_bytes: dir_size_bytes(&mods_sub),
                        version: None,
                        enabled: true,
                    });
                } else if let Ok(entries) = fs::read_dir(&mods_sub) {
                    for entry in entries.flatten() {
                        let mp = entry.path();
                        if !mp.is_dir() {
                            continue;
                        }
                        let Some(mname) = mp.file_name().and_then(|n| n.to_str()) else {
                            continue;
                        };
                        let pstr = mp.to_string_lossy().to_string();
                        seen_paths.insert(pstr.to_lowercase());
                        items.push(GameAddonItem {
                            name: mname.to_string(),
                            kind: "mod".to_string(),
                            status: "active".to_string(),
                            source: label.to_string(),
                            path: pstr,
                            size_bytes: dir_size_bytes(&mp),
                            version: extract_version_tag(mname),
                            enabled: true,
                        });
                    }
                }
            }
        }
    }

    // 2. Scan dedicated `<console>/mods/` folder (and `<workspace>/switch/games/Updates e DLCs/` if present)
    let mut scan_roots: Vec<(PathBuf, &str, &str)> = Vec::new();
    if let Some(ref mdir) = mods_dir_path {
        if mdir.is_dir() {
            let status_tag = if console_id == "switch" {
                "autoload"
            } else {
                "active"
            };
            scan_roots.push((mdir.clone(), "Pasta mods/", status_tag));
        }
    }
    if console_id == "switch" {
        let legacy_addons = console_games_dir(workspace, "switch").join("Updates e DLCs");
        if legacy_addons.is_dir() {
            scan_roots.push((legacy_addons, "switch/games/Updates e DLCs", "detected"));
        }
    }

    for (root, source_label, status_tag) in scan_roots {
        for entry in WalkDir::new(&root)
            .min_depth(1)
            .max_depth(4)
            .into_iter()
            .filter_map(|e| e.ok())
        {
            let p = entry.path();
            let pstr = p.to_string_lossy().to_string();
            let p_lower = pstr.to_lowercase();
            if seen_paths.contains(&p_lower) {
                continue;
            }
            let rel = p
                .strip_prefix(&root)
                .unwrap_or(p)
                .to_string_lossy()
                .to_string();

            let matches_tid = title_id
                .as_deref()
                .map_or(false, |tid| rel.to_lowercase().contains(tid));
            let matches_title = titles_match_loose(game_title, &rel);

            if !matches_tid && !matches_title {
                continue;
            }

            if p.is_dir() && has_switch_mod_payload(p) {
                let mname = p
                    .file_name()
                    .and_then(|n| n.to_str())
                    .unwrap_or(&rel)
                    .to_string();
                // Avoid duplicating mod already mirrored in Ryujinx portable/mods/contents
                if items
                    .iter()
                    .any(|it| it.kind == "mod" && it.name.eq_ignore_ascii_case(&mname))
                {
                    continue;
                }
                seen_paths.insert(p_lower);
                items.push(GameAddonItem {
                    name: mname.clone(),
                    kind: "mod".to_string(),
                    status: status_tag.to_string(),
                    source: source_label.to_string(),
                    path: pstr,
                    size_bytes: dir_size_bytes(p),
                    version: extract_version_tag(&mname),
                    enabled: status_tag != "detected",
                });
            } else if p.is_file() && is_user_system_file(p) {
                let ext = p
                    .extension()
                    .and_then(|e| e.to_str())
                    .map(|e| e.to_lowercase())
                    .unwrap_or_default();
                let is_pkg = matches!(
                    ext.as_str(),
                    "nsp" | "xci" | "nsz" | "xcz" | "pkg" | "cia" | "pchtxt" | "ips" | "zip"
                );
                if !is_pkg {
                    continue;
                }
                let fname = p
                    .file_name()
                    .and_then(|n| n.to_str())
                    .unwrap_or(&rel)
                    .to_string();
                let kind = if matches!(ext.as_str(), "pchtxt" | "ips") {
                    "mod".to_string()
                } else {
                    classify_addon_file_kind(&rel)
                };
                if kind == "update" {
                    has_update_entry = true;
                } else if kind == "dlc" {
                    has_dlc_entry = true;
                }
                seen_paths.insert(p_lower);
                items.push(GameAddonItem {
                    name: fname.clone(),
                    kind,
                    status: status_tag.to_string(),
                    source: source_label.to_string(),
                    path: pstr,
                    size_bytes: fs::metadata(p).map(|m| m.len()).unwrap_or(0),
                    version: extract_version_tag(&fname),
                    enabled: status_tag != "detected",
                });
            }
        }
    }

    // 3. Detect bundled Updates/DLCs inside combined ROM filenames if not already reported
    let fname_lower = rom_filename.to_lowercase();
    if !has_update_entry && fname_lower.contains("+ update") {
        items.push(GameAddonItem {
            name: format!(
                "Update embutido ({})",
                extract_version_tag(rom_filename).unwrap_or_else(|| "Incluso".to_string())
            ),
            kind: "update".to_string(),
            status: "bundled".to_string(),
            source: "Embutido na ROM".to_string(),
            path: rom_full_path.to_string(),
            size_bytes: 0,
            version: extract_version_tag(rom_filename),
            enabled: true,
        });
    }
    if !has_dlc_entry && (fname_lower.contains("+ dlc") || Regex::new(r"(?i)\+\s*\d+\s*dlcs?").map_or(false, |r| r.is_match(rom_filename))) {
        items.push(GameAddonItem {
            name: "DLCs embutidas na ROM".to_string(),
            kind: "dlc".to_string(),
            status: "bundled".to_string(),
            source: "Embutido na ROM".to_string(),
            path: rom_full_path.to_string(),
            size_bytes: 0,
            version: None,
            enabled: true,
        });
    }

    // Sort: Updates -> DLCs -> Mods, then alphabetically
    items.sort_by(|a, b| {
        let rank = |k: &str| match k {
            "update" => 0,
            "dlc" => 1,
            _ => 2,
        };
        rank(&a.kind)
            .cmp(&rank(&b.kind))
            .then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase()))
    });

    GameAddonsReport {
        console_id: console_id.to_string(),
        mods_dir: mods_dir_path.map(|p| p.to_string_lossy().to_string()),
        title_id,
        items,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_switch_addons_detection() {
        let tmp = std::env::temp_dir().join(format!(
            "zl_test_addons_{}",
            Utc::now().timestamp_nanos_opt().unwrap_or(0)
        ));
        let tid = "01007ef00011e000";
        let ryu_game = tmp
            .join(".emulators")
            .join("switch")
            .join("portable")
            .join("games")
            .join(tid);
        fs::create_dir_all(ryu_game.join("gui")).unwrap();
        fs::write(
            ryu_game.join("gui").join("metadata.json"),
            r#"{"title": "The Legend of Zelda: Breath of the Wild"}"#,
        )
        .unwrap();

        let mods_dir = tmp
            .join("switch")
            .join("mods")
            .join("The Legend of Zelda - Breath of the Wild");
        fs::create_dir_all(mods_dir.join("Traducao PT-BR").join("romfs")).unwrap();
        fs::write(
            mods_dir.join("The Legend of Zelda - Breath of the Wild - Update v1.6.0.nsp"),
            b"fake-update",
        )
        .unwrap();
        fs::write(
            mods_dir.join("The Legend of Zelda - Breath of the Wild - DLC - The Master Trials.nsp"),
            b"fake-dlc",
        )
        .unwrap();

        sync_switch_mods(&tmp);
        assert!(tmp
            .join(".emulators")
            .join("switch")
            .join("portable")
            .join("mods")
            .join("contents")
            .join(tid)
            .join("Traducao PT-BR")
            .join("romfs")
            .is_dir());

        let report = inspect_game_addons(
            &tmp,
            "switch",
            "The Legend of Zelda - Breath of the Wild",
            "The Legend of Zelda - Breath of the Wild - Base [v0].nsp",
            "switch/games/The Legend of Zelda - Breath of the Wild - Base [v0].nsp",
        );

        assert_eq!(report.title_id.as_deref(), Some(tid));
        assert!(report.items.iter().any(|i| i.kind == "update"));
        assert!(report.items.iter().any(|i| i.kind == "dlc"));
        assert!(report
            .items
            .iter()
            .any(|i| i.kind == "mod" && i.name == "Traducao PT-BR"));

        let _ = fs::remove_dir_all(&tmp);
    }
}
