use crate::models::{Catalog, EmulatorCatalogEntry, GameEntry, LibraryCache, ScanResult};
use crate::workspace::{
    console_games_dir, hydrate_game_paths, load_library_cache, save_library_cache,
};
use chrono::Utc;
use regex::Regex;
use sha2::{Digest, Sha256};
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::OnceLock;
use walkdir::WalkDir;

fn re_parens() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| Regex::new(r"\([^)]*\)").expect("valid regex"))
}

fn re_brackets() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| Regex::new(r"\[[^\]]*\]").expect("valid regex"))
}

fn re_braces() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| Regex::new(r"\{[^}]*\}").expect("valid regex"))
}

fn re_sep() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| Regex::new(r"[_\.]+").expect("valid regex"))
}

fn re_spaces() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| Regex::new(r"\s{2,}").expect("valid regex"))
}

fn re_switch_suffix() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| {
        Regex::new(r"(?i)\s*[-–]\s*base(\s*\+.*)?$|\s*\+\s*(update|upd|dlc).*$")
            .expect("valid regex")
    })
}

fn re_has_base() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| {
        Regex::new(r"(?i)(^|[\s\-_\[(\+])base([\s\-_\])\+]|\b|$)").expect("valid regex")
    })
}

fn re_tid() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| Regex::new(r"(?i)\b0100[0-9a-f]{9}([0-9a-f]{3})\b").expect("valid regex"))
}

fn re_addon_token() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| {
        Regex::new(r"(?i)(^|[\s\-_\[(])(dlc|dlcs|update|upd|patch|addon|add-on)([\s\-_\]).]|$)")
            .expect("valid regex")
    })
}

fn re_nonzero_ver() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| Regex::new(r"(?i)[\[(]v([1-9][0-9]{4,})[\])]").expect("valid regex"))
}

/// Cleans a ROM filename into a readable title by stripping extension,
/// region/revision/verification tags like `(USA)`, `[!]`, `(Rev 1)`, `{...}`,
/// normalizing separators, and fixing `, The` suffixes.
pub fn clean_rom_name(filename: &str) -> String {
    let stem = Path::new(filename)
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or(filename);

    let s = re_parens().replace_all(stem, " ");
    let s = re_brackets().replace_all(&s, " ");
    let s = re_braces().replace_all(&s, " ");
    let s = re_sep().replace_all(&s, " ");
    let s = re_spaces().replace_all(&s, " ");
    let trimmed = s.trim();
    // Strip Switch packaging suffixes such as "- Base", "- Base + Update v1 3 0 + 7 DLCs"
    let s = re_switch_suffix().replace_all(trimmed, "");
    let mut cleaned = s.trim().trim_matches('-').trim().to_string();

    // Normalize "Legend of Zelda, The" -> "The Legend of Zelda"
    if let Some(prefix) = cleaned.strip_suffix(", The") {
        cleaned = format!("The {}", prefix.trim());
    } else if let Some(prefix) = cleaned.strip_suffix(", A") {
        cleaned = format!("A {}", prefix.trim());
    } else if let Some(prefix) = cleaned.strip_suffix(", An") {
        cleaned = format!("An {}", prefix.trim());
    }

    if cleaned.is_empty() {
        stem.to_string()
    } else {
        cleaned
    }
}

pub fn compute_game_id(console_id: &str, rel_path: &str) -> String {
    let normalized = rel_path.replace('\\', "/").to_lowercase();
    let mut hasher = Sha256::new();
    hasher.update(format!("{}:{}", console_id.to_lowercase(), normalized).as_bytes());
    let digest = hex::encode(hasher.finalize());
    digest[..16].to_string()
}

/// Detects standalone Nintendo Switch DLC / Update / Patch packages so only actual
/// playable base games (including combined `Base + Update/DLC` dumps) appear in the library.
pub fn is_switch_addon_or_update(rel_path: &str, filename: &str) -> bool {
    let stem = Path::new(filename)
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or(filename);

    // Check if any parent subfolder is explicitly named DLC / Updates
    let path_norm = rel_path.replace('\\', "/").to_lowercase();
    let parts: Vec<&str> = path_norm.split('/').collect();
    if parts.len() > 1 {
        for folder in &parts[..parts.len() - 1] {
            if matches!(
                *folder,
                "dlc" | "dlcs" | "update" | "updates" | "upd" | "patch" | "patches" | "addons"
            ) {
                return true;
            }
        }
    }

    // Combined dumps like "Super Mario Odyssey - Base + Update v1.3.0.xci" or
    // "Crash Team Racing - Base + Update v1.0.15 + 7 DLCs.xci" are playable base games!
    if re_has_base().is_match(stem) {
        return false;
    }

    // Nintendo Switch Title ID check: 16 hex chars starting with 0100.
    // Base game Title IDs end in `000`; `800` is an Update; any other non-000 suffix is a DLC.
    if let Some(caps) = re_tid().captures(stem) {
        if let Some(suffix) = caps.get(1) {
            if suffix.as_str() != "000" {
                return true;
            }
        }
    }

    // Explicit standalone DLC / Update / Patch tokens in filename
    if re_addon_token().is_match(stem) {
        return true;
    }

    // Non-zero Switch update version tag `[v65536]`, `[v131072]`, `[v196608]`, etc. without "Base"
    re_nonzero_ver().is_match(stem)
}

struct DiscoveredRomFile {
    path: PathBuf,
    rel_path: String,
    filename: String,
    file_size: u64,
}

fn scan_single_console_files(
    workspace: &Path,
    emu: &EmulatorCatalogEntry,
) -> Option<(String, Vec<DiscoveredRomFile>)> {
    let games_dir = console_games_dir(workspace, &emu.id);
    if !games_dir.is_dir() {
        return None;
    }

    let allowed_exts: HashSet<String> = emu
        .rom_extensions
        .iter()
        .map(|ext| ext.to_lowercase())
        .collect();

    // Collect all candidate files in this console's games directory
    // For Switch, skip descending into mod/romfs/DLC/Update folders to avoid scanning thousands of asset files
    let mut all_files: Vec<PathBuf> = Vec::new();
    for entry in WalkDir::new(&games_dir)
        .max_depth(3)
        .into_iter()
        .filter_entry(|e| {
            if e.depth() == 0 || !e.file_type().is_dir() {
                return true;
            }
            if matches!(emu.id.as_str(), "switch" | "switch_eden") {
                let name = e.file_name().to_string_lossy().to_lowercase();
                if matches!(
                    name.as_str(),
                    "dlc"
                        | "dlcs"
                        | "update"
                        | "updates"
                        | "upd"
                        | "patch"
                        | "patches"
                        | "addons"
                        | "romfs"
                        | "exefs"
                        | "mod"
                        | "mods"
                        | "cheats"
                        | "atmosphere"
                        | "contents"
                ) || name.contains("tradu")
                    || name.contains("patch")
                {
                    return false;
                }
            }
            true
        })
        .filter_map(|e| e.ok())
    {
        if entry.file_type().is_file() {
            all_files.push(entry.into_path());
        }
    }

    // Track directories that contain .cue or .m3u sheets so raw .bin audio tracks are not duplicated
    let mut dirs_with_cue_or_m3u: HashSet<PathBuf> = HashSet::new();
    for path in &all_files {
        if let Some(ext) = path.extension().and_then(|e| e.to_str()) {
            let ext_lower = ext.to_lowercase();
            if ext_lower == "cue" || ext_lower == "m3u" {
                if let Some(parent) = path.parent() {
                    dirs_with_cue_or_m3u.insert(parent.to_path_buf());
                }
            }
        }
    }

    let mut rom_files = Vec::new();
    for path in all_files {
        let Some(ext) = path.extension().and_then(|e| e.to_str()) else {
            continue;
        };
        let ext_lower = ext.to_lowercase();
        if !allowed_exts.contains(&ext_lower) {
            continue;
        }

        // Skip .bin files when a .cue/.m3u exists in the same folder
        if ext_lower == "bin" {
            if let Some(parent) = path.parent() {
                if dirs_with_cue_or_m3u.contains(parent) {
                    continue;
                }
            }
        }

        let rel_path = path
            .strip_prefix(workspace)
            .unwrap_or(&path)
            .to_string_lossy()
            .replace('\\', "/");

        let filename = path
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("Unknown")
            .to_string();

        // Skip standalone Nintendo Switch DLC / Update packages (keep base & Base+Update dumps)
        if matches!(emu.id.as_str(), "switch" | "switch_eden")
            && is_switch_addon_or_update(&rel_path, &filename)
        {
            continue;
        }

        let file_size = std::fs::metadata(&path).map(|m| m.len()).unwrap_or(0);
        rom_files.push(DiscoveredRomFile {
            path,
            rel_path,
            filename,
            file_size,
        });
    }

    Some((emu.id.clone(), rom_files))
}

/// Scans ONLY the `<console>/games/` directories that currently exist inside `workspace`,
/// scanning independent consoles in parallel via `std::thread::scope`.
/// Preserves existing metadata, manual edits, covers, favorites, and play stats.
pub fn scan_workspace_games(workspace: &Path, catalog: &Catalog) -> Result<ScanResult, String> {
    let existing_cache = load_library_cache(workspace)?;
    let mut existing_by_id: HashMap<String, GameEntry> = existing_cache
        .games
        .into_iter()
        .map(|g| (g.id.clone(), g))
        .collect();

    // Scan each existing console directory concurrently, preserving catalog order on join
    let console_results: Vec<Option<(String, Vec<DiscoveredRomFile>)>> =
        std::thread::scope(|scope| {
            let handles: Vec<_> = catalog
                .emulators
                .iter()
                .map(|emu| scope.spawn(move || scan_single_console_files(workspace, emu)))
                .collect();
            handles
                .into_iter()
                .map(|h| h.join().ok().flatten())
                .collect()
        });

    let mut discovered_games: Vec<GameEntry> = Vec::new();
    let mut discovered_ids: HashSet<String> = HashSet::new();
    let mut scanned_consoles: Vec<String> = Vec::new();
    let mut added_count: usize = 0;

    for result in console_results.into_iter().flatten() {
        let (console_id, rom_files) = result;
        scanned_consoles.push(console_id.clone());

        for rom in rom_files {
            let game_id = compute_game_id(&console_id, &rom.rel_path);
            let clean_title = clean_rom_name(&rom.filename);

            if !discovered_ids.insert(game_id.clone()) {
                continue;
            }

            if let Some(mut existing) = existing_by_id.remove(&game_id) {
                existing.rom_rel_path = rom.rel_path;
                existing.rom_full_path = rom.path.to_string_lossy().to_string();
                existing.rom_filename = rom.filename;
                existing.file_size_bytes = rom.file_size;
                let prev_clean = existing.clean_title.clone();
                existing.clean_title = clean_title.clone();
                if !existing.custom_edited
                    && (existing.title.trim().is_empty() || existing.title == prev_clean)
                {
                    existing.title = clean_title;
                }
                discovered_games.push(existing);
            } else {
                added_count += 1;
                discovered_games.push(GameEntry {
                    id: game_id,
                    console_id: console_id.clone(),
                    rom_rel_path: rom.rel_path,
                    rom_full_path: rom.path.to_string_lossy().to_string(),
                    rom_filename: rom.filename,
                    file_size_bytes: rom.file_size,
                    clean_title: clean_title.clone(),
                    title: clean_title,
                    description: None,
                    cover_file: None,
                    cover_full_path: None,
                    release_year: None,
                    developer: None,
                    genre: None,
                    play_count: 0,
                    play_time_seconds: 0,
                    last_played: None,
                    favorite: false,
                    custom_edited: false,
                    metadata_source: None,
                });
            }
        }
    }

    let removed_count = existing_by_id.len();

    discovered_games.sort_by_key(|a| a.title.to_lowercase());
    hydrate_game_paths(workspace, &mut discovered_games);

    let cache = LibraryCache {
        schema_version: 1,
        updated_at: Utc::now().to_rfc3339(),
        games: discovered_games.clone(),
    };
    save_library_cache(workspace, &cache)?;

    Ok(ScanResult {
        total_games: discovered_games.len(),
        added: added_count,
        removed: removed_count,
        scanned_consoles,
        games: discovered_games,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_clean_rom_name_strips_tags() {
        assert_eq!(
            clean_rom_name("Super Mario World (USA) [!].sfc"),
            "Super Mario World"
        );
        assert_eq!(
            clean_rom_name("Legend of Zelda, The - A Link to the Past (USA) (Rev 1).smc"),
            "Legend of Zelda, The - A Link to the Past"
        );
        assert_eq!(
            clean_rom_name("Chrono_Trigger_(USA)_[T+Por].sfc"),
            "Chrono Trigger"
        );
        assert_eq!(
            clean_rom_name("Legend of Zelda, The (USA).rvz"),
            "The Legend of Zelda"
        );
    }

    #[test]
    fn test_game_id_is_deterministic_across_slashes() {
        let a = compute_game_id("snes", "snes\\games\\Super Mario World.sfc");
        let b = compute_game_id("snes", "snes/games/Super Mario World.sfc");
        assert_eq!(a, b);
        assert_eq!(a.len(), 16);
    }

    #[test]
    fn test_switch_dlc_and_update_filtering() {
        // Standalone DLCs and Updates must be skipped
        assert!(is_switch_addon_or_update(
            "switch/games/Mario Kart 8 Deluxe - DLC - Booster Course Pass.nsp",
            "Mario Kart 8 Deluxe - DLC - Booster Course Pass.nsp"
        ));
        assert!(is_switch_addon_or_update(
            "switch/games/Sifu - DLC - Deluxe Cosmetic Pack.nsp",
            "Sifu - DLC - Deluxe Cosmetic Pack.nsp"
        ));
        assert!(is_switch_addon_or_update(
            "switch/games/Animal Crossing - New Horizons - Update v2.0.7.nsp",
            "Animal Crossing - New Horizons - Update v2.0.7.nsp"
        ));
        assert!(is_switch_addon_or_update(
            "switch/games/Pokemon Legends - Arceus - Update [v262144].nsp",
            "Pokemon Legends - Arceus - Update [v262144].nsp"
        ));
        assert!(is_switch_addon_or_update(
            "switch/games/Game [0100152000022800].nsp",
            "Game [0100152000022800].nsp"
        ));
        assert!(is_switch_addon_or_update(
            "switch/games/Game [0100152000023001].nsp",
            "Game [0100152000023001].nsp"
        ));
        assert!(is_switch_addon_or_update(
            "switch/games/DLC/Pack1.nsp",
            "Pack1.nsp"
        ));

        // Base games & combined Base+Update/DLC dumps must be kept
        assert!(!is_switch_addon_or_update(
            "switch/games/Animal Crossing - New Horizons - Base [US] [v0].nsp",
            "Animal Crossing - New Horizons - Base [US] [v0].nsp"
        ));
        assert!(!is_switch_addon_or_update(
            "switch/games/Super Mario Odyssey - Base + Update v1.3.0.xci",
            "Super Mario Odyssey - Base + Update v1.3.0.xci"
        ));
        assert!(!is_switch_addon_or_update(
            "switch/games/Crash Team Racing - Nitro-Fueled - Base + Update v1.0.15 + 7 DLCs.xci",
            "Crash Team Racing - Nitro-Fueled - Base + Update v1.0.15 + 7 DLCs.xci"
        ));
        assert!(!is_switch_addon_or_update(
            "switch/games/Super Mario Bros. Wonder [010015100B514000][v0].xci",
            "Super Mario Bros. Wonder [010015100B514000][v0].xci"
        ));

        // Clean titles should strip "- Base" and "+ Update / DLCs"
        assert_eq!(
            clean_rom_name("Animal Crossing - New Horizons - Base [US] [v0].nsp"),
            "Animal Crossing - New Horizons"
        );
        assert_eq!(
            clean_rom_name("Crash Team Racing - Nitro-Fueled - Base + Update v1.0.15 + 7 DLCs.xci"),
            "Crash Team Racing - Nitro-Fueled"
        );
        assert_eq!(
            clean_rom_name("Super Mario Odyssey - Base + Update v1.3.0.xci"),
            "Super Mario Odyssey"
        );
    }

    #[test]
    fn test_scan_workspace_games_parallel_multi_console() {
        let tmp = std::env::temp_dir().join(format!(
            "zl_parallel_scan_{}",
            Utc::now().timestamp_nanos_opt().unwrap_or(0)
        ));
        let _ = crate::workspace::create_workspace(&tmp.to_string_lossy()).unwrap();
        let snes_dir = console_games_dir(&tmp, "snes");
        let gba_dir = console_games_dir(&tmp, "gba");
        let sw_dir = console_games_dir(&tmp, "switch");
        std::fs::create_dir_all(&snes_dir).unwrap();
        std::fs::create_dir_all(&gba_dir).unwrap();
        std::fs::create_dir_all(&sw_dir).unwrap();
        std::fs::write(snes_dir.join("Chrono Trigger (USA).sfc"), b"snes-rom").unwrap();
        std::fs::write(gba_dir.join("Metroid Fusion (USA).gba"), b"gba-rom").unwrap();
        std::fs::write(
            sw_dir.join("Zelda Tears - Base [v0].xci"),
            b"switch-base-rom",
        )
        .unwrap();
        std::fs::write(sw_dir.join("Zelda Tears - Update v1.2.1.nsp"), b"upd").unwrap();

        let catalog = crate::catalog::load_embedded_catalog().unwrap();
        let first = scan_workspace_games(&tmp, &catalog).unwrap();
        assert_eq!(first.total_games, 3);
        assert_eq!(first.added, 3);
        assert_eq!(first.removed, 0);
        assert!(first.scanned_consoles.contains(&"snes".to_string()));
        assert!(first.scanned_consoles.contains(&"gba".to_string()));
        assert!(first.scanned_consoles.contains(&"switch".to_string()));

        // Re-scan preserves existing entries without re-adding
        let second = scan_workspace_games(&tmp, &catalog).unwrap();
        assert_eq!(second.total_games, 3);
        assert_eq!(second.added, 0);
        assert_eq!(second.removed, 0);

        let _ = std::fs::remove_dir_all(&tmp);
    }
}
