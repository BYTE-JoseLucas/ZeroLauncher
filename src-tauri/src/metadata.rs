use crate::models::{
    Catalog, EmulatorCatalogEntry, GameEntry, MetadataProgressEvent, MetadataSettings,
    UpdateGamePayload,
};
use crate::workspace::{
    covers_dir, hydrate_game_paths, load_library_cache, save_library_cache,
};
use chrono::Utc;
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

fn build_client() -> Result<reqwest::Client, String> {
    reqwest::Client::builder()
        .user_agent("ZeroLauncher/0.1.0")
        .timeout(Duration::from_secs(15))
        .build()
        .map_err(|e| e.to_string())
}

/// Provider 1: ScreenScraper.fr (supports platform filtering & PT-BR descriptions)
async fn query_screenscraper(
    client: &reqwest::Client,
    game: &GameEntry,
    emu: &EmulatorCatalogEntry,
    settings: &MetadataSettings,
) -> Option<ScrapedMetadata> {
    if settings.screenscraper_dev_id.trim().is_empty()
        || settings.screenscraper_dev_pass.trim().is_empty()
    {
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
    let api_key = settings.rawg_api_key.trim();
    if api_key.is_empty() {
        return None;
    }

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

/// Provider 3: Libretro Thumbnails CDN (zero API key required! Automatic boxart out-of-the-box)
async fn query_libretro_boxart(
    client: &reqwest::Client,
    game: &GameEntry,
    emu: &EmulatorCatalogEntry,
) -> Option<ScrapedMetadata> {
    let system_name = emu.libretro_system_name.as_deref()?;
    let sanitize = |name: &str| -> String {
        name.chars()
            .map(|c| match c {
                '&' | '*' | '/' | ':' | '`' | '<' | '>' | '?' | '\\' | '|' | '"' => '_',
                _ => c,
            })
            .collect()
    };

    let stem = Path::new(&game.rom_filename)
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or(&game.clean_title);

    let candidates = vec![
        sanitize(stem),
        sanitize(&format!("{} (USA)", game.clean_title)),
        sanitize(&format!("{} (USA, Europe)", game.clean_title)),
        sanitize(&format!("{} (Europe)", game.clean_title)),
        sanitize(&format!("{} (World)", game.clean_title)),
        sanitize(&game.clean_title),
    ];

    let sys_enc = urlencoding::encode(system_name);
    for candidate in candidates {
        let url = format!(
            "https://thumbnails.libretro.com/{}/Named_Boxarts/{}.png",
            sys_enc,
            urlencoding::encode(&candidate)
        );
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

async fn download_cover_to_cache(
    client: &reqwest::Client,
    workspace: &Path,
    game_id: &str,
    cover_url: &str,
) -> Result<String, String> {
    let resp = client
        .get(cover_url)
        .send()
        .await
        .map_err(|e| format!("Erro ao baixar capa: {}", e))?;

    if !resp.status().is_success() {
        return Err(format!("Falha ao baixar capa (HTTP {}).", resp.status()));
    }

    let content_type = resp
        .headers()
        .get(reqwest::header::CONTENT_TYPE)
        .and_then(|v| v.to_str().ok())
        .unwrap_or("")
        .to_lowercase();

    let ext = if content_type.contains("webp") || cover_url.to_lowercase().ends_with(".webp") {
        "webp"
    } else if content_type.contains("png") || cover_url.to_lowercase().ends_with(".png") {
        "png"
    } else {
        "jpg"
    };

    let bytes = resp
        .bytes()
        .await
        .map_err(|e| format!("Erro ao ler bytes da capa: {}", e))?;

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

async fn scrape_single(
    client: &reqwest::Client,
    game: &GameEntry,
    emu: &EmulatorCatalogEntry,
    settings: &MetadataSettings,
) -> Option<ScrapedMetadata> {
    match settings.provider.as_str() {
        "screenscraper" => query_screenscraper(client, game, emu, settings).await,
        "rawg" => query_rawg(client, game, emu, settings).await,
        "libretro" => query_libretro_boxart(client, game, emu).await,
        _ => {
            // Auto priority: ScreenScraper (PT-BR) -> RAWG -> Libretro Boxart (zero-key)
            if let Some(meta) = query_screenscraper(client, game, emu, settings).await {
                return Some(meta);
            }
            if let Some(meta) = query_rawg(client, game, emu, settings).await {
                return Some(meta);
            }
            query_libretro_boxart(client, game, emu).await
        }
    }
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

    if let Some(scraped) = scrape_single(&client, &game_snapshot, emu, settings).await {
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

        if let Some(ref cover_url) = scraped.cover_url {
            if let Ok(cover_file) =
                download_cover_to_cache(&client, workspace, &target.id, cover_url).await
            {
                target.cover_file = Some(cover_file);
            }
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

    let target_indices: Vec<usize> = cache
        .games
        .iter()
        .enumerate()
        .filter(|(_, g)| {
            if only_missing {
                g.cover_file.is_none() || g.description.is_none()
            } else {
                true
            }
        })
        .map(|(i, _)| i)
        .collect();

    let total = target_indices.len();
    for (pos, idx) in target_indices.into_iter().enumerate() {
        let snapshot = cache.games[idx].clone();
        let Some(emu) = catalog
            .emulators
            .iter()
            .find(|e| e.id == snapshot.console_id)
        else {
            continue;
        };

        let mut found = false;
        let mut source = None;

        if let Some(scraped) = scrape_single(&client, &snapshot, emu, settings).await {
            found = true;
            source = Some(scraped.source.clone());

            let target = &mut cache.games[idx];
            if !target.custom_edited {
                if let Some(t) = scraped.title {
                    target.title = t;
                }
                if let Some(d) = scraped.description {
                    target.description = Some(d);
                }
            }
            if target.release_year.is_none() {
                target.release_year = scraped.release_year;
            }
            if target.developer.is_none() {
                target.developer = scraped.developer;
            }
            if target.genre.is_none() {
                target.genre = scraped.genre;
            }
            target.metadata_source = Some(scraped.source);

            if target.cover_file.is_none() || !only_missing {
                if let Some(ref cover_url) = scraped.cover_url {
                    if let Ok(cover_file) =
                        download_cover_to_cache(&client, workspace, &target.id, cover_url).await
                    {
                        target.cover_file = Some(cover_file);
                    }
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
