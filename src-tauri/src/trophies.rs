use crate::models::{AchievementItem, GameAchievementsDetail, GameAchievementsSummary, GameEntry};
use crate::workspace::emulators_dir;
use chrono::{DateTime, Utc};
use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};

/// Console IDs supported by offline PlayStation local trophy readers.
pub fn is_local_trophy_console(console_id: &str) -> bool {
    matches!(console_id, "ps3" | "ps4" | "psvita")
}

#[derive(Debug, Clone)]
struct ParsedTrophySet {
    title_name: String,
    folder_id: String,
    trophies: Vec<AchievementItem>,
}

fn unescape_xml(raw: &str) -> String {
    raw.replace("&amp;", "&")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("&apos;", "'")
        .replace("&#39;", "'")
        .replace("&#10;", " ")
        .replace("&#13;", "")
        .trim()
        .to_string()
}

fn extract_tag_text(block: &str, tag: &str) -> Option<String> {
    let open = format!("<{}", tag);
    let start_pos = block.find(&open)?;
    let after_open = &block[start_pos + open.len()..];
    let gt = after_open.find('>')?;
    let content = &after_open[gt + 1..];
    let close = format!("</{}>", tag);
    let end_pos = content.find(&close)?;
    Some(unescape_xml(&content[..end_pos]))
}

fn extract_attr(header: &str, attr: &str) -> Option<String> {
    let needle = format!("{}=\"", attr);
    let start = header.find(&needle)? + needle.len();
    let rest = &header[start..];
    let end = rest.find('"')?;
    Some(unescape_xml(&rest[..end]))
}

fn normalize_trophy_grade(ttype: &str) -> Option<String> {
    match ttype.trim().to_uppercase().as_str() {
        "P" | "PLATINUM" => Some("platinum".to_string()),
        "G" | "GOLD" => Some("gold".to_string()),
        "S" | "SILVER" => Some("silver".to_string()),
        "B" | "BRONZE" => Some("bronze".to_string()),
        _ => None,
    }
}

fn trophy_points_for_grade(grade: Option<&str>) -> u32 {
    match grade {
        Some("platinum") => 300,
        Some("gold") => 90,
        Some("silver") => 30,
        Some("bronze") => 15,
        _ => 15,
    }
}

fn format_unix_timestamp(ts: i64) -> Option<String> {
    if ts <= 0 {
        return None;
    }
    DateTime::<Utc>::from_timestamp(ts, 0).map(|dt| dt.to_rfc3339())
}

/// Parses RPCS3 / Vita3K `TROPUSR.DAT` binary unlock table (type-6 records: 112 bytes each).
/// Returns map of `trophy_id -> Option<iso_timestamp>` for unlocked trophies.
fn parse_tropusr_dat(path: &Path) -> HashMap<u32, Option<String>> {
    let mut unlocked = HashMap::new();
    let Ok(bytes) = fs::read(path) else {
        return unlocked;
    };
    if bytes.len() < 64 {
        return unlocked;
    }
    // Check magic 0x818F54AD (big-endian PS3/Vita TROPUSR.DAT)
    if bytes[0..4] != [0x81, 0x8F, 0x54, 0xAD] {
        return unlocked;
    }

    // Walk big-endian section headers starting at offset 0x40 (64) or scan for type-6 blocks.
    // Standard TROPUSR.DAT header: 0x00..0x04 magic, 0x04..0x08 version, 0x08..0x10 file size,
    // 0x10..0x14 entry table count. Each section descriptor is 32 bytes starting at 0x40:
    //   u32 type, u32 entry_size, u32 entry_count, u32 pad, u64 offset, u64 pad
    let table_count =
        u32::from_be_bytes([bytes[0x10], bytes[0x11], bytes[0x12], bytes[0x13]]) as usize;
    let mut pos = 0x40usize;
    for _ in 0..table_count.min(16) {
        if pos + 32 > bytes.len() {
            break;
        }
        let sec_type =
            u32::from_be_bytes([bytes[pos], bytes[pos + 1], bytes[pos + 2], bytes[pos + 3]]);
        let entry_size = u32::from_be_bytes([
            bytes[pos + 4],
            bytes[pos + 5],
            bytes[pos + 6],
            bytes[pos + 7],
        ]) as usize;
        let entry_count = u32::from_be_bytes([
            bytes[pos + 8],
            bytes[pos + 9],
            bytes[pos + 10],
            bytes[pos + 11],
        ]) as usize;
        let offset = u64::from_be_bytes([
            bytes[pos + 16],
            bytes[pos + 17],
            bytes[pos + 18],
            bytes[pos + 19],
            bytes[pos + 20],
            bytes[pos + 21],
            bytes[pos + 22],
            bytes[pos + 23],
        ]) as usize;
        pos += 32;

        // Type 6 = Trophy unlock state entries (entry_size typically 112 bytes)
        // Inside each entry:
        //   +0x00..0x04: u32 sequence / trophy_id (or +0x10 u32 trophy_id)
        //   +0x14..0x18: u32 state (1 = unlocked, 0 = locked)
        //   +0x20..0x28: u64 timestamp (microseconds since 0001-01-01 AD in PS3 epoch)
        if sec_type == 6 && entry_size >= 48 {
            for idx in 0..entry_count.min(512) {
                let base = offset.saturating_add(idx.saturating_mul(entry_size));
                if base + 48 > bytes.len() {
                    break;
                }
                let trophy_id = u32::from_be_bytes([
                    bytes[base + 16],
                    bytes[base + 17],
                    bytes[base + 18],
                    bytes[base + 19],
                ]);
                let state = u32::from_be_bytes([
                    bytes[base + 20],
                    bytes[base + 21],
                    bytes[base + 22],
                    bytes[base + 23],
                ]);
                if state == 1 {
                    // Convert PS3 Gregorian microseconds (since 0001-01-01) to Unix seconds if valid
                    let ps_us = u64::from_be_bytes([
                        bytes[base + 32],
                        bytes[base + 33],
                        bytes[base + 34],
                        bytes[base + 35],
                        bytes[base + 36],
                        bytes[base + 37],
                        bytes[base + 38],
                        bytes[base + 39],
                    ]);
                    const UNIX_EPOCH_OFFSET_US: u64 = 62_135_596_800_000_000;
                    let iso = if ps_us > UNIX_EPOCH_OFFSET_US {
                        let unix_secs = ((ps_us - UNIX_EPOCH_OFFSET_US) / 1_000_000) as i64;
                        format_unix_timestamp(unix_secs)
                    } else {
                        None
                    };
                    unlocked.insert(trophy_id, iso);
                }
            }
        }
    }

    unlocked
}

/// Parses `TROPCONF.SFM` / `TROP.SFM` / shadPS4 `TROP.XML` into a `ParsedTrophySet`.
fn parse_trophy_xml(
    xml: &str,
    folder_id: &str,
    icon_dir: &Path,
    dat_unlocks: Option<&HashMap<u32, Option<String>>>,
) -> Option<ParsedTrophySet> {
    let title_name = extract_tag_text(xml, "title-name").unwrap_or_else(|| folder_id.to_string());
    let mut trophies = Vec::new();
    let mut cursor = 0usize;

    while let Some(rel_start) = xml[cursor..].find("<trophy ") {
        let abs_start = cursor + rel_start;
        let Some(rel_end) = xml[abs_start..].find("</trophy>") else {
            break;
        };
        let abs_end = abs_start + rel_end + "</trophy>".len();
        let block = &xml[abs_start..abs_end];
        cursor = abs_end;

        let header_end = block.find('>').unwrap_or(block.len());
        let header = &block[..header_end];

        let id_str = extract_attr(header, "id").unwrap_or_default();
        let id_num = id_str.parse::<u32>().unwrap_or(trophies.len() as u32);
        let ttype = extract_attr(header, "ttype").unwrap_or_else(|| "B".to_string());
        let grade = normalize_trophy_grade(&ttype);
        let points = trophy_points_for_grade(grade.as_deref());

        let xml_unlocked = extract_attr(header, "unlockstate")
            .map(|v| v.eq_ignore_ascii_case("true") || v == "1")
            .unwrap_or(false);
        let xml_ts = extract_attr(header, "timestamp")
            .and_then(|v| v.parse::<i64>().ok())
            .and_then(format_unix_timestamp);

        let (unlocked, unlocked_at) = if xml_unlocked {
            (true, xml_ts)
        } else if let Some(map) = dat_unlocks {
            if let Some(ts) = map.get(&id_num) {
                (true, ts.clone())
            } else {
                (false, None)
            }
        } else {
            (false, None)
        };

        let name =
            extract_tag_text(block, "name").unwrap_or_else(|| format!("Troféu #{:03}", id_num));
        let detail = extract_tag_text(block, "detail").unwrap_or_default();

        // Find matching local trophy icon (`TROP000.PNG` / `trop000.png`)
        let icon_candidates = [
            format!("TROP{:03}.PNG", id_num),
            format!("TROP{:03}.png", id_num),
            format!("trop{:03}.png", id_num),
        ];
        let badge_full_path = icon_candidates
            .iter()
            .map(|c| icon_dir.join(c))
            .find(|p| p.is_file())
            .map(|p| p.to_string_lossy().to_string());

        trophies.push(AchievementItem {
            id: format!("{}_{:03}", folder_id, id_num),
            title: name,
            description: detail,
            points,
            grade,
            unlocked,
            unlocked_hardcore: unlocked,
            unlocked_at,
            badge_full_path,
        });
    }

    if trophies.is_empty() {
        return None;
    }

    Some(ParsedTrophySet {
        title_name,
        folder_id: folder_id.to_string(),
        trophies,
    })
}

fn scan_rpcs3_trophies(workspace: &Path) -> Vec<ParsedTrophySet> {
    let mut sets = Vec::new();
    let base = emulators_dir(workspace)
        .join("ps3")
        .join("dev_hdd0")
        .join("home");
    let Ok(homes) = fs::read_dir(&base) else {
        return sets;
    };
    for home in homes.flatten() {
        let trophy_root = home.path().join("trophy");
        let Ok(entries) = fs::read_dir(&trophy_root) else {
            continue;
        };
        for entry in entries.flatten() {
            let dir = entry.path();
            if !dir.is_dir() {
                continue;
            }
            let conf = dir.join("TROPCONF.SFM");
            if !conf.is_file() {
                continue;
            }
            let Ok(xml) = fs::read_to_string(&conf) else {
                continue;
            };
            let dat = parse_tropusr_dat(&dir.join("TROPUSR.DAT"));
            let folder_id = entry.file_name().to_string_lossy().to_string();
            if let Some(set) = parse_trophy_xml(&xml, &folder_id, &dir, Some(&dat)) {
                sets.push(set);
            }
        }
    }
    sets
}

fn scan_shadps4_trophies(workspace: &Path) -> Vec<ParsedTrophySet> {
    let mut sets = Vec::new();
    let base = emulators_dir(workspace)
        .join("ps4")
        .join("user")
        .join("game_data");
    let Ok(games) = fs::read_dir(&base) else {
        return sets;
    };
    for game_dir in games.flatten() {
        let trophy_files = game_dir.path().join("TrophyFiles");
        let Ok(slots) = fs::read_dir(&trophy_files) else {
            continue;
        };
        let folder_id = game_dir.file_name().to_string_lossy().to_string();
        for slot in slots.flatten() {
            let slot_path = slot.path();
            let xml_path = slot_path.join("Xml").join("TROP.XML");
            if !xml_path.is_file() {
                continue;
            }
            let Ok(xml) = fs::read_to_string(&xml_path) else {
                continue;
            };
            let icons_dir = slot_path.join("Icons");
            if let Some(set) = parse_trophy_xml(&xml, &folder_id, &icons_dir, None) {
                sets.push(set);
            }
        }
    }
    sets
}

fn scan_vita3k_trophies(workspace: &Path) -> Vec<ParsedTrophySet> {
    let mut sets = Vec::new();
    let data_dir = emulators_dir(workspace).join("psvita").join("data");
    let roots = [
        data_dir.join("ux0").join("user").join("00").join("trophy"),
        data_dir.join("ur0").join("user").join("00").join("trophy"),
    ];
    for root in roots {
        let conf_root = root.join("conf");
        let Ok(entries) = fs::read_dir(&conf_root) else {
            continue;
        };
        for entry in entries.flatten() {
            let dir = entry.path();
            if !dir.is_dir() {
                continue;
            }
            let conf = if dir.join("TROP.SFM").is_file() {
                dir.join("TROP.SFM")
            } else if dir.join("TROPCONF.SFM").is_file() {
                dir.join("TROPCONF.SFM")
            } else {
                continue;
            };
            let Ok(xml) = fs::read_to_string(&conf) else {
                continue;
            };
            let folder_id = entry.file_name().to_string_lossy().to_string();
            let dat_path = root.join("data").join(&folder_id).join("TROPUSR.DAT");
            let dat = parse_tropusr_dat(&dat_path);
            if let Some(set) = parse_trophy_xml(&xml, &folder_id, &dir, Some(&dat)) {
                sets.push(set);
            }
        }
    }
    sets
}

fn normalize_match_key(s: &str) -> String {
    s.to_lowercase()
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() { c } else { ' ' })
        .collect::<String>()
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

fn match_trophy_set_to_game<'a>(
    game: &GameEntry,
    sets: &'a [ParsedTrophySet],
) -> Option<&'a ParsedTrophySet> {
    let game_key = normalize_match_key(&game.clean_title);
    let title_key = normalize_match_key(&game.title);
    let fname_upper = game.rom_filename.to_uppercase();

    // 1. Direct CUSA/NPWR ID embedded in filename
    for set in sets {
        let fid = set.folder_id.to_uppercase();
        if fid.len() >= 6 && fname_upper.contains(&fid) {
            return Some(set);
        }
    }

    // 2. Exact normalized title match
    for set in sets {
        let sk = normalize_match_key(&set.title_name);
        if !sk.is_empty() && (sk == game_key || sk == title_key) {
            return Some(set);
        }
    }

    // 3. Token overlap best score
    let target_tokens: Vec<&str> = game_key
        .split_whitespace()
        .filter(|t| t.len() >= 2)
        .collect();
    if target_tokens.is_empty() {
        return None;
    }

    let mut best: Option<(usize, &ParsedTrophySet)> = None;
    for set in sets {
        let sk = normalize_match_key(&set.title_name);
        let set_tokens: Vec<&str> = sk.split_whitespace().filter(|t| t.len() >= 2).collect();
        if set_tokens.is_empty() {
            continue;
        }
        let overlap = target_tokens
            .iter()
            .filter(|t| set_tokens.contains(*t))
            .count();
        let min_len = target_tokens.len().min(set_tokens.len());
        if overlap > 0 && overlap * 2 >= min_len && best.map(|(b, _)| overlap > b).unwrap_or(true) {
            best = Some((overlap, set));
        }
    }

    best.map(|(_, s)| s)
}

fn build_summary_from_set(game_id: &str, set: &ParsedTrophySet) -> GameAchievementsSummary {
    let total_count = set.trophies.len() as u32;
    let unlocked_count = set.trophies.iter().filter(|t| t.unlocked).count() as u32;
    let total_points: u32 = set.trophies.iter().map(|t| t.points).sum();
    let earned_points: u32 = set
        .trophies
        .iter()
        .filter(|t| t.unlocked)
        .map(|t| t.points)
        .sum();
    let completion_pct = if total_count > 0 {
        ((unlocked_count as f32 / total_count as f32) * 100.0 * 10.0).round() / 10.0
    } else {
        0.0
    };

    let count_grade = |g: &str| {
        set.trophies
            .iter()
            .filter(|t| t.unlocked && t.grade.as_deref() == Some(g))
            .count() as u32
    };

    GameAchievementsSummary {
        game_id: game_id.to_string(),
        provider: "local_trophy".to_string(),
        external_id: Some(set.folder_id.clone()),
        external_url: None,
        unlocked_count,
        unlocked_hardcore_count: unlocked_count,
        total_count,
        earned_points,
        total_points,
        completion_pct,
        mastered: total_count > 0 && unlocked_count == total_count,
        beaten: false,
        platinum_count: count_grade("platinum"),
        gold_count: count_grade("gold"),
        silver_count: count_grade("silver"),
        bronze_count: count_grade("bronze"),
        updated_at: Utc::now().to_rfc3339(),
    }
}

/// Scans offline PlayStation trophy folders (RPCS3, shadPS4, Vita3K) for all matching games.
pub fn scan_all_local_trophy_summaries(
    workspace: &Path,
    games: &[GameEntry],
) -> HashMap<String, GameAchievementsSummary> {
    let mut out = HashMap::new();
    let has_ps3 = games.iter().any(|g| g.console_id == "ps3");
    let has_ps4 = games.iter().any(|g| g.console_id == "ps4");
    let has_vita = games.iter().any(|g| g.console_id == "psvita");

    let ps3_sets = if has_ps3 {
        scan_rpcs3_trophies(workspace)
    } else {
        Vec::new()
    };
    let ps4_sets = if has_ps4 {
        scan_shadps4_trophies(workspace)
    } else {
        Vec::new()
    };
    let vita_sets = if has_vita {
        scan_vita3k_trophies(workspace)
    } else {
        Vec::new()
    };

    for game in games {
        let sets = match game.console_id.as_str() {
            "ps3" => &ps3_sets,
            "ps4" => &ps4_sets,
            "psvita" => &vita_sets,
            _ => continue,
        };
        if let Some(matched) = match_trophy_set_to_game(game, sets) {
            out.insert(game.id.clone(), build_summary_from_set(&game.id, matched));
        }
    }

    out
}

/// Loads full offline PlayStation trophy details for a single game (RPCS3 / shadPS4 / Vita3K).
pub fn get_local_game_trophies(
    workspace: &Path,
    game: &GameEntry,
) -> Option<GameAchievementsDetail> {
    let sets = match game.console_id.as_str() {
        "ps3" => scan_rpcs3_trophies(workspace),
        "ps4" => scan_shadps4_trophies(workspace),
        "psvita" => scan_vita3k_trophies(workspace),
        _ => return None,
    };

    let matched = match_trophy_set_to_game(game, &sets)?;
    let summary = build_summary_from_set(&game.id, matched);

    Some(GameAchievementsDetail {
        summary,
        rom_hash: None,
        match_method: "local_files".to_string(),
        achievements: matched.trophies.clone(),
        warning: None,
    })
}

/// Returns directories containing local trophy icons to allow in Tauri's `assetProtocol` scope.
pub fn local_trophy_icon_dirs(workspace: &Path) -> Vec<PathBuf> {
    let emu = emulators_dir(workspace);
    vec![
        emu.join("ps3").join("dev_hdd0").join("home"),
        emu.join("ps4").join("user").join("game_data"),
        emu.join("psvita").join("data"),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_parse_shadps4_trophy_xml() {
        let xml = r#"<?xml version="1.0" encoding="utf-8"?>
<trophyconf version="1.1">
  <title-name>Bloodborne</title-name>
  <trophy id="000" hidden="no" ttype="P" unlockstate="false">
    <name>Bloodborne</name>
    <detail>All trophies acquired.</detail>
  </trophy>
  <trophy id="001" hidden="no" ttype="B" unlockstate="true" timestamp="1700000000">
    <name>Father Gascoigne</name>
    <detail>Defeat the beast &amp; hunter.</detail>
  </trophy>
</trophyconf>"#;

        let parsed = parse_trophy_xml(xml, "CUSA00900", Path::new("."), None).unwrap();
        assert_eq!(parsed.title_name, "Bloodborne");
        assert_eq!(parsed.trophies.len(), 2);
        assert!(!parsed.trophies[0].unlocked);
        assert_eq!(parsed.trophies[0].grade.as_deref(), Some("platinum"));
        assert!(parsed.trophies[1].unlocked);
        assert_eq!(parsed.trophies[1].description, "Defeat the beast & hunter.");
        assert!(parsed.trophies[1].unlocked_at.is_some());
    }
}
