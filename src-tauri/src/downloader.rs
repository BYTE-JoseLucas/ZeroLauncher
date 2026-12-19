use crate::models::{
    DownloadProgressEvent, EmulatorCatalogEntry, InstalledEmulatorInfo, ReleaseCheckResult,
};
use crate::saves::configure_emulator_saves;
use crate::workspace::{
    emulators_dir, ensure_console_directories, load_library_cache, load_manifest,
    save_library_cache, save_manifest,
};
use chrono::Utc;
use futures_util::StreamExt;
use regex::Regex;
use serde::Deserialize;
use sha2::{Digest, Sha256};
use std::fs::{self, File};
use std::io::{BufReader, BufWriter, Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};
use tauri::{AppHandle, Emitter};
use walkdir::WalkDir;

#[derive(Debug, Deserialize)]
struct GenericRelease {
    tag_name: Option<String>,
    name: Option<String>,
    #[serde(default)]
    assets: Vec<GenericAsset>,
}

#[derive(Debug, Deserialize)]
struct GenericAsset {
    name: String,
    browser_download_url: String,
}

#[derive(Debug, Deserialize)]
struct DolphinUpdateResponse {
    version: Option<String>,
    shortrev: Option<String>,
}

pub struct ResolvedRelease {
    pub version: String,
    pub download_url: String,
    pub filename: String,
}

fn build_http_client(github_token: Option<&str>) -> Result<reqwest::Client, String> {
    let mut headers = reqwest::header::HeaderMap::new();
    if let Some(token) = github_token {
        let t = token.trim();
        if !t.is_empty() {
            if let Ok(val) = reqwest::header::HeaderValue::from_str(&format!("Bearer {}", t)) {
                headers.insert(reqwest::header::AUTHORIZATION, val);
            }
        }
    }

    reqwest::Client::builder()
        .user_agent("ZeroLauncher/0.1.0 (Windows x64)")
        .default_headers(headers)
        .timeout(Duration::from_secs(600))
        .build()
        .map_err(|e| format!("Erro ao inicializar cliente HTTP: {}", e))
}

pub fn sanitize_archive_filename(raw: &str) -> String {
    let base = raw
        .split('?')
        .next()
        .unwrap_or("emulator.zip")
        .rsplit(['/', '\\'])
        .next()
        .unwrap_or("emulator.zip");
    let cleaned: String = base
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '_' | '+'))
        .collect();
    if cleaned.is_empty() || cleaned == "." || cleaned == ".." || cleaned.contains("..") {
        "emulator.zip".to_string()
    } else {
        cleaned
    }
}

/// Resolves the latest Windows x64 download URL and version for an emulator entry.
pub async fn resolve_latest_release(
    entry: &EmulatorCatalogEntry,
    github_token: Option<&str>,
) -> Result<ResolvedRelease, String> {
    if let Some(ref direct_url) = entry.download_url {
        let trimmed = direct_url.trim();
        if !trimmed.is_empty() {
            if !trimmed.starts_with("https://") {
                return Err(format!(
                    "URL de download insegura (requer HTTPS) para {}.",
                    entry.name
                ));
            }
            let filename = sanitize_archive_filename(trimmed);
            return Ok(ResolvedRelease {
                version: entry
                    .latest_version
                    .clone()
                    .unwrap_or_else(|| "latest".to_string()),
                download_url: trimmed.to_string(),
                filename,
            });
        }
    }

    let client = build_http_client(github_token)?;
    let pattern = Regex::new(&entry.asset_pattern)
        .map_err(|e| format!("Regex de asset inválido '{}': {}", entry.asset_pattern, e))?;

    match entry.source_type.as_str() {
        "github" => {
            // 1. Prefer /releases/latest first (repos like RPCS3/rpcs3-binaries-win publish
            //    the newest release as `latest` while /releases may list older tags first).
            let latest_url = format!(
                "https://api.github.com/repos/{}/releases/latest",
                entry.repo
            );
            if let Ok(latest_resp) = client
                .get(&latest_url)
                .header("Accept", "application/vnd.github+json")
                .send()
                .await
            {
                if latest_resp.status().is_success() {
                    if let Ok(rel) = latest_resp.json::<GenericRelease>().await {
                        for asset in rel.assets {
                            if pattern.is_match(&asset.name) {
                                let version = rel
                                    .tag_name
                                    .or(rel.name)
                                    .unwrap_or_else(|| "latest".to_string());
                                return Ok(ResolvedRelease {
                                    version,
                                    download_url: asset.browser_download_url,
                                    filename: asset.name,
                                });
                            }
                        }
                    }
                }
            }

            // 2. Fallback to recent releases list (handles pre-release / nightly / continuous tags)
            let url = format!(
                "https://api.github.com/repos/{}/releases?per_page=10",
                entry.repo
            );
            let resp = client
                .get(&url)
                .header("Accept", "application/vnd.github+json")
                .send()
                .await
                .map_err(|e| format!("Erro ao consultar GitHub ({}): {}", entry.repo, e))?;

            if !resp.status().is_success() {
                return Err(format!(
                    "GitHub retornou HTTP {} para {}. (Dica: adicione um GitHub Token ou catalog.json nas Configurações se atingir rate limit.)",
                    resp.status(),
                    entry.repo
                ));
            }

            let releases = resp
                .json::<Vec<GenericRelease>>()
                .await
                .map_err(|e| format!("Erro ao ler releases do GitHub: {}", e))?;

            for rel in releases {
                for asset in rel.assets {
                    if pattern.is_match(&asset.name) {
                        let version = rel
                            .tag_name
                            .or(rel.name)
                            .unwrap_or_else(|| "latest".to_string());
                        return Ok(ResolvedRelease {
                            version,
                            download_url: asset.browser_download_url,
                            filename: asset.name,
                        });
                    }
                }
            }

            Err(format!(
                "Nenhum pacote Windows x64 compatível encontrado nas releases de {}.",
                entry.repo
            ))
        }
        "dolphin" => {
            let api_url = entry
                .api_base
                .as_deref()
                .unwrap_or("https://dolphin-emu.org/update/latest/beta");
            let resp = client
                .get(api_url)
                .send()
                .await
                .map_err(|e| format!("Erro ao consultar feed oficial do Dolphin: {}", e))?;

            if !resp.status().is_success() {
                return Err(format!(
                    "Feed oficial do Dolphin retornou HTTP {}.",
                    resp.status()
                ));
            }

            let data = resp
                .json::<DolphinUpdateResponse>()
                .await
                .map_err(|e| format!("Erro ao ler JSON do Dolphin: {}", e))?;

            let version = data
                .version
                .or(data.shortrev)
                .ok_or_else(|| "Versão não encontrada no feed oficial do Dolphin.".to_string())?;
            let filename = format!("dolphin-{}-x64.7z", version);
            let download_url = format!(
                "https://dl.dolphin-emu.org/releases/{}/{}",
                version, filename
            );

            Ok(ResolvedRelease {
                version,
                download_url,
                filename,
            })
        }
        "forgejo" => {
            let base = entry
                .api_base
                .as_deref()
                .ok_or_else(|| "api_base ausente para fonte forgejo.".to_string())?;
            let url = format!(
                "{}/repos/{}/releases/latest",
                base.trim_end_matches('/'),
                entry.repo
            );
            let resp = client
                .get(&url)
                .send()
                .await
                .map_err(|e| format!("Erro ao consultar releases de {}: {}", entry.name, e))?;

            if !resp.status().is_success() {
                return Err(format!(
                    "Servidor de releases de {} retornou HTTP {}.",
                    entry.name,
                    resp.status()
                ));
            }

            let rel = resp
                .json::<GenericRelease>()
                .await
                .map_err(|e| format!("Erro ao ler JSON de releases de {}: {}", entry.name, e))?;

            for asset in rel.assets {
                if pattern.is_match(&asset.name) {
                    let version = rel
                        .tag_name
                        .or(rel.name)
                        .unwrap_or_else(|| "latest".to_string());
                    return Ok(ResolvedRelease {
                        version,
                        download_url: asset.browser_download_url,
                        filename: asset.name,
                    });
                }
            }

            Err(format!(
                "Nenhum pacote Windows x64 compatível encontrado para {}.",
                entry.name
            ))
        }
        "retroarch_core" => {
            let url = entry
                .download_url
                .clone()
                .ok_or_else(|| format!("URL de download do core {} ausente.", entry.name))?;
            let filename = sanitize_archive_filename(&url);
            let version = match client.head(&url).send().await {
                Ok(resp) if resp.status().is_success() => resp
                    .headers()
                    .get(reqwest::header::LAST_MODIFIED)
                    .and_then(|v| v.to_str().ok())
                    .and_then(|s| chrono::DateTime::parse_from_rfc2822(s).ok())
                    .map(|dt| dt.format("%Y-%m-%d").to_string())
                    .unwrap_or_else(|| "libretro-latest".to_string()),
                _ => entry
                    .latest_version
                    .clone()
                    .unwrap_or_else(|| "libretro-latest".to_string()),
            };
            Ok(ResolvedRelease {
                version,
                download_url: url,
                filename,
            })
        }
        other => Err(format!("Tipo de fonte não suportado: '{}'", other)),
    }
}

pub async fn check_emulator_update(
    entry: &EmulatorCatalogEntry,
    installed_version: Option<&str>,
    github_token: Option<&str>,
) -> ReleaseCheckResult {
    match resolve_latest_release(entry, github_token).await {
        Ok(rel) => {
            let update_available = match installed_version {
                Some(curr) => curr != rel.version,
                None => false,
            };
            ReleaseCheckResult {
                emulator_id: entry.id.clone(),
                latest_version: Some(rel.version),
                download_url: Some(rel.download_url),
                update_available,
                error: None,
            }
        }
        Err(err) => ReleaseCheckResult {
            emulator_id: entry.id.clone(),
            latest_version: None,
            download_url: None,
            update_available: false,
            error: Some(err),
        },
    }
}

fn emit_progress(
    app: &AppHandle,
    emulator_id: &str,
    phase: &str,
    downloaded: u64,
    total: Option<u64>,
    percent: f64,
    message: &str,
) {
    let _ = app.emit(
        "emulator-download-progress",
        DownloadProgressEvent {
            emulator_id: emulator_id.to_string(),
            phase: phase.to_string(),
            downloaded_bytes: downloaded,
            total_bytes: total,
            percent,
            message: message.to_string(),
        },
    );
}

const MAX_DOWNLOAD_BYTES: u64 = 1024 * 1024 * 1024; // 1 GiB
const MAX_EXTRACT_BYTES: u64 = 2 * 1024 * 1024 * 1024; // 2 GiB
const MAX_ARCHIVE_ENTRIES: usize = 25_000;

fn extract_zip_archive(archive_path: &Path, dst_dir: &Path) -> Result<(), String> {
    use std::io::Read;

    let file = File::open(archive_path).map_err(|e| format!("Erro ao abrir arquivo ZIP: {}", e))?;
    let mut archive = zip::ZipArchive::new(file)
        .map_err(|e| format!("Arquivo ZIP inválido ou corrompido: {}", e))?;

    if archive.len() > MAX_ARCHIVE_ENTRIES {
        return Err(format!(
            "Arquivo ZIP excedeu o limite máximo de {} arquivos.",
            MAX_ARCHIVE_ENTRIES
        ));
    }

    let mut total_extracted: u64 = 0;
    for i in 0..archive.len() {
        let mut entry = archive
            .by_index(i)
            .map_err(|e| format!("Erro ao ler item do ZIP: {}", e))?;
        let Some(rel_path) = entry.enclosed_name().map(|p| p.to_path_buf()) else {
            continue;
        };
        let out_path = dst_dir.join(rel_path);

        if entry.is_dir() {
            fs::create_dir_all(&out_path).map_err(|e| e.to_string())?;
        } else {
            if let Some(parent) = out_path.parent() {
                fs::create_dir_all(parent).map_err(|e| e.to_string())?;
            }
            let remaining = MAX_EXTRACT_BYTES.saturating_sub(total_extracted);
            let mut limited = (&mut entry).take(remaining.saturating_add(1));
            let mut out_file = File::create(&out_path)
                .map_err(|e| format!("Erro ao extrair '{}': {}", out_path.display(), e))?;
            let copied = std::io::copy(&mut limited, &mut out_file)
                .map_err(|e| format!("Erro ao copiar '{}': {}", out_path.display(), e))?;
            if copied > remaining {
                let _ = fs::remove_file(&out_path);
                return Err("Arquivo ZIP excedeu o limite de extração permitido.".to_string());
            }
            total_extracted = total_extracted.saturating_add(copied);
        }
    }

    Ok(())
}

fn is_safe_7z_entry(entry_name: &str, dst_root: &Path, dest: &Path) -> bool {
    use std::path::Component;

    if entry_name.is_empty() || entry_name.starts_with('/') || entry_name.starts_with('\\') {
        return false;
    }
    let rel = Path::new(entry_name);
    let safe = rel
        .components()
        .all(|c| matches!(c, Component::Normal(_) | Component::CurDir));
    safe && dest.starts_with(dst_root)
}

fn is_reserved_windows_name(name: &str) -> bool {
    let stem = name.split('.').next().unwrap_or(name).to_ascii_uppercase();
    matches!(
        stem.as_str(),
        "CON"
            | "PRN"
            | "AUX"
            | "NUL"
            | "COM1"
            | "COM2"
            | "COM3"
            | "COM4"
            | "COM5"
            | "COM6"
            | "COM7"
            | "COM8"
            | "COM9"
            | "LPT1"
            | "LPT2"
            | "LPT3"
            | "LPT4"
            | "LPT5"
            | "LPT6"
            | "LPT7"
            | "LPT8"
            | "LPT9"
    )
}

/// Validates a `.7z` entry path against Zip-Slip and sanitizes each segment so virtual
/// Windows filesystems such as Google Drive for Desktop (`G:\`) accept names with leading/trailing
/// spaces, trailing dots, reserved device names, or invalid characters.
pub(crate) fn sanitize_7z_entry_path(entry_name: &str, dst_root: &Path) -> Option<PathBuf> {
    use std::path::Component;

    if entry_name.is_empty() || entry_name.starts_with('/') || entry_name.starts_with('\\') {
        return None;
    }

    let mut out = dst_root.to_path_buf();
    let mut pushed_any = false;

    for comp in Path::new(entry_name).components() {
        match comp {
            Component::CurDir => continue,
            Component::Normal(seg) => {
                let raw = seg.to_string_lossy();
                let mut clean: String = raw
                    .chars()
                    .map(|c| {
                        if matches!(c, '<' | '>' | ':' | '"' | '|' | '?' | '*') || c < '\u{20}' {
                            '_'
                        } else {
                            c
                        }
                    })
                    .collect();
                clean = clean.trim().trim_end_matches([' ', '.']).to_string();
                if clean.is_empty() || clean == "." || clean == ".." {
                    return None;
                }
                if is_reserved_windows_name(&clean) {
                    clean = format!("_{}", clean);
                }
                out.push(clean);
                pushed_any = true;
            }
            Component::ParentDir | Component::RootDir | Component::Prefix(_) => return None,
        }
    }

    if !pushed_any || !out.starts_with(dst_root) {
        return None;
    }
    Some(out)
}

fn is_fs_name_error(err: &std::io::Error) -> bool {
    err.kind() == std::io::ErrorKind::InvalidInput
        || matches!(err.raw_os_error(), Some(87 | 123 | 206))
}

fn is_critical_binary_entry(entry_name: &str) -> bool {
    let lower = entry_name.to_ascii_lowercase();
    lower.ends_with(".exe") || lower.ends_with(".dll") || lower.ends_with(".sys")
}

/// Safely extracts a single `.7z` entry to `safe_dest`, draining solid streams to `io::sink()`
/// and warning when a non-critical file cannot be created due to Windows/Drive naming limits.
pub(crate) fn extract_7z_entry_to_path(
    entry: &sevenz_rust::SevenZArchiveEntry,
    reader: &mut dyn Read,
    safe_dest: &Path,
    remaining_bytes: u64,
) -> Result<u64, sevenz_rust::Error> {
    if entry.is_directory() {
        if !safe_dest.exists() {
            if let Err(err) = fs::create_dir_all(safe_dest) {
                if is_fs_name_error(&err) {
                    log::warn!(
                        "Ignorando pasta .7z incompatível com o sistema de arquivos: '{}' ({})",
                        entry.name(),
                        err
                    );
                    return Ok(0);
                }
                return Err(sevenz_rust::Error::io(err));
            }
        }
        return Ok(0);
    }

    if entry.size() > remaining_bytes {
        return Err(sevenz_rust::Error::other(
            "Arquivo .7z excedeu o limite de extração permitido.",
        ));
    }

    let mut limited = reader.take(remaining_bytes.saturating_add(1));

    if let Some(parent) = safe_dest.parent() {
        if !parent.exists() {
            if let Err(err) = fs::create_dir_all(parent) {
                if is_fs_name_error(&err) && !is_critical_binary_entry(entry.name()) {
                    let _ = std::io::copy(&mut limited, &mut std::io::sink());
                    log::warn!(
                        "Ignorando entrada .7z incompatível com o sistema de arquivos: '{}' ({})",
                        entry.name(),
                        err
                    );
                    return Ok(0);
                }
                return Err(sevenz_rust::Error::io(err));
            }
        }
    }

    let file = match File::create(safe_dest) {
        Ok(f) => f,
        Err(err) => {
            if is_fs_name_error(&err) && !is_critical_binary_entry(entry.name()) {
                let _ = std::io::copy(&mut limited, &mut std::io::sink());
                log::warn!(
                    "Ignorando entrada .7z incompatível com o sistema de arquivos: '{}' ({})",
                    entry.name(),
                    err
                );
                return Ok(0);
            }
            return Err(sevenz_rust::Error::other(format!(
                "Erro ao criar '{}': {}",
                safe_dest.display(),
                err
            )));
        }
    };

    if entry.size() == 0 {
        return Ok(0);
    }

    let mut writer = BufWriter::new(file);
    let written = std::io::copy(&mut limited, &mut writer).map_err(sevenz_rust::Error::io)?;
    writer.flush().map_err(sevenz_rust::Error::io)?;
    if written > remaining_bytes {
        drop(writer);
        let _ = fs::remove_file(safe_dest);
        return Err(sevenz_rust::Error::other(
            "Arquivo .7z excedeu o limite de extração permitido.",
        ));
    }
    Ok(written)
}

fn extract_7z_archive(archive_path: &Path, dst_dir: &Path) -> Result<(), String> {
    let dst_root = dst_dir.to_path_buf();
    let mut entry_count: usize = 0;
    let mut total_extracted: u64 = 0;

    sevenz_rust::decompress_file_with_extract_fn(archive_path, dst_dir, |entry, reader, dest| {
        // Protect against Zip-Slip / path traversal inside untrusted .7z archives
        if !is_safe_7z_entry(entry.name(), &dst_root, dest) {
            return Err(sevenz_rust::Error::other(format!(
                "Caminho inseguro no arquivo .7z: '{}'",
                entry.name()
            )));
        }
        let Some(safe_dest) = sanitize_7z_entry_path(entry.name(), &dst_root) else {
            return Err(sevenz_rust::Error::other(format!(
                "Caminho inseguro no arquivo .7z: '{}'",
                entry.name()
            )));
        };
        entry_count += 1;
        if entry_count > MAX_ARCHIVE_ENTRIES {
            return Err(sevenz_rust::Error::other(format!(
                "Arquivo .7z excedeu o limite máximo de {} itens.",
                MAX_ARCHIVE_ENTRIES
            )));
        }
        let remaining = MAX_EXTRACT_BYTES.saturating_sub(total_extracted);
        let written = extract_7z_entry_to_path(entry, reader, &safe_dest, remaining)?;
        total_extracted = total_extracted.saturating_add(written);
        Ok(true)
    })
    .map_err(|e| format!("Erro ao extrair arquivo .7z: {}", e))
}

fn copy_dir_overlay(src: &Path, dst: &Path) -> Result<(), String> {
    fs::create_dir_all(dst).map_err(|e| e.to_string())?;
    for entry in fs::read_dir(src).map_err(|e| e.to_string())? {
        let entry = entry.map_err(|e| e.to_string())?;
        let src_path = entry.path();
        let dst_path = dst.join(entry.file_name());
        if src_path.is_dir() {
            copy_dir_overlay(&src_path, &dst_path)?;
        } else {
            fs::copy(&src_path, &dst_path)
                .map_err(|e| format!("Erro ao instalar arquivo '{}': {}", dst_path.display(), e))?;
        }
    }
    Ok(())
}

/// Verifies a downloaded file's SHA-256 digest against a 64-character hex string.
pub(crate) fn verify_file_sha256(path: &Path, expected_hex: &str) -> Result<(), String> {
    let expected = expected_hex.trim().to_ascii_lowercase();
    if expected.len() != 64 || !expected.chars().all(|c| c.is_ascii_hexdigit()) {
        return Err("Checksum SHA-256 inválido no catálogo (esperado 64 dígitos hex).".to_string());
    }

    let file = File::open(path)
        .map_err(|e| format!("Erro ao abrir arquivo para verificar SHA-256: {}", e))?;
    let mut reader = BufReader::with_capacity(64 * 1024, file);
    let mut hasher = Sha256::new();
    let mut buf = [0u8; 64 * 1024];

    loop {
        let n = reader
            .read(&mut buf)
            .map_err(|e| format!("Erro ao ler arquivo para verificar SHA-256: {}", e))?;
        if n == 0 {
            break;
        }
        hasher.update(&buf[..n]);
    }

    let actual = hex::encode(hasher.finalize());
    if actual != expected {
        return Err(format!(
            "Falha na verificação de integridade SHA-256: esperado {}, obtido {}.",
            expected, actual
        ));
    }
    Ok(())
}

/// If an extracted archive wrapped everything in a single root folder, returns that inner folder.
fn unwrap_single_root_dir(dir: &Path) -> PathBuf {
    if let Ok(entries) = fs::read_dir(dir) {
        let items: Vec<PathBuf> = entries.flatten().map(|e| e.path()).collect();
        if items.len() == 1 && items[0].is_dir() {
            return items[0].clone();
        }
    }
    dir.to_path_buf()
}

/// Finds the emulator executable inside `emu_dir`, checking the exact expected name
/// first and then falling back to substring matches so upstream renames don't break launching.
pub fn find_emulator_executable(emu_dir: &Path, entry: &EmulatorCatalogEntry) -> Option<PathBuf> {
    if !emu_dir.is_dir() {
        return None;
    }

    if entry.executable_name.is_empty()
        || entry.executable_name.contains('/')
        || entry.executable_name.contains('\\')
        || entry.executable_name.contains("..")
    {
        return None;
    }

    let direct = emu_dir.join(&entry.executable_name);
    if direct.is_file() {
        return Some(direct);
    }

    let expected_lower = entry.executable_name.to_lowercase();
    let mut fallback_match: Option<PathBuf> = None;

    for item in WalkDir::new(emu_dir)
        .max_depth(3)
        .into_iter()
        .filter_map(|e| e.ok())
    {
        if !item.file_type().is_file() {
            continue;
        }
        let Some(fname) = item.path().file_name().and_then(|n| n.to_str()) else {
            continue;
        };
        let fname_lower = fname.to_lowercase();
        if !fname_lower.ends_with(".exe") {
            continue;
        }

        if fname_lower == expected_lower {
            return Some(item.into_path());
        }

        if fallback_match.is_none() {
            for fb in &entry.executable_fallbacks {
                let fb_lower = fb.to_lowercase();
                if fname_lower == fb_lower || fname_lower.contains(&fb_lower) {
                    fallback_match = Some(item.into_path());
                    break;
                }
            }
        }
    }

    fallback_match
}

/// Downloads, extracts, creates on-demand `<console>/games/` and `<console>/saves/`,
/// configures portable save redirection, and records installation in `zerolauncher-library.json`.
pub async fn install_or_update_emulator(
    app: &AppHandle,
    workspace: &Path,
    entry: &EmulatorCatalogEntry,
    github_token: Option<&str>,
) -> Result<InstalledEmulatorInfo, String> {
    if entry.source_type == "retroarch_core" {
        let ra_cfg = crate::retroachievements::load_ra_config(workspace);
        return crate::retroarch::install_single_core(app, workspace, entry, &ra_cfg).await;
    }

    emit_progress(
        app,
        &entry.id,
        "resolving",
        0,
        None,
        2.0,
        &format!("Buscando última versão oficial de {}...", entry.name),
    );

    let resolved = resolve_latest_release(entry, github_token).await?;
    if !resolved.download_url.starts_with("https://") {
        return Err("URL de download rejeitada: apenas HTTPS é permitido.".to_string());
    }

    emit_progress(
        app,
        &entry.id,
        "downloading",
        0,
        None,
        5.0,
        &format!("Baixando {} ({})...", entry.name, resolved.version),
    );

    let client = build_http_client(github_token)?;
    let resp = client
        .get(&resolved.download_url)
        .send()
        .await
        .map_err(|e| format!("Falha ao baixar {}: {}", entry.name, e))?;

    if !resp.status().is_success() {
        return Err(format!(
            "Download de {} falhou com HTTP {}.",
            entry.name,
            resp.status()
        ));
    }

    let total_bytes = resp.content_length();
    if total_bytes.is_some_and(|n| n > MAX_DOWNLOAD_BYTES) {
        return Err(format!(
            "Download de {} excedeu o limite máximo permitido (1 GiB).",
            entry.name
        ));
    }
    let temp_root = std::env::temp_dir().join(format!(
        "zerolauncher_install_{}_{}",
        entry.id,
        Utc::now().timestamp_millis()
    ));
    fs::create_dir_all(&temp_root).map_err(|e| e.to_string())?;

    let safe_filename = sanitize_archive_filename(&resolved.filename);
    let archive_path = temp_root.join(&safe_filename);
    let mut out_file = File::create(&archive_path).map_err(|e| {
        let _ = fs::remove_dir_all(&temp_root);
        format!("Erro ao criar arquivo temporário: {}", e)
    })?;

    let mut downloaded: u64 = 0;
    let mut stream = resp.bytes_stream();
    let mut last_emit = Instant::now();

    while let Some(chunk_res) = stream.next().await {
        let chunk = chunk_res.map_err(|e| {
            let _ = fs::remove_dir_all(&temp_root);
            format!("Erro durante download: {}", e)
        })?;
        downloaded = downloaded.saturating_add(chunk.len() as u64);
        if downloaded > MAX_DOWNLOAD_BYTES {
            drop(out_file);
            let _ = fs::remove_dir_all(&temp_root);
            return Err(format!(
                "Download de {} excedeu o limite máximo permitido (1 GiB).",
                entry.name
            ));
        }
        out_file.write_all(&chunk).map_err(|e| {
            let _ = fs::remove_dir_all(&temp_root);
            format!("Erro ao gravar arquivo baixado: {}", e)
        })?;

        if last_emit.elapsed() >= Duration::from_millis(80) {
            let pct = match total_bytes {
                Some(total) if total > 0 => 5.0 + (downloaded as f64 / total as f64) * 75.0,
                _ => 40.0,
            };
            emit_progress(
                app,
                &entry.id,
                "downloading",
                downloaded,
                total_bytes,
                pct,
                &format!(
                    "Baixando {} ({:.1} MB{})...",
                    entry.name,
                    downloaded as f64 / (1024.0 * 1024.0),
                    total_bytes
                        .map(|t| format!(" / {:.1} MB", t as f64 / (1024.0 * 1024.0)))
                        .unwrap_or_default()
                ),
            );
            last_emit = Instant::now();
        }
    }
    drop(out_file);

    if let Some(expected_sha) = entry
        .sha256
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        let expected_owned = expected_sha.to_string();
        let verify_path = archive_path.clone();
        let verify_res =
            tokio::task::spawn_blocking(move || verify_file_sha256(&verify_path, &expected_owned))
                .await
                .map_err(|e| format!("Erro interno na verificação SHA-256: {}", e));
        match verify_res {
            Ok(Ok(())) => {}
            Ok(Err(e)) | Err(e) => {
                let _ = fs::remove_dir_all(&temp_root);
                return Err(e);
            }
        }
    }

    emit_progress(
        app,
        &entry.id,
        "extracting",
        downloaded,
        total_bytes,
        82.0,
        &format!("Extraindo {}...", resolved.filename),
    );

    let staging_dir = temp_root.join("extracted");
    fs::create_dir_all(&staging_dir).map_err(|e| e.to_string())?;

    let lower_name = resolved.filename.to_lowercase();
    let archive_clone = archive_path.clone();
    let staging_clone = staging_dir.clone();

    let extract_res = tokio::task::spawn_blocking(move || {
        if lower_name.ends_with(".7z") {
            extract_7z_archive(&archive_clone, &staging_clone)
        } else if lower_name.ends_with(".zip") {
            extract_zip_archive(&archive_clone, &staging_clone)
        } else {
            Err(format!("Formato de arquivo não suportado: {}", lower_name))
        }
    })
    .await
    .map_err(|e| format!("Erro interno na extração: {}", e));
    match extract_res {
        Ok(Ok(())) => {}
        Ok(Err(e)) | Err(e) => {
            let _ = fs::remove_dir_all(&temp_root);
            return Err(e);
        }
    }

    let payload_root = unwrap_single_root_dir(&staging_dir);
    let emu_dir = emulators_dir(workspace).join(&entry.id);
    fs::create_dir_all(&emu_dir).map_err(|e| e.to_string())?;

    // Overlay extracted files into .emulators/<id>/ (preserves existing bios/ and user config)
    copy_dir_overlay(&payload_root, &emu_dir)?;

    // Cleanup temporary staging directory
    let _ = fs::remove_dir_all(&temp_root);

    emit_progress(
        app,
        &entry.id,
        "configuring",
        downloaded,
        total_bytes,
        93.0,
        &format!(
            "Criando pastas {}/games e {}/saves e configurando modo portátil...",
            entry.id, entry.id
        ),
    );

    // On-demand idempotent creation of <console>/games/ and <console>/saves/
    ensure_console_directories(workspace, &entry.id)?;

    // Configure portable.txt / .ini / Directory Junctions
    configure_emulator_saves(workspace, &entry.id, &emu_dir)?;

    let exe_rel = find_emulator_executable(&emu_dir, entry).and_then(|p| {
        p.strip_prefix(workspace)
            .ok()
            .map(|r| r.to_string_lossy().to_string())
    });

    let info = InstalledEmulatorInfo {
        id: entry.id.clone(),
        version: resolved.version.clone(),
        installed_at: Utc::now().to_rfc3339(),
        executable_rel_path: exe_rel,
        saves_configured: true,
    };

    let mut manifest = load_manifest(workspace)?;
    manifest
        .installed_emulators
        .insert(entry.id.clone(), info.clone());
    manifest.updated_at = Utc::now().to_rfc3339();
    save_manifest(workspace, &manifest)?;

    emit_progress(
        app,
        &entry.id,
        "completed",
        downloaded,
        total_bytes,
        100.0,
        &format!(
            "{} ({}) instalado e configurado!",
            entry.name, resolved.version
        ),
    );

    Ok(info)
}

/// Launches a game via its configured emulator executable (or portable RetroArch when
/// enabled for retro consoles with RetroAchievements), records play_count and last_played
/// in library-cache.json, and returns `(child, game_snapshot, effective_emulator_name)`.
pub fn launch_game_process(
    workspace: &Path,
    game_id: &str,
    entry: &EmulatorCatalogEntry,
) -> Result<(std::process::Child, crate::models::GameEntry, String), String> {
    let mut cache = load_library_cache(workspace)?;
    let game_idx = cache
        .games
        .iter()
        .position(|g| g.id == game_id)
        .ok_or_else(|| "Jogo não encontrado na biblioteca.".to_string())?;

    let rom_path = PathBuf::from(&cache.games[game_idx].rom_full_path);
    if !rom_path.is_file() {
        return Err(format!(
            "Arquivo da ROM não encontrado em '{}'. Tente escanear os jogos novamente.",
            rom_path.display()
        ));
    }

    let _ = ensure_console_directories(workspace, &entry.id);
    let ra_cfg = crate::retroachievements::load_ra_config(workspace);

    // RetroArch-backed consoles launch directly via portable RetroArch + their individual Libretro core
    let (exe_path, args, effective_name) = if entry.source_type == "retroarch_core" {
        let _ = crate::saves::restore_game_saves_to_emulator(
            workspace,
            &entry.id,
            &cache.games[game_idx].rom_filename,
        );
        crate::retroarch::resolve_retroarch_launch(workspace, &entry.id, &rom_path, &ra_cfg)
            .ok_or_else(|| {
                format!(
                    "Emulador {} não está instalado. Abra o gerenciador de Emuladores para instalá-lo com 1 clique.",
                    entry.name
                )
            })?
    } else {
        let emu_dir = emulators_dir(workspace).join(&entry.id);
        let exe_path = find_emulator_executable(&emu_dir, entry).ok_or_else(|| {
            format!(
                "Emulador {} não está instalado. Abra o gerenciador de Emuladores para instalá-lo com 1 clique.",
                entry.name
            )
        })?;

        // Ensure saves redirection, portable save sync, controller config, and native RA login are active
        let _ = configure_emulator_saves(workspace, &entry.id, &emu_dir);
        let _ = crate::saves::restore_game_saves_to_emulator(
            workspace,
            &entry.id,
            &cache.games[game_idx].rom_filename,
        );
        let ctrl_cfg = crate::controls::load_controller_config(workspace);
        let detected_ctrls = crate::controls::detect_connected_controllers();
        let _ = crate::controls::apply_controls_for_emulator(
            workspace,
            &entry.id,
            &emu_dir,
            &ctrl_cfg,
            &detected_ctrls,
        );
        if crate::retroachievements::is_native_ra_emulator(&entry.id)
            && ra_cfg.enabled
            && !ra_cfg.username.trim().is_empty()
            && !ra_cfg.token.trim().is_empty()
        {
            let _ = crate::retroachievements::apply_ra_to_emulator(workspace, &entry.id, &ra_cfg);
        }

        let rom_str = rom_path.to_string_lossy().to_string();
        let args: Vec<String> = entry
            .launch_args
            .iter()
            .map(|arg| arg.replace("{rom_path}", &rom_str))
            .collect();
        (exe_path, args, entry.name.clone())
    };

    let mut cmd = Command::new(&exe_path);
    cmd.args(&args)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    if let Some(exe_parent) = exe_path.parent() {
        cmd.current_dir(exe_parent);
    }

    let child = cmd
        .spawn()
        .map_err(|e| format!("Falha ao iniciar {}: {}", effective_name, e))?;

    // Update play telemetry in cache
    cache.games[game_idx].play_count += 1;
    cache.games[game_idx].last_played = Some(Utc::now().to_rfc3339());
    let game_snapshot = cache.games[game_idx].clone();
    cache.updated_at = Utc::now().to_rfc3339();
    save_library_cache(workspace, &cache)?;

    Ok((child, game_snapshot, effective_name))
}

/// Safely removes a directory tree without ever traversing into NTFS directory junctions
/// or symlinks (deleting only the reparse point itself so `<console>/saves/`, `bios/`,
/// `mods/`, `keys/`, and `firmware/` stay 100% intact).
fn remove_dir_preserving_junction_targets(dir: &Path) -> Result<(), String> {
    if !dir.exists() {
        return Ok(());
    }
    let meta = fs::symlink_metadata(dir)
        .map_err(|e| format!("Erro ao inspecionar '{}': {}", dir.display(), e))?;

    #[cfg(windows)]
    {
        if junction::exists(dir).unwrap_or(false) {
            let _ = junction::delete(dir);
            if dir.exists() {
                let _ = fs::remove_dir(dir);
            }
            return Ok(());
        }
    }

    if meta.file_type().is_symlink() {
        let _ = fs::remove_dir(dir).or_else(|_| fs::remove_file(dir));
        return Ok(());
    }

    if meta.is_dir() {
        for entry in fs::read_dir(dir)
            .map_err(|e| format!("Erro ao ler pasta '{}': {}", dir.display(), e))?
        {
            let entry = entry.map_err(|e| e.to_string())?;
            let path = entry.path();
            let entry_meta = fs::symlink_metadata(&path)
                .map_err(|e| format!("Erro ao inspecionar '{}': {}", path.display(), e))?;
            if entry_meta.is_dir() || entry_meta.file_type().is_symlink() {
                remove_dir_preserving_junction_targets(&path)?;
            } else {
                fs::remove_file(&path).map_err(|e| {
                    format!(
                        "Não foi possível remover '{}' (verifique se o emulador está fechado): {}",
                        path.display(),
                        e
                    )
                })?;
            }
        }
        fs::remove_dir(dir).map_err(|e| {
            format!(
                "Não foi possível remover pasta '{}' (verifique se o emulador está fechado): {}",
                dir.display(),
                e
            )
        })?;
    }
    Ok(())
}

/// Safely uninstalls an emulator by syncing any pending saves back to `<console>/saves/`,
/// deleting only `.emulators/<emulator_id>/` (never touching games, saves, mods, or BIOS),
/// and removing its entry from `zerolauncher-library.json`.
pub fn uninstall_emulator(workspace: &Path, emulator_id: &str) -> Result<(), String> {
    crate::workspace::validate_console_id(emulator_id)?;
    let emu_dir = emulators_dir(workspace).join(emulator_id);
    if !crate::workspace::is_path_within_workspace(workspace, &emu_dir) {
        return Err("Caminho do emulador fora do workspace.".to_string());
    }

    if crate::retroarch::core_for_console(emulator_id).is_some() {
        crate::saves::sync_emulator_saves_after_session(workspace, emulator_id);
        crate::retroarch::uninstall_single_core(workspace, emulator_id)?;
    }

    if emu_dir.exists() {
        // Preserve any unsynced saves before removing the emulator directory
        crate::saves::sync_emulator_saves_after_session(workspace, emulator_id);
        remove_dir_preserving_junction_targets(&emu_dir)?;
    }

    if let Ok(mut manifest) = load_manifest(workspace) {
        if manifest.installed_emulators.remove(emulator_id).is_some() {
            manifest.updated_at = Utc::now().to_rfc3339();
            save_manifest(workspace, &manifest)?;
        }
    }

    log::info!("Emulador '{}' desinstalado com sucesso.", emulator_id);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_uninstall_emulator_removes_binaries_and_preserves_saves() {
        let tmp = std::env::temp_dir().join(format!(
            "zl_uninstall_test_{}",
            Utc::now().timestamp_nanos_opt().unwrap_or(0)
        ));
        let _ = crate::workspace::create_workspace(&tmp.to_string_lossy()).unwrap();
        let emu_dir = emulators_dir(&tmp).join("snes");
        let saves_target = crate::workspace::console_dir(&tmp, "snes").join("saves");
        fs::create_dir_all(&emu_dir).unwrap();
        fs::create_dir_all(&saves_target).unwrap();
        fs::write(emu_dir.join("snes9x-x64.exe"), b"binary").unwrap();
        fs::write(saves_target.join("mario.srm"), b"save-data").unwrap();

        let mut manifest = load_manifest(&tmp).unwrap();
        manifest.installed_emulators.insert(
            "snes".to_string(),
            InstalledEmulatorInfo {
                id: "snes".to_string(),
                version: "1.63".to_string(),
                installed_at: Utc::now().to_rfc3339(),
                executable_rel_path: Some(".emulators/snes/snes9x-x64.exe".to_string()),
                saves_configured: true,
            },
        );
        save_manifest(&tmp, &manifest).unwrap();

        uninstall_emulator(&tmp, "snes").unwrap();

        assert!(!emu_dir.exists());
        assert_eq!(
            fs::read(saves_target.join("mario.srm")).unwrap(),
            b"save-data"
        );
        let updated = load_manifest(&tmp).unwrap();
        assert!(!updated.installed_emulators.contains_key("snes"));

        let _ = fs::remove_dir_all(&tmp);
    }

    #[test]
    fn test_sanitize_archive_filename_strips_traversal() {
        assert_eq!(
            sanitize_archive_filename("https://example.com/a/b/snes9x-1.63.zip?dl=1"),
            "snes9x-1.63.zip"
        );
        assert_eq!(sanitize_archive_filename("../../../evil.exe"), "evil.exe");
        assert_eq!(sanitize_archive_filename(".."), "emulator.zip");
        assert_eq!(sanitize_archive_filename(""), "emulator.zip");
    }

    #[test]
    fn test_is_safe_7z_entry_blocks_leading_slashes_and_traversal() {
        let root = Path::new(r"D:\PortableApps\ZeroLauncher\.emulators\test");
        assert!(is_safe_7z_entry(
            "bin/emu.exe",
            root,
            &root.join("bin/emu.exe")
        ));
        assert!(!is_safe_7z_entry(
            "/etc/passwd",
            root,
            Path::new("/etc/passwd")
        ));
        assert!(!is_safe_7z_entry(
            r"\Windows\evil.exe",
            root,
            Path::new(r"\Windows\evil.exe")
        ));
        assert!(!is_safe_7z_entry(
            "../evil.exe",
            root,
            &root.join("../evil.exe")
        ));
    }

    #[test]
    fn test_extract_zip_archive_extracts_safe_entries_and_skips_traversal() {
        let tmp = std::env::temp_dir().join(format!(
            "zl_zip_safe_test_{}",
            Utc::now().timestamp_nanos_opt().unwrap_or(0)
        ));
        fs::create_dir_all(&tmp).unwrap();
        let zip_path = tmp.join("sample.zip");
        {
            let file = File::create(&zip_path).unwrap();
            let mut zw = zip::ZipWriter::new(file);
            let opts = zip::write::SimpleFileOptions::default();
            zw.start_file("ok/readme.txt", opts).unwrap();
            zw.write_all(b"hello").unwrap();
            zw.start_file("../escape.txt", opts).unwrap();
            zw.write_all(b"nope").unwrap();
            zw.finish().unwrap();
        }
        let dst = tmp.join("out");
        extract_zip_archive(&zip_path, &dst).unwrap();
        assert_eq!(
            fs::read_to_string(dst.join("ok/readme.txt")).unwrap(),
            "hello"
        );
        assert!(!tmp.join("escape.txt").exists());
        let _ = fs::remove_dir_all(&tmp);
    }

    #[test]
    fn test_verify_file_sha256_accepts_match_and_rejects_mismatch() {
        let tmp = std::env::temp_dir().join(format!(
            "zl_sha256_test_{}",
            Utc::now().timestamp_nanos_opt().unwrap_or(0)
        ));
        fs::create_dir_all(&tmp).unwrap();
        let file_path = tmp.join("payload.bin");
        fs::write(&file_path, b"zerolauncher").unwrap();

        let expected = hex::encode(Sha256::digest(b"zerolauncher"));
        assert!(verify_file_sha256(&file_path, &expected).is_ok());
        assert!(verify_file_sha256(&file_path, &expected.to_ascii_uppercase()).is_ok());
        assert!(verify_file_sha256(&file_path, &"0".repeat(64)).is_err());
        assert!(verify_file_sha256(&file_path, "not-a-valid-sha256").is_err());

        let _ = fs::remove_dir_all(&tmp);
    }

    #[test]
    fn test_sanitize_7z_entry_path_handles_drive_spaces_and_blocks_traversal() {
        let root = Path::new(r"D:\PortableApps\ZeroLauncher\.tools\retroarch");

        let spaced = sanitize_7z_entry_path(
            "RetroArch-Win64/autoconfig/dinput/ NES PC Game Pad .cfg",
            root,
        )
        .unwrap();
        assert!(spaced.starts_with(root));
        assert_eq!(
            spaced.file_name().and_then(|n| n.to_str()),
            Some("NES PC Game Pad .cfg")
        );

        let bad_chars = sanitize_7z_entry_path("dir/bad:name?.cfg", root).unwrap();
        assert_eq!(
            bad_chars.file_name().and_then(|n| n.to_str()),
            Some("bad_name_.cfg")
        );

        let reserved = sanitize_7z_entry_path("dir/CON.cfg", root).unwrap();
        assert_eq!(
            reserved.file_name().and_then(|n| n.to_str()),
            Some("_CON.cfg")
        );

        assert!(sanitize_7z_entry_path("../escape.exe", root).is_none());
        assert!(sanitize_7z_entry_path("/etc/passwd", root).is_none());
        assert!(sanitize_7z_entry_path(r"\Windows\evil.exe", root).is_none());
    }
}
