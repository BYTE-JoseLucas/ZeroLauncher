use crate::models::{Catalog, GameEntry, LibraryCache, ScanResult};
use crate::workspace::{
    console_games_dir, hydrate_game_paths, load_library_cache, save_library_cache,
};
use chrono::Utc;
use regex::Regex;
use sha2::{Digest, Sha256};
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use walkdir::WalkDir;

/// Cleans a ROM filename into a readable title by stripping extension,
/// region/revision/verification tags like `(USA)`, `[!]`, `(Rev 1)`, `{...}`,
/// normalizing separators, and fixing `, The` suffixes.
pub fn clean_rom_name(filename: &str) -> String {
    let stem = Path::new(filename)
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or(filename);

    let re_parens = Regex::new(r"\([^)]*\)").expect("valid regex");
    let re_brackets = Regex::new(r"\[[^\]]*\]").expect("valid regex");
    let re_braces = Regex::new(r"\{[^}]*\}").expect("valid regex");
    let re_sep = Regex::new(r"[_\.]+").expect("valid regex");
    let re_spaces = Regex::new(r"\s{2,}").expect("valid regex");

    let s = re_parens.replace_all(stem, " ");
    let s = re_brackets.replace_all(&s, " ");
    let s = re_braces.replace_all(&s, " ");
    let s = re_sep.replace_all(&s, " ");
    let s = re_spaces.replace_all(&s, " ");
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

/// Scans ONLY the `<console>/games/` directories that currently exist inside `workspace`.
/// Preserves existing metadata, manual edits, covers, favorites, and play stats.
pub fn scan_workspace_games(workspace: &Path, catalog: &Catalog) -> Result<ScanResult, String> {
    let existing_cache = load_library_cache(workspace)?;
    let mut existing_by_id: HashMap<String, GameEntry> = existing_cache
        .games
        .into_iter()
        .map(|g| (g.id.clone(), g))
        .collect();

    let mut discovered_games: Vec<GameEntry> = Vec::new();
    let mut discovered_ids: HashSet<String> = HashSet::new();
    let mut scanned_consoles: Vec<String> = Vec::new();
    let mut added_count: usize = 0;

    for emu in &catalog.emulators {
        let games_dir = console_games_dir(workspace, &emu.id);
        if !games_dir.is_dir() {
            continue;
        }
        scanned_consoles.push(emu.id.clone());

        let allowed_exts: HashSet<String> = emu
            .rom_extensions
            .iter()
            .map(|ext| ext.to_lowercase())
            .collect();

        // Collect all candidate files in this console's games directory
        let mut all_files: Vec<PathBuf> = Vec::new();
        for entry in WalkDir::new(&games_dir)
            .max_depth(3)
            .into_iter()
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

            let file_size = std::fs::metadata(&path).map(|m| m.len()).unwrap_or(0);
            let game_id = compute_game_id(&emu.id, &rel_path);
            let clean_title = clean_rom_name(&filename);

            if !discovered_ids.insert(game_id.clone()) {
                continue;
            }

            if let Some(mut existing) = existing_by_id.remove(&game_id) {
                existing.rom_rel_path = rel_path;
                existing.rom_full_path = path.to_string_lossy().to_string();
                existing.rom_filename = filename;
                existing.file_size_bytes = file_size;
                existing.clean_title = clean_title.clone();
                if !existing.custom_edited && existing.title.trim().is_empty() {
                    existing.title = clean_title;
                }
                discovered_games.push(existing);
            } else {
                added_count += 1;
                discovered_games.push(GameEntry {
                    id: game_id,
                    console_id: emu.id.clone(),
                    rom_rel_path: rel_path,
                    rom_full_path: path.to_string_lossy().to_string(),
                    rom_filename: filename,
                    file_size_bytes: file_size,
                    clean_title: clean_title.clone(),
                    title: clean_title,
                    description: None,
                    cover_file: None,
                    cover_full_path: None,
                    release_year: None,
                    developer: None,
                    genre: None,
                    play_count: 0,
                    last_played: None,
                    favorite: false,
                    custom_edited: false,
                    metadata_source: None,
                });
            }
        }
    }

    let removed_count = existing_by_id.len();

    discovered_games.sort_by(|a, b| a.title.to_lowercase().cmp(&b.title.to_lowercase()));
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
}
