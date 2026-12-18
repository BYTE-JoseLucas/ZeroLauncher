use crate::controls::upsert_ini_entries;
use crate::models::{
    AchievementItem, GameAchievementsDetail, GameAchievementsSummary, GameEntry,
    RaEmulatorSupportItem, RaUserProfile, RetroAchievementsConfig, RetroAchievementsSettingsUpdate,
    RetroAchievementsSettingsView, RetroAchievementsStatus,
};
use crate::retroarch::{self, apply_retroarch_config, get_retroarch_status};
use crate::trophies;
use crate::workspace::{
    backup_corrupt_file, emulators_dir, load_library_cache, ra_badges_dir, ra_cache_dir,
    ra_config_path, write_file_atomic,
};
use chrono::{Duration as ChronoDuration, Utc};
use futures_util::stream::{self, StreamExt};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::fs::{self, File};
use std::io::Read;
use std::path::{Path, PathBuf};
use std::time::Duration;

const RA_CONNECT_URL: &str = "https://retroachievements.org/dorequest.php";
const RA_API_BASE: &str = "https://retroachievements.org/API";
const RA_MEDIA_HOST: &str = "media.retroachievements.org";
const MAX_BADGE_BYTES: usize = 5 * 1024 * 1024;
const MAX_CARTRIDGE_HASH_BYTES: u64 = 32 * 1024 * 1024;

/// Maps ZeroLauncher `console_id` to the official RetroAchievements System ID.
pub fn ra_system_id_for_console(console_id: &str) -> Option<u32> {
    match console_id {
        "megadrive" => Some(1),
        "n64" => Some(2),
        "snes" => Some(3),
        "gba" => Some(5),
        "nes" => Some(7),
        "ps1" => Some(12),
        "gamecube" => Some(16),
        "nds" => Some(18),
        "ps2" => Some(21),
        "dreamcast" => Some(40),
        "psp" => Some(41),
        _ => None,
    }
}

pub fn is_native_ra_emulator(console_id: &str) -> bool {
    matches!(console_id, "ps1" | "ps2" | "gamecube" | "psp" | "dreamcast")
}

// ---------------------------------------------------------------------------
// Pure Rust MD5 (RFC 1321) — zero extra Cargo dependencies
// ---------------------------------------------------------------------------

pub fn md5_hex(data: &[u8]) -> String {
    const S: [u32; 64] = [
        7, 12, 17, 22, 7, 12, 17, 22, 7, 12, 17, 22, 7, 12, 17, 22, 5, 9, 14, 20, 5, 9, 14, 20, 5,
        9, 14, 20, 5, 9, 14, 20, 4, 11, 16, 23, 4, 11, 16, 23, 4, 11, 16, 23, 4, 11, 16, 23, 6, 10,
        15, 21, 6, 10, 15, 21, 6, 10, 15, 21, 6, 10, 15, 21,
    ];
    const K: [u32; 64] = [
        0xd76aa478, 0xe8c7b756, 0x242070db, 0xc1bdceee, 0xf57c0faf, 0x4787c62a, 0xa8304613,
        0xfd469501, 0x698098d8, 0x8b44f7af, 0xffff5bb1, 0x895cd7be, 0x6b901122, 0xfd987193,
        0xa679438e, 0x49b40821, 0xf61e2562, 0xc040b340, 0x265e5a51, 0xe9b6c7aa, 0xd62f105d,
        0x02441453, 0xd8a1e681, 0xe7d3fbc8, 0x21e1cde6, 0xc33707d6, 0xf4d50d87, 0x455a14ed,
        0xa9e3e905, 0xfcefa3f8, 0x676f02d9, 0x8d2a4c8a, 0xfffa3942, 0x8771f681, 0x6d9d6122,
        0xfde5380c, 0xa4beea44, 0x4bdecfa9, 0xf6bb4b60, 0xbebfbc70, 0x289b7ec6, 0xeaa127fa,
        0xd4ef3085, 0x04881d05, 0xd9d4d039, 0xe6db99e5, 0x1fa27cf8, 0xc4ac5665, 0xf4292244,
        0x432aff97, 0xab9423a7, 0xfc93a039, 0x655b59c3, 0x8f0ccc92, 0xffeff47d, 0x85845dd1,
        0x6fa87e4f, 0xfe2ce6e0, 0xa3014314, 0x4e0811a1, 0xf7537e82, 0xbd3af235, 0x2ad7d2bb,
        0xeb86d391,
    ];

    let orig_bit_len = (data.len() as u64).wrapping_mul(8);
    let mut msg = Vec::with_capacity(data.len() + 72);
    msg.extend_from_slice(data);
    msg.push(0x80);
    while (msg.len() % 64) != 56 {
        msg.push(0);
    }
    msg.extend_from_slice(&orig_bit_len.to_le_bytes());

    let mut a0: u32 = 0x67452301;
    let mut b0: u32 = 0xefcdab89;
    let mut c0: u32 = 0x98badcfe;
    let mut d0: u32 = 0x10325476;

    for chunk in msg.as_chunks::<64>().0 {
        let mut m = [0u32; 16];
        for (i, word) in m.iter_mut().enumerate() {
            let o = i * 4;
            *word = u32::from_le_bytes([chunk[o], chunk[o + 1], chunk[o + 2], chunk[o + 3]]);
        }

        let (mut a, mut b, mut c, mut d) = (a0, b0, c0, d0);
        for i in 0..64 {
            let (f, g) = match i {
                0..=15 => ((b & c) | ((!b) & d), i),
                16..=31 => ((d & b) | ((!d) & c), (5 * i + 1) % 16),
                32..=47 => (b ^ c ^ d, (3 * i + 5) % 16),
                _ => (c ^ (b | (!d)), (7 * i) % 16),
            };
            let temp = d;
            d = c;
            c = b;
            let sum = a.wrapping_add(f).wrapping_add(K[i]).wrapping_add(m[g]);
            b = b.wrapping_add(sum.rotate_left(S[i]));
            a = temp;
        }
        a0 = a0.wrapping_add(a);
        b0 = b0.wrapping_add(b);
        c0 = c0.wrapping_add(c);
        d0 = d0.wrapping_add(d);
    }

    let mut digest = [0u8; 16];
    digest[0..4].copy_from_slice(&a0.to_le_bytes());
    digest[4..8].copy_from_slice(&b0.to_le_bytes());
    digest[8..12].copy_from_slice(&c0.to_le_bytes());
    digest[12..16].copy_from_slice(&d0.to_le_bytes());
    hex::encode(digest)
}

/// Computes an rcheevos-compatible MD5 hash for cartridge ROM bytes (SNES, NES, GBA/GB, Mega Drive).
pub fn compute_rcheevos_bytes_hash(console_id: &str, bytes: &[u8]) -> Option<String> {
    if bytes.is_empty() {
        return None;
    }
    match console_id {
        // SNES: strip 512-byte SMC/SWC copier header when present
        "snes" => {
            let slice = if bytes.len() % 1024 == 512 && bytes.len() > 512 {
                &bytes[512..]
            } else {
                bytes
            };
            Some(md5_hex(slice))
        }
        // NES: strip 16-byte iNES header (`NES\x1A`) when present
        "nes" => {
            let slice = if bytes.len() > 16 && &bytes[0..4] == b"NES\x1a" {
                &bytes[16..]
            } else {
                bytes
            };
            Some(md5_hex(slice))
        }
        // GBA / GB / GBC / Mega Drive / SMS / GG: straight MD5 over ROM bytes
        "gba" | "megadrive" => Some(md5_hex(bytes)),
        _ => None,
    }
}

/// Computes an rcheevos-compatible hash from a local cartridge ROM file (transparently handling `.zip`).
pub fn compute_rcheevos_rom_hash(console_id: &str, rom_path: &Path) -> Option<String> {
    if !matches!(console_id, "snes" | "nes" | "gba" | "megadrive") {
        return None;
    }
    let meta = fs::metadata(rom_path).ok()?;
    if meta.len() == 0 || meta.len() > MAX_CARTRIDGE_HASH_BYTES {
        return None;
    }

    let ext = rom_path
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("")
        .to_lowercase();

    if ext == "zip" {
        let f = File::open(rom_path).ok()?;
        let mut archive = zip::ZipArchive::new(f).ok()?;
        for i in 0..archive.len() {
            let mut entry = archive.by_index(i).ok()?;
            if entry.is_dir() || entry.size() > MAX_CARTRIDGE_HASH_BYTES {
                continue;
            }
            let name = entry.name().to_lowercase();
            if name.ends_with(".txt") || name.ends_with(".nfo") || name.ends_with(".png") {
                continue;
            }
            let mut buf =
                Vec::with_capacity((entry.size() as usize).min(MAX_CARTRIDGE_HASH_BYTES as usize));
            (&mut entry)
                .take(MAX_CARTRIDGE_HASH_BYTES.saturating_add(1))
                .read_to_end(&mut buf)
                .ok()?;
            if buf.len() as u64 > MAX_CARTRIDGE_HASH_BYTES {
                continue;
            }
            return compute_rcheevos_bytes_hash(console_id, &buf);
        }
        return None;
    }

    let bytes = fs::read(rom_path).ok()?;
    compute_rcheevos_bytes_hash(console_id, &bytes)
}

// ---------------------------------------------------------------------------
// Config Persistence (never logs tokens / web_api_key)
// ---------------------------------------------------------------------------

pub fn load_ra_config(workspace: &Path) -> RetroAchievementsConfig {
    let path = ra_config_path(workspace);
    if !path.is_file() {
        return RetroAchievementsConfig::default();
    }
    let Ok(raw) = fs::read_to_string(&path) else {
        return RetroAchievementsConfig::default();
    };
    match serde_json::from_str::<RetroAchievementsConfig>(&raw) {
        Ok(cfg) => cfg,
        Err(e) => {
            log::warn!("retroachievements.json corrompido ({}); recriando.", e);
            let _ = backup_corrupt_file(&path);
            RetroAchievementsConfig::default()
        }
    }
}

pub fn save_ra_config(workspace: &Path, cfg: &RetroAchievementsConfig) -> Result<(), String> {
    let path = ra_config_path(workspace);
    let content = serde_json::to_string_pretty(cfg)
        .map_err(|e| format!("Erro ao serializar retroachievements.json: {}", e))?;
    write_file_atomic(&path, content.as_bytes())
}

pub fn to_settings_view(cfg: &RetroAchievementsConfig) -> RetroAchievementsSettingsView {
    RetroAchievementsSettingsView {
        enabled: cfg.enabled,
        username: cfg.username.clone(),
        has_token: !cfg.token.trim().is_empty(),
        has_web_api_key: !cfg.web_api_key.trim().is_empty(),
        hardcore_mode: cfg.hardcore_mode,
        rich_presence: cfg.rich_presence,
        notifications_enabled: cfg.notifications_enabled,
        encore_mode: cfg.encore_mode,
        use_retroarch_for_retro: cfg.use_retroarch_for_retro,
    }
}

fn build_http_client() -> Result<reqwest::Client, String> {
    static CLIENT: std::sync::OnceLock<reqwest::Client> = std::sync::OnceLock::new();
    if let Some(client) = CLIENT.get() {
        return Ok(client.clone());
    }
    let client = reqwest::Client::builder()
        .user_agent(concat!(
            "ZeroLauncher/",
            env!("CARGO_PKG_VERSION"),
            " (Windows; RetroAchievements Integration)"
        ))
        .connect_timeout(Duration::from_secs(12))
        .timeout(Duration::from_secs(25))
        .build()
        .map_err(|e| format!("Erro ao criar cliente HTTP: {}", e))?;
    let _ = CLIENT.set(client.clone());
    Ok(client)
}

fn validate_ra_media_url(raw: &str) -> Result<String, String> {
    let parsed = url::Url::parse(raw).map_err(|_| "URL de mídia RA inválida.".to_string())?;
    if parsed.scheme() != "https" {
        return Err("Apenas URLs HTTPS são permitidas para badges.".to_string());
    }
    let host = parsed.host_str().unwrap_or("").to_lowercase();
    if host != RA_MEDIA_HOST && host != "retroachievements.org" {
        return Err(format!("Host não permitido para mídia RA: '{}'", host));
    }
    Ok(parsed.to_string())
}

async fn download_ra_media_cached(
    client: &reqwest::Client,
    workspace: &Path,
    rel_url: &str,
    cache_filename: &str,
) -> Option<String> {
    let badges_dir = ra_badges_dir(workspace);
    let dest = badges_dir.join(cache_filename);
    if dest.is_file() {
        return Some(dest.to_string_lossy().to_string());
    }

    let full_url = if rel_url.starts_with("https://") {
        rel_url.to_string()
    } else if rel_url.starts_with('/') {
        format!("https://{}{}", RA_MEDIA_HOST, rel_url)
    } else {
        format!("https://{}/{}", RA_MEDIA_HOST, rel_url)
    };

    let safe_url = validate_ra_media_url(&full_url).ok()?;
    let resp = client.get(&safe_url).send().await.ok()?;
    if !resp.status().is_success() {
        return None;
    }
    if let Some(len) = resp.content_length() {
        if len as usize > MAX_BADGE_BYTES {
            return None;
        }
    }
    let bytes = resp.bytes().await.ok()?;
    if bytes.is_empty() || bytes.len() > MAX_BADGE_BYTES {
        return None;
    }
    let _ = fs::create_dir_all(&badges_dir);
    let _ = fs::write(&dest, &bytes);
    Some(dest.to_string_lossy().to_string())
}

// ---------------------------------------------------------------------------
// Auto-Login INI/CFG Injection into the 5 Native Standalone Emulators
// ---------------------------------------------------------------------------

fn dolphin_config_dir(emu_dir: &Path) -> PathBuf {
    let user_cfg = emu_dir.join("User").join("Config");
    if user_cfg.is_dir() || emu_dir.join("User").is_dir() {
        return user_cfg;
    }
    emu_dir.join("User").join("Config")
}

/// Injects (or clears when disabled/disconnected) RetroAchievements credentials in the
/// portable INI/CFG file of a native standalone emulator (`ps1`, `ps2`, `gamecube`, `psp`, `dreamcast`).
pub fn apply_ra_to_emulator(
    workspace: &Path,
    console_id: &str,
    cfg: &RetroAchievementsConfig,
) -> Result<bool, String> {
    let emu_dir = emulators_dir(workspace).join(console_id);
    if !emu_dir.is_dir() {
        return Ok(false);
    }

    let active = cfg.enabled && !cfg.username.trim().is_empty() && !cfg.token.trim().is_empty();
    let user = if active {
        cfg.username.trim().to_string()
    } else {
        String::new()
    };
    let token = if active {
        cfg.token.trim().to_string()
    } else {
        String::new()
    };
    let b_lower = |v: bool| if v { "true" } else { "false" }.to_string();
    let b_cap = |v: bool| if v { "True" } else { "False" }.to_string();
    let b_yesno = |v: bool| if v { "yes" } else { "no" }.to_string();

    match console_id {
        "ps1" => {
            // DuckStation portable settings.ini -> [Cheevos]
            let ini_path = emu_dir.join("settings.ini");
            let existing = fs::read_to_string(&ini_path).unwrap_or_default();
            let updated = upsert_ini_entries(
                &existing,
                "Cheevos",
                &[
                    ("Enabled", b_lower(active)),
                    ("Username", user),
                    ("Token", token),
                    ("ChallengeMode", b_lower(cfg.hardcore_mode)),
                    ("RichPresence", b_lower(cfg.rich_presence)),
                    ("Notifications", b_lower(cfg.notifications_enabled)),
                    ("EncoreMode", b_lower(cfg.encore_mode)),
                ],
            );
            write_file_atomic(&ini_path, updated.as_bytes())?;
            Ok(true)
        }
        "ps2" => {
            // PCSX2 Qt portable inis/PCSX2.ini -> [Achievements]
            let ini_path = emu_dir.join("inis").join("PCSX2.ini");
            let existing = fs::read_to_string(&ini_path).unwrap_or_default();
            let updated = upsert_ini_entries(
                &existing,
                "Achievements",
                &[
                    ("Enabled", b_lower(active)),
                    ("Username", user),
                    ("Token", token),
                    ("ChallengeMode", b_lower(cfg.hardcore_mode)),
                    ("RichPresence", b_lower(cfg.rich_presence)),
                    ("Notifications", b_lower(cfg.notifications_enabled)),
                    ("EncoreMode", b_lower(cfg.encore_mode)),
                ],
            );
            write_file_atomic(&ini_path, updated.as_bytes())?;
            Ok(true)
        }
        "gamecube" => {
            // Dolphin portable User/Config/RetroAchievements.ini -> [Achievements]
            let cfg_dir = dolphin_config_dir(&emu_dir);
            let ini_path = cfg_dir.join("RetroAchievements.ini");
            let existing = fs::read_to_string(&ini_path).unwrap_or_default();
            let updated = upsert_ini_entries(
                &existing,
                "Achievements",
                &[
                    ("Enabled", b_cap(active)),
                    ("Username", user),
                    ("ApiToken", token),
                    ("HardcoreEnabled", b_cap(cfg.hardcore_mode)),
                    ("RichPresenceEnabled", b_cap(cfg.rich_presence)),
                    ("ProgressEnabled", b_cap(cfg.notifications_enabled)),
                    ("BadgesEnabled", b_cap(cfg.notifications_enabled)),
                    ("EncoreEnabled", b_cap(cfg.encore_mode)),
                ],
            );
            write_file_atomic(&ini_path, updated.as_bytes())?;
            Ok(true)
        }
        "psp" => {
            // PPSSPP portable memstick/PSP/SYSTEM/ppsspp.ini + ppsspp_retroachievements.dat
            let sys_dir = emu_dir.join("memstick").join("PSP").join("SYSTEM");
            fs::create_dir_all(&sys_dir).map_err(|e| e.to_string())?;
            let ini_path = sys_dir.join("ppsspp.ini");
            let existing = fs::read_to_string(&ini_path).unwrap_or_default();
            let updated = upsert_ini_entries(
                &existing,
                "Achievements",
                &[
                    ("AchievementsEnable", b_cap(active)),
                    ("AchievementsUserName", user),
                    ("AchievementsChallengeMode", b_cap(cfg.hardcore_mode)),
                    ("AchievementsEncoreMode", b_cap(cfg.encore_mode)),
                    ("AchievementsSoundEffects", b_cap(cfg.notifications_enabled)),
                ],
            );
            write_file_atomic(&ini_path, updated.as_bytes())?;

            let token_dat = sys_dir.join("ppsspp_retroachievements.dat");
            if active {
                write_file_atomic(&token_dat, token.as_bytes())?;
            } else if token_dat.is_file() {
                let _ = fs::remove_file(&token_dat);
            }
            Ok(true)
        }
        "dreamcast" => {
            // Flycast portable emu.cfg -> [achievements]
            let cfg_path = emu_dir.join("emu.cfg");
            let existing = fs::read_to_string(&cfg_path).unwrap_or_default();
            let updated = upsert_ini_entries(
                &existing,
                "achievements",
                &[
                    ("Enabled", b_yesno(active)),
                    ("UserName", user),
                    ("Token", token),
                    ("HardcoreMode", b_yesno(cfg.hardcore_mode)),
                ],
            );
            write_file_atomic(&cfg_path, updated.as_bytes())?;
            Ok(true)
        }
        _ => Ok(false),
    }
}

/// Applies RetroAchievements config to all installed native emulators + portable RetroArch.
/// Returns list of human-readable emulator labels updated.
pub fn apply_ra_to_all_emulators(
    workspace: &Path,
    cfg: &RetroAchievementsConfig,
) -> Result<Vec<String>, String> {
    let mut updated = Vec::new();
    let targets = [
        ("ps1", "DuckStation (PS1)"),
        ("ps2", "PCSX2 (PS2)"),
        ("gamecube", "Dolphin (GameCube)"),
        ("psp", "PPSSPP (PSP)"),
        ("dreamcast", "Flycast (Dreamcast)"),
    ];

    for (cid, label) in targets {
        if apply_ra_to_emulator(workspace, cid, cfg)? {
            updated.push(label.to_string());
        }
    }

    if apply_retroarch_config(workspace, cfg, None)? {
        updated.push("RetroArch (Portátil)".to_string());
    }

    Ok(updated)
}

// ---------------------------------------------------------------------------
// Login / Logout / Settings / Status
// ---------------------------------------------------------------------------

#[derive(Deserialize)]
struct RaLoginResponse {
    #[serde(rename = "Success")]
    success: bool,
    #[serde(rename = "User")]
    user: Option<String>,
    #[serde(rename = "Token")]
    token: Option<String>,
    #[serde(rename = "Error")]
    error: Option<String>,
}

fn profile_cache_path(workspace: &Path) -> PathBuf {
    ra_cache_dir(workspace).join("profile.json")
}

fn progress_cache_path(workspace: &Path) -> PathBuf {
    ra_cache_dir(workspace).join("progress.json")
}

fn game_map_cache_path(workspace: &Path) -> PathBuf {
    ra_cache_dir(workspace).join("game-map.json")
}

pub fn load_cached_profile(workspace: &Path) -> Option<RaUserProfile> {
    let raw = fs::read_to_string(profile_cache_path(workspace)).ok()?;
    serde_json::from_str::<RaUserProfile>(&raw).ok()
}

pub fn load_cached_progress_map(workspace: &Path) -> HashMap<String, GameAchievementsSummary> {
    let Ok(raw) = fs::read_to_string(progress_cache_path(workspace)) else {
        return HashMap::new();
    };
    serde_json::from_str::<HashMap<String, GameAchievementsSummary>>(&raw).unwrap_or_default()
}

fn save_cached_progress_map(
    workspace: &Path,
    map: &HashMap<String, GameAchievementsSummary>,
) -> Result<(), String> {
    let content = serde_json::to_string_pretty(map)
        .map_err(|e| format!("Erro ao serializar progresso RA: {}", e))?;
    write_file_atomic(&progress_cache_path(workspace), content.as_bytes())
}

fn load_game_map(workspace: &Path) -> HashMap<String, u64> {
    let Ok(raw) = fs::read_to_string(game_map_cache_path(workspace)) else {
        return HashMap::new();
    };
    serde_json::from_str::<HashMap<String, u64>>(&raw).unwrap_or_default()
}

fn save_game_map(workspace: &Path, map: &HashMap<String, u64>) -> Result<(), String> {
    let content = serde_json::to_string_pretty(map)
        .map_err(|e| format!("Erro ao serializar mapa de jogos RA: {}", e))?;
    write_file_atomic(&game_map_cache_path(workspace), content.as_bytes())
}

/// Logs in against RetroAchievements `dorequest.php?r=login2`, storing ONLY the returned Connect Token
/// (never persisting the plaintext password on disk).
pub async fn login_retroachievements(
    workspace: &Path,
    username: &str,
    password: &str,
    web_api_key: Option<&str>,
) -> Result<RetroAchievementsStatus, String> {
    let clean_user = username.trim();
    if clean_user.is_empty() || password.is_empty() {
        return Err("Informe usuário e senha do RetroAchievements.".to_string());
    }

    let client = build_http_client()?;
    let resp = client
        .post(RA_CONNECT_URL)
        .form(&[("r", "login2"), ("u", clean_user), ("p", password)])
        .send()
        .await
        .map_err(|e| format!("Falha ao conectar ao RetroAchievements: {}", e))?;

    if !resp.status().is_success() {
        return Err(format!(
            "RetroAchievements retornou HTTP {}.",
            resp.status().as_u16()
        ));
    }

    let parsed: RaLoginResponse = resp
        .json()
        .await
        .map_err(|e| format!("Resposta inválida do RetroAchievements: {}", e))?;

    if !parsed.success {
        return Err(parsed
            .error
            .unwrap_or_else(|| "Usuário ou senha inválidos no RetroAchievements.".to_string()));
    }

    let token = parsed
        .token
        .filter(|t| !t.trim().is_empty())
        .ok_or_else(|| "RetroAchievements não retornou Connect Token.".to_string())?;

    let mut cfg = load_ra_config(workspace);
    cfg.enabled = true;
    cfg.username = parsed.user.unwrap_or_else(|| clean_user.to_string());
    cfg.token = token;
    if let Some(key) = web_api_key {
        let trimmed = key.trim();
        if !trimmed.is_empty() {
            cfg.web_api_key = trimmed.to_string();
        }
    }
    save_ra_config(workspace, &cfg)?;

    let _ = apply_ra_to_all_emulators(workspace, &cfg);
    log::info!("Conta RetroAchievements conectada para '{}'.", cfg.username);

    if !cfg.web_api_key.trim().is_empty() {
        let _ = fetch_and_cache_profile(&client, workspace, &cfg).await;
    }

    Ok(get_ra_status(workspace))
}

pub fn logout_retroachievements(
    workspace: &Path,
    clear_emulators: bool,
) -> Result<RetroAchievementsStatus, String> {
    let mut cfg = load_ra_config(workspace);
    cfg.username.clear();
    cfg.token.clear();
    cfg.web_api_key.clear();
    cfg.enabled = false;
    save_ra_config(workspace, &cfg)?;

    let _ = fs::remove_file(profile_cache_path(workspace));
    let _ = fs::remove_file(progress_cache_path(workspace));

    if clear_emulators {
        let _ = apply_ra_to_all_emulators(workspace, &cfg);
    }

    log::info!("Conta RetroAchievements desconectada.");
    Ok(get_ra_status(workspace))
}

pub async fn update_ra_settings(
    workspace: &Path,
    update: RetroAchievementsSettingsUpdate,
) -> Result<RetroAchievementsStatus, String> {
    let mut cfg = load_ra_config(workspace);
    cfg.enabled = update.enabled;
    cfg.hardcore_mode = update.hardcore_mode;
    cfg.rich_presence = update.rich_presence;
    cfg.notifications_enabled = update.notifications_enabled;
    cfg.encore_mode = update.encore_mode;
    cfg.use_retroarch_for_retro = update.use_retroarch_for_retro;
    if let Some(key) = update.web_api_key {
        let trimmed = key.trim();
        if !trimmed.is_empty() {
            cfg.web_api_key = trimmed.to_string();
        }
    }
    save_ra_config(workspace, &cfg)?;
    let _ = apply_ra_to_all_emulators(workspace, &cfg);

    if !cfg.username.trim().is_empty() && !cfg.web_api_key.trim().is_empty() {
        if let Ok(client) = build_http_client() {
            let _ = fetch_and_cache_profile(&client, workspace, &cfg).await;
        }
    }

    Ok(get_ra_status(workspace))
}

pub fn get_ra_status(workspace: &Path) -> RetroAchievementsStatus {
    let cfg = load_ra_config(workspace);
    let connected = !cfg.username.trim().is_empty() && !cfg.token.trim().is_empty();
    let retroarch = get_retroarch_status(workspace);
    let profile = if connected {
        load_cached_profile(workspace)
    } else {
        None
    };

    let emu_root = emulators_dir(workspace);
    let mut emulators = Vec::new();

    // 5 Native standalone RA emulators
    for (cid, cname, ename) in [
        ("ps1", "PS1", "DuckStation"),
        ("ps2", "PS2", "PCSX2"),
        ("gamecube", "GameCube", "Dolphin"),
        ("psp", "PSP", "PPSSPP"),
        ("dreamcast", "Dreamcast", "Flycast"),
    ] {
        let installed = emu_root.join(cid).is_dir();
        emulators.push(RaEmulatorSupportItem {
            console_id: cid.to_string(),
            console_name: cname.to_string(),
            emulator_name: ename.to_string(),
            mode: "native".to_string(),
            installed,
            core_installed: true,
            configured: installed && connected && cfg.enabled,
            note: "Suporte nativo completo — auto-login e conquistas ao jogar.".to_string(),
        });
    }

    // 6 Retro consoles backed individually by portable RetroArch cores
    for spec in retroarch::RETRO_CORES {
        let core_ok =
            retroarch.installed && retroarch::core_dll_path(workspace, spec.console_id).is_some();
        emulators.push(RaEmulatorSupportItem {
            console_id: spec.console_id.to_string(),
            console_name: spec.console_name.to_string(),
            emulator_name: spec.core_name.to_string(),
            mode: "retroarch".to_string(),
            installed: core_ok,
            core_installed: core_ok,
            configured: core_ok && connected && cfg.enabled,
            note: if core_ok {
                "Core instalado via RetroArch portátil — conquistas ativas ao jogar.".to_string()
            } else {
                "Instale este core separadamente no Gerenciador de Emuladores.".to_string()
            },
        });
    }

    // 3 Local PlayStation Trophy readers (offline, zero login needed)
    for (cid, cname, ename) in [
        ("ps3", "PS3", "RPCS3"),
        ("ps4", "PS4", "shadPS4"),
        ("psvita", "PS Vita", "Vita3K"),
    ] {
        let installed = emu_root.join(cid).is_dir();
        emulators.push(RaEmulatorSupportItem {
            console_id: cid.to_string(),
            console_name: cname.to_string(),
            emulator_name: ename.to_string(),
            mode: "local_trophy".to_string(),
            installed,
            core_installed: true,
            configured: installed,
            note: "Troféus locais lidos direto do disco (offline, sem login).".to_string(),
        });
    }

    RetroAchievementsStatus {
        connected,
        settings: to_settings_view(&cfg),
        profile,
        retroarch,
        emulators,
    }
}

// ---------------------------------------------------------------------------
// RetroAchievements Web API: Profile, System Catalog, Progress, Game Details
// ---------------------------------------------------------------------------

async fn fetch_and_cache_profile(
    client: &reqwest::Client,
    workspace: &Path,
    cfg: &RetroAchievementsConfig,
) -> Result<RaUserProfile, String> {
    if cfg.username.trim().is_empty() || cfg.web_api_key.trim().is_empty() {
        return Err(
            "Configure sua Web API Key do RetroAchievements para sincronizar perfil e conquistas."
                .to_string(),
        );
    }

    let url = format!(
        "{}/API_GetUserSummary.php?y={}&u={}&g=0&a=0",
        RA_API_BASE,
        urlencoding::encode(cfg.web_api_key.trim()),
        urlencoding::encode(cfg.username.trim())
    );

    let resp = client
        .get(&url)
        .send()
        .await
        .map_err(|e| format!("Erro ao consultar perfil RA: {}", e))?;
    if !resp.status().is_success() {
        return Err(format!(
            "API RetroAchievements retornou HTTP {} (verifique sua Web API Key).",
            resp.status().as_u16()
        ));
    }

    let v: serde_json::Value = resp
        .json()
        .await
        .map_err(|e| format!("JSON inválido de perfil RA: {}", e))?;

    let avatar_rel = v.get("UserPic").and_then(|x| x.as_str()).unwrap_or("");
    let avatar_local = if !avatar_rel.is_empty() {
        let fname = format!("avatar_{}.png", cfg.username.trim().to_lowercase());
        download_ra_media_cached(client, workspace, avatar_rel, &fname).await
    } else {
        None
    };

    let profile = RaUserProfile {
        username: v
            .get("User")
            .and_then(|x| x.as_str())
            .unwrap_or(&cfg.username)
            .to_string(),
        total_points: v.get("TotalPoints").and_then(|x| x.as_u64()).unwrap_or(0),
        total_softcore_points: v
            .get("TotalSoftcorePoints")
            .and_then(|x| x.as_u64())
            .unwrap_or(0),
        total_true_points: v
            .get("TotalTruePoints")
            .and_then(|x| x.as_u64())
            .unwrap_or(0),
        rank: v.get("Rank").and_then(|x| x.as_u64()),
        total_ranked: v
            .get("TotalRanked")
            .and_then(|x| x.as_u64().or_else(|| x.as_str()?.parse().ok())),
        motto: v
            .get("Motto")
            .and_then(|x| x.as_str())
            .filter(|s| !s.trim().is_empty())
            .map(|s| s.to_string()),
        member_since: v
            .get("MemberSince")
            .and_then(|x| x.as_str())
            .map(|s| s.to_string()),
        avatar_full_path: avatar_local,
        last_synced_at: Utc::now().to_rfc3339(),
    };

    let json = serde_json::to_string_pretty(&profile)
        .map_err(|e| format!("Erro ao salvar perfil RA: {}", e))?;
    write_file_atomic(&profile_cache_path(workspace), json.as_bytes())?;
    Ok(profile)
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct RaSystemGameEntry {
    id: u64,
    title: String,
    #[serde(default)]
    num_achievements: u32,
    #[serde(default)]
    points: u32,
    #[serde(default)]
    hashes: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct RaSystemCatalogCache {
    system_id: u32,
    fetched_at: String,
    games: Vec<RaSystemGameEntry>,
}

async fn load_or_fetch_system_catalog(
    client: &reqwest::Client,
    workspace: &Path,
    api_key: &str,
    system_id: u32,
) -> Option<Vec<RaSystemGameEntry>> {
    let cache_file = ra_cache_dir(workspace).join(format!("system-{}.json", system_id));
    if let Ok(raw) = fs::read_to_string(&cache_file) {
        if let Ok(cached) = serde_json::from_str::<RaSystemCatalogCache>(&raw) {
            if let Ok(dt) = chrono::DateTime::parse_from_rfc3339(&cached.fetched_at) {
                if Utc::now().signed_duration_since(dt.with_timezone(&Utc))
                    < ChronoDuration::days(7)
                {
                    return Some(cached.games);
                }
            }
        }
    }

    let url = format!(
        "{}/API_GetGameList.php?y={}&i={}&f=1&h=1",
        RA_API_BASE,
        urlencoding::encode(api_key.trim()),
        system_id
    );
    let resp = client.get(&url).send().await.ok()?;
    if !resp.status().is_success() {
        return None;
    }
    let arr: Vec<serde_json::Value> = resp.json().await.ok()?;
    let games: Vec<RaSystemGameEntry> = arr
        .into_iter()
        .filter_map(|item| {
            let id = item.get("ID")?.as_u64()?;
            let title = item.get("Title")?.as_str()?.to_string();
            let num_achievements = item
                .get("NumAchievements")
                .and_then(|v| v.as_u64())
                .unwrap_or(0) as u32;
            let points = item.get("Points").and_then(|v| v.as_u64()).unwrap_or(0) as u32;
            let hashes = item
                .get("Hashes")
                .and_then(|v| v.as_array())
                .map(|a| {
                    a.iter()
                        .filter_map(|h| h.as_str().map(|s| s.to_lowercase()))
                        .collect()
                })
                .unwrap_or_default();
            Some(RaSystemGameEntry {
                id,
                title,
                num_achievements,
                points,
                hashes,
            })
        })
        .collect();

    let payload = RaSystemCatalogCache {
        system_id,
        fetched_at: Utc::now().to_rfc3339(),
        games: games.clone(),
    };
    if let Ok(json) = serde_json::to_string(&payload) {
        let _ = write_file_atomic(&cache_file, json.as_bytes());
    }
    Some(games)
}

fn normalize_title_for_ra(s: &str) -> String {
    s.to_lowercase()
        .replace('&', " and ")
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() { c } else { ' ' })
        .collect::<String>()
        .split_whitespace()
        .filter(|w| !matches!(*w, "the" | "a" | "an"))
        .collect::<Vec<_>>()
        .join(" ")
}

fn match_game_in_ra_catalog<'a>(
    game: &GameEntry,
    rom_hash: Option<&str>,
    catalog: &'a [RaSystemGameEntry],
) -> Option<(&'a RaSystemGameEntry, &'static str)> {
    // 1. Exact rcheevos MD5 hash match (100% accurate)
    if let Some(h) = rom_hash {
        let hl = h.to_lowercase();
        if let Some(found) = catalog.iter().find(|entry| entry.hashes.contains(&hl)) {
            return Some((found, "hash"));
        }
    }

    // 2. Exact normalized title match
    let key_clean = normalize_title_for_ra(&game.clean_title);
    let key_title = normalize_title_for_ra(&game.title);
    if let Some(found) = catalog.iter().find(|entry| {
        let ek = normalize_title_for_ra(&entry.title);
        !ek.is_empty() && (ek == key_clean || ek == key_title)
    }) {
        return Some((found, "title"));
    }

    // 3. Best token overlap (>= 75% of tokens, avoiding subset/hack tags starting with '~')
    let target_tokens: Vec<&str> = key_clean.split_whitespace().collect();
    if target_tokens.is_empty() {
        return None;
    }

    let mut best: Option<(usize, usize, &'a RaSystemGameEntry)> = None;
    for entry in catalog {
        if entry.title.starts_with('~') || entry.title.contains("[Subset") {
            continue;
        }
        let ek = normalize_title_for_ra(&entry.title);
        let etokens: Vec<&str> = ek.split_whitespace().collect();
        if etokens.is_empty() {
            continue;
        }
        let overlap = target_tokens
            .iter()
            .filter(|t| etokens.contains(*t))
            .count();
        let max_len = target_tokens.len().max(etokens.len());
        if overlap * 4 >= max_len * 3 {
            let diff = target_tokens.len().abs_diff(etokens.len());
            let better = match best {
                None => true,
                Some((bo, bd, _)) => overlap > bo || (overlap == bo && diff < bd),
            };
            if better {
                best = Some((overlap, diff, entry));
            }
        }
    }

    best.map(|(_, _, entry)| (entry, "title"))
}

#[derive(Debug, Clone)]
struct UserCompletionEntry {
    num_awarded: u32,
    num_awarded_hardcore: u32,
    max_possible: u32,
    mastered: bool,
    beaten: bool,
}

async fn fetch_user_completion_map(
    client: &reqwest::Client,
    cfg: &RetroAchievementsConfig,
) -> Result<HashMap<u64, UserCompletionEntry>, String> {
    let mut map = HashMap::new();
    let mut offset: usize = 0;
    const PAGE_SIZE: usize = 500;

    for _ in 0..10 {
        let url = format!(
            "{}/API_GetUserCompletionProgress.php?y={}&u={}&c={}&o={}",
            RA_API_BASE,
            urlencoding::encode(cfg.web_api_key.trim()),
            urlencoding::encode(cfg.username.trim()),
            PAGE_SIZE,
            offset
        );
        let resp = client
            .get(&url)
            .send()
            .await
            .map_err(|e| format!("Erro ao buscar progresso do usuário no RA: {}", e))?;
        if !resp.status().is_success() {
            return Err(format!(
                "API RetroAchievements retornou HTTP {} ao buscar progresso.",
                resp.status().as_u16()
            ));
        }

        let v: serde_json::Value = resp
            .json()
            .await
            .map_err(|e| format!("JSON inválido de progresso RA: {}", e))?;
        let results = v
            .get("Results")
            .and_then(|r| r.as_array())
            .cloned()
            .unwrap_or_default();
        let count = results.len();

        for item in results {
            let Some(gid) = item.get("GameID").and_then(|x| x.as_u64()) else {
                continue;
            };
            let max_possible = item
                .get("MaxPossible")
                .and_then(|x| x.as_u64())
                .unwrap_or(0) as u32;
            let num_awarded = item.get("NumAwarded").and_then(|x| x.as_u64()).unwrap_or(0) as u32;
            let num_awarded_hardcore = item
                .get("NumAwardedHardcore")
                .and_then(|x| x.as_u64())
                .unwrap_or(0) as u32;
            let award_kind = item
                .get("HighestAwardKind")
                .and_then(|x| x.as_str())
                .unwrap_or("");
            let mastered = award_kind.starts_with("mastered")
                || award_kind.starts_with("completed")
                || (max_possible > 0 && num_awarded >= max_possible);
            let beaten = mastered || award_kind.starts_with("beaten");

            map.insert(
                gid,
                UserCompletionEntry {
                    num_awarded,
                    num_awarded_hardcore,
                    max_possible,
                    mastered,
                    beaten,
                },
            );
        }

        if count < PAGE_SIZE {
            break;
        }
        offset += PAGE_SIZE;
    }

    Ok(map)
}

/// Returns cached RetroAchievements summaries merged with live offline PlayStation trophies.
/// Safe to call at startup with zero network calls!
pub fn get_all_cached_summaries(workspace: &Path) -> HashMap<String, GameAchievementsSummary> {
    let mut merged = load_cached_progress_map(workspace);
    if let Ok(cache) = load_library_cache(workspace) {
        let local_trophies = trophies::scan_all_local_trophy_summaries(workspace, &cache.games);
        for (gid, summary) in local_trophies {
            merged.insert(gid, summary);
        }
    }
    merged
}

/// Synchronizes user profile, RA game matching, and achievement progress across the entire library,
/// merged with offline local PlayStation trophies (RPCS3, shadPS4, Vita3K).
pub async fn sync_all_achievements(
    workspace: &Path,
) -> Result<
    (
        RetroAchievementsStatus,
        HashMap<String, GameAchievementsSummary>,
    ),
    String,
> {
    let ws_load = workspace.to_path_buf();
    let (cfg, cache, mut progress_map) = tokio::task::spawn_blocking(move || {
        let cfg = load_ra_config(&ws_load);
        let cache = load_library_cache(&ws_load)?;
        let progress_map = load_cached_progress_map(&ws_load);
        Ok::<_, String>((cfg, cache, progress_map))
    })
    .await
    .map_err(|e| format!("Erro interno ao carregar biblioteca para RA: {}", e))??;

    if !cfg.username.trim().is_empty() && !cfg.web_api_key.trim().is_empty() {
        let client = build_http_client()?;
        let _ = fetch_and_cache_profile(&client, workspace, &cfg).await?;
        let user_completion = fetch_user_completion_map(&client, &cfg).await?;

        // Preload RA system catalogs for distinct supported consoles present in library
        let mut catalogs: HashMap<u32, Vec<RaSystemGameEntry>> = HashMap::new();
        for game in &cache.games {
            let Some(sys_id) = ra_system_id_for_console(&game.console_id) else {
                continue;
            };
            if catalogs.contains_key(&sys_id) {
                continue;
            }
            if let Some(list) =
                load_or_fetch_system_catalog(&client, workspace, &cfg.web_api_key, sys_id).await
            {
                catalogs.insert(sys_id, list);
            }
        }

        let ws_match = workspace.to_path_buf();
        let games_match = cache.games.clone();
        progress_map = tokio::task::spawn_blocking(move || {
            let mut game_map = load_game_map(&ws_match);
            let now = Utc::now().to_rfc3339();

            for game in &games_match {
                let Some(sys_id) = ra_system_id_for_console(&game.console_id) else {
                    continue;
                };
                let Some(sys_list) = catalogs.get(&sys_id) else {
                    continue;
                };

                let matched_entry = if let Some(&existing_ra_id) = game_map.get(&game.id) {
                    sys_list.iter().find(|e| e.id == existing_ra_id)
                } else {
                    let rom_hash =
                        compute_rcheevos_rom_hash(&game.console_id, Path::new(&game.rom_full_path));
                    match_game_in_ra_catalog(game, rom_hash.as_deref(), sys_list).map(|(e, _)| e)
                };

                if let Some(ra_entry) = matched_entry {
                    game_map.insert(game.id.clone(), ra_entry.id);
                    let comp = user_completion.get(&ra_entry.id);
                    let total_count = comp
                        .map(|c| c.max_possible.max(ra_entry.num_achievements))
                        .unwrap_or(ra_entry.num_achievements);
                    let unlocked_count = comp.map(|c| c.num_awarded).unwrap_or(0);
                    let unlocked_hc = comp.map(|c| c.num_awarded_hardcore).unwrap_or(0);
                    let completion_pct = if total_count > 0 {
                        ((unlocked_count as f32 / total_count as f32) * 100.0 * 10.0).round() / 10.0
                    } else {
                        0.0
                    };

                    progress_map.insert(
                        game.id.clone(),
                        GameAchievementsSummary {
                            game_id: game.id.clone(),
                            provider: "retroachievements".to_string(),
                            external_id: Some(ra_entry.id.to_string()),
                            external_url: Some(format!(
                                "https://retroachievements.org/game/{}",
                                ra_entry.id
                            )),
                            unlocked_count,
                            unlocked_hardcore_count: unlocked_hc,
                            total_count,
                            earned_points: 0,
                            total_points: ra_entry.points,
                            completion_pct,
                            mastered: comp.map(|c| c.mastered).unwrap_or(false),
                            beaten: comp.map(|c| c.beaten).unwrap_or(false),
                            platinum_count: 0,
                            gold_count: 0,
                            silver_count: 0,
                            bronze_count: 0,
                            updated_at: now.clone(),
                        },
                    );
                }
            }

            let _ = save_game_map(&ws_match, &game_map);
            let _ = save_cached_progress_map(&ws_match, &progress_map);
            progress_map
        })
        .await
        .map_err(|e| format!("Erro interno ao processar hashes e progresso RA: {}", e))?;
    }

    // Always merge offline PlayStation local trophies (RPCS3, shadPS4, Vita3K) off the async runtime
    let ws_fin = workspace.to_path_buf();
    let games_fin = cache.games;
    tokio::task::spawn_blocking(move || {
        let local_trophies = trophies::scan_all_local_trophy_summaries(&ws_fin, &games_fin);
        for (gid, summary) in local_trophies {
            progress_map.insert(gid, summary);
        }
        (get_ra_status(&ws_fin), progress_map)
    })
    .await
    .map_err(|e| format!("Erro interno ao ler troféus locais: {}", e))
}

/// Fetches detailed achievement/trophy list for a single game (on demand in GameDetailModal).
pub async fn get_game_achievements_detail(
    workspace: &Path,
    game_id: &str,
) -> Result<Option<GameAchievementsDetail>, String> {
    enum DetailPrep {
        Done(Option<GameAchievementsDetail>),
        FetchRa {
            game: Box<GameEntry>,
            cfg: RetroAchievementsConfig,
            sys_id: u32,
            game_map: HashMap<String, u64>,
            rom_hash: Option<String>,
        },
    }

    let ws_prep = workspace.to_path_buf();
    let gid_prep = game_id.to_string();
    let prep = tokio::task::spawn_blocking(move || {
        let cache = load_library_cache(&ws_prep)?;
        let game = cache
            .games
            .into_iter()
            .find(|g| g.id == gid_prep)
            .ok_or_else(|| "Jogo não encontrado na biblioteca.".to_string())?;

        // 1. Offline PlayStation Local Trophies (PS3 / PS4 / Vita) — works without any login!
        if trophies::is_local_trophy_console(&game.console_id) {
            return Ok::<_, String>(DetailPrep::Done(trophies::get_local_game_trophies(
                &ws_prep, &game,
            )));
        }

        // 2. RetroAchievements (requires supported console + connected account + Web API Key)
        let Some(sys_id) = ra_system_id_for_console(&game.console_id) else {
            return Ok(DetailPrep::Done(None));
        };
        let cfg = load_ra_config(&ws_prep);
        if cfg.username.trim().is_empty() || cfg.web_api_key.trim().is_empty() {
            return Ok(DetailPrep::Done(None));
        }

        let game_map = load_game_map(&ws_prep);
        let rom_hash = compute_rcheevos_rom_hash(&game.console_id, Path::new(&game.rom_full_path));
        Ok(DetailPrep::FetchRa {
            game: Box::new(game),
            cfg,
            sys_id,
            game_map,
            rom_hash,
        })
    })
    .await
    .map_err(|e| format!("Erro interno ao preparar detalhes de conquistas: {}", e))??;

    let (game, cfg, sys_id, mut game_map, rom_hash) = match prep {
        DetailPrep::Done(result) => return Ok(result),
        DetailPrep::FetchRa {
            game,
            cfg,
            sys_id,
            game_map,
            rom_hash,
        } => (game, cfg, sys_id, game_map, rom_hash),
    };

    let client = build_http_client()?;

    let (ra_game_id, match_method) = if let Some(&id) = game_map.get(&game.id) {
        (id, if rom_hash.is_some() { "hash" } else { "title" })
    } else {
        let Some(sys_list) =
            load_or_fetch_system_catalog(&client, workspace, &cfg.web_api_key, sys_id).await
        else {
            return Ok(None);
        };
        let Some((matched, method)) =
            match_game_in_ra_catalog(&game, rom_hash.as_deref(), &sys_list)
        else {
            return Ok(None);
        };
        game_map.insert(game.id.clone(), matched.id);
        let _ = save_game_map(workspace, &game_map);
        (matched.id, method)
    };

    let url = format!(
        "{}/API_GetGameInfoAndUserProgress.php?y={}&u={}&g={}&a=1",
        RA_API_BASE,
        urlencoding::encode(cfg.web_api_key.trim()),
        urlencoding::encode(cfg.username.trim()),
        ra_game_id
    );
    let resp = client
        .get(&url)
        .send()
        .await
        .map_err(|e| format!("Erro ao buscar conquistas do jogo no RA: {}", e))?;
    if !resp.status().is_success() {
        return Err(format!(
            "API RetroAchievements retornou HTTP {} ao consultar jogo.",
            resp.status().as_u16()
        ));
    }

    let v: serde_json::Value = resp
        .json()
        .await
        .map_err(|e| format!("JSON inválido de conquistas do jogo: {}", e))?;

    let mut raw_items: Vec<(u64, AchievementItem, String)> = Vec::new();
    if let Some(obj) = v.get("Achievements").and_then(|a| a.as_object()) {
        for (aid, item) in obj {
            let order = item
                .get("DisplayOrder")
                .and_then(|x| x.as_u64())
                .unwrap_or(u64::MAX);
            let title = item
                .get("Title")
                .and_then(|x| x.as_str())
                .unwrap_or("Conquista")
                .to_string();
            let description = item
                .get("Description")
                .and_then(|x| x.as_str())
                .unwrap_or("")
                .to_string();
            let points = item.get("Points").and_then(|x| x.as_u64()).unwrap_or(0) as u32;
            let grade = item
                .get("type")
                .and_then(|x| x.as_str())
                .filter(|s| !s.is_empty())
                .map(|s| s.to_string());
            let date_sc = item
                .get("DateEarned")
                .and_then(|x| x.as_str())
                .filter(|s| !s.is_empty())
                .map(|s| s.to_string());
            let date_hc = item
                .get("DateEarnedHardcore")
                .and_then(|x| x.as_str())
                .filter(|s| !s.is_empty())
                .map(|s| s.to_string());
            let unlocked_hardcore = date_hc.is_some();
            let unlocked = unlocked_hardcore || date_sc.is_some();
            let badge_name = item
                .get("BadgeName")
                .and_then(|x| x.as_str())
                .unwrap_or("")
                .to_string();

            raw_items.push((
                order,
                AchievementItem {
                    id: aid.clone(),
                    title,
                    description,
                    points,
                    grade,
                    unlocked,
                    unlocked_hardcore,
                    unlocked_at: date_hc.or(date_sc),
                    badge_full_path: None,
                },
                badge_name,
            ));
        }
    }

    raw_items.sort_by_key(|(order, item, _)| (!item.unlocked, *order));

    // Download missing achievement badges with bounded concurrency (6 at a time) into `.metadata/ra-cache/badges/`
    let ws_buf = workspace.to_path_buf();
    let with_badges: Vec<AchievementItem> =
        stream::iter(raw_items.into_iter().map(|(_, mut item, badge_name)| {
            let client = client.clone();
            let ws = ws_buf.clone();
            async move {
                if !badge_name.is_empty() {
                    let suffix = if item.unlocked { ".png" } else { "_lock.png" };
                    let fname = format!("{}{}", badge_name, suffix);
                    let rel = format!("/Badge/{}", fname);
                    item.badge_full_path =
                        download_ra_media_cached(&client, &ws, &rel, &fname).await;
                }
                item
            }
        }))
        .buffered(6)
        .collect()
        .await;

    let total_count = with_badges.len() as u32;
    let unlocked_count = with_badges.iter().filter(|a| a.unlocked).count() as u32;
    let unlocked_hc = with_badges.iter().filter(|a| a.unlocked_hardcore).count() as u32;
    let total_points: u32 = with_badges.iter().map(|a| a.points).sum();
    let earned_points: u32 = with_badges
        .iter()
        .filter(|a| a.unlocked)
        .map(|a| a.points)
        .sum();
    let completion_pct = if total_count > 0 {
        ((unlocked_count as f32 / total_count as f32) * 100.0 * 10.0).round() / 10.0
    } else {
        0.0
    };
    let award_kind = v
        .get("HighestAwardKind")
        .and_then(|x| x.as_str())
        .unwrap_or("");
    let mastered = award_kind.starts_with("mastered")
        || award_kind.starts_with("completed")
        || (total_count > 0 && unlocked_count == total_count);
    let beaten = mastered || award_kind.starts_with("beaten");

    let summary = GameAchievementsSummary {
        game_id: game.id.clone(),
        provider: "retroachievements".to_string(),
        external_id: Some(ra_game_id.to_string()),
        external_url: Some(format!("https://retroachievements.org/game/{}", ra_game_id)),
        unlocked_count,
        unlocked_hardcore_count: unlocked_hc,
        total_count,
        earned_points,
        total_points,
        completion_pct,
        mastered,
        beaten,
        platinum_count: 0,
        gold_count: 0,
        silver_count: 0,
        bronze_count: 0,
        updated_at: Utc::now().to_rfc3339(),
    };

    // Update cached progress summary for GameList
    let mut progress_map = load_cached_progress_map(workspace);
    progress_map.insert(game.id.clone(), summary.clone());
    let _ = save_cached_progress_map(workspace, &progress_map);

    let warning = if retroarch::core_for_console(&game.console_id).is_some()
        && (!cfg.use_retroarch_for_retro
            || retroarch::core_dll_path(workspace, &game.console_id).is_none())
    {
        Some(
            "Para desbloquear conquistas jogando este console, instale o RetroArch portátil e ative o modo retrô no menu RetroAchievements."
                .to_string(),
        )
    } else {
        None
    };

    Ok(Some(GameAchievementsDetail {
        summary,
        rom_hash,
        match_method: match_method.to_string(),
        achievements: with_badges,
        warning,
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_md5_rfc1321_vectors() {
        assert_eq!(md5_hex(b""), "d41d8cd98f00b204e9800998ecf8427e");
        assert_eq!(md5_hex(b"abc"), "900150983cd24fb0d6963f7d28e17f72");
        assert_eq!(
            md5_hex(b"message digest"),
            "f96b697d7cb7938d525a2f31aaf161d0"
        );
    }

    #[test]
    fn test_rcheevos_header_stripping_for_snes_and_nes() {
        // SNES: 1024-byte ROM vs 512-byte SMC header + same 1024-byte ROM must yield identical hash
        let snes_body = vec![0x42u8; 1024];
        let mut snes_with_header = vec![0x00u8; 512];
        snes_with_header.extend_from_slice(&snes_body);
        assert_eq!(
            compute_rcheevos_bytes_hash("snes", &snes_body),
            compute_rcheevos_bytes_hash("snes", &snes_with_header)
        );

        // NES: iNES 16-byte header (`NES\x1A`) stripped
        let nes_body = vec![0x99u8; 256];
        let mut nes_with_header =
            b"NES\x1a\x02\x01\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00".to_vec();
        nes_with_header.extend_from_slice(&nes_body);
        assert_eq!(
            compute_rcheevos_bytes_hash("nes", &nes_body),
            compute_rcheevos_bytes_hash("nes", &nes_with_header)
        );
    }

    #[test]
    fn test_validate_ra_media_url_restricts_host_and_scheme() {
        assert!(
            validate_ra_media_url("https://media.retroachievements.org/Badge/12345.png").is_ok()
        );
        assert!(
            validate_ra_media_url("http://media.retroachievements.org/Badge/12345.png").is_err()
        );
        assert!(validate_ra_media_url("https://evil.example.com/Badge/12345.png").is_err());
        assert!(validate_ra_media_url("http://127.0.0.1/Badge/12345.png").is_err());
    }

    #[test]
    fn test_compute_rcheevos_rom_hash_from_zip() {
        use std::io::Write;
        let tmp = std::env::temp_dir().join(format!(
            "zl_ra_zip_hash_{}",
            Utc::now().timestamp_nanos_opt().unwrap_or(0)
        ));
        fs::create_dir_all(&tmp).unwrap();
        let zip_path = tmp.join("game.zip");
        let rom_bytes = vec![0x42u8; 1024];
        {
            let f = File::create(&zip_path).unwrap();
            let mut zw = zip::ZipWriter::new(f);
            let opts = zip::write::SimpleFileOptions::default();
            zw.start_file("readme.txt", opts).unwrap();
            zw.write_all(b"ignore me").unwrap();
            zw.start_file("game.sfc", opts).unwrap();
            zw.write_all(&rom_bytes).unwrap();
            zw.finish().unwrap();
        }
        assert_eq!(
            compute_rcheevos_rom_hash("snes", &zip_path),
            Some(md5_hex(&rom_bytes))
        );
        let _ = fs::remove_dir_all(&tmp);
    }

    #[test]
    fn test_apply_ra_to_all_5_native_emulators_preserves_ini_and_clears() {
        let tmp = std::env::temp_dir().join(format!(
            "zl_ra_ini_test_{}",
            Utc::now().timestamp_nanos_opt().unwrap_or(0)
        ));
        for cid in ["ps1", "ps2", "gamecube", "psp", "dreamcast"] {
            fs::create_dir_all(emulators_dir(&tmp).join(cid)).unwrap();
        }
        // Pre-seed DuckStation settings.ini with an unrelated section to ensure preservation
        fs::write(
            emulators_dir(&tmp).join("ps1").join("settings.ini"),
            "[GPU]\r\nRenderer = Vulkan\r\n",
        )
        .unwrap();

        let cfg = RetroAchievementsConfig {
            enabled: true,
            username: "JoseLucas".into(),
            token: "secret_connect_token".into(),
            web_api_key: String::new(),
            hardcore_mode: true,
            rich_presence: true,
            notifications_enabled: true,
            encore_mode: false,
            use_retroarch_for_retro: false,
        };

        let applied = apply_ra_to_all_emulators(&tmp, &cfg).unwrap();
        assert_eq!(applied.len(), 5);

        let ps1_ini =
            fs::read_to_string(emulators_dir(&tmp).join("ps1").join("settings.ini")).unwrap();
        assert!(ps1_ini.contains("Renderer = Vulkan"));
        assert!(ps1_ini.contains("[Cheevos]"));
        assert!(ps1_ini.contains("Username = JoseLucas"));
        assert!(ps1_ini.contains("Token = secret_connect_token"));

        let gc_ini = fs::read_to_string(
            emulators_dir(&tmp)
                .join("gamecube")
                .join("User")
                .join("Config")
                .join("RetroAchievements.ini"),
        )
        .unwrap();
        assert!(gc_ini.contains("ApiToken = secret_connect_token"));
        assert!(gc_ini.contains("HardcoreEnabled = True"));

        let psp_dat = emulators_dir(&tmp)
            .join("psp")
            .join("memstick")
            .join("PSP")
            .join("SYSTEM")
            .join("ppsspp_retroachievements.dat");
        assert_eq!(
            fs::read_to_string(&psp_dat).unwrap(),
            "secret_connect_token"
        );

        // Now disable / logout and verify token is cleared
        let cleared_cfg = RetroAchievementsConfig::default();
        let _ = apply_ra_to_all_emulators(&tmp, &cleared_cfg).unwrap();
        assert!(!psp_dat.exists());
        let ps1_after =
            fs::read_to_string(emulators_dir(&tmp).join("ps1").join("settings.ini")).unwrap();
        assert!(ps1_after.contains("Enabled = false"));
        assert!(!ps1_after.contains("secret_connect_token"));

        let _ = fs::remove_dir_all(&tmp);
    }
}
