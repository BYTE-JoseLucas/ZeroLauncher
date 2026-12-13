use crate::models::{GameAddonItem, GameAddonsReport, GameSaveInfo};
use crate::workspace::{
    backup_corrupt_file, console_bios_dir, console_firmware_dir, console_games_dir,
    console_keys_dir, console_mods_dir, console_saves_dir, console_supports_mods, emulators_dir,
    write_file_atomic,
};
use chrono::Utc;
use ini::Ini;
use regex::Regex;
use serde::{Deserialize, Serialize};
use std::collections::HashSet;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;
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
            saves_root.join("Wii"),
            emu_dir.join("User").join("StateSaves"),
            emu_dir.join("User").join("GC"),
            emu_dir.join("User").join("Wii"),
        ],
        "switch" => vec![
            saves_root.join("user_save"),
            emu_dir
                .join("portable")
                .join("bis")
                .join("user")
                .join("save"),
        ],
        "switch_eden" => vec![
            saves_root.join("user_save"),
            emu_dir.join("user").join("nand").join("user").join("save"),
        ],
        "psp" => vec![
            saves_root.join("PPSSPP_STATE"),
            saves_root.join("SAVEDATA"),
            emu_dir.join("memstick").join("PSP").join("PPSSPP_STATE"),
            emu_dir.join("memstick").join("PSP").join("SAVEDATA"),
        ],
        "gba" => vec![saves_root, emu_dir.join("saves")],
        "nes" => vec![
            saves_root.clone(),
            saves_root.join("SaveStates"),
            emu_dir.join("Saves"),
            emu_dir.join("SaveStates"),
        ],
        "wiiu" => vec![
            saves_root.join("usr_save"),
            emu_dir
                .join("portable")
                .join("mlc01")
                .join("usr")
                .join("save"),
        ],
        "ps3" => vec![
            saves_root.join("savedata"),
            emu_dir
                .join("dev_hdd0")
                .join("home")
                .join("00000001")
                .join("savedata"),
        ],
        "nds" => vec![saves_root, emu_dir.join("saves")],
        "3ds" => vec![saves_root.join("sdmc"), emu_dir.join("user").join("sdmc")],
        "dreamcast" => vec![saves_root.join("data"), emu_dir.join("data")],
        "n64" => vec![
            saves_root.clone(),
            saves_root.join("states"),
            emu_dir.join("Save").join("Game"),
            emu_dir.join("Save").join("State"),
        ],
        "megadrive" => vec![saves_root, emu_dir.join("saves")],
        "xbox360" => vec![saves_root, emu_dir.join("content")],
        "xbox" => vec![saves_root, emu_dir.join("saves")],
        "psvita" => vec![
            saves_root.join("savedata"),
            emu_dir
                .join("data")
                .join("ux0")
                .join("user")
                .join("00")
                .join("savedata"),
        ],
        "ps4" => vec![saves_root, emu_dir.join("user").join("savedata")],
        _ => vec![saves_root],
    }
}

fn is_savestate_file(name_lower: &str) -> bool {
    let is_numbered = |prefix: &[u8; 3]| -> bool {
        name_lower.len() > 4
            && name_lower.as_bytes()[name_lower.len() - 4..name_lower.len() - 1] == *prefix
            && name_lower.as_bytes()[name_lower.len() - 1].is_ascii_digit()
    };
    name_lower.ends_with(".000")
        || name_lower.ends_with(".001")
        || name_lower.ends_with(".sav")
        || name_lower.ends_with(".p2s")
        || name_lower.ends_with(".s01")
        || name_lower.ends_with(".s02")
        || name_lower.ends_with(".state")
        || name_lower.ends_with(".mst")
        || name_lower.ends_with(".ppst")
        || is_numbered(b".ss")
        || is_numbered(b".ml")
        || is_numbered(b".st")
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
                    .is_some_and(|age| age.as_secs() <= 15);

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
        let _ = write_file_atomic(&dest_dir.join("save-info.json"), serialized.as_bytes());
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
        "snes" | "gba" | "nds" | "megadrive" | "xbox360" | "xbox" | "ps4" => saves_root.clone(),
        "ps1" => saves_root.join("savestates"),
        "ps2" => saves_root.join("sstates"),
        "gamecube" => saves_root.join("StateSaves"),
        "psp" => saves_root.join("PPSSPP_STATE"),
        "nes" => saves_root.join("SaveStates"),
        "n64" => saves_root.join("states"),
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
pub fn get_game_save_info(workspace: &Path, console_id: &str, rom_filename: &str) -> GameSaveInfo {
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
    !(lower.starts_with('.')
        || lower == "leia-me.txt"
        || lower == "readme.txt"
        || lower == "desktop.ini"
        || lower == "thumbs.db")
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
                                        .map(|n| {
                                            n.to_string_lossy().to_lowercase().ends_with(".keys")
                                        })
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

fn is_skippable_sync_file(name: &str) -> bool {
    let lower = name.to_lowercase();
    lower.starts_with('.')
        || lower == "leia-me.txt"
        || lower == "readme.txt"
        || lower == "desktop.ini"
        || lower == "thumbs.db"
        || lower.ends_with(".lock")
        || lower.ends_with(".tmp")
}

/// Recursively copies files from `src` to `dst` whenever the destination file is missing
/// or strictly older than the source file. Never deletes files or overwrites newer data.
fn sync_dir_one_way_newer(src: &Path, dst: &Path) {
    if !src.is_dir() {
        return;
    }
    let _ = fs::create_dir_all(dst);
    let Ok(entries) = fs::read_dir(src) else {
        return;
    };
    for entry in entries.flatten() {
        let Some(name_str) = entry.file_name().to_str().map(|s| s.to_string()) else {
            continue;
        };
        if is_skippable_sync_file(&name_str) {
            continue;
        }
        let sp = entry.path();
        let dp = dst.join(&name_str);
        if sp.is_dir() {
            sync_dir_one_way_newer(&sp, &dp);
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

/// Synchronizes two directories bidirectionally by copying missing or newer files in both
/// directions. Safe no-op when `a` is already an NTFS junction pointing to `b`.
pub fn sync_dir_bidirectional(a: &Path, b: &Path) {
    #[cfg(windows)]
    {
        if junction::exists(a).unwrap_or(false) {
            if let Ok(existing_target) = junction::get_target(a) {
                let norm_existing = existing_target
                    .to_string_lossy()
                    .trim_start_matches(r"\\?\")
                    .to_lowercase();
                let norm_b = b
                    .to_string_lossy()
                    .trim_start_matches(r"\\?\")
                    .to_lowercase();
                if norm_existing == norm_b {
                    return;
                }
            }
        }
    }
    let _ = fs::create_dir_all(a);
    let _ = fs::create_dir_all(b);
    sync_dir_one_way_newer(a, b);
    sync_dir_one_way_newer(b, a);
}

#[cfg(windows)]
fn filesystem_supports_junctions(parent_dir: &Path, target_path: &Path) -> bool {
    let probe = parent_dir.join(format!(
        ".zl_jprobe_{}_{}",
        std::process::id(),
        Utc::now().timestamp_nanos_opt().unwrap_or(0)
    ));
    let ok = junction::create(target_path, &probe).is_ok();
    if ok {
        let _ = junction::delete(&probe);
        let _ = fs::remove_dir(&probe);
    }
    ok
}

/// Creates or repairs a Windows Directory Junction (`link_path` -> `target_path`)
/// without requiring Administrator privileges.
/// Returns `Ok(true)` if an NTFS junction is active, or `Ok(false)` when running on a
/// filesystem that does not support junctions (e.g., Google Drive `G:\`, exFAT, FAT32),
/// in which case existing files are preserved intact and synced bidirectionally.
pub fn ensure_directory_junction(link_path: &Path, target_path: &Path) -> Result<bool, String> {
    fs::create_dir_all(target_path).map_err(|e| {
        format!(
            "Erro ao criar pasta alvo '{}': {}",
            target_path.display(),
            e
        )
    })?;

    if let Some(parent) = link_path.parent() {
        fs::create_dir_all(parent)
            .map_err(|e| format!("Erro ao criar pasta pai '{}': {}", parent.display(), e))?;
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
                    return Ok(true);
                }
            }
            // Junction points to an old location (e.g. library was moved to another drive)
            let _ = junction::delete(link_path);
            let _ = fs::remove_dir(link_path);
        }

        // Before removing any existing directory, verify the drive supports NTFS junctions.
        // On Google Drive (G:\) or exFAT, junctions fail; never destroy `link_path` there.
        let parent_dir = link_path.parent().unwrap_or(link_path);
        if !filesystem_supports_junctions(parent_dir, target_path) {
            let _ = fs::create_dir_all(link_path);
            sync_dir_bidirectional(link_path, target_path);
            return Ok(false);
        }

        if link_path.is_dir() {
            // Preserve every newer file in `target_path` before replacing with a junction
            sync_dir_one_way_newer(link_path, target_path);
            fs::remove_dir_all(link_path).map_err(|e| {
                format!(
                    "Erro ao substituir diretório '{}' por junction: {}",
                    link_path.display(),
                    e
                )
            })?;
        }

        match junction::create(target_path, link_path) {
            Ok(()) => Ok(true),
            Err(err) => {
                let _ = fs::create_dir_all(link_path);
                sync_dir_bidirectional(link_path, target_path);
                eprintln!(
                    "Aviso: não foi possível criar junction '{}' -> '{}': {} (usando sincronização bidirecional)",
                    link_path.display(),
                    target_path.display(),
                    err
                );
                Ok(false)
            }
        }
    }

    #[cfg(not(windows))]
    {
        let _ = fs::create_dir_all(link_path);
        sync_dir_bidirectional(link_path, target_path);
        Ok(false)
    }
}

/// Ensures `link_path` either points directly to `target_path` via an NTFS Directory Junction
/// or stays bidirectionally synchronized with `target_path` on non-NTFS drives (e.g. Google Drive).
fn ensure_linked_or_synced_dir(link_path: &Path, target_path: &Path) -> Result<(), String> {
    let linked = ensure_directory_junction(link_path, target_path)?;
    if !linked {
        sync_dir_bidirectional(link_path, target_path);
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

fn toml_quote(val: &str) -> String {
    let escaped = val.replace('\\', "/").replace('"', "\\\"");
    format!("\"{}\"", escaped)
}

/// Upserts key/value pairs inside a TOML file, either at the top-level (`section == None`)
/// or inside `[section]`, while preserving all comments and unrelated sections/keys.
fn upsert_toml_entries(
    existing: &str,
    section: Option<&str>,
    entries: &[(&str, String)],
) -> String {
    let mut lines: Vec<String> = existing
        .lines()
        .map(|l| l.trim_end_matches('\r').to_string())
        .collect();
    let mut pending: Vec<(&str, String)> = entries.to_vec();

    match section {
        None => {
            let mut first_section_idx = lines.len();
            for (idx, line) in lines.iter_mut().enumerate() {
                let trimmed = line.trim();
                if trimmed.starts_with('[') && trimmed.ends_with(']') {
                    first_section_idx = idx;
                    break;
                }
                if trimmed.is_empty() || trimmed.starts_with('#') {
                    continue;
                }
                if let Some((k, _)) = trimmed.split_once('=') {
                    let k_trim = k.trim();
                    if let Some(pos) = pending
                        .iter()
                        .position(|(pk, _)| pk.eq_ignore_ascii_case(k_trim))
                    {
                        let (pk, pv) = pending.remove(pos);
                        *line = format!("{} = {}", pk, pv);
                    }
                }
            }
            if !pending.is_empty() {
                let to_insert: Vec<String> = pending
                    .into_iter()
                    .map(|(k, v)| format!("{} = {}", k, v))
                    .collect();
                lines.splice(first_section_idx..first_section_idx, to_insert);
            }
        }
        Some(sec_name) => {
            let target_header = format!("[{}]", sec_name);
            let mut in_section = false;
            let mut found_section = false;
            let mut insert_idx = lines.len();

            for (idx, line) in lines.iter_mut().enumerate() {
                let trimmed = line.trim();
                if trimmed.starts_with('[') && trimmed.ends_with(']') {
                    if in_section {
                        insert_idx = idx;
                        in_section = false;
                    }
                    if trimmed.eq_ignore_ascii_case(&target_header) {
                        in_section = true;
                        found_section = true;
                        insert_idx = idx + 1;
                    }
                    continue;
                }
                if in_section {
                    insert_idx = idx + 1;
                    if trimmed.is_empty() || trimmed.starts_with('#') {
                        continue;
                    }
                    if let Some((k, _)) = trimmed.split_once('=') {
                        let k_trim = k.trim();
                        if let Some(pos) = pending
                            .iter()
                            .position(|(pk, _)| pk.eq_ignore_ascii_case(k_trim))
                        {
                            let (pk, pv) = pending.remove(pos);
                            *line = format!("{} = {}", pk, pv);
                        }
                    }
                }
            }

            if !pending.is_empty() {
                if found_section {
                    let to_insert: Vec<String> = pending
                        .into_iter()
                        .map(|(k, v)| format!("{} = {}", k, v))
                        .collect();
                    lines.splice(insert_idx..insert_idx, to_insert);
                } else {
                    if !lines.is_empty() && !lines.last().is_none_or(|l| l.trim().is_empty()) {
                        lines.push(String::new());
                    }
                    lines.push(target_header);
                    for (k, v) in pending {
                        lines.push(format!("{} = {}", k, v));
                    }
                }
            }
        }
    }

    let mut out = lines.join("\r\n");
    if !out.ends_with("\r\n") {
        out.push_str("\r\n");
    }
    out
}

/// Upserts `Saves:` and `Games:` entries inside the `Paths` block of Ares's `settings.bml`.
fn upsert_ares_bml_paths(existing: &str, saves_fwd: &str, games_fwd: &str) -> String {
    let saves_val = format!("{}/", saves_fwd.trim_end_matches('/'));
    let games_val = format!("{}/", games_fwd.trim_end_matches('/'));

    let mut lines: Vec<String> = existing
        .lines()
        .map(|l| l.trim_end_matches('\r').to_string())
        .collect();
    let mut found_paths = false;
    let mut in_paths = false;
    let mut insert_idx = lines.len();
    let mut set_saves = false;
    let mut set_games = false;

    for (idx, line) in lines.iter_mut().enumerate() {
        let is_top_level = !line.is_empty() && !line.starts_with(' ') && !line.starts_with('\t');
        if is_top_level {
            if in_paths {
                insert_idx = idx;
                in_paths = false;
            }
            if line.trim() == "Paths" {
                found_paths = true;
                in_paths = true;
                insert_idx = idx + 1;
            }
            continue;
        }
        if in_paths {
            insert_idx = idx + 1;
            let trimmed = line.trim();
            if trimmed.starts_with("Saves:") {
                *line = format!("  Saves: {}", saves_val);
                set_saves = true;
            } else if trimmed.starts_with("Games:") {
                *line = format!("  Games: {}", games_val);
                set_games = true;
            }
        }
    }

    if found_paths {
        let mut to_insert = Vec::new();
        if !set_saves {
            to_insert.push(format!("  Saves: {}", saves_val));
        }
        if !set_games {
            to_insert.push(format!("  Games: {}", games_val));
        }
        if !to_insert.is_empty() {
            lines.splice(insert_idx..insert_idx, to_insert);
        }
    } else {
        if !lines.is_empty() && !lines.last().is_none_or(|l| l.trim().is_empty()) {
            lines.push(String::new());
        }
        lines.push("Paths".to_string());
        lines.push(format!("  Saves: {}", saves_val));
        lines.push(format!("  Games: {}", games_val));
    }

    let mut out = lines.join("\n");
    if !out.ends_with('\n') {
        out.push('\n');
    }
    out
}

/// Upserts a top-level YAML key (e.g. `pref-path` in Vita3K `config.yml`).
fn upsert_yaml_key(existing: &str, key: &str, value: &str) -> String {
    let prefix = format!("{}:", key);
    let formatted = format!(
        "{}: \"{}\"",
        key,
        value.replace('\\', "/").replace('"', "\\\"")
    );
    let mut lines: Vec<String> = existing
        .lines()
        .map(|l| l.trim_end_matches('\r').to_string())
        .collect();
    let mut replaced = false;
    for line in &mut lines {
        if !line.starts_with(' ')
            && !line.starts_with('\t')
            && line.trim_start().starts_with(&prefix)
        {
            *line = formatted.clone();
            replaced = true;
            break;
        }
    }
    if !replaced {
        lines.push(formatted);
    }
    let mut out = lines.join("\n");
    if !out.ends_with('\n') {
        out.push('\n');
    }
    out
}

fn xml_escape(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
}

/// Ensures Cemu `portable/settings.xml` includes `games_path` inside `<GamePaths>`,
/// pruning dead stale `wiiu/games` entries left behind when the library changes drive letters.
fn upsert_cemu_settings_xml_game_path(existing: &str, games_path: &str) -> String {
    let escaped = xml_escape(games_path);
    let entry_tag = format!("<Entry>{}</Entry>", escaped);
    if existing.trim().is_empty() {
        return format!(
            "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\r\n<content>\r\n    <GamePaths>\r\n        {}\r\n    </GamePaths>\r\n</content>\r\n",
            entry_tag
        );
    }

    // Prune stale `<Entry>...wiiu/games</Entry>` lines whose directory no longer exists
    let cleaned_lines: Vec<&str> = existing
        .lines()
        .filter(|line| {
            let trimmed = line.trim();
            if let (Some(start), Some(end)) = (trimmed.find("<Entry>"), trimmed.find("</Entry>")) {
                let inner = &trimmed[start + 7..end];
                let norm = inner.replace('\\', "/").to_lowercase();
                if norm.ends_with("/wiiu/games") && !Path::new(inner).exists() {
                    return false;
                }
            }
            true
        })
        .collect();
    let cleaned = cleaned_lines.join("\r\n");

    if cleaned.to_lowercase().contains(&entry_tag.to_lowercase()) {
        return cleaned;
    }
    if let Some(pos) = cleaned.find("</GamePaths>") {
        let mut out = String::with_capacity(cleaned.len() + entry_tag.len() + 16);
        out.push_str(&cleaned[..pos]);
        out.push_str("    ");
        out.push_str(&entry_tag);
        out.push_str("\r\n    ");
        out.push_str(&cleaned[pos..]);
        return out;
    }
    if let Some(pos) = cleaned.rfind("</content>") {
        let mut out = String::with_capacity(cleaned.len() + entry_tag.len() + 64);
        out.push_str(&cleaned[..pos]);
        out.push_str("    <GamePaths>\r\n        ");
        out.push_str(&entry_tag);
        out.push_str("\r\n    </GamePaths>\r\n");
        out.push_str(&cleaned[pos..]);
        return out;
    }
    cleaned
}

/// Moves stray battery/savestate files accidentally written inside `<console>/games/`
/// cleanly into `<console>/saves/`, preserving whichever version is newer.
fn migrate_stray_saves_from_games(
    games_dir: &Path,
    saves_dir: &Path,
    exts: &[&str],
    numbered_prefix: Option<&[u8; 3]>,
) {
    let _ = fs::create_dir_all(saves_dir);
    let Ok(entries) = fs::read_dir(games_dir) else {
        return;
    };
    for entry in entries.flatten() {
        let src = entry.path();
        if !src.is_file() {
            continue;
        }
        let Some(fname) = src.file_name().and_then(|n| n.to_str()) else {
            continue;
        };
        let lower = fname.to_lowercase();
        let matches_ext = exts.iter().any(|ext| lower.ends_with(ext));
        let matches_numbered = numbered_prefix.is_some_and(|pref| {
            lower.len() > 4
                && lower.as_bytes()[lower.len() - 4..lower.len() - 1] == *pref
                && lower.as_bytes()[lower.len() - 1].is_ascii_digit()
        });
        if !matches_ext && !matches_numbered {
            continue;
        }
        let dst = saves_dir.join(fname);
        let should_copy = match (
            fs::metadata(&src).and_then(|m| m.modified()).ok(),
            fs::metadata(&dst).and_then(|m| m.modified()).ok(),
        ) {
            (Some(st), Some(dt)) => st >= dt,
            (Some(_), None) => true,
            _ => false,
        };
        if should_copy {
            if fs::copy(&src, &dst).is_ok() {
                let _ = fs::remove_file(&src);
            }
        } else {
            let _ = fs::remove_file(&src);
        }
    }
}

fn find_first_file_matching(dir: &Path, predicate: impl Fn(&str) -> bool) -> Option<PathBuf> {
    let entries = fs::read_dir(dir).ok()?;
    for entry in entries.flatten() {
        let p = entry.path();
        if !p.is_file() {
            continue;
        }
        if let Some(name) = p.file_name().and_then(|n| n.to_str()) {
            let lower = name.to_lowercase();
            if !is_skippable_sync_file(&lower) && predicate(&lower) {
                return Some(p);
            }
        }
    }
    None
}

/// Synchronizes `.keys` files bidirectionally for Eden (`switch_eden/keys/` <-> `.emulators/switch_eden/user/keys/`).
pub fn sync_eden_keys(workspace: &Path) {
    let keys_dir = console_keys_dir(workspace, "switch_eden");
    let emu_root = emulators_dir(workspace).join("switch_eden");
    if !emu_root.is_dir() {
        return;
    }
    let eden_keys = emu_root.join("user").join("keys");
    let _ = fs::create_dir_all(&keys_dir);
    let _ = fs::create_dir_all(&eden_keys);

    let copy_keys = |src_dir: &Path, dst_dir: &Path| {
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

    copy_keys(&keys_dir, &eden_keys);
    copy_keys(&eden_keys, &keys_dir);
}

/// Applies portable mode markers, native config injection, Directory Junctions, and
/// bidirectional sync fallback (for Google Drive / non-NTFS drives) across all 20 emulators
/// so every emulator stores saves inside `<workspace>/<console>/saves/`, loads ROMs from
/// `<workspace>/<console>/games/`, and respects `bios/`, `keys/`, `firmware/`, and `mods/`.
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
    let games_fwd = games_str.replace('\\', "/");
    let saves_fwd = saves_str.replace('\\', "/");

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
            write_file_atomic(&conf_path, updated.as_bytes())
                .map_err(|e| format!("Erro ao configurar snes9x.conf: {}", e))?;

            ensure_linked_or_synced_dir(&emu_dir.join("Saves"), &saves_dir)?;
        }
        "ps1" => {
            ensure_marker_file(&emu_dir.join("portable.txt"), "")?;
            let bios_target = console_bios_dir(workspace, "ps1");
            ensure_linked_or_synced_dir(&emu_dir.join("bios"), &bios_target)?;
            ensure_readme_if_empty(
                &bios_target,
                "Coloque aqui seus arquivos de BIOS do PlayStation 1 (ex.: scph1001.bin, scph5501.bin).\r\nO DuckStation já está configurado para ler esta pasta automaticamente.\r\n",
            );

            let memcards_target = saves_dir.join("memcards");
            let states_target = saves_dir.join("savestates");
            ensure_linked_or_synced_dir(&emu_dir.join("memcards"), &memcards_target)?;
            ensure_linked_or_synced_dir(&emu_dir.join("savestates"), &states_target)?;

            let ini_path = emu_dir.join("settings.ini");
            let mut conf = Ini::load_from_file(&ini_path).unwrap_or_else(|_| Ini::new());
            conf.with_section(Some("Folders"))
                .set("MemoryCards", memcards_target.to_string_lossy().as_ref())
                .set("SaveStates", states_target.to_string_lossy().as_ref())
                .set("Bios", bios_target.to_string_lossy().as_ref());
            conf.with_section(Some("GameList")).set("Paths", &games_str);
            conf.write_to_file(&ini_path)
                .map_err(|e| format!("Erro ao configurar DuckStation settings.ini: {}", e))?;
        }
        "ps2" => {
            ensure_marker_file(&emu_dir.join("portable.ini"), "")?;
            ensure_marker_file(&emu_dir.join("portable.txt"), "")?;
            let bios_target = console_bios_dir(workspace, "ps2");
            ensure_linked_or_synced_dir(&emu_dir.join("bios"), &bios_target)?;
            ensure_readme_if_empty(
                &bios_target,
                "Coloque aqui seus arquivos de BIOS do PlayStation 2 (ex.: scph39001.bin).\r\nO PCSX2 já está configurado para ler esta pasta automaticamente.\r\n",
            );
            fs::create_dir_all(emu_dir.join("inis")).map_err(|e| e.to_string())?;

            let memcards_target = saves_dir.join("memcards");
            let states_target = saves_dir.join("sstates");
            ensure_linked_or_synced_dir(&emu_dir.join("memcards"), &memcards_target)?;
            ensure_linked_or_synced_dir(&emu_dir.join("sstates"), &states_target)?;

            let ini_path = emu_dir.join("inis").join("PCSX2.ini");
            let mut conf = Ini::load_from_file(&ini_path).unwrap_or_else(|_| Ini::new());
            conf.with_section(Some("Folders"))
                .set("MemoryCards", memcards_target.to_string_lossy().as_ref())
                .set("Savestates", states_target.to_string_lossy().as_ref())
                .set("Bios", bios_target.to_string_lossy().as_ref());
            conf.with_section(Some("GameList")).set("Paths", &games_str);
            conf.write_to_file(&ini_path)
                .map_err(|e| format!("Erro ao configurar PCSX2.ini: {}", e))?;
        }
        "gamecube" => {
            ensure_marker_file(&emu_dir.join("portable.txt"), "")?;
            let user_dir = emu_dir.join("User");
            let config_dir = user_dir.join("Config");
            fs::create_dir_all(&config_dir).map_err(|e| e.to_string())?;

            let gc_target = saves_dir.join("GC");
            let wii_target = saves_dir.join("Wii");
            let states_target = saves_dir.join("StateSaves");
            ensure_linked_or_synced_dir(&user_dir.join("GC"), &gc_target)?;
            ensure_linked_or_synced_dir(&user_dir.join("Wii"), &wii_target)?;
            ensure_linked_or_synced_dir(&user_dir.join("StateSaves"), &states_target)?;

            let mods_target = console_mods_dir(workspace, "gamecube");
            ensure_readme_if_empty(&mods_target, mods_readme_for_console("gamecube"));
            ensure_linked_or_synced_dir(&user_dir.join("Load"), &mods_target)?;

            let ini_path = config_dir.join("Dolphin.ini");
            let mut conf = Ini::load_from_file(&ini_path).unwrap_or_else(|_| Ini::new());
            conf.with_section(Some("General"))
                .set("ISOPath0", &games_str)
                .set("ISOPaths", "1");
            conf.with_section(Some("Core"))
                .set(
                    "MemcardAPath",
                    gc_target
                        .join("MemoryCardA.USA.raw")
                        .to_string_lossy()
                        .as_ref(),
                )
                .set(
                    "MemcardBPath",
                    gc_target
                        .join("MemoryCardB.USA.raw")
                        .to_string_lossy()
                        .as_ref(),
                )
                .set("GCIPathOverride", gc_target.to_string_lossy().as_ref());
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
            ensure_linked_or_synced_dir(
                &portable_dir.join("bis").join("user").join("save"),
                &user_save_target,
            )?;
            ensure_linked_or_synced_dir(
                &portable_dir.join("bis").join("user").join("saveMeta"),
                &user_meta_target,
            )?;

            // Inject game_dirs AND autoload_dirs (switch/mods) into portable/Config.json
            let mods_str = mods_dir.to_string_lossy().to_string();
            let config_path = portable_dir.join("Config.json");
            let mut json_val: serde_json::Value = if config_path.exists() {
                match fs::read_to_string(&config_path)
                    .ok()
                    .and_then(|s| serde_json::from_str(&s).ok())
                {
                    Some(v) => v,
                    None => {
                        let _ = backup_corrupt_file(&config_path);
                        serde_json::json!({})
                    }
                }
            } else {
                serde_json::json!({})
            };

            if let Some(obj) = json_val.as_object_mut() {
                let dirs = obj
                    .entry("game_dirs")
                    .or_insert_with(|| serde_json::json!([]));
                if let Some(arr) = dirs.as_array_mut() {
                    // Prune dead `switch/games` paths from previous drive letters
                    arr.retain(|v| {
                        v.as_str().is_none_or(|p| {
                            let norm = p.replace('\\', "/").to_lowercase();
                            !(norm.ends_with("/switch/games") && !Path::new(p).exists())
                        })
                    });
                    let already = arr.iter().any(|v| {
                        v.as_str()
                            .is_some_and(|s| s.eq_ignore_ascii_case(&games_str))
                    });
                    if !already {
                        arr.push(serde_json::Value::String(games_str.clone()));
                    }
                }

                let autoload = obj
                    .entry("autoload_dirs")
                    .or_insert_with(|| serde_json::json!([]));
                if let Some(arr) = autoload.as_array_mut() {
                    arr.retain(|v| {
                        v.as_str().is_none_or(|p| {
                            let norm = p.replace('\\', "/").to_lowercase();
                            !(norm.ends_with("/switch/mods") && !Path::new(p).exists())
                        })
                    });
                    let already = arr.iter().any(|v| {
                        v.as_str()
                            .is_some_and(|s| s.eq_ignore_ascii_case(&mods_str))
                    });
                    if !already {
                        arr.push(serde_json::Value::String(mods_str));
                    }
                }

                // Optimize Ryujinx for ZeroLauncher & cloud drives (G:\):
                // - Hide the debug console window so it doesn't cover the game or confuse window embedding
                // - Disable FS integrity checks (massive speedup when reading multi-GB NSP/XCI over Google Drive)
                // - Disable exit confirmation modal so ZeroLauncher can close cleanly
                // - Ensure Switch VSync is enabled (prevents boot/loading stalls in titles like Animal Crossing)
                obj.insert("show_console".to_string(), serde_json::Value::Bool(false));
                obj.insert(
                    "enable_fs_integrity_checks".to_string(),
                    serde_json::Value::Bool(false),
                );
                obj.insert(
                    "show_confirm_exit".to_string(),
                    serde_json::Value::Bool(false),
                );
                if obj.get("enable_vsync").and_then(|v| v.as_bool()) == Some(false) {
                    obj.insert("enable_vsync".to_string(), serde_json::Value::Bool(true));
                    obj.insert("vsync_mode".to_string(), serde_json::json!(1));
                }
            }

            if let Ok(serialized) = serde_json::to_string_pretty(&json_val) {
                let _ = write_file_atomic(&config_path, serialized.as_bytes());
            }
        }
        "psp" => {
            let memstick = emu_dir.join("memstick").join("PSP");
            let system_dir = memstick.join("SYSTEM");
            fs::create_dir_all(&system_dir).map_err(|e| e.to_string())?;
            ensure_linked_or_synced_dir(&memstick.join("SAVEDATA"), &saves_dir.join("SAVEDATA"))?;
            ensure_linked_or_synced_dir(
                &memstick.join("PPSSPP_STATE"),
                &saves_dir.join("PPSSPP_STATE"),
            )?;
            let mods_target = console_mods_dir(workspace, "psp");
            ensure_readme_if_empty(&mods_target, mods_readme_for_console("psp"));
            ensure_linked_or_synced_dir(&memstick.join("TEXTURES"), &mods_target)?;

            let ini_path = system_dir.join("ppsspp.ini");
            let existing = fs::read_to_string(&ini_path).unwrap_or_default();
            let updated = crate::controls::upsert_ini_entries(
                &existing,
                "General",
                &[("CurrentDirectory", games_fwd.clone())],
            );
            fs::write(&ini_path, updated)
                .map_err(|e| format!("Erro ao configurar ppsspp.ini: {}", e))?;
        }
        "gba" => {
            ensure_marker_file(&emu_dir.join("portable.ini"), "")?;
            ensure_linked_or_synced_dir(&emu_dir.join("saves"), &saves_dir)?;

            // Force mGBA Qt to store battery saves (.sav), savestates (.ss0-.ss9), and cheats
            // inside `<workspace>/gba/saves/` instead of next to the ROM in `gba/games/`.
            let ini_path = emu_dir.join("config.ini");
            let mut conf = Ini::load_from_file(&ini_path).unwrap_or_else(|_| Ini::new());
            conf.with_section(Some("ports.qt"))
                .set("savegameSameDir", "0")
                .set("savegamePath", &saves_fwd)
                .set("savestateSameDir", "0")
                .set("savestatePath", &saves_fwd)
                .set("cheatsSameDir", "0")
                .set("cheatsPath", &saves_fwd)
                .set("lastDirectory", &games_fwd);
            conf.write_to_file(&ini_path)
                .map_err(|e| format!("Erro ao configurar mGBA config.ini: {}", e))?;

            migrate_stray_saves_from_games(&games_dir, &saves_dir, &[".sav", ".srm"], Some(b".ss"));
        }
        "nes" => {
            // Mesen 2 enables portable mode when `settings.json` exists next to `Mesen.exe`
            // (it does NOT use portable.txt). Configure native folder overrides directly.
            let states_dir = saves_dir.join("SaveStates");
            fs::create_dir_all(&states_dir).map_err(|e| e.to_string())?;
            ensure_linked_or_synced_dir(&emu_dir.join("Saves"), &saves_dir)?;
            ensure_linked_or_synced_dir(&emu_dir.join("SaveStates"), &states_dir)?;

            let settings_path = emu_dir.join("settings.json");
            let mut json_val: serde_json::Value = if settings_path.exists() {
                fs::read_to_string(&settings_path)
                    .ok()
                    .and_then(|s| serde_json::from_str(&s).ok())
                    .unwrap_or_else(|| serde_json::json!({}))
            } else {
                serde_json::json!({})
            };
            if let Some(root) = json_val.as_object_mut() {
                let prefs = root
                    .entry("Preferences")
                    .or_insert_with(|| serde_json::json!({}));
                if let Some(p) = prefs.as_object_mut() {
                    p.insert(
                        "OverrideSaveDataFolder".to_string(),
                        serde_json::Value::Bool(true),
                    );
                    p.insert(
                        "SaveDataFolder".to_string(),
                        serde_json::Value::String(saves_str.clone()),
                    );
                    p.insert(
                        "OverrideSaveStateFolder".to_string(),
                        serde_json::Value::Bool(true),
                    );
                    p.insert(
                        "SaveStateFolder".to_string(),
                        serde_json::Value::String(states_dir.to_string_lossy().to_string()),
                    );
                    p.insert(
                        "OverrideGameFolder".to_string(),
                        serde_json::Value::Bool(true),
                    );
                    p.insert(
                        "GameFolder".to_string(),
                        serde_json::Value::String(games_str.clone()),
                    );
                }
            }
            if let Ok(serialized) = serde_json::to_string_pretty(&json_val) {
                write_file_atomic(&settings_path, serialized.as_bytes())
                    .map_err(|e| format!("Erro ao configurar Mesen settings.json: {}", e))?;
            }
        }
        "wiiu" => {
            let portable_dir = emu_dir.join("portable");
            fs::create_dir_all(&portable_dir).map_err(|e| e.to_string())?;
            ensure_linked_or_synced_dir(
                &portable_dir.join("mlc01").join("usr").join("save"),
                &saves_dir.join("usr_save"),
            )?;
            let mods_target = console_mods_dir(workspace, "wiiu");
            ensure_readme_if_empty(&mods_target, mods_readme_for_console("wiiu"));
            ensure_linked_or_synced_dir(&portable_dir.join("graphicPacks"), &mods_target)?;

            let xml_path = portable_dir.join("settings.xml");
            let existing = fs::read_to_string(&xml_path).unwrap_or_default();
            let updated = upsert_cemu_settings_xml_game_path(&existing, &games_str);
            fs::write(&xml_path, updated)
                .map_err(|e| format!("Erro ao configurar Cemu settings.xml: {}", e))?;
        }
        "ps3" => {
            let fw_dir = console_firmware_dir(workspace, "ps3");
            ensure_readme_if_empty(
                &fw_dir,
                "Coloque aqui o firmware oficial do PlayStation 3 (PS3UPDAT.PUP).\r\nPara instalar: clique em 'Abrir Emulador' -> File -> Install Firmware.\r\n",
            );
            ensure_linked_or_synced_dir(
                &emu_dir
                    .join("dev_hdd0")
                    .join("home")
                    .join("00000001")
                    .join("savedata"),
                &saves_dir.join("savedata"),
            )?;
        }
        "nds" => {
            let bios_target = console_bios_dir(workspace, "nds");
            ensure_readme_if_empty(
                &bios_target,
                "Coloque aqui opcionalmente os arquivos de BIOS/firmware do Nintendo DS (bios7.bin, bios9.bin, firmware.bin).\r\nO melonDS detecta automaticamente os arquivos desta pasta.\r\n",
            );
            ensure_linked_or_synced_dir(&emu_dir.join("saves"), &saves_dir)?;

            // Force melonDS to write .sav and .ml0-.ml9 savestates into nds/saves/ instead of nds/games/
            let toml_path = emu_dir.join("melonDS.toml");
            let existing = fs::read_to_string(&toml_path).unwrap_or_default();
            let mut updated = upsert_toml_entries(
                &existing,
                None,
                &[
                    ("SaveFilePath", toml_quote(&saves_fwd)),
                    ("SavestatePath", toml_quote(&saves_fwd)),
                    ("LastROMFolder", toml_quote(&games_fwd)),
                ],
            );
            let mut ds_bios_entries: Vec<(&str, String)> = Vec::new();
            if let Some(p) = find_first_file_matching(&bios_target, |n| {
                n.contains("bios7") && n.ends_with(".bin")
            }) {
                ds_bios_entries.push(("BIOS7Path", toml_quote(&p.to_string_lossy())));
            }
            if let Some(p) = find_first_file_matching(&bios_target, |n| {
                n.contains("bios9") && n.ends_with(".bin")
            }) {
                ds_bios_entries.push(("BIOS9Path", toml_quote(&p.to_string_lossy())));
            }
            if let Some(p) = find_first_file_matching(&bios_target, |n| {
                n.contains("firmware") && n.ends_with(".bin")
            }) {
                ds_bios_entries.push(("FirmwarePath", toml_quote(&p.to_string_lossy())));
            }
            if !ds_bios_entries.is_empty() {
                updated = upsert_toml_entries(&updated, Some("DS"), &ds_bios_entries);
            }
            fs::write(&toml_path, updated)
                .map_err(|e| format!("Erro ao configurar melonDS.toml: {}", e))?;

            migrate_stray_saves_from_games(&games_dir, &saves_dir, &[".sav", ".srm"], Some(b".ml"));
        }
        "3ds" => {
            let user_dir = emu_dir.join("user");
            let cfg_dir = user_dir.join("config");
            fs::create_dir_all(&cfg_dir).map_err(|e| e.to_string())?;
            ensure_linked_or_synced_dir(&user_dir.join("sdmc"), &saves_dir.join("sdmc"))?;
            let mods_target = console_mods_dir(workspace, "3ds");
            ensure_readme_if_empty(&mods_target, mods_readme_for_console("3ds"));
            ensure_linked_or_synced_dir(&user_dir.join("load").join("mods"), &mods_target)?;

            let qt_ini = cfg_dir.join("qt-config.ini");
            let existing = fs::read_to_string(&qt_ini).unwrap_or_default();
            let updated = crate::controls::upsert_ini_entries(
                &existing,
                "UI",
                &[
                    ("Paths\\gamedirs\\size", "1".to_string()),
                    ("Paths\\gamedirs\\1\\path", games_fwd.clone()),
                    ("Paths\\gamedirs\\1\\deep_scan", "true".to_string()),
                ],
            );
            fs::write(&qt_ini, updated)
                .map_err(|e| format!("Erro ao configurar Azahar qt-config.ini: {}", e))?;
        }
        "dreamcast" => {
            ensure_linked_or_synced_dir(&emu_dir.join("data"), &saves_dir.join("data"))?;
            let cfg_path = emu_dir.join("emu.cfg");
            let existing = fs::read_to_string(&cfg_path).unwrap_or_default();
            let updated = crate::controls::upsert_ini_entries(
                &existing,
                "config",
                &[("Dreamcast.ContentPath", games_str.clone())],
            );
            fs::write(&cfg_path, updated)
                .map_err(|e| format!("Erro ao configurar Flycast emu.cfg: {}", e))?;
        }
        "n64" => {
            let states_dir = saves_dir.join("states");
            let cfg_dir = emu_dir.join("Config");
            fs::create_dir_all(&states_dir).map_err(|e| e.to_string())?;
            fs::create_dir_all(&cfg_dir).map_err(|e| e.to_string())?;

            ensure_linked_or_synced_dir(&emu_dir.join("Save").join("Game"), &saves_dir)?;
            ensure_linked_or_synced_dir(&emu_dir.join("Save").join("State"), &states_dir)?;

            let states_fwd = states_dir.to_string_lossy().replace('\\', "/");
            let cfg_path = cfg_dir.join("mupen64plus.cfg");
            let existing = fs::read_to_string(&cfg_path).unwrap_or_default();
            let updated = crate::controls::upsert_ini_entries(
                &existing,
                "Core",
                &[
                    ("SaveSRAMPath", format!("\"{}\"", saves_fwd)),
                    ("SaveStatePath", format!("\"{}\"", states_fwd)),
                ],
            );
            let updated = crate::controls::upsert_ini_entries(
                &updated,
                "Rosalie's Mupen GUI",
                &[("RomBrowserDirectory", format!("\"{}\"", games_fwd))],
            );
            fs::write(&cfg_path, updated)
                .map_err(|e| format!("Erro ao configurar RMG mupen64plus.cfg: {}", e))?;
        }
        "megadrive" => {
            ensure_linked_or_synced_dir(&emu_dir.join("saves"), &saves_dir)?;
            let bml_path = emu_dir.join("settings.bml");
            let existing = fs::read_to_string(&bml_path).unwrap_or_default();
            let updated = upsert_ares_bml_paths(&existing, &saves_fwd, &games_fwd);
            fs::write(&bml_path, updated)
                .map_err(|e| format!("Erro ao configurar Ares settings.bml: {}", e))?;

            migrate_stray_saves_from_games(
                &games_dir,
                &saves_dir,
                &[".srm", ".sav", ".ram", ".brm"],
                None,
            );
        }
        "switch_eden" => {
            let user_dir = emu_dir.join("user");
            let cfg_dir = user_dir.join("config");
            fs::create_dir_all(user_dir.join("keys")).map_err(|e| e.to_string())?;
            fs::create_dir_all(&cfg_dir).map_err(|e| e.to_string())?;

            let keys_dir = console_keys_dir(workspace, "switch_eden");
            let fw_dir = console_firmware_dir(workspace, "switch_eden");
            let mods_target = console_mods_dir(workspace, "switch_eden");
            ensure_readme_if_empty(
                &keys_dir,
                "Coloque aqui seus arquivos prod.keys (e title.keys, se possuir) para o Eden.\r\nO ZeroLauncher sincroniza automaticamente para o Eden antes de abrir qualquer jogo.\r\n",
            );
            ensure_readme_if_empty(
                &fw_dir,
                "Coloque aqui o arquivo .zip do firmware do Nintendo Switch para instalar no Eden.\r\n",
            );
            ensure_readme_if_empty(&mods_target, mods_readme_for_console("switch_eden"));
            sync_eden_keys(workspace);

            ensure_linked_or_synced_dir(
                &user_dir.join("nand").join("user").join("save"),
                &saves_dir.join("user_save"),
            )?;
            ensure_linked_or_synced_dir(&user_dir.join("load"), &mods_target)?;

            let qt_ini = cfg_dir.join("qt-config.ini");
            let existing = fs::read_to_string(&qt_ini).unwrap_or_default();
            let updated = crate::controls::upsert_ini_entries(
                &existing,
                "UI",
                &[
                    ("Paths\\gamedirs\\size", "1".to_string()),
                    ("Paths\\gamedirs\\1\\path", games_fwd.clone()),
                    ("Paths\\gamedirs\\1\\deep_scan", "true".to_string()),
                ],
            );
            fs::write(&qt_ini, updated)
                .map_err(|e| format!("Erro ao configurar Eden qt-config.ini: {}", e))?;
        }
        "xbox360" => {
            ensure_marker_file(&emu_dir.join("portable.txt"), "")?;
            ensure_linked_or_synced_dir(&emu_dir.join("content"), &saves_dir)?;

            let toml_path = emu_dir.join("xenia-canary.config.toml");
            let existing = fs::read_to_string(&toml_path).unwrap_or_default();
            let updated = upsert_toml_entries(
                &existing,
                Some("Storage"),
                &[("content_root", toml_quote(&saves_fwd))],
            );
            fs::write(&toml_path, updated)
                .map_err(|e| format!("Erro ao configurar xenia-canary.config.toml: {}", e))?;
        }
        "xbox" => {
            let bios_target = console_bios_dir(workspace, "xbox");
            ensure_readme_if_empty(
                &bios_target,
                "Coloque aqui os arquivos de BIOS do Xbox Clássico (mcpx_1.0.bin, BIOS Complex .bin e imagem de HDD .qcow2).\r\nO ZeroLauncher configura automaticamente o xemu.toml apontando para esta pasta.\r\n",
            );
            ensure_linked_or_synced_dir(&emu_dir.join("saves"), &saves_dir)?;

            // Creating `xemu.toml` alongside `xemu.exe` activates xemu's native portable mode.
            let toml_path = emu_dir.join("xemu.toml");
            let existing = fs::read_to_string(&toml_path).unwrap_or_default();
            let eeprom_path = saves_dir.join("eeprom.bin");
            let mut sys_entries: Vec<(&str, String)> =
                vec![("eeprom_path", toml_quote(&eeprom_path.to_string_lossy()))];
            if let Some(p) = find_first_file_matching(&bios_target, |n| {
                n.contains("mcpx") && n.ends_with(".bin")
            }) {
                sys_entries.push(("bootrom_path", toml_quote(&p.to_string_lossy())));
            }
            if let Some(p) = find_first_file_matching(&bios_target, |n| {
                !n.contains("mcpx") && n.ends_with(".bin")
            }) {
                sys_entries.push(("flashrom_path", toml_quote(&p.to_string_lossy())));
            }
            if let Some(p) = find_first_file_matching(&bios_target, |n| {
                n.ends_with(".qcow2") || n.ends_with(".img")
            }) {
                sys_entries.push(("hdd_path", toml_quote(&p.to_string_lossy())));
            }
            let updated = upsert_toml_entries(&existing, Some("sys.files"), &sys_entries);
            fs::write(&toml_path, updated)
                .map_err(|e| format!("Erro ao configurar xemu.toml: {}", e))?;
        }
        "psvita" => {
            let fw_dir = console_firmware_dir(workspace, "psvita");
            ensure_readme_if_empty(
                &fw_dir,
                "Coloque aqui os arquivos de firmware oficial do PS Vita (PSVUPDAT.PUP / PSP2UPDAT.PUP).\r\nPara instalar: clique em 'Abrir Emulador' -> File -> Install Firmware.\r\n",
            );
            let data_dir = emu_dir.join("data");
            fs::create_dir_all(&data_dir).map_err(|e| e.to_string())?;
            let pref_fwd = format!(
                "{}/",
                data_dir
                    .to_string_lossy()
                    .replace('\\', "/")
                    .trim_end_matches('/')
            );
            let yml_path = emu_dir.join("config.yml");
            let existing = fs::read_to_string(&yml_path).unwrap_or_default();
            let updated = upsert_yaml_key(&existing, "pref-path", &pref_fwd);
            fs::write(&yml_path, updated)
                .map_err(|e| format!("Erro ao configurar Vita3K config.yml: {}", e))?;

            ensure_linked_or_synced_dir(
                &data_dir
                    .join("ux0")
                    .join("user")
                    .join("00")
                    .join("savedata"),
                &saves_dir.join("savedata"),
            )?;
        }
        "ps4" => {
            let user_dir = emu_dir.join("user");
            fs::create_dir_all(&user_dir).map_err(|e| e.to_string())?;
            ensure_linked_or_synced_dir(&user_dir.join("savedata"), &saves_dir)?;

            let toml_path = user_dir.join("config.toml");
            let existing = fs::read_to_string(&toml_path).unwrap_or_default();
            let updated = upsert_toml_entries(
                &existing,
                Some("General"),
                &[
                    ("saveDataPath", toml_quote(&saves_fwd)),
                    ("gameInstallDirectory", toml_quote(&games_fwd)),
                ],
            );
            fs::write(&toml_path, updated)
                .map_err(|e| format!("Erro ao configurar shadPS4 config.toml: {}", e))?;
        }
        _ => {
            ensure_marker_file(&emu_dir.join("portable.txt"), "")?;
            ensure_linked_or_synced_dir(&emu_dir.join("saves"), &saves_dir)?;
        }
    }

    Ok(())
}

/// Runs right after a game saves or exits to mirror any updated save files from the
/// emulator's internal directory back into `<workspace>/<console>/saves/` (crucial on
/// Google Drive `G:\` or exFAT drives where NTFS junctions are unavailable) and sweep
/// any stray save files out of `<workspace>/<console>/games/`.
pub fn sync_emulator_saves_after_session(workspace: &Path, console_id: &str) {
    let emu_dir = emulators_dir(workspace).join(console_id);
    if !emu_dir.is_dir() {
        return;
    }
    let games_dir = console_games_dir(workspace, console_id);
    let saves_dir = console_saves_dir(workspace, console_id);

    match console_id {
        "switch" => {
            let portable = emu_dir.join("portable");
            sync_dir_bidirectional(
                &portable.join("bis").join("user").join("save"),
                &saves_dir.join("user_save"),
            );
            sync_dir_bidirectional(
                &portable.join("bis").join("user").join("saveMeta"),
                &saves_dir.join("user_saveMeta"),
            );
        }
        "switch_eden" => {
            sync_dir_bidirectional(
                &emu_dir.join("user").join("nand").join("user").join("save"),
                &saves_dir.join("user_save"),
            );
        }
        "gamecube" => {
            let user_dir = emu_dir.join("User");
            sync_dir_bidirectional(&user_dir.join("GC"), &saves_dir.join("GC"));
            sync_dir_bidirectional(&user_dir.join("Wii"), &saves_dir.join("Wii"));
            sync_dir_bidirectional(&user_dir.join("StateSaves"), &saves_dir.join("StateSaves"));
        }
        "psp" => {
            let memstick = emu_dir.join("memstick").join("PSP");
            sync_dir_bidirectional(&memstick.join("SAVEDATA"), &saves_dir.join("SAVEDATA"));
            sync_dir_bidirectional(
                &memstick.join("PPSSPP_STATE"),
                &saves_dir.join("PPSSPP_STATE"),
            );
        }
        "ps1" => {
            sync_dir_bidirectional(&emu_dir.join("memcards"), &saves_dir.join("memcards"));
            sync_dir_bidirectional(&emu_dir.join("savestates"), &saves_dir.join("savestates"));
        }
        "ps2" => {
            sync_dir_bidirectional(&emu_dir.join("memcards"), &saves_dir.join("memcards"));
            sync_dir_bidirectional(&emu_dir.join("sstates"), &saves_dir.join("sstates"));
        }
        "snes" => {
            sync_dir_bidirectional(&emu_dir.join("Saves"), &saves_dir);
        }
        "gba" => {
            sync_dir_bidirectional(&emu_dir.join("saves"), &saves_dir);
            migrate_stray_saves_from_games(&games_dir, &saves_dir, &[".sav", ".srm"], Some(b".ss"));
        }
        "nes" => {
            sync_dir_bidirectional(&emu_dir.join("Saves"), &saves_dir);
            sync_dir_bidirectional(&emu_dir.join("SaveStates"), &saves_dir.join("SaveStates"));
        }
        "wiiu" => {
            sync_dir_bidirectional(
                &emu_dir
                    .join("portable")
                    .join("mlc01")
                    .join("usr")
                    .join("save"),
                &saves_dir.join("usr_save"),
            );
        }
        "ps3" => {
            sync_dir_bidirectional(
                &emu_dir
                    .join("dev_hdd0")
                    .join("home")
                    .join("00000001")
                    .join("savedata"),
                &saves_dir.join("savedata"),
            );
        }
        "nds" => {
            sync_dir_bidirectional(&emu_dir.join("saves"), &saves_dir);
            migrate_stray_saves_from_games(&games_dir, &saves_dir, &[".sav", ".srm"], Some(b".ml"));
        }
        "3ds" => {
            sync_dir_bidirectional(&emu_dir.join("user").join("sdmc"), &saves_dir.join("sdmc"));
        }
        "dreamcast" => {
            sync_dir_bidirectional(&emu_dir.join("data"), &saves_dir.join("data"));
        }
        "n64" => {
            sync_dir_bidirectional(&emu_dir.join("Save").join("Game"), &saves_dir);
            sync_dir_bidirectional(
                &emu_dir.join("Save").join("State"),
                &saves_dir.join("states"),
            );
        }
        "megadrive" => {
            sync_dir_bidirectional(&emu_dir.join("saves"), &saves_dir);
            migrate_stray_saves_from_games(
                &games_dir,
                &saves_dir,
                &[".srm", ".sav", ".ram", ".brm"],
                None,
            );
        }
        "xbox360" => {
            sync_dir_bidirectional(&emu_dir.join("content"), &saves_dir);
        }
        "xbox" => {
            sync_dir_bidirectional(&emu_dir.join("saves"), &saves_dir);
        }
        "psvita" => {
            sync_dir_bidirectional(
                &emu_dir
                    .join("data")
                    .join("ux0")
                    .join("user")
                    .join("00")
                    .join("savedata"),
                &saves_dir.join("savedata"),
            );
        }
        "ps4" => {
            sync_dir_bidirectional(&emu_dir.join("user").join("savedata"), &saves_dir);
        }
        _ => {
            sync_dir_bidirectional(&emu_dir.join("saves"), &saves_dir);
        }
    }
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
                    "the"
                        | "of"
                        | "and"
                        | "for"
                        | "base"
                        | "update"
                        | "dlc"
                        | "dlcs"
                        | "mod"
                        | "mods"
                        | "usa"
                        | "eur"
                        | "jpn"
                        | "nsp"
                        | "xci"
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

fn re_switch_tid() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| Regex::new(r"(?i)\b(0100[0-9a-f]{12})\b").expect("valid regex"))
}

fn re_version_tag() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| Regex::new(r"(?i)\b(v\d+(?:\.\d+)+|v\d{4,})\b").expect("valid regex"))
}

fn re_bundled_dlcs() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| Regex::new(r"(?i)\+\s*\d+\s*dlcs?").expect("valid regex"))
}

fn extract_title_id_from_text(text: &str) -> Option<String> {
    re_switch_tid()
        .captures(text)
        .and_then(|c| c.get(1))
        .map(|m| m.as_str().to_lowercase())
}

fn extract_version_tag(text: &str) -> Option<String> {
    re_version_tag()
        .captures(text)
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
                    let selected = json.get("selected").and_then(|s| s.as_str()).unwrap_or("");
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
                .is_some_and(|tid| rel.to_lowercase().contains(tid));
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
    if !has_dlc_entry && (fname_lower.contains("+ dlc") || re_bundled_dlcs().is_match(rom_filename))
    {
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

    #[test]
    fn test_all_20_emulators_configure_paths_cleanly() {
        let tmp = std::env::temp_dir().join(format!(
            "zl_test_20_emus_{}",
            Utc::now().timestamp_nanos_opt().unwrap_or(0)
        ));
        let all_ids = [
            "snes",
            "ps1",
            "ps2",
            "gamecube",
            "switch",
            "psp",
            "gba",
            "nes",
            "wiiu",
            "ps3",
            "nds",
            "3ds",
            "dreamcast",
            "n64",
            "megadrive",
            "switch_eden",
            "xbox360",
            "xbox",
            "psvita",
            "ps4",
        ];

        // Seed stray saves in games/ for consoles that default to saving next to the ROM
        for (cid, stray_name) in [
            ("gba", "Pokemon.sav"),
            ("nds", "MarioKartDS.sav"),
            ("megadrive", "Sonic3.srm"),
        ] {
            let gdir = console_games_dir(&tmp, cid);
            fs::create_dir_all(&gdir).unwrap();
            fs::write(gdir.join(stray_name), b"save-bytes").unwrap();
        }

        // Seed BIOS files for nds and xbox to verify auto-detection
        let nds_bios = console_bios_dir(&tmp, "nds");
        fs::create_dir_all(&nds_bios).unwrap();
        fs::write(nds_bios.join("bios7.bin"), b"b7").unwrap();
        fs::write(nds_bios.join("bios9.bin"), b"b9").unwrap();
        fs::write(nds_bios.join("firmware.bin"), b"fw").unwrap();

        let xbox_bios = console_bios_dir(&tmp, "xbox");
        fs::create_dir_all(&xbox_bios).unwrap();
        fs::write(xbox_bios.join("mcpx_1.0.bin"), b"mcpx").unwrap();
        fs::write(xbox_bios.join("Complex_4627.bin"), b"flash").unwrap();
        fs::write(xbox_bios.join("xbox_hdd.qcow2"), b"hdd").unwrap();

        for cid in all_ids {
            let emu_dir = emulators_dir(&tmp).join(cid);
            fs::create_dir_all(&emu_dir).unwrap();
            configure_emulator_saves(&tmp, cid, &emu_dir)
                .unwrap_or_else(|e| panic!("configure_emulator_saves failed for {}: {}", cid, e));
            // Also verify post-session sync runs cleanly without error
            sync_emulator_saves_after_session(&tmp, cid);
        }

        // Verify stray saves were migrated out of games/ into saves/
        assert!(!console_games_dir(&tmp, "gba").join("Pokemon.sav").exists());
        assert!(console_saves_dir(&tmp, "gba").join("Pokemon.sav").is_file());
        assert!(!console_games_dir(&tmp, "nds")
            .join("MarioKartDS.sav")
            .exists());
        assert!(console_saves_dir(&tmp, "nds")
            .join("MarioKartDS.sav")
            .is_file());
        assert!(!console_games_dir(&tmp, "megadrive")
            .join("Sonic3.srm")
            .exists());
        assert!(console_saves_dir(&tmp, "megadrive")
            .join("Sonic3.srm")
            .is_file());

        // Verify key native config files were generated with the workspace paths
        let mesen_cfg =
            fs::read_to_string(emulators_dir(&tmp).join("nes").join("settings.json")).unwrap();
        assert!(mesen_cfg.contains("OverrideSaveDataFolder"));
        assert!(mesen_cfg.contains("SaveDataFolder"));

        let nds_cfg =
            fs::read_to_string(emulators_dir(&tmp).join("nds").join("melonDS.toml")).unwrap();
        assert!(nds_cfg.contains("SaveFilePath"));
        assert!(nds_cfg.contains("BIOS7Path"));
        assert!(nds_cfg.contains("FirmwarePath"));

        let ares_cfg =
            fs::read_to_string(emulators_dir(&tmp).join("megadrive").join("settings.bml")).unwrap();
        assert!(ares_cfg.contains("Paths"));
        assert!(ares_cfg.contains("Saves:"));
        assert!(ares_cfg.contains("Games:"));

        let rmg_cfg = fs::read_to_string(
            emulators_dir(&tmp)
                .join("n64")
                .join("Config")
                .join("mupen64plus.cfg"),
        )
        .unwrap();
        assert!(rmg_cfg.contains("SaveSRAMPath"));
        assert!(rmg_cfg.contains("RomBrowserDirectory"));

        let flycast_cfg =
            fs::read_to_string(emulators_dir(&tmp).join("dreamcast").join("emu.cfg")).unwrap();
        assert!(flycast_cfg.contains("Dreamcast.ContentPath"));

        let xenia_cfg = fs::read_to_string(
            emulators_dir(&tmp)
                .join("xbox360")
                .join("xenia-canary.config.toml"),
        )
        .unwrap();
        assert!(xenia_cfg.contains("content_root"));

        let xemu_cfg =
            fs::read_to_string(emulators_dir(&tmp).join("xbox").join("xemu.toml")).unwrap();
        assert!(xemu_cfg.contains("eeprom_path"));
        assert!(xemu_cfg.contains("bootrom_path"));
        assert!(xemu_cfg.contains("flashrom_path"));
        assert!(xemu_cfg.contains("hdd_path"));

        let vita_cfg =
            fs::read_to_string(emulators_dir(&tmp).join("psvita").join("config.yml")).unwrap();
        assert!(vita_cfg.contains("pref-path:"));

        let ps4_cfg = fs::read_to_string(
            emulators_dir(&tmp)
                .join("ps4")
                .join("user")
                .join("config.toml"),
        )
        .unwrap();
        assert!(ps4_cfg.contains("saveDataPath"));
        assert!(ps4_cfg.contains("gameInstallDirectory"));

        let cemu_cfg = fs::read_to_string(
            emulators_dir(&tmp)
                .join("wiiu")
                .join("portable")
                .join("settings.xml"),
        )
        .unwrap();
        assert!(cemu_cfg.contains("<GamePaths>"));
        assert!(cemu_cfg.contains("<Entry>"));

        let psp_cfg = fs::read_to_string(
            emulators_dir(&tmp)
                .join("psp")
                .join("memstick")
                .join("PSP")
                .join("SYSTEM")
                .join("ppsspp.ini"),
        )
        .unwrap();
        assert!(psp_cfg.contains("CurrentDirectory"));

        let gc_cfg = fs::read_to_string(
            emulators_dir(&tmp)
                .join("gamecube")
                .join("User")
                .join("Config")
                .join("Dolphin.ini"),
        )
        .unwrap();
        assert!(gc_cfg.contains("MemcardAPath"));
        assert!(gc_cfg.contains("GCIPathOverride"));

        let _ = fs::remove_dir_all(&tmp);
    }

    #[test]
    fn test_bidirectional_sync_preserves_newer_files() {
        let tmp = std::env::temp_dir().join(format!(
            "zl_test_bidir_{}",
            Utc::now().timestamp_nanos_opt().unwrap_or(0)
        ));
        let dir_a = tmp.join("a");
        let dir_b = tmp.join("b");
        fs::create_dir_all(&dir_a).unwrap();
        fs::create_dir_all(&dir_b).unwrap();

        fs::write(dir_a.join("slot1.sav"), b"from-a").unwrap();
        fs::write(dir_b.join("slot2.sav"), b"from-b").unwrap();
        fs::write(dir_a.join("LEIA-ME.txt"), b"ignore-me").unwrap();

        sync_dir_bidirectional(&dir_a, &dir_b);

        assert_eq!(fs::read(dir_b.join("slot1.sav")).unwrap(), b"from-a");
        assert_eq!(fs::read(dir_a.join("slot2.sav")).unwrap(), b"from-b");
        assert!(!dir_b.join("LEIA-ME.txt").exists());

        let _ = fs::remove_dir_all(&tmp);
    }
}
