use crate::models::{
    Catalog, EmulatorCatalogEntry, GameEntry, MetadataProgressEvent, MetadataSettings,
    UpdateGamePayload,
};
use crate::workspace::{
    covers_dir, hydrate_game_paths, load_library_cache, metadata_dir, save_library_cache,
};
use chrono::{Duration as ChronoDuration, Utc};
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};
use std::fs;
use std::path::Path;
use std::time::Duration;
use tauri::{AppHandle, Emitter};

#[derive(Debug, Default)]
struct ScrapedMetadata {
    title: Option<String>,
    description: Option<String>,
    cover_url: Option<String>,
    release_year: Option<String>,
    developer: Option<String>,
    genre: Option<String>,
    source: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct LibretroIndexCache {
    repo: String,
    fetched_at: String,
    files: Vec<String>,
}

fn build_client() -> Result<reqwest::Client, String> {
    reqwest::Client::builder()
        .user_agent("ZeroLauncher/0.1.0 (https://github.com/BYTE-JoseLucas/ZeroLauncher)")
        .timeout(Duration::from_secs(20))
        .build()
        .map_err(|e| e.to_string())
}

fn has_screenscraper_credentials(settings: &MetadataSettings) -> bool {
    !settings.screenscraper_dev_id.trim().is_empty()
        && !settings.screenscraper_dev_pass.trim().is_empty()
}

fn has_rawg_credentials(settings: &MetadataSettings) -> bool {
    !settings.rawg_api_key.trim().is_empty()
}

fn has_text_metadata_provider(settings: &MetadataSettings) -> bool {
    match settings.provider.as_str() {
        "libretro" => false,
        "screenscraper" => has_screenscraper_credentials(settings),
        "rawg" => has_rawg_credentials(settings),
        _ => has_screenscraper_credentials(settings) || has_rawg_credentials(settings),
    }
}

/// Provider 1: ScreenScraper.fr (supports platform filtering & PT-BR descriptions)
async fn query_screenscraper(
    client: &reqwest::Client,
    game: &GameEntry,
    emu: &EmulatorCatalogEntry,
    settings: &MetadataSettings,
) -> Option<ScrapedMetadata> {
    if !has_screenscraper_credentials(settings) {
        return None;
    }

    let system_id = emu.screenscraper_system_id?;
    let mut url = format!(
        "https://www.screenscraper.fr/api2/jeuInfos.php?devid={}&devpassword={}&softname=ZeroLauncher&output=json&systemeid={}&romnom={}",
        urlencoding::encode(settings.screenscraper_dev_id.trim()),
        urlencoding::encode(settings.screenscraper_dev_pass.trim()),
        system_id,
        urlencoding::encode(&game.rom_filename),
    );

    if !settings.screenscraper_user.trim().is_empty()
        && !settings.screenscraper_pass.trim().is_empty()
    {
        url.push_str(&format!(
            "&ssid={}&sspassword={}",
            urlencoding::encode(settings.screenscraper_user.trim()),
            urlencoding::encode(settings.screenscraper_pass.trim())
        ));
    }

    let resp = client.get(&url).send().await.ok()?;
    if !resp.status().is_success() {
        return None;
    }

    let json: serde_json::Value = resp.json().await.ok()?;
    let jeu = json.get("response")?.get("jeu")?;

    let title = pick_localized_text(jeu.get("noms"), "region", &["br", "us", "wor", "eu", "ss"]);
    let description =
        pick_localized_text(jeu.get("synopsis"), "langue", &["pt", "br", "en", "es"]);
    let release_year = jeu
        .get("dates")
        .and_then(|d| d.as_array())
        .and_then(|arr| arr.first())
        .and_then(|item| item.get("text"))
        .and_then(|t| t.as_str())
        .map(|s| s.chars().take(4).collect::<String>());
    let developer = jeu
        .get("developpeur")
        .and_then(|d| d.get("text"))
        .and_then(|t| t.as_str())
        .map(|s| s.to_string());
    let genre = jeu
        .get("genres")
        .and_then(|g| g.as_array())
        .and_then(|arr| arr.first())
        .and_then(|first| pick_localized_text(first.get("noms"), "langue", &["pt", "en"]));

    let cover_url = jeu.get("medias").and_then(|m| m.as_array()).and_then(|arr| {
        for preferred_region in ["us", "wor", "br", "eu", "jp"] {
            if let Some(found) = arr.iter().find(|media| {
                media.get("type").and_then(|t| t.as_str()) == Some("box-2D")
                    && media.get("region").and_then(|r| r.as_str()) == Some(preferred_region)
            }) {
                if let Some(u) = found.get("url").and_then(|u| u.as_str()) {
                    return Some(u.to_string());
                }
            }
        }
        arr.iter()
            .find(|media| {
                matches!(
                    media.get("type").and_then(|t| t.as_str()),
                    Some("box-2D") | Some("box-3D") | Some("ss")
                )
            })
            .and_then(|m| m.get("url"))
            .and_then(|u| u.as_str())
            .map(|s| s.to_string())
    });

    Some(ScrapedMetadata {
        title,
        description,
        cover_url,
        release_year,
        developer,
        genre,
        source: "ScreenScraper".to_string(),
    })
}

fn pick_localized_text(
    arr_val: Option<&serde_json::Value>,
    key_field: &str,
    preferred: &[&str],
) -> Option<String> {
    let arr = arr_val?.as_array()?;
    for pref in preferred {
        if let Some(item) = arr
            .iter()
            .find(|v| v.get(key_field).and_then(|k| k.as_str()) == Some(*pref))
        {
            if let Some(text) = item.get("text").and_then(|t| t.as_str()) {
                let trimmed = text.trim();
                if !trimmed.is_empty() {
                    return Some(trimmed.to_string());
                }
            }
        }
    }
    arr.first()
        .and_then(|v| v.get("text"))
        .and_then(|t| t.as_str())
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
}

/// Provider 2: RAWG.io API (free API key, supports platform filter + descriptions + cover art)
async fn query_rawg(
    client: &reqwest::Client,
    game: &GameEntry,
    emu: &EmulatorCatalogEntry,
    settings: &MetadataSettings,
) -> Option<ScrapedMetadata> {
    if !has_rawg_credentials(settings) {
        return None;
    }
    let api_key = settings.rawg_api_key.trim();

    let mut url = format!(
        "https://api.rawg.io/api/games?key={}&search={}&page_size=3",
        urlencoding::encode(api_key),
        urlencoding::encode(&game.clean_title)
    );
    if let Some(pid) = emu.rawg_platform_id {
        url.push_str(&format!("&platforms={}", pid));
    }

    let resp = client.get(&url).send().await.ok()?;
    if !resp.status().is_success() {
        return None;
    }

    let json: serde_json::Value = resp.json().await.ok()?;
    let first = json.get("results")?.as_array()?.first()?;
    let rawg_id = first.get("id")?.as_u64()?;
    let title = first
        .get("name")
        .and_then(|v| v.as_str())
        .map(|s| s.to_string());
    let cover_url = first
        .get("background_image")
        .and_then(|v| v.as_str())
        .map(|s| s.to_string());
    let release_year = first
        .get("released")
        .and_then(|v| v.as_str())
        .map(|s| s.chars().take(4).collect::<String>());
    let genre = first
        .get("genres")
        .and_then(|g| g.as_array())
        .and_then(|arr| arr.first())
        .and_then(|v| v.get("name"))
        .and_then(|n| n.as_str())
        .map(|s| s.to_string());

    // Fetch full details for synopsis & developer
    let detail_url = format!(
        "https://api.rawg.io/api/games/{}?key={}",
        rawg_id,
        urlencoding::encode(api_key)
    );
    let mut description = None;
    let mut developer = None;
    if let Ok(detail_resp) = client.get(&detail_url).send().await {
        if let Ok(detail_json) = detail_resp.json::<serde_json::Value>().await {
            description = detail_json
                .get("description_raw")
                .and_then(|v| v.as_str())
                .map(|s| s.trim().to_string())
                .filter(|s| !s.is_empty());
            developer = detail_json
                .get("developers")
                .and_then(|d| d.as_array())
                .and_then(|arr| arr.first())
                .and_then(|v| v.get("name"))
                .and_then(|n| n.as_str())
                .map(|s| s.to_string());
        }
    }

    Some(ScrapedMetadata {
        title,
        description,
        cover_url,
        release_year,
        developer,
        genre,
        source: "RAWG".to_string(),
    })
}

fn sanitize_libretro_name(name: &str) -> String {
    name.chars()
        .map(|c| match c {
            '&' | '*' | '/' | ':' | '`' | '<' | '>' | '?' | '\\' | '|' | '"' => '_',
            _ => c,
        })
        .collect()
}

fn libretro_repo_name(system_name: &str) -> String {
    system_name.trim().replace(' ', "_")
}

fn libretro_raw_url(repo: &str, folder: &str, filename: &str) -> String {
    format!(
        "https://raw.githubusercontent.com/libretro-thumbnails/{}/master/{}/{}",
        urlencoding::encode(repo),
        folder,
        urlencoding::encode(filename)
    )
}

fn libretro_raw_boxart_url(repo: &str, filename: &str) -> String {
    libretro_raw_url(repo, "Named_Boxarts", filename)
}

fn strip_bracketed_tags(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    let mut paren_depth: u32 = 0;
    let mut bracket_depth: u32 = 0;
    let mut brace_depth: u32 = 0;

    for ch in input.chars() {
        match ch {
            '(' => paren_depth += 1,
            ')' => {
                if paren_depth > 0 {
                    paren_depth -= 1;
                }
            }
            '[' => bracket_depth += 1,
            ']' => {
                if bracket_depth > 0 {
                    bracket_depth -= 1;
                }
            }
            '{' => brace_depth += 1,
            '}' => {
                if brace_depth > 0 {
                    brace_depth -= 1;
                }
            }
            _ => {
                if paren_depth == 0 && bracket_depth == 0 && brace_depth == 0 {
                    out.push(ch);
                }
            }
        }
    }
    out
}

fn normalize_for_match(raw: &str) -> String {
    let no_ext = raw.strip_suffix(".png").unwrap_or(raw);
    let stripped = strip_bracketed_tags(no_ext).to_lowercase();
    // Normalize ", the" / ", a" / ", an" (both at end and before subtitle dash)
    let stripped = stripped
        .replace(", the ", " ")
        .replace(", the-", " ")
        .replace(", a ", " ")
        .replace(", an ", " ");
    let stripped = stripped
        .strip_suffix(", the")
        .or_else(|| stripped.strip_suffix(", a"))
        .or_else(|| stripped.strip_suffix(", an"))
        .unwrap_or(&stripped);

    // Keep alphanumeric characters separated by single spaces
    let mut cleaned = String::with_capacity(stripped.len());
    for ch in stripped.chars() {
        if ch.is_ascii_alphanumeric() {
            cleaned.push(ch);
        } else if ch == '\'' || ch == '’' {
            // Drop apostrophes so "Diddy's" and "Diddys" match cleanly
        } else {
            cleaned.push(' ');
        }
    }

    let mut tokens: Vec<&str> = cleaned.split_whitespace().collect();
    if matches!(tokens.first().copied(), Some("the") | Some("a") | Some("an")) {
        tokens.remove(0);
    }

    let normalized_tokens: Vec<&str> = tokens
        .into_iter()
        .map(|tok| match tok {
            "ii" => "2",
            "iii" => "3",
            "iv" => "4",
            "vi" => "6",
            "vii" => "7",
            "viii" => "8",
            "ix" => "9",
            _ => tok,
        })
        .collect();

    normalized_tokens.join(" ")
}

fn extract_number_tokens(normalized: &str) -> Vec<&str> {
    normalized
        .split_whitespace()
        .filter(|t| t.chars().all(|c| c.is_ascii_digit()))
        .collect()
}

fn boxart_quality_score(filename: &str) -> i32 {
    let mut score: i32 = 0;
    if filename.contains("(USA)") {
        score += 60;
    } else if filename.contains("(USA,") || filename.contains(", USA)") {
        score += 52;
    } else if filename.contains("(World)") {
        score += 45;
    } else if filename.contains("(Europe)") || filename.contains("(Europe,") {
        score += 35;
    } else if filename.contains("(Japan)") || filename.contains("(Japan,") {
        score += 22;
    } else {
        score += 10;
    }

    let lower = filename.to_lowercase();
    for penalty_tag in ["(beta", "(proto", "(sample", "(demo", "(promo", "(kiosk"] {
        if lower.contains(penalty_tag) {
            score -= 50;
        }
    }
    for minor_penalty in [
        "(virtual console)",
        "(switch online)",
        "(classic mini)",
        "collection)",
        "(competition",
        "(rev ",
        "(alt",
        "(unl)",
        "(pirate)",
        "(aftermarket)",
        "(arcade)",
        "(np)",
    ] {
        if lower.contains(minor_penalty) {
            score -= 18;
        }
    }

    let paren_count = filename.matches('(').count() as i32;
    if paren_count > 1 {
        score -= (paren_count - 1) * 4;
    }

    score
}

fn levenshtein_distance(a: &str, b: &str) -> usize {
    let b_chars: Vec<char> = b.chars().collect();
    let m = b_chars.len();
    let mut prev: Vec<usize> = (0..=m).collect();
    let mut curr: Vec<usize> = vec![0; m + 1];

    for (i, ca) in a.chars().enumerate() {
        curr[0] = i + 1;
        for (j, &cb) in b_chars.iter().enumerate() {
            let cost = usize::from(ca != cb);
            curr[j + 1] = (prev[j + 1] + 1)
                .min(curr[j] + 1)
                .min(prev[j] + cost);
        }
        std::mem::swap(&mut prev, &mut curr);
    }

    prev[m]
}

fn find_best_libretro_match(files: &[String], rom_filename: &str, clean_title: &str) -> Option<String> {
    let stem = Path::new(rom_filename)
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or(clean_title);

    // Stage 1: Exact sanitized stem match
    let exact_target = format!("{}.png", sanitize_libretro_name(stem)).to_lowercase();
    if let Some(found) = files.iter().find(|f| f.to_lowercase() == exact_target) {
        return Some(found.clone());
    }

    let query_norm = normalize_for_match(clean_title);
    let stem_norm = normalize_for_match(stem);
    if query_norm.is_empty() && stem_norm.is_empty() {
        return None;
    }

    // Stage 2: Exact normalized title match, preferring clean USA/World/Europe retail boxart
    let mut exact_norm_best: Option<(i32, &String)> = None;
    for file in files {
        let cand_norm = normalize_for_match(file);
        if (!query_norm.is_empty() && cand_norm == query_norm)
            || (!stem_norm.is_empty() && cand_norm == stem_norm)
        {
            let score = boxart_quality_score(file);
            if exact_norm_best.map_or(true, |(best_score, _)| score > best_score) {
                exact_norm_best = Some((score, file));
            }
        }
    }
    if let Some((_, best)) = exact_norm_best {
        return Some(best.clone());
    }

    // Stage 3: Smart prefix & high-similarity fuzzy match (preserving sequel numbers)
    let primary_query = if !query_norm.is_empty() {
        &query_norm
    } else {
        &stem_norm
    };
    let query_nums = extract_number_tokens(primary_query);
    let query_len = primary_query.chars().count();
    let mut fuzzy_best: Option<(i32, &String)> = None;

    for file in files {
        let cand_norm = normalize_for_match(file);
        if cand_norm.is_empty() {
            continue;
        }
        let cand_nums = extract_number_tokens(&cand_norm);
        if query_nums != cand_nums {
            continue;
        }

        let cand_len = cand_norm.chars().count();
        let quality = boxart_quality_score(file);

        // Case A: Query has extra suffix (e.g. "super bomberman 5 gold cartridge" -> "super bomberman 5"
        // or "super street fighter 2 new challengers" -> "super street fighter 2")
        let mut match_score: Option<i32> = None;
        if primary_query.starts_with(&format!("{} ", cand_norm))
            && (cand_norm.split_whitespace().count() >= 2 || cand_len >= 8)
        {
            let coverage = ((cand_len as f64 / query_len.max(1) as f64) * 200.0) as i32;
            match_score = Some(750 + coverage + quality);
        } else if cand_norm.starts_with(&format!("{} ", primary_query))
            && primary_query.split_whitespace().count() >= 2
            && (query_len as f64 / cand_len.max(1) as f64) >= 0.72
        {
            let coverage = ((query_len as f64 / cand_len.max(1) as f64) * 180.0) as i32;
            match_score = Some(700 + coverage + quality);
        } else {
            // Case B: High Levenshtein similarity (handles minor spelling diffs like Butoden vs Butouden)
            let max_len = query_len.max(cand_len);
            let min_len = query_len.min(cand_len);
            if max_len >= 6 && (min_len as f64 / max_len as f64) >= 0.80 {
                let dist = levenshtein_distance(primary_query, &cand_norm);
                let sim = 1.0 - (dist as f64 / max_len as f64);
                if sim >= 0.86 {
                    match_score = Some((sim * 1000.0) as i32 + quality);
                }
            }
        }

        if let Some(score) = match_score {
            if fuzzy_best.map_or(true, |(best_score, _)| score > best_score) {
                fuzzy_best = Some((score, file));
            }
        }
    }

    fuzzy_best.map(|(_, f)| f.clone())
}

async fn load_or_fetch_libretro_folder_index(
    client: &reqwest::Client,
    workspace: &Path,
    cache_key: &str,
    repo: &str,
    folder: &str,
    github_token: &str,
) -> Option<Vec<String>> {
    let cache_file = metadata_dir(workspace).join(format!("libretro-index-{}.json", cache_key));

    // Reuse local index cache for 7 days to avoid repeated GitHub API calls
    if let Ok(raw) = fs::read_to_string(&cache_file) {
        if let Ok(cached) = serde_json::from_str::<LibretroIndexCache>(&raw) {
            if cached.repo == format!("{}/{}", repo, folder) && !cached.files.is_empty() {
                if let Ok(ts) = chrono::DateTime::parse_from_rfc3339(&cached.fetched_at) {
                    if Utc::now().signed_duration_since(ts.with_timezone(&Utc))
                        < ChronoDuration::days(7)
                    {
                        return Some(cached.files);
                    }
                }
            }
        }
    }

    let root_url = format!(
        "https://api.github.com/repos/libretro-thumbnails/{}/git/trees/master",
        urlencoding::encode(repo)
    );
    let mut req = client.get(&root_url);
    if !github_token.trim().is_empty() {
        req = req.header("Authorization", format!("Bearer {}", github_token.trim()));
    }
    let root_resp = req.send().await.ok()?;
    if !root_resp.status().is_success() {
        return None;
    }
    let root_json: serde_json::Value = root_resp.json().await.ok()?;
    let target_tree_url = root_json
        .get("tree")?
        .as_array()?
        .iter()
        .find(|item| item.get("path").and_then(|p| p.as_str()) == Some(folder))
        .and_then(|item| item.get("url"))
        .and_then(|u| u.as_str())?
        .to_string();

    let mut tree_req = client.get(&target_tree_url);
    if !github_token.trim().is_empty() {
        tree_req = tree_req.header("Authorization", format!("Bearer {}", github_token.trim()));
    }
    let tree_resp = tree_req.send().await.ok()?;
    if !tree_resp.status().is_success() {
        return None;
    }
    let tree_json: serde_json::Value = tree_resp.json().await.ok()?;
    let files: Vec<String> = tree_json
        .get("tree")?
        .as_array()?
        .iter()
        .filter_map(|item| item.get("path").and_then(|p| p.as_str()))
        .filter(|p| p.to_lowercase().ends_with(".png"))
        .map(|p| p.to_string())
        .collect();

    if files.is_empty() {
        return None;
    }

    let _ = fs::create_dir_all(metadata_dir(workspace));
    let cache_obj = LibretroIndexCache {
        repo: format!("{}/{}", repo, folder),
        fetched_at: Utc::now().to_rfc3339(),
        files: files.clone(),
    };
    if let Ok(serialized) = serde_json::to_string(&cache_obj) {
        let _ = fs::write(&cache_file, serialized);
    }

    Some(files)
}

async fn load_or_fetch_libretro_index(
    client: &reqwest::Client,
    workspace: &Path,
    emu: &EmulatorCatalogEntry,
    github_token: &str,
) -> Option<Vec<String>> {
    let system_name = emu.libretro_system_name.as_deref()?;
    let repo = libretro_repo_name(system_name);
    load_or_fetch_libretro_folder_index(
        client,
        workspace,
        &emu.id,
        &repo,
        "Named_Boxarts",
        github_token,
    )
    .await
}

fn url_extension_without_query(url: &str) -> &str {
    let without_query = url.split('?').next().unwrap_or(url);
    Path::new(without_query)
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("")
}

fn is_wikipedia_title_relevant(query_title: &str, wiki_title: &str) -> bool {
    let q_norm = normalize_for_match(query_title);
    let w_norm = normalize_for_match(wiki_title);
    if q_norm.is_empty() || w_norm.is_empty() {
        return false;
    }
    let w_lower = wiki_title.to_lowercase();
    if w_lower.contains("disambiguation") || w_lower.starts_with("list of ") {
        return false;
    }

    let q_words: Vec<&str> = q_norm
        .split_whitespace()
        .filter(|w| w.len() >= 2)
        .collect();
    if q_words.is_empty() {
        return false;
    }
    let matches = q_words
        .iter()
        .filter(|qw| w_norm.split_whitespace().any(|ww| ww == **qw || ww.starts_with(*qw)))
        .count();

    // Require at least 50% of meaningful words (or >= 2 words) to overlap
    matches >= 2 || (matches * 2 >= q_words.len() && matches >= 1)
}

/// Provider 4: Libretro Named_Titles (official game title screen fallback) + Satellaview for SNES `BS ` ROMs
async fn query_libretro_secondary_art(
    client: &reqwest::Client,
    workspace: &Path,
    game: &GameEntry,
    emu: &EmulatorCatalogEntry,
    github_token: &str,
    extra_indices: &mut HashMap<String, Option<Vec<String>>>,
) -> Option<ScrapedMetadata> {
    // 1. For SNES `BS ` Broadcast Satellaview ROMs, try the Satellaview boxarts repo first
    if emu.id == "snes" && game.clean_title.to_lowercase().starts_with("bs ") {
        let sat_key = "satellaview-boxarts".to_string();
        if !extra_indices.contains_key(&sat_key) {
            let idx = load_or_fetch_libretro_folder_index(
                client,
                workspace,
                &sat_key,
                "Nintendo_-_Satellaview",
                "Named_Boxarts",
                github_token,
            )
            .await;
            extra_indices.insert(sat_key.clone(), idx);
        }
        if let Some(Some(files)) = extra_indices.get(&sat_key) {
            let trimmed_bs = game
                .clean_title
                .trim_start_matches("BS ")
                .trim_start_matches("bs ");
            if let Some(matched) = find_best_libretro_match(files, &game.rom_filename, trimmed_bs)
                .or_else(|| find_best_libretro_match(files, &game.rom_filename, &game.clean_title))
            {
                return Some(ScrapedMetadata {
                    cover_url: Some(libretro_raw_boxart_url("Nintendo_-_Satellaview", &matched)),
                    source: "Libretro Satellaview".to_string(),
                    ..Default::default()
                });
            }
        }
    }

    // 2. Try Libretro Named_Titles (official game title screen) for this console
    let system_name = emu.libretro_system_name.as_deref()?;
    let repo = libretro_repo_name(system_name);
    let titles_key = format!("{}-titles", emu.id);
    if !extra_indices.contains_key(&titles_key) {
        let idx = load_or_fetch_libretro_folder_index(
            client,
            workspace,
            &titles_key,
            &repo,
            "Named_Titles",
            github_token,
        )
        .await;
        extra_indices.insert(titles_key.clone(), idx);
    }

    if let Some(Some(files)) = extra_indices.get(&titles_key) {
        if let Some(matched) =
            find_best_libretro_match(files, &game.rom_filename, &game.clean_title)
        {
            return Some(ScrapedMetadata {
                cover_url: Some(libretro_raw_url(&repo, "Named_Titles", &matched)),
                source: "Libretro Title Art".to_string(),
                ..Default::default()
            });
        }
    }

    None
}

/// Provider 5: Wikipedia / Wikimedia API (zero API key required! Great fallback for Switch,
/// Japanese exclusives, hacks, and rare ROMs).
async fn query_wikipedia_cover(
    client: &reqwest::Client,
    game: &GameEntry,
    emu: &EmulatorCatalogEntry,
) -> Option<ScrapedMetadata> {
    let queries = vec![
        format!("{} {}", game.clean_title, emu.console_full_name),
        format!("{} video game", game.clean_title),
        game.clean_title.clone(),
    ];

    for query in queries {
        let url = format!(
            "https://en.wikipedia.org/w/api.php?action=query&generator=search&gsrsearch={}&gsrlimit=4&prop=pageimages|extracts&pilicense=any&piprop=thumbnail&pithumbsize=600&exintro=1&explaintext=1&exchars=420&format=json",
            urlencoding::encode(&query)
        );

        let Ok(resp) = client.get(&url).send().await else {
            continue;
        };
        if !resp.status().is_success() {
            continue;
        }
        let Ok(json) = resp.json::<serde_json::Value>().await else {
            continue;
        };
        let Some(pages_obj) = json
            .get("query")
            .and_then(|q| q.get("pages"))
            .and_then(|p| p.as_object())
        else {
            continue;
        };

        let mut pages: Vec<&serde_json::Value> = pages_obj.values().collect();
        pages.sort_by_key(|p| p.get("index").and_then(|i| i.as_u64()).unwrap_or(999));

        for page in pages {
            let page_title = page.get("title").and_then(|t| t.as_str()).unwrap_or("");
            if !is_wikipedia_title_relevant(&game.clean_title, page_title) {
                continue;
            }
            let Some(thumb_url) = page
                .get("thumbnail")
                .and_then(|t| t.get("source"))
                .and_then(|s| s.as_str())
            else {
                continue;
            };
            let ext = url_extension_without_query(thumb_url).to_lowercase();
            // Skip SVG icons/diagrams or non-raster images
            if ext == "svg" || thumb_url.to_lowercase().contains(".svg") {
                continue;
            }

            let description = page
                .get("extract")
                .and_then(|e| e.as_str())
                .map(|s| s.trim().to_string())
                .filter(|s| s.len() >= 40);

            return Some(ScrapedMetadata {
                title: None,
                description,
                cover_url: Some(thumb_url.to_string()),
                release_year: None,
                developer: None,
                genre: None,
                source: "Wikipedia".to_string(),
            });
        }
    }

    None
}

async fn query_libretro_direct_probe(
    client: &reqwest::Client,
    game: &GameEntry,
    repo: &str,
) -> Option<ScrapedMetadata> {
    let stem = Path::new(&game.rom_filename)
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or(&game.clean_title);

    let mut candidates = vec![
        sanitize_libretro_name(stem),
        sanitize_libretro_name(&format!("{} (USA)", game.clean_title)),
        sanitize_libretro_name(&format!("{} (USA, Europe)", game.clean_title)),
        sanitize_libretro_name(&format!("{} (Japan, USA)", game.clean_title)),
        sanitize_libretro_name(&format!("{} (Europe)", game.clean_title)),
        sanitize_libretro_name(&format!("{} (World)", game.clean_title)),
        sanitize_libretro_name(&format!("{} (Japan)", game.clean_title)),
        sanitize_libretro_name(&game.clean_title),
    ];

    if let Some(rest) = game.clean_title.strip_prefix("The ") {
        candidates.push(sanitize_libretro_name(&format!("{}, The (USA)", rest)));
        candidates.push(sanitize_libretro_name(&format!("{}, The (Europe)", rest)));
    }

    let mut seen = HashSet::new();
    for candidate in candidates {
        if !seen.insert(candidate.clone()) {
            continue;
        }
        let filename = format!("{}.png", candidate);
        let url = libretro_raw_boxart_url(repo, &filename);
        if let Ok(resp) = client.head(&url).send().await {
            if resp.status().is_success() {
                return Some(ScrapedMetadata {
                    title: None,
                    description: None,
                    cover_url: Some(url),
                    release_year: None,
                    developer: None,
                    genre: None,
                    source: "Libretro Boxart".to_string(),
                });
            }
        }
    }

    None
}

/// Provider 3: Libretro Thumbnails via official GitHub mirror (zero API key required!)
async fn query_libretro_boxart(
    client: &reqwest::Client,
    game: &GameEntry,
    emu: &EmulatorCatalogEntry,
    index: Option<&[String]>,
) -> Option<ScrapedMetadata> {
    let system_name = emu.libretro_system_name.as_deref()?;
    let repo = libretro_repo_name(system_name);

    if let Some(files) = index {
        if let Some(matched_filename) =
            find_best_libretro_match(files, &game.rom_filename, &game.clean_title)
        {
            return Some(ScrapedMetadata {
                title: None,
                description: None,
                cover_url: Some(libretro_raw_boxart_url(&repo, &matched_filename)),
                release_year: None,
                developer: None,
                genre: None,
                source: "Libretro Boxart".to_string(),
            });
        }
        return None;
    }

    query_libretro_direct_probe(client, game, &repo).await
}

fn resolve_github_symlink_url(cover_url: &str, bytes: &[u8]) -> Option<String> {
    if !cover_url.starts_with("https://raw.githubusercontent.com/") || bytes.len() >= 512 {
        return None;
    }
    let text = std::str::from_utf8(bytes).ok()?.trim();
    if text.is_empty() || text.contains('\n') || text.contains('\r') || text.contains('<') {
        return None;
    }
    let lower = text.to_lowercase();
    if !(lower.ends_with(".png")
        || lower.ends_with(".jpg")
        || lower.ends_with(".jpeg")
        || lower.ends_with(".webp"))
    {
        return None;
    }
    let slash_idx = cover_url.rfind('/')?;
    let base = &cover_url[..=slash_idx];
    let target_filename = text.trim_start_matches("./");
    Some(format!("{}{}", base, urlencoding::encode(target_filename)))
}

async fn download_cover_to_cache(
    client: &reqwest::Client,
    workspace: &Path,
    game_id: &str,
    cover_url: &str,
) -> Result<String, String> {
    let mut current_url = cover_url.to_string();
    let mut content_type = String::new();
    let mut bytes = Vec::new();

    // Follow up to 2 Git symlink hops (common in libretro-thumbnails for Rev 1/Rev 2 ROMs)
    for _ in 0..3 {
        let resp = client
            .get(&current_url)
            .send()
            .await
            .map_err(|e| format!("Erro ao baixar capa: {}", e))?;

        if !resp.status().is_success() {
            return Err(format!("Falha ao baixar capa (HTTP {}).", resp.status()));
        }

        content_type = resp
            .headers()
            .get(reqwest::header::CONTENT_TYPE)
            .and_then(|v| v.to_str().ok())
            .unwrap_or("")
            .to_lowercase();

        let chunk = resp
            .bytes()
            .await
            .map_err(|e| format!("Erro ao ler bytes da capa: {}", e))?;

        if let Some(next_url) = resolve_github_symlink_url(&current_url, &chunk) {
            if next_url != current_url {
                current_url = next_url;
                continue;
            }
        }

        bytes = chunk.to_vec();
        break;
    }

    let url_ext = url_extension_without_query(&current_url).to_lowercase();
    let ext = if content_type.contains("webp") || url_ext == "webp" {
        "webp"
    } else if content_type.contains("png") || url_ext == "png" {
        "png"
    } else {
        "jpg"
    };

    if bytes.len() < 512 {
        return Err("Arquivo de imagem retornado é inválido ou muito pequeno.".to_string());
    }

    let dir = covers_dir(workspace);
    fs::create_dir_all(&dir).map_err(|e| e.to_string())?;

    // Remove previous cover files for this game with other extensions
    for old_ext in ["jpg", "jpeg", "png", "webp"] {
        let old = dir.join(format!("{}.{}", game_id, old_ext));
        if old.exists() {
            let _ = fs::remove_file(old);
        }
    }

    let filename = format!("{}.{}", game_id, ext);
    let dest = dir.join(&filename);
    fs::write(&dest, &bytes).map_err(|e| format!("Erro ao salvar capa local: {}", e))?;

    Ok(filename)
}

fn merge_scraped_result(
    best_meta: &mut Option<ScrapedMetadata>,
    downloaded_cover: &mut Option<String>,
    incoming: ScrapedMetadata,
    downloaded: Option<String>,
) {
    let got_cover = downloaded.is_some();
    if got_cover {
        *downloaded_cover = downloaded;
    }
    match best_meta {
        None => *best_meta = Some(incoming),
        Some(ref mut existing) => {
            if existing.title.is_none() {
                existing.title = incoming.title;
            }
            if existing.description.is_none() {
                existing.description = incoming.description;
            }
            if existing.release_year.is_none() {
                existing.release_year = incoming.release_year;
            }
            if existing.developer.is_none() {
                existing.developer = incoming.developer;
            }
            if existing.genre.is_none() {
                existing.genre = incoming.genre;
            }
            if got_cover && existing.cover_url.is_none() {
                existing.cover_url = incoming.cover_url;
                existing.source = incoming.source;
            }
        }
    }
}

/// Multi-source cover & metadata cascade:
/// Tries configured primary providers first, then Libretro Boxart -> Libretro Titles/Satellaview -> Wikipedia.
/// Importantly, if a source returns a URL that fails to download, it automatically continues to the next source!
async fn scrape_and_download_cascade(
    client: &reqwest::Client,
    workspace: &Path,
    game: &GameEntry,
    emu: &EmulatorCatalogEntry,
    settings: &MetadataSettings,
    libretro_boxart_index: Option<&[String]>,
    extra_indices: &mut HashMap<String, Option<Vec<String>>>,
    need_cover: bool,
) -> (Option<ScrapedMetadata>, Option<String>) {
    let mut best_meta: Option<ScrapedMetadata> = None;
    let mut downloaded_cover: Option<String> = None;

    // Stage 1: ScreenScraper (if selected or auto, and credentials exist)
    if settings.provider == "screenscraper" || settings.provider == "auto" {
        if let Some(meta) = query_screenscraper(client, game, emu, settings).await {
            let cov = if need_cover {
                if let Some(ref u) = meta.cover_url {
                    download_cover_to_cache(client, workspace, &game.id, u).await.ok()
                } else {
                    None
                }
            } else {
                None
            };
            merge_scraped_result(&mut best_meta, &mut downloaded_cover, meta, cov);
        }
    }

    // Stage 2: RAWG (if selected or auto, and still missing text or cover)
    if (settings.provider == "rawg" || settings.provider == "auto")
        && (best_meta.is_none() || (need_cover && downloaded_cover.is_none()))
    {
        if let Some(meta) = query_rawg(client, game, emu, settings).await {
            let cov = if need_cover && downloaded_cover.is_none() {
                if let Some(ref u) = meta.cover_url {
                    download_cover_to_cache(client, workspace, &game.id, u).await.ok()
                } else {
                    None
                }
            } else {
                None
            };
            merge_scraped_result(&mut best_meta, &mut downloaded_cover, meta, cov);
        }
    }

    // Stage 3: Libretro Named_Boxarts (GitHub official mirror + symlink resolution)
    if need_cover && downloaded_cover.is_none() {
        if let Some(meta) = query_libretro_boxart(client, game, emu, libretro_boxart_index).await {
            let cov = if let Some(ref u) = meta.cover_url {
                download_cover_to_cache(client, workspace, &game.id, u).await.ok()
            } else {
                None
            };
            if cov.is_some() {
                merge_scraped_result(&mut best_meta, &mut downloaded_cover, meta, cov);
            }
        }
    }

    // Stage 4: Libretro Satellaview (for SNES BS ROMs) & Named_Titles (official title screen)
    if need_cover && downloaded_cover.is_none() {
        if let Some(meta) = query_libretro_secondary_art(
            client,
            workspace,
            game,
            emu,
            &settings.github_token,
            extra_indices,
        )
        .await
        {
            let cov = if let Some(ref u) = meta.cover_url {
                download_cover_to_cache(client, workspace, &game.id, u).await.ok()
            } else {
                None
            };
            if cov.is_some() {
                merge_scraped_result(&mut best_meta, &mut downloaded_cover, meta, cov);
            }
        }
    }

    // Stage 5: Wikipedia / Wikimedia API (zero-key universal fallback across all consoles & rare ROMs)
    if need_cover && downloaded_cover.is_none() {
        if let Some(meta) = query_wikipedia_cover(client, game, emu).await {
            let cov = if let Some(ref u) = meta.cover_url {
                download_cover_to_cache(client, workspace, &game.id, u).await.ok()
            } else {
                None
            };
            if cov.is_some() {
                merge_scraped_result(&mut best_meta, &mut downloaded_cover, meta, cov);
            }
        }
    }

    (best_meta, downloaded_cover)
}

pub async fn fetch_metadata_for_game(
    workspace: &Path,
    catalog: &Catalog,
    game_id: &str,
    settings: &MetadataSettings,
) -> Result<GameEntry, String> {
    let client = build_client()?;
    let mut cache = load_library_cache(workspace)?;

    let idx = cache
        .games
        .iter()
        .position(|g| g.id == game_id)
        .ok_or_else(|| "Jogo não encontrado no cache.".to_string())?;

    let game_snapshot = cache.games[idx].clone();
    let emu = catalog
        .emulators
        .iter()
        .find(|e| e.id == game_snapshot.console_id)
        .ok_or_else(|| "Console do jogo não encontrado no catálogo.".to_string())?;

    let libretro_index =
        load_or_fetch_libretro_index(&client, workspace, emu, &settings.github_token).await;
    let mut extra_indices = HashMap::new();

    let (scraped_opt, downloaded_cover) = scrape_and_download_cascade(
        &client,
        workspace,
        &game_snapshot,
        emu,
        settings,
        libretro_index.as_deref(),
        &mut extra_indices,
        true,
    )
    .await;

    if let Some(scraped) = scraped_opt {
        let target = &mut cache.games[idx];
        if !target.custom_edited {
            if let Some(t) = scraped.title {
                target.title = t;
            }
            if let Some(d) = scraped.description {
                target.description = Some(d);
            }
        } else if target.description.is_none() {
            target.description = scraped.description;
        }
        if let Some(y) = scraped.release_year {
            target.release_year = Some(y);
        }
        if let Some(dev) = scraped.developer {
            target.developer = Some(dev);
        }
        if let Some(g) = scraped.genre {
            target.genre = Some(g);
        }
        target.metadata_source = Some(scraped.source);
        if let Some(cover_file) = downloaded_cover {
            target.cover_file = Some(cover_file);
        }
    }

    hydrate_game_paths(workspace, &mut cache.games);
    cache.updated_at = Utc::now().to_rfc3339();
    save_library_cache(workspace, &cache)?;

    Ok(cache.games[idx].clone())
}

pub async fn fetch_missing_metadata_batch(
    app: &AppHandle,
    workspace: &Path,
    catalog: &Catalog,
    settings: &MetadataSettings,
    only_missing: bool,
) -> Result<Vec<GameEntry>, String> {
    let client = build_client()?;
    let mut cache = load_library_cache(workspace)?;
    let can_fetch_descriptions = has_text_metadata_provider(settings);

    let target_indices: Vec<usize> = cache
        .games
        .iter()
        .enumerate()
        .filter(|(_, g)| {
            if only_missing {
                let missing_cover = g.cover_file.is_none() || g.cover_full_path.is_none();
                if can_fetch_descriptions {
                    missing_cover || g.description.is_none()
                } else {
                    missing_cover
                }
            } else {
                true
            }
        })
        .map(|(i, _)| i)
        .collect();

    // Preload Libretro boxart index once per distinct console present in target games
    let mut libretro_indices: HashMap<String, Option<Vec<String>>> = HashMap::new();
    let mut extra_indices: HashMap<String, Option<Vec<String>>> = HashMap::new();
    for &idx in &target_indices {
        let console_id = cache.games[idx].console_id.clone();
        if libretro_indices.contains_key(&console_id) {
            continue;
        }
        let fetched = if let Some(emu) = catalog.emulators.iter().find(|e| e.id == console_id) {
            load_or_fetch_libretro_index(&client, workspace, emu, &settings.github_token).await
        } else {
            None
        };
        libretro_indices.insert(console_id, fetched);
    }

    let total = target_indices.len();
    let mut dirty_since_save: usize = 0;

    for (pos, idx) in target_indices.into_iter().enumerate() {
        let snapshot = cache.games[idx].clone();
        let Some(emu) = catalog
            .emulators
            .iter()
            .find(|e| e.id == snapshot.console_id)
        else {
            continue;
        };

        let index_slice = libretro_indices
            .get(&snapshot.console_id)
            .and_then(|opt| opt.as_deref());

        let need_cover =
            snapshot.cover_file.is_none() || snapshot.cover_full_path.is_none() || !only_missing;

        let mut found = false;
        let mut source = None;
        let mut updated_game: Option<GameEntry> = None;

        let (scraped_opt, downloaded_cover) = scrape_and_download_cascade(
            &client,
            workspace,
            &snapshot,
            emu,
            settings,
            index_slice,
            &mut extra_indices,
            need_cover,
        )
        .await;

        if let Some(scraped) = scraped_opt {
            let target = &mut cache.games[idx];
            let mut changed = false;

            if !target.custom_edited {
                if let Some(t) = scraped.title {
                    target.title = t;
                    changed = true;
                }
                if target.description.is_none() {
                    if let Some(d) = scraped.description {
                        target.description = Some(d);
                        changed = true;
                    }
                }
            }
            if target.release_year.is_none() && scraped.release_year.is_some() {
                target.release_year = scraped.release_year;
                changed = true;
            }
            if target.developer.is_none() && scraped.developer.is_some() {
                target.developer = scraped.developer;
                changed = true;
            }
            if target.genre.is_none() && scraped.genre.is_some() {
                target.genre = scraped.genre;
                changed = true;
            }

            if let Some(cover_file) = downloaded_cover {
                target.cover_file = Some(cover_file);
                changed = true;
            }

            if changed {
                found = true;
                source = Some(scraped.source.clone());
                target.metadata_source = Some(scraped.source);
                hydrate_game_paths(workspace, std::slice::from_mut(target));
                updated_game = Some(target.clone());
                dirty_since_save += 1;

                // Persist progressively so covers are not lost if app closes mid-batch
                if dirty_since_save >= 5 {
                    cache.updated_at = Utc::now().to_rfc3339();
                    let _ = save_library_cache(workspace, &cache);
                    dirty_since_save = 0;
                }
            }
        }

        let _ = app.emit(
            "metadata-scrape-progress",
            MetadataProgressEvent {
                current: pos + 1,
                total,
                game_id: snapshot.id,
                game_title: snapshot.title,
                found,
                source,
                updated_game,
            },
        );
    }

    hydrate_game_paths(workspace, &mut cache.games);
    cache.updated_at = Utc::now().to_rfc3339();
    save_library_cache(workspace, &cache)?;

    Ok(cache.games)
}

pub fn update_game_manual(
    workspace: &Path,
    payload: UpdateGamePayload,
) -> Result<GameEntry, String> {
    let mut cache = load_library_cache(workspace)?;
    let idx = cache
        .games
        .iter()
        .position(|g| g.id == payload.game_id)
        .ok_or_else(|| "Jogo não encontrado na biblioteca.".to_string())?;

    let game = &mut cache.games[idx];
    let trimmed_title = payload.title.trim();
    if !trimmed_title.is_empty() {
        game.title = trimmed_title.to_string();
    }
    game.description = payload
        .description
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty());
    game.release_year = payload
        .release_year
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty());
    game.developer = payload
        .developer
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty());
    game.genre = payload
        .genre
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty());
    if let Some(fav) = payload.favorite {
        game.favorite = fav;
    }
    game.custom_edited = true;
    game.metadata_source = Some("Manual".to_string());

    hydrate_game_paths(workspace, &mut cache.games);
    cache.updated_at = Utc::now().to_rfc3339();
    save_library_cache(workspace, &cache)?;

    Ok(cache.games[idx].clone())
}

pub fn set_game_cover_from_local_file(
    workspace: &Path,
    game_id: &str,
    source_image_path: &str,
) -> Result<GameEntry, String> {
    let src = Path::new(source_image_path);
    if !src.is_file() {
        return Err("Arquivo de imagem selecionado não foi encontrado.".to_string());
    }

    let ext = src
        .extension()
        .and_then(|e| e.to_str())
        .map(|e| e.to_lowercase())
        .filter(|e| matches!(e.as_str(), "png" | "jpg" | "jpeg" | "webp"))
        .ok_or_else(|| "Formato de capa inválido. Use PNG, JPG ou WebP.".to_string())?;

    let mut cache = load_library_cache(workspace)?;
    let idx = cache
        .games
        .iter()
        .position(|g| g.id == game_id)
        .ok_or_else(|| "Jogo não encontrado na biblioteca.".to_string())?;

    let dir = covers_dir(workspace);
    fs::create_dir_all(&dir).map_err(|e| e.to_string())?;

    for old_ext in ["jpg", "jpeg", "png", "webp"] {
        let old = dir.join(format!("{}.{}", game_id, old_ext));
        if old.exists() {
            let _ = fs::remove_file(old);
        }
    }

    let filename = format!("{}.{}", game_id, ext);
    let dst = dir.join(&filename);
    fs::copy(src, &dst).map_err(|e| format!("Erro ao copiar imagem da capa: {}", e))?;

    cache.games[idx].cover_file = Some(filename);
    cache.games[idx].custom_edited = true;

    hydrate_game_paths(workspace, &mut cache.games);
    cache.updated_at = Utc::now().to_rfc3339();
    save_library_cache(workspace, &cache)?;

    Ok(cache.games[idx].clone())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_libretro_smart_matching() {
        let files: Vec<String> = vec![
            "Aero Fighters (USA).png",
            "Aladdin (Europe).png",
            "Aladdin (USA) (Beta).png",
            "Aladdin (USA).png",
            "Castlevania - Dracula X (USA) (Castlevania Advance Collection).png",
            "Castlevania - Dracula X (USA).png",
            "Donkey Kong Country (Europe).png",
            "Donkey Kong Country (USA).png",
            "Dragon Ball Z - Super Butouden 2 (Japan).png",
            "Final Fantasy II (USA).png",
            "Final Fantasy III (USA).png",
            "Legend of Zelda, The - A Link to the Past (USA).png",
            "Lion King, The (USA).png",
            "Super Bomberman 2 (USA).png",
            "Super Bomberman 5 (Japan).png",
            "Super Street Fighter II (USA).png",
            "Street Fighter II (USA).png",
        ]
        .into_iter()
        .map(String::from)
        .collect();

        assert_eq!(
            find_best_libretro_match(&files, "Aladdin (USA).sfc", "Aladdin").as_deref(),
            Some("Aladdin (USA).png")
        );
        assert_eq!(
            find_best_libretro_match(
                &files,
                "Donkey Kong Country (U) (V1.2) [!].smc",
                "Donkey Kong Country"
            )
            .as_deref(),
            Some("Donkey Kong Country (USA).png")
        );
        assert_eq!(
            find_best_libretro_match(&files, "Lion King, The (USA).sfc", "The Lion King")
                .as_deref(),
            Some("Lion King, The (USA).png")
        );
        assert_eq!(
            find_best_libretro_match(
                &files,
                "Legend of Zelda, The - A Link to the Past (USA).sfc",
                "Legend of Zelda, The - A Link to the Past"
            )
            .as_deref(),
            Some("Legend of Zelda, The - A Link to the Past (USA).png")
        );
        assert_eq!(
            find_best_libretro_match(&files, "Final Fantasy 2 (V1.1) (U).smc", "Final Fantasy 2")
                .as_deref(),
            Some("Final Fantasy II (USA).png")
        );
        assert_eq!(
            find_best_libretro_match(
                &files,
                "Dragon Ball Z - Super Butoden 2 (V1.1) (J).fig",
                "Dragon Ball Z - Super Butoden 2"
            )
            .as_deref(),
            Some("Dragon Ball Z - Super Butouden 2 (Japan).png")
        );
        assert_eq!(
            find_best_libretro_match(
                &files,
                "Super Bomberman 5 Gold Cartridge (J) [!].smc",
                "Super Bomberman 5 Gold Cartridge"
            )
            .as_deref(),
            Some("Super Bomberman 5 (Japan).png")
        );
        assert_eq!(
            find_best_libretro_match(
                &files,
                "Super Street Fighter II - The New Challengers (U).smc",
                "Super Street Fighter II - The New Challengers"
            )
            .as_deref(),
            Some("Super Street Fighter II (USA).png")
        );
        // Should NOT mismatch sequel numbers
        assert_eq!(
            find_best_libretro_match(&files, "Street Fighter 5 (Hack).smc", "Street Fighter 5"),
            None
        );
    }

    #[test]
    fn test_resolve_github_symlink_url() {
        let url = "https://raw.githubusercontent.com/libretro-thumbnails/Nintendo_-_Super_Nintendo_Entertainment_System/master/Named_Boxarts/Donkey%20Kong%20Country%20%28USA%29%20%28Rev%202%29.png";
        let resolved = resolve_github_symlink_url(url, b"Donkey Kong Country (USA).png\n");
        assert_eq!(
            resolved.as_deref(),
            Some("https://raw.githubusercontent.com/libretro-thumbnails/Nintendo_-_Super_Nintendo_Entertainment_System/master/Named_Boxarts/Donkey%20Kong%20Country%20%28USA%29.png")
        );
    }

    #[test]
    fn test_wikipedia_relevance_and_url_ext() {
        assert!(is_wikipedia_title_relevant("Super Mario Odyssey", "Super Mario Odyssey"));
        assert!(is_wikipedia_title_relevant("Street Fighter 5", "Street Fighter V"));
        assert!(!is_wikipedia_title_relevant("Street Fighter 5", "List of fighting games"));
        assert_eq!(
            url_extension_without_query("https://upload.wikimedia.org/foo/Cover.png?utm_source=en"),
            "png"
        );
    }
}
