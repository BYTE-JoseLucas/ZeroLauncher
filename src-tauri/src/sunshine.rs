use crate::catalog::load_embedded_catalog;
use crate::downloader::find_emulator_executable;
use crate::models::{
    SunshinePairedClient, SunshineProgressEvent, SunshineSettings, SunshineStatus,
};
use crate::workspace::{
    backup_corrupt_file, emulators_dir, load_library_cache, sunshine_dir, write_file_atomic,
};
use chrono::Utc;
use futures_util::StreamExt;
use regex::Regex;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::fs::{self, File};
use std::io::Write;
use std::net::{IpAddr, Ipv4Addr, SocketAddr, TcpStream, UdpSocket};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::{Duration, Instant};
use tauri::{AppHandle, Emitter};
use tauri_plugin_opener::OpenerExt;
use walkdir::WalkDir;

#[cfg(windows)]
use std::os::windows::process::CommandExt;

#[cfg(windows)]
const CREATE_NO_WINDOW: u32 = 0x08000000;

const ZEROLAUNCHER_ICON_PNG: &[u8] = include_bytes!("../icons/128x128@2x.png");
const SUNSHINE_GITHUB_REPO: &str = "LizardByte/Sunshine";
const VIGEMBUS_GITHUB_REPO: &str = "nefarius/ViGEmBus";

#[derive(Debug, Deserialize)]
struct GhRelease {
    tag_name: Option<String>,
    name: Option<String>,
    #[serde(default)]
    assets: Vec<GhAsset>,
}

#[derive(Debug, Deserialize)]
struct GhAsset {
    name: String,
    browser_download_url: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct SunshineInstallMeta {
    version: String,
    installed_at: String,
}

struct ManagedSunshineProcess {
    child: Child,
    stop_on_exit: bool,
}

#[derive(Clone, Default)]
pub struct SunshineManager {
    process: Arc<Mutex<Option<ManagedSunshineProcess>>>,
}

impl SunshineManager {
    pub fn new() -> Self {
        Self {
            process: Arc::new(Mutex::new(None)),
        }
    }

    /// Returns `(is_managed_running, pid)` after reaping any exited child handle.
    pub fn managed_pid(&self) -> Option<u32> {
        let mut guard = self.process.lock().ok()?;
        if let Some(ref mut proc) = *guard {
            match proc.child.try_wait() {
                Ok(Some(_)) => {
                    *guard = None;
                    None
                }
                Ok(None) => Some(proc.child.id()),
                Err(_) => None,
            }
        } else {
            None
        }
    }

    pub fn update_stop_on_exit(&self, stop_on_exit: bool) {
        if let Ok(mut guard) = self.process.lock() {
            if let Some(ref mut proc) = *guard {
                proc.stop_on_exit = stop_on_exit;
            }
        }
    }

    pub fn stop_managed(&self) -> Result<bool, String> {
        let mut guard = self
            .process
            .lock()
            .map_err(|_| "Estado interno do Sunshine bloqueado.".to_string())?;
        if let Some(mut proc) = guard.take() {
            log::info!("Encerrando Sunshine gerenciado (PID {}).", proc.child.id());
            let _ = proc.child.kill();
            let _ = proc.child.wait();
            return Ok(true);
        }
        Ok(false)
    }

    /// Called when the ZeroLauncher window closes.
    pub fn shutdown_on_app_exit(&self) {
        if let Ok(mut guard) = self.process.lock() {
            if let Some(ref proc) = *guard {
                if !proc.stop_on_exit {
                    return;
                }
            }
            if let Some(mut proc) = guard.take() {
                let _ = proc.child.kill();
                let _ = proc.child.wait();
            }
        }
    }

    pub fn start_managed(
        &self,
        workspace: &Path,
        settings: &SunshineSettings,
    ) -> Result<u32, String> {
        // Check if already running under our manager
        if let Some(pid) = self.managed_pid() {
            return Ok(pid);
        }

        let (exe_path, mode) = find_sunshine_executable(workspace).ok_or_else(|| {
            "Sunshine não está instalado. Clique em 'Instalar Sunshine' primeiro.".to_string()
        })?;

        // Ensure config files, logo, apps.json, and API credentials exist before boot
        let effective_settings = ensure_sunshine_config_files(workspace, settings)?;
        let conf_path = sunshine_conf_path(workspace);

        // If Sunshine is already listening on the Web UI port (e.g. Windows service), reuse it
        let web_port = effective_settings.port.saturating_add(1);
        if is_local_port_open(web_port) {
            return Ok(0);
        }

        if mode == "portable" {
            if let Err(err) = ensure_sunshine_credentials(workspace, &exe_path, &effective_settings)
            {
                log::warn!(
                    "Falha ao inicializar credenciais locais do Sunshine: {}",
                    err
                );
            }
        }

        let mut cmd = Command::new(&exe_path);
        if mode == "portable" {
            cmd.arg(&conf_path);
        }
        if let Some(parent) = exe_path.parent() {
            cmd.current_dir(parent);
        }
        cmd.stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null());
        #[cfg(windows)]
        {
            cmd.creation_flags(CREATE_NO_WINDOW);
        }

        let mut child = cmd
            .spawn()
            .map_err(|e| format!("Falha ao iniciar Sunshine ({}): {}", exe_path.display(), e))?;

        let pid = child.id();

        // Wait up to 4.5s for the Web UI port to start listening or fail early if it crashed
        let deadline = Instant::now() + Duration::from_millis(4500);
        while Instant::now() < deadline {
            if let Ok(Some(exit_status)) = child.try_wait() {
                return Err(format!(
                    "O Sunshine encerrou logo ao iniciar (código {:?}). Verifique se já existe outra instância rodando na porta {}.",
                    exit_status.code(),
                    effective_settings.port
                ));
            }
            if is_local_port_open(web_port) {
                break;
            }
            std::thread::sleep(Duration::from_millis(200));
        }

        let mut guard = self
            .process
            .lock()
            .map_err(|_| "Estado interno do Sunshine bloqueado.".to_string())?;
        *guard = Some(ManagedSunshineProcess {
            child,
            stop_on_exit: effective_settings.stop_on_exit,
        });

        Ok(pid)
    }
}

pub fn sunshine_config_dir(workspace: &Path) -> PathBuf {
    sunshine_dir(workspace).join("config")
}

pub fn sunshine_conf_path(workspace: &Path) -> PathBuf {
    sunshine_config_dir(workspace).join("sunshine.conf")
}

pub fn sunshine_apps_path(workspace: &Path) -> PathBuf {
    sunshine_config_dir(workspace).join("apps.json")
}

fn sunshine_settings_path(workspace: &Path) -> PathBuf {
    sunshine_config_dir(workspace).join("zl-streaming.json")
}

fn sunshine_meta_path(workspace: &Path) -> PathBuf {
    sunshine_dir(workspace).join("zerolauncher-sunshine.json")
}

fn generate_api_password(workspace: &Path) -> String {
    let mut random_bytes = [0u8; 16];
    if getrandom::getrandom(&mut random_bytes).is_ok() {
        return format!("ZL-{}", hex::encode(random_bytes));
    }
    let mut hasher = Sha256::new();
    hasher.update(workspace.to_string_lossy().as_bytes());
    hasher.update(Utc::now().to_rfc3339().as_bytes());
    hasher.update(std::process::id().to_le_bytes());
    let hex_str = hex::encode(hasher.finalize());
    format!("ZL-{}", &hex_str[..24])
}

#[cfg(windows)]
fn system32_binary(name: &str) -> PathBuf {
    let root =
        std::env::var_os("SystemRoot").unwrap_or_else(|| std::ffi::OsString::from(r"C:\Windows"));
    PathBuf::from(root).join("System32").join(name)
}

pub fn load_sunshine_settings(workspace: &Path) -> SunshineSettings {
    let path = sunshine_settings_path(workspace);
    let mut settings = match fs::read_to_string(&path) {
        Ok(raw) => match serde_json::from_str::<SunshineSettings>(&raw) {
            Ok(s) => s,
            Err(_) => {
                let _ = backup_corrupt_file(&path);
                SunshineSettings::default()
            }
        },
        Err(_) => SunshineSettings::default(),
    };

    if settings.api_user.trim().is_empty() {
        settings.api_user = "zerolauncher".to_string();
    }
    if settings.api_pass.trim().is_empty() {
        settings.api_pass = generate_api_password(workspace);
        let _ = save_sunshine_settings_only(workspace, &settings);
    }
    if settings.port < 1024 || settings.port > 65500 {
        settings.port = 47989;
    }
    settings
}

fn save_sunshine_settings_only(
    workspace: &Path,
    settings: &SunshineSettings,
) -> Result<(), String> {
    let cfg_dir = sunshine_config_dir(workspace);
    fs::create_dir_all(&cfg_dir).map_err(|e| e.to_string())?;
    let serialized = serde_json::to_string_pretty(settings).map_err(|e| e.to_string())?;
    write_file_atomic(&sunshine_settings_path(workspace), serialized.as_bytes())
        .map_err(|e| format!("Erro ao salvar configurações do Sunshine: {}", e))
}

/// Finds `sunshine.exe`, preferring the portable installation inside `<workspace>/.tools/sunshine/`,
/// then checking standard Windows installation paths.
pub fn find_sunshine_executable(workspace: &Path) -> Option<(PathBuf, String)> {
    let portable_root = sunshine_dir(workspace);
    if portable_root.is_dir() {
        let direct = portable_root.join("sunshine.exe");
        if direct.is_file() {
            return Some((direct, "portable".to_string()));
        }
        for entry in WalkDir::new(&portable_root)
            .max_depth(3)
            .into_iter()
            .filter_map(|e| e.ok())
        {
            if entry.file_type().is_file() {
                if let Some(name) = entry.file_name().to_str() {
                    if name.eq_ignore_ascii_case("sunshine.exe") {
                        return Some((entry.into_path(), "portable".to_string()));
                    }
                }
            }
        }
    }

    #[cfg(windows)]
    {
        let mut system_candidates: Vec<PathBuf> = vec![
            PathBuf::from(r"C:\Program Files\Sunshine\sunshine.exe"),
            PathBuf::from(r"C:\Program Files (x86)\Sunshine\sunshine.exe"),
        ];
        if let Ok(local_app) = std::env::var("LOCALAPPDATA") {
            system_candidates.push(
                PathBuf::from(local_app)
                    .join("Sunshine")
                    .join("sunshine.exe"),
            );
        }
        for cand in system_candidates {
            if cand.is_file() {
                return Some((cand, "system".to_string()));
            }
        }
    }

    None
}

pub fn is_local_port_open(port: u16) -> bool {
    let addr = SocketAddr::new(IpAddr::V4(Ipv4Addr::LOCALHOST), port);
    TcpStream::connect_timeout(&addr, Duration::from_millis(180)).is_ok()
}

pub fn detect_lan_ip() -> Option<String> {
    let sock = UdpSocket::bind("0.0.0.0:0").ok()?;
    sock.connect("8.8.8.8:80").ok()?;
    let ip = sock.local_addr().ok()?.ip();
    if ip.is_loopback() || ip.is_unspecified() {
        return None;
    }
    Some(ip.to_string())
}

#[cfg(windows)]
fn resolve_tailscale_binary() -> Option<PathBuf> {
    let mut candidates = Vec::new();
    if let Some(pf) = std::env::var_os("ProgramFiles") {
        candidates.push(PathBuf::from(pf).join("Tailscale").join("tailscale.exe"));
    } else {
        candidates.push(PathBuf::from(r"C:\Program Files\Tailscale\tailscale.exe"));
    }
    if let Some(pf86) = std::env::var_os("ProgramFiles(x86)") {
        candidates.push(PathBuf::from(pf86).join("Tailscale").join("tailscale.exe"));
    }
    if let Some(local) = std::env::var_os("LOCALAPPDATA") {
        candidates.push(PathBuf::from(local).join("Tailscale").join("tailscale.exe"));
    }
    candidates.into_iter().find(|p| p.is_file())
}

pub fn detect_tailscale_ip() -> Option<String> {
    #[cfg(windows)]
    {
        if let Some(ts_bin) = resolve_tailscale_binary() {
            let mut cmd = Command::new(&ts_bin);
            cmd.args(["ip", "-4"]).creation_flags(CREATE_NO_WINDOW);
            if let Ok(out) = cmd.output() {
                if out.status.success() {
                    if let Some(first_line) = String::from_utf8_lossy(&out.stdout).lines().next() {
                        let trimmed = first_line.trim();
                        if trimmed.parse::<Ipv4Addr>().is_ok() {
                            return Some(trimmed.to_string());
                        }
                    }
                }
            }
        }

        // Fallback: check ipconfig for Tailscale CGNAT IPv4 (100.64.0.0/10)
        let mut ipcfg = Command::new(system32_binary("ipconfig.exe"));
        ipcfg.creation_flags(CREATE_NO_WINDOW);
        if let Ok(out) = ipcfg.output() {
            let text = String::from_utf8_lossy(&out.stdout);
            static RE_TS: OnceLock<Regex> = OnceLock::new();
            let re = RE_TS.get_or_init(|| {
                Regex::new(r"\b(100\.(?:6[4-9]|[7-9]\d|1[01]\d|12[0-7])\.\d{1,3}\.\d{1,3})\b")
                    .expect("valid regex")
            });
            if let Some(caps) = re.captures(&text) {
                if let Some(m) = caps.get(1) {
                    return Some(m.as_str().to_string());
                }
            }
        }
    }
    None
}

pub fn detect_vigembus_installed() -> bool {
    #[cfg(windows)]
    {
        let sys_driver = Path::new(r"C:\Windows\System32\drivers\ViGEmBus.sys");
        if sys_driver.is_file() {
            return true;
        }
        let mut cmd = Command::new(system32_binary("sc.exe"));
        cmd.args(["query", "ViGEmBus"])
            .creation_flags(CREATE_NO_WINDOW);
        if let Ok(out) = cmd.output() {
            if out.status.success() {
                return true;
            }
        }
        false
    }
    #[cfg(not(windows))]
    {
        false
    }
}

/// Upserts key = value entries inside `sunshine.conf` (flat key-value syntax, preserving user comments).
pub fn upsert_sunshine_conf(existing: &str, entries: &[(&str, Option<String>)]) -> String {
    let mut lines: Vec<String> = existing
        .lines()
        .map(|l| l.trim_end_matches('\r').to_string())
        .collect();

    let mut handled: Vec<bool> = vec![false; entries.len()];
    let mut out_lines: Vec<String> = Vec::with_capacity(lines.len() + entries.len());

    for line in lines.drain(..) {
        let trimmed = line.trim();
        if trimmed.is_empty() || trimmed.starts_with('#') {
            out_lines.push(line);
            continue;
        }
        if let Some((k, _)) = trimmed.split_once('=') {
            let k_trim = k.trim();
            if let Some((idx, (ek, maybe_val))) = entries
                .iter()
                .enumerate()
                .find(|(_, (ek, _))| ek.eq_ignore_ascii_case(k_trim))
            {
                handled[idx] = true;
                if let Some(val) = maybe_val {
                    out_lines.push(format!("{} = {}", ek, val));
                }
                // If None, omit key so Sunshine falls back to automatic detection
                continue;
            }
        }
        out_lines.push(line);
    }

    for (idx, (ek, maybe_val)) in entries.iter().enumerate() {
        if !handled[idx] {
            if let Some(val) = maybe_val {
                out_lines.push(format!("{} = {}", ek, val));
            }
        }
    }

    let mut result = out_lines.join("\r\n");
    if !result.ends_with("\r\n") {
        result.push_str("\r\n");
    }
    result
}

/// Writes `sunshine.conf`, ZeroLauncher PNG logo, and `apps.json` inside `<workspace>/.tools/sunshine/config/`.
pub fn ensure_sunshine_config_files(
    workspace: &Path,
    incoming: &SunshineSettings,
) -> Result<SunshineSettings, String> {
    let mut settings = incoming.clone();
    let existing_saved = load_sunshine_settings(workspace);
    if settings.api_user.trim().is_empty() {
        settings.api_user = existing_saved.api_user;
    }
    if settings.api_pass.trim().is_empty() {
        settings.api_pass = existing_saved.api_pass;
    }
    if settings.host_name.trim().is_empty() {
        settings.host_name = "ZeroLauncher".to_string();
    }
    if settings.port < 1024 || settings.port > 65500 {
        settings.port = 47989;
    }

    let cfg_dir = sunshine_config_dir(workspace);
    let creds_dir = cfg_dir.join("credentials");
    fs::create_dir_all(&creds_dir).map_err(|e| e.to_string())?;

    // Write bundled ZeroLauncher logo PNG for Moonlight cover art
    let logo_path = cfg_dir.join("zerolauncher-logo.png");
    if !logo_path.is_file() {
        let _ = fs::write(&logo_path, ZEROLAUNCHER_ICON_PNG);
    }

    save_sunshine_settings_only(workspace, &settings)?;

    let apps_path = sunshine_apps_path(workspace);
    let state_path = cfg_dir.join("sunshine_state.json");
    let pkey_path = creds_dir.join("cakey.pem");
    let cert_path = creds_dir.join("cacert.pem");

    let fwd = |p: &Path| p.to_string_lossy().replace('\\', "/");

    let encoder_val = match settings.encoder.as_str() {
        "nvenc" => Some("nvenc".to_string()),
        "amf" | "amdvce" => Some("amdvce".to_string()),
        "quicksync" => Some("quicksync".to_string()),
        "software" => Some("software".to_string()),
        _ => None, // "auto" -> let Sunshine choose best GPU encoder
    };

    let conf_path = sunshine_conf_path(workspace);
    let existing_conf = fs::read_to_string(&conf_path).unwrap_or_default();
    let updated_conf = upsert_sunshine_conf(
        &existing_conf,
        &[
            ("sunshine_name", Some(settings.host_name.clone())),
            ("port", Some(settings.port.to_string())),
            (
                "upnp",
                Some(if settings.upnp { "enabled" } else { "disabled" }.to_string()),
            ),
            ("encoder", encoder_val),
            ("origin_web_ui_allowed", Some("lan".to_string())),
            ("file_apps", Some(fwd(&apps_path))),
            ("credentials_file", Some(fwd(&state_path))),
            ("file_state", Some(fwd(&state_path))),
            ("pkey", Some(fwd(&pkey_path))),
            ("cert", Some(fwd(&cert_path))),
            ("min_log_level", Some("info".to_string())),
        ],
    );
    write_file_atomic(&conf_path, updated_conf.as_bytes())
        .map_err(|e| format!("Erro ao gravar sunshine.conf: {}", e))?;

    let _ = sync_sunshine_apps_json(workspace, settings.sync_favorites_to_moonlight)?;

    Ok(settings)
}

/// Ensures portable Sunshine has non-interactive Web/API credentials provisioned via `--creds`.
fn ensure_sunshine_credentials(
    workspace: &Path,
    exe_path: &Path,
    settings: &SunshineSettings,
) -> Result<(), String> {
    let state_path = sunshine_config_dir(workspace).join("sunshine_state.json");
    if let Ok(raw) = fs::read_to_string(&state_path) {
        if raw.contains("\"username\"") && raw.contains("\"password\"") {
            return Ok(());
        }
    }
    apply_sunshine_credentials(workspace, exe_path, settings)
}

fn apply_sunshine_credentials(
    workspace: &Path,
    exe_path: &Path,
    settings: &SunshineSettings,
) -> Result<(), String> {
    let conf_path = sunshine_conf_path(workspace);
    let mut cmd = Command::new(exe_path);
    cmd.arg(&conf_path)
        .arg("--creds")
        .arg(&settings.api_user)
        .arg(&settings.api_pass);
    if let Some(parent) = exe_path.parent() {
        cmd.current_dir(parent);
    }
    #[cfg(windows)]
    {
        cmd.creation_flags(CREATE_NO_WINDOW);
    }

    let output = cmd
        .output()
        .map_err(|e| format!("Erro ao configurar credenciais do Sunshine: {}", e))?;
    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        return Err(format!(
            "Falha ao aplicar credenciais do Sunshine: {}",
            stderr.trim()
        ));
    }
    Ok(())
}

/// Regenerates `apps.json` with ZeroLauncher, Desktop, and (optionally) all favorited games
/// while preserving any manual custom apps added by the user.
pub fn sync_sunshine_apps_json(workspace: &Path, include_favorites: bool) -> Result<usize, String> {
    let cfg_dir = sunshine_config_dir(workspace);
    fs::create_dir_all(&cfg_dir).map_err(|e| e.to_string())?;
    let logo_path = cfg_dir.join("zerolauncher-logo.png");
    if !logo_path.is_file() {
        let _ = fs::write(&logo_path, ZEROLAUNCHER_ICON_PNG);
    }
    let logo_str = logo_path.to_string_lossy().replace('\\', "/");

    let apps_path = sunshine_apps_path(workspace);
    let existing_json: serde_json::Value = fs::read_to_string(&apps_path)
        .ok()
        .and_then(|raw| serde_json::from_str(&raw).ok())
        .unwrap_or_else(
            || serde_json::json!({ "env": { "PATH": "$(PATH):$(HOME)/.local/bin" }, "apps": [] }),
        );

    let env_obj = existing_json
        .get("env")
        .cloned()
        .unwrap_or_else(|| serde_json::json!({ "PATH": "$(PATH):$(HOME)/.local/bin" }));

    // Keep user-created custom apps that were NOT generated by ZeroLauncher
    let mut custom_user_apps: Vec<serde_json::Value> = Vec::new();
    if let Some(arr) = existing_json.get("apps").and_then(|v| v.as_array()) {
        for item in arr {
            let is_zl = item
                .get("zl-managed")
                .and_then(|v| v.as_bool())
                .unwrap_or(false);
            let name = item.get("name").and_then(|v| v.as_str()).unwrap_or("");
            if !is_zl
                && !name.eq_ignore_ascii_case("ZeroLauncher")
                && !name.eq_ignore_ascii_case("Desktop")
            {
                custom_user_apps.push(item.clone());
            }
        }
    }

    let mut apps: Vec<serde_json::Value> = Vec::new();

    // 1. ZeroLauncher primary entry (uses current executable path)
    let self_exe = std::env::current_exe().ok();
    let zl_detached = self_exe
        .as_ref()
        .map(|p| vec![format!("\"{}\"", p.to_string_lossy())])
        .unwrap_or_default();
    let zl_workdir = self_exe
        .as_ref()
        .and_then(|p| p.parent())
        .map(|p| p.to_string_lossy().to_string())
        .unwrap_or_default();

    apps.push(serde_json::json!({
        "name": "ZeroLauncher",
        "output": "",
        "detached": zl_detached,
        "working-dir": zl_workdir,
        "image-path": logo_str,
        "auto-detach": "true",
        "wait-all": "true",
        "zl-managed": true
    }));

    // 2. Standard Desktop fallback
    apps.push(serde_json::json!({
        "name": "Desktop",
        "image-path": "desktop.png",
        "zl-managed": true
    }));

    // 3. Favorited games (if enabled and emulator is installed)
    if include_favorites {
        if let (Ok(cache), Ok(cat)) = (load_library_cache(workspace), load_embedded_catalog()) {
            let mut favs: Vec<_> = cache.games.into_iter().filter(|g| g.favorite).collect();
            favs.sort_by_key(|a| a.title.to_lowercase());
            for game in favs {
                let Some(entry) = cat.emulators.iter().find(|e| e.id == game.console_id) else {
                    continue;
                };
                let emu_dir = emulators_dir(workspace).join(&entry.id);
                let Some(exe) = find_emulator_executable(&emu_dir, entry) else {
                    continue;
                };
                let mut cmd_parts = vec![format!("\"{}\"", exe.to_string_lossy())];
                for arg in &entry.launch_args {
                    if arg == "{rom_path}" {
                        cmd_parts.push(format!("\"{}\"", game.rom_full_path));
                    } else {
                        cmd_parts.push(arg.replace("{rom_path}", &game.rom_full_path));
                    }
                }
                let cmd_line = cmd_parts.join(" ");
                let img = game
                    .cover_full_path
                    .as_deref()
                    .filter(|p| p.to_lowercase().ends_with(".png") && Path::new(p).is_file())
                    .map(|p| p.replace('\\', "/"))
                    .unwrap_or_else(|| logo_str.clone());
                let workdir = exe
                    .parent()
                    .map(|p| p.to_string_lossy().to_string())
                    .unwrap_or_default();

                apps.push(serde_json::json!({
                    "name": format!("{} ({})", game.title, entry.console_name),
                    "cmd": cmd_line,
                    "working-dir": workdir,
                    "image-path": img,
                    "auto-detach": "true",
                    "wait-all": "true",
                    "zl-managed": true
                }));
            }
        }
    }

    apps.extend(custom_user_apps);
    let count = apps.len();

    let payload = serde_json::json!({
        "env": env_obj,
        "apps": apps
    });
    let serialized = serde_json::to_string_pretty(&payload).map_err(|e| e.to_string())?;
    write_file_atomic(&apps_path, serialized.as_bytes())
        .map_err(|e| format!("Erro ao gravar apps.json do Sunshine: {}", e))?;

    Ok(count)
}

fn count_sunshine_apps(workspace: &Path) -> usize {
    fs::read_to_string(sunshine_apps_path(workspace))
        .ok()
        .and_then(|raw| serde_json::from_str::<serde_json::Value>(&raw).ok())
        .and_then(|v| v.get("apps").and_then(|a| a.as_array()).map(|a| a.len()))
        .unwrap_or(0)
}

pub fn get_sunshine_status(workspace: &Path, manager: &SunshineManager) -> SunshineStatus {
    get_sunshine_status_with_probes(workspace, manager, true)
}

pub fn get_sunshine_status_with_probes(
    workspace: &Path,
    manager: &SunshineManager,
    include_network_probes: bool,
) -> SunshineStatus {
    let settings = load_sunshine_settings(workspace);
    let found = find_sunshine_executable(workspace);
    let (installed, install_mode, executable_path) = match found {
        Some((p, m)) => (true, m, Some(p.to_string_lossy().to_string())),
        None => (false, "none".to_string(), None),
    };

    let version = fs::read_to_string(sunshine_meta_path(workspace))
        .ok()
        .and_then(|raw| serde_json::from_str::<SunshineInstallMeta>(&raw).ok())
        .map(|m| m.version);

    let managed_pid = manager.managed_pid();
    let web_port = settings.port.saturating_add(1);
    let port_open = is_local_port_open(web_port);
    let running = managed_pid.is_some() || port_open;

    let (lan_ip, tailscale_ip, vigembus_installed) = if include_network_probes {
        (
            detect_lan_ip(),
            detect_tailscale_ip(),
            detect_vigembus_installed(),
        )
    } else {
        (None, None, false)
    };

    SunshineStatus {
        installed,
        install_mode,
        version,
        executable_path,
        config_dir: sunshine_config_dir(workspace).to_string_lossy().to_string(),
        running,
        managed_by_launcher: managed_pid.is_some(),
        pid: managed_pid,
        web_ui_url: format!("https://localhost:{}", web_port),
        lan_ip,
        tailscale_ip,
        vigembus_installed,
        synced_apps_count: count_sunshine_apps(workspace),
        settings,
    }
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
        .user_agent("ZeroLauncher/0.2.0 (Windows x64)")
        .default_headers(headers)
        .timeout(Duration::from_secs(600))
        .build()
        .map_err(|e| format!("Erro ao inicializar cliente HTTP: {}", e))
}

fn build_local_sunshine_api_client() -> Result<reqwest::Client, String> {
    // Loopback-only client for Sunshine's local self-signed HTTPS certificate (`https://127.0.0.1:47990`)
    reqwest::Client::builder()
        .danger_accept_invalid_certs(true)
        .timeout(Duration::from_secs(8))
        .build()
        .map_err(|e| format!("Erro ao criar cliente local do Sunshine: {}", e))
}

fn emit_progress(
    app: &AppHandle,
    phase: &str,
    downloaded: u64,
    total: Option<u64>,
    percent: f64,
    message: impl Into<String>,
) {
    let _ = app.emit(
        "sunshine-install-progress",
        SunshineProgressEvent {
            phase: phase.to_string(),
            downloaded_bytes: downloaded,
            total_bytes: total,
            percent,
            message: message.into(),
        },
    );
}

fn extract_zip_preserving_config(archive_path: &Path, dest_dir: &Path) -> Result<(), String> {
    let file = File::open(archive_path)
        .map_err(|e| format!("Erro ao abrir arquivo ZIP do Sunshine: {}", e))?;
    let mut archive =
        zip::ZipArchive::new(file).map_err(|e| format!("ZIP do Sunshine inválido: {}", e))?;

    let temp_extract = dest_dir.join(".extract_tmp");
    if temp_extract.exists() {
        let _ = fs::remove_dir_all(&temp_extract);
    }
    fs::create_dir_all(&temp_extract).map_err(|e| e.to_string())?;

    for i in 0..archive.len() {
        let mut entry = archive.by_index(i).map_err(|e| e.to_string())?;
        let Some(rel_path) = entry.enclosed_name().map(|p| p.to_path_buf()) else {
            continue;
        };
        let out_path = temp_extract.join(&rel_path);
        if entry.is_dir() {
            fs::create_dir_all(&out_path).map_err(|e| e.to_string())?;
        } else {
            if let Some(parent) = out_path.parent() {
                fs::create_dir_all(parent).map_err(|e| e.to_string())?;
            }
            let mut outfile = File::create(&out_path).map_err(|e| e.to_string())?;
            std::io::copy(&mut entry, &mut outfile).map_err(|e| e.to_string())?;
        }
    }

    // Flatten single wrapper directory if ZIP wrapped everything inside `Sunshine/`
    let mut top_entries: Vec<PathBuf> = fs::read_dir(&temp_extract)
        .map_err(|e| e.to_string())?
        .flatten()
        .map(|e| e.path())
        .collect();
    let source_root = if top_entries.len() == 1 && top_entries[0].is_dir() {
        top_entries.remove(0)
    } else {
        temp_extract.clone()
    };

    fn copy_overwrite_skip_config(src: &Path, dst: &Path) -> Result<(), String> {
        fs::create_dir_all(dst).map_err(|e| e.to_string())?;
        for entry in fs::read_dir(src).map_err(|e| e.to_string())?.flatten() {
            let sp = entry.path();
            let name = entry.file_name();
            let dp = dst.join(&name);
            if sp.is_dir() {
                // Never overwrite user's `config/` directory on Sunshine updates
                if name.to_string_lossy().eq_ignore_ascii_case("config") && dp.is_dir() {
                    continue;
                }
                copy_overwrite_skip_config(&sp, &dp)?;
            } else if sp.is_file() {
                fs::copy(&sp, &dp).map_err(|e| {
                    format!(
                        "Erro ao copiar '{}' para '{}': {}",
                        sp.display(),
                        dp.display(),
                        e
                    )
                })?;
            }
        }
        Ok(())
    }

    copy_overwrite_skip_config(&source_root, dest_dir)?;
    let _ = fs::remove_dir_all(&temp_extract);
    Ok(())
}

/// Downloads and installs portable Sunshine (Windows x64) into `<workspace>/.tools/sunshine/`.
pub async fn install_portable_sunshine(
    app: &AppHandle,
    workspace: &Path,
    manager: &SunshineManager,
    github_token: Option<&str>,
) -> Result<SunshineStatus, String> {
    // Stop managed process before updating binaries
    let _ = manager.stop_managed();

    emit_progress(
        app,
        "resolving",
        0,
        None,
        5.0,
        "Buscando versão mais recente do Sunshine no GitHub...",
    );

    let client = build_http_client(github_token)?;
    let api_url = format!(
        "https://api.github.com/repos/{}/releases/latest",
        SUNSHINE_GITHUB_REPO
    );
    let resp = client
        .get(&api_url)
        .header("Accept", "application/vnd.github+json")
        .send()
        .await
        .map_err(|e| format!("Erro ao consultar GitHub do Sunshine: {}", e))?;

    if !resp.status().is_success() {
        let msg = format!(
            "GitHub retornou HTTP {} ao consultar Sunshine. Se houver limite de taxa, adicione um GitHub Token nas Configurações.",
            resp.status()
        );
        emit_progress(app, "error", 0, None, 0.0, &msg);
        return Err(msg);
    }

    let release: GhRelease = resp
        .json()
        .await
        .map_err(|e| format!("Erro ao interpretar resposta do GitHub: {}", e))?;

    static RE_WIN_ZIP: OnceLock<Regex> = OnceLock::new();
    let pattern = RE_WIN_ZIP.get_or_init(|| {
        Regex::new(r"(?i)sunshine-windows-(amd64|x64)-(lite|portable)\.zip$").expect("valid regex")
    });
    let asset = release
        .assets
        .iter()
        .find(|a| pattern.is_match(&a.name))
        .or_else(|| {
            release.assets.iter().find(|a| {
                let l = a.name.to_lowercase();
                l.contains("windows")
                    && (l.contains("amd64") || l.contains("x64"))
                    && l.ends_with(".zip")
            })
        })
        .ok_or_else(|| {
            "Pacote portátil Windows x64 (.zip) do Sunshine não encontrado na release mais recente."
                .to_string()
        })?;

    let version = release
        .tag_name
        .or(release.name)
        .unwrap_or_else(|| "latest".to_string());

    emit_progress(
        app,
        "downloading",
        0,
        None,
        10.0,
        format!("Baixando {} ({})...", asset.name, version),
    );

    let dl_resp = client
        .get(&asset.browser_download_url)
        .send()
        .await
        .map_err(|e| format!("Erro ao baixar Sunshine: {}", e))?;
    if !dl_resp.status().is_success() {
        return Err(format!(
            "Falha no download do Sunshine (HTTP {}).",
            dl_resp.status()
        ));
    }

    let total_bytes = dl_resp.content_length();
    let temp_zip = std::env::temp_dir().join(format!(
        "zerolauncher_sunshine_{}.zip",
        Utc::now().timestamp_millis()
    ));
    let mut out_file =
        File::create(&temp_zip).map_err(|e| format!("Erro ao criar arquivo temporário: {}", e))?;

    let mut downloaded: u64 = 0;
    let mut last_emit = Instant::now();
    let mut stream = dl_resp.bytes_stream();
    while let Some(chunk) = stream.next().await {
        let bytes = chunk.map_err(|e| format!("Erro durante download do Sunshine: {}", e))?;
        out_file
            .write_all(&bytes)
            .map_err(|e| format!("Erro ao gravar arquivo temporário: {}", e))?;
        downloaded += bytes.len() as u64;
        if last_emit.elapsed() >= Duration::from_millis(120) {
            let pct = total_bytes
                .filter(|&t| t > 0)
                .map(|t| 10.0 + (downloaded as f64 / t as f64) * 65.0)
                .unwrap_or(40.0);
            emit_progress(
                app,
                "downloading",
                downloaded,
                total_bytes,
                pct,
                format!("Baixando Sunshine ({})...", version),
            );
            last_emit = Instant::now();
        }
    }
    drop(out_file);

    emit_progress(
        app,
        "extracting",
        downloaded,
        total_bytes,
        80.0,
        "Extraindo Sunshine portátil para a biblioteca...",
    );

    let dest_dir = sunshine_dir(workspace);
    fs::create_dir_all(&dest_dir).map_err(|e| e.to_string())?;
    let zip_clone = temp_zip.clone();
    let dest_clone = dest_dir.clone();
    let extract_res =
        tokio::task::spawn_blocking(move || extract_zip_preserving_config(&zip_clone, &dest_clone))
            .await
            .map_err(|e| format!("Erro interno na extração do Sunshine: {}", e))?;
    let _ = fs::remove_file(&temp_zip);
    extract_res?;

    emit_progress(
        app,
        "configuring",
        downloaded,
        total_bytes,
        92.0,
        "Configurando modo portátil, credenciais e apps.json...",
    );

    let meta = SunshineInstallMeta {
        version: version.clone(),
        installed_at: Utc::now().to_rfc3339(),
    };
    if let Ok(serialized) = serde_json::to_string_pretty(&meta) {
        let _ = fs::write(sunshine_meta_path(workspace), serialized);
    }

    let settings = load_sunshine_settings(workspace);
    let effective = ensure_sunshine_config_files(workspace, &settings)?;
    if let Some((exe, _)) = find_sunshine_executable(workspace) {
        let _ = ensure_sunshine_credentials(workspace, &exe, &effective);
    }

    emit_progress(
        app,
        "completed",
        downloaded,
        total_bytes,
        100.0,
        format!("Sunshine {} instalado em modo portátil!", version),
    );

    Ok(get_sunshine_status(workspace, manager))
}

/// Sends the 4-digit Moonlight pairing PIN directly to Sunshine's local HTTPS API (`POST /api/pin`).
pub async fn pair_moonlight_pin(
    workspace: &Path,
    pin: &str,
    client_name: Option<&str>,
) -> Result<String, String> {
    let clean_pin: String = pin.chars().filter(|c| c.is_ascii_digit()).collect();
    if clean_pin.len() != 4 {
        return Err("O PIN do Moonlight precisa ter exatamente 4 dígitos numéricos.".to_string());
    }

    let settings = load_sunshine_settings(workspace);
    let web_port = settings.port.saturating_add(1);
    if !is_local_port_open(web_port) {
        return Err(
            "O servidor Sunshine está desligado. Ligue o servidor antes de digitar o PIN."
                .to_string(),
        );
    }

    let device_name = client_name
        .map(|s| s.trim())
        .filter(|s| !s.is_empty())
        .unwrap_or("Moonlight");

    let client = build_local_sunshine_api_client()?;
    let url = format!("https://127.0.0.1:{}/api/pin", web_port);
    let body = serde_json::json!({
        "pin": clean_pin,
        "name": device_name
    });

    let resp = client
        .post(&url)
        .basic_auth(&settings.api_user, Some(&settings.api_pass))
        .json(&body)
        .send()
        .await
        .map_err(|e| format!("Não foi possível conectar à API local do Sunshine: {}", e))?;

    if resp.status() == reqwest::StatusCode::UNAUTHORIZED {
        return Err(
            "Falha de autenticação na API local do Sunshine. Se você usa um Sunshine externo já instalado, use o botão 'Abrir Web UI' ou reinicie pelo Sunshine portátil."
                .to_string(),
        );
    }

    let status_code = resp.status();
    let text = resp.text().await.unwrap_or_default();
    if let Ok(json) = serde_json::from_str::<serde_json::Value>(&text) {
        let ok = json
            .get("status")
            .map(|v| v.as_bool() == Some(true) || v.as_str() == Some("true"))
            .unwrap_or(false);
        if ok {
            return Ok(format!(
                "Dispositivo '{}' pareado com sucesso! O ZeroLauncher já deve aparecer no Moonlight.",
                device_name
            ));
        }
    }

    if status_code.is_success() {
        return Ok(format!("PIN enviado para '{}'.", device_name));
    }

    Err(format!(
        "Sunshine recusou o PIN (HTTP {}). Confirme se a janela de pareamento do Moonlight ainda está aberta.",
        status_code
    ))
}

/// Lists paired Moonlight clients from Sunshine's local HTTPS API (`GET /api/clients/list`).
pub async fn list_paired_clients(workspace: &Path) -> Result<Vec<SunshinePairedClient>, String> {
    let settings = load_sunshine_settings(workspace);
    let web_port = settings.port.saturating_add(1);
    if !is_local_port_open(web_port) {
        return Ok(Vec::new());
    }

    let client = build_local_sunshine_api_client()?;
    let url = format!("https://127.0.0.1:{}/api/clients/list", web_port);
    let resp = client
        .get(&url)
        .basic_auth(&settings.api_user, Some(&settings.api_pass))
        .send()
        .await
        .map_err(|e| format!("Erro ao listar clientes do Sunshine: {}", e))?;

    if !resp.status().is_success() {
        return Ok(Vec::new());
    }

    let json: serde_json::Value = resp.json().await.unwrap_or_else(|_| serde_json::json!({}));
    let mut out = Vec::new();
    if let Some(arr) = json.get("named_certs").and_then(|v| v.as_array()) {
        for item in arr {
            if let Some(uuid) = item.get("uuid").and_then(|v| v.as_str()) {
                let name = item
                    .get("name")
                    .and_then(|v| v.as_str())
                    .filter(|s| !s.trim().is_empty())
                    .unwrap_or("Dispositivo Moonlight")
                    .to_string();
                out.push(SunshinePairedClient {
                    uuid: uuid.to_string(),
                    name,
                });
            }
        }
    }
    Ok(out)
}

/// Unpairs a single Moonlight client by UUID (`POST /api/clients/unpair`).
pub async fn unpair_moonlight_client(workspace: &Path, uuid: &str) -> Result<(), String> {
    let settings = load_sunshine_settings(workspace);
    let web_port = settings.port.saturating_add(1);
    let client = build_local_sunshine_api_client()?;
    let url = format!("https://127.0.0.1:{}/api/clients/unpair", web_port);
    let resp = client
        .post(&url)
        .basic_auth(&settings.api_user, Some(&settings.api_pass))
        .json(&serde_json::json!({ "uuid": uuid }))
        .send()
        .await
        .map_err(|e| format!("Erro ao remover dispositivo: {}", e))?;

    if !resp.status().is_success() {
        return Err(format!(
            "Falha ao desparear dispositivo (HTTP {}).",
            resp.status()
        ));
    }
    Ok(())
}

/// Downloads the official ViGEmBus driver installer and launches it via ShellExecute
/// (no `cmd.exe` intermediary) so Windows prompts UAC cleanly.
pub async fn download_and_launch_vigembus(
    app: &AppHandle,
    github_token: Option<&str>,
) -> Result<String, String> {
    const MAX_VIGEM_BYTES: u64 = 50 * 1024 * 1024;
    let client = build_http_client(github_token)?;
    let api_url = format!(
        "https://api.github.com/repos/{}/releases/latest",
        VIGEMBUS_GITHUB_REPO
    );
    let mut dl_url = "https://github.com/nefarius/ViGEmBus/releases/download/v1.22.0/ViGEmBus_1.22.0_x64_x86_arm64.exe".to_string();

    if let Ok(resp) = client
        .get(&api_url)
        .header("Accept", "application/vnd.github+json")
        .send()
        .await
    {
        if resp.status().is_success() {
            if let Ok(rel) = resp.json::<GhRelease>().await {
                if let Some(asset) = rel.assets.iter().find(|a| {
                    a.name.to_lowercase().ends_with(".exe")
                        && a.browser_download_url
                            .starts_with("https://github.com/nefarius/ViGEmBus/")
                }) {
                    dl_url = asset.browser_download_url.clone();
                }
            }
        }
    }

    if !dl_url.starts_with("https://github.com/nefarius/ViGEmBus/") {
        return Err("URL do instalador ViGEmBus rejeitada por segurança.".to_string());
    }

    let resp = client
        .get(&dl_url)
        .send()
        .await
        .map_err(|e| format!("Erro ao baixar instalador do ViGEmBus: {}", e))?;
    if !resp.status().is_success() {
        return Err(format!(
            "Falha ao baixar ViGEmBus (HTTP {}).",
            resp.status()
        ));
    }
    if resp
        .content_length()
        .is_some_and(|len| len > MAX_VIGEM_BYTES)
    {
        return Err("Instalador ViGEmBus excedeu o tamanho máximo permitido.".to_string());
    }

    let bytes = resp
        .bytes()
        .await
        .map_err(|e| format!("Erro ao ler instalador do ViGEmBus: {}", e))?;
    if bytes.len() as u64 > MAX_VIGEM_BYTES {
        return Err("Instalador ViGEmBus excedeu o tamanho máximo permitido.".to_string());
    }

    let temp_dir = std::env::temp_dir().join(format!(
        "zl_vigembus_{}_{}",
        std::process::id(),
        Utc::now().timestamp_millis()
    ));
    fs::create_dir_all(&temp_dir)
        .map_err(|e| format!("Erro ao criar pasta temporária do ViGEmBus: {}", e))?;
    let installer_path = temp_dir.join("ViGEmBus_Setup.exe");
    fs::write(&installer_path, &bytes)
        .map_err(|e| format!("Erro ao salvar instalador do ViGEmBus: {}", e))?;

    #[cfg(windows)]
    {
        app.opener()
            .open_path(installer_path.to_string_lossy().as_ref(), None::<&str>)
            .map_err(|e| format!("Erro ao abrir instalador do ViGEmBus: {}", e))?;
    }
    #[cfg(not(windows))]
    {
        let _ = app;
    }

    Ok("Instalador oficial do ViGEmBus iniciado! Conclua a instalação e clique em Atualizar Status.".to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_upsert_sunshine_conf_preserves_comments_and_auto_encoder() {
        let initial = "# User comment\r\nport = 47989\r\nencoder = nvenc\r\ncustom_flag = 1\r\n";
        let updated = upsert_sunshine_conf(
            initial,
            &[
                ("sunshine_name", Some("ZeroLauncher".to_string())),
                ("port", Some("47989".to_string())),
                ("encoder", None),
                ("upnp", Some("enabled".to_string())),
            ],
        );
        assert!(updated.contains("# User comment"));
        assert!(updated.contains("custom_flag = 1"));
        assert!(updated.contains("sunshine_name = ZeroLauncher"));
        assert!(updated.contains("upnp = enabled"));
        assert!(!updated.contains("encoder ="));
    }

    #[test]
    fn test_sunshine_config_and_apps_generation() {
        let tmp = std::env::temp_dir().join(format!(
            "zl_test_sunshine_{}",
            Utc::now().timestamp_nanos_opt().unwrap_or(0)
        ));
        fs::create_dir_all(&tmp).unwrap();

        let settings = SunshineSettings {
            host_name: "MeuPC-Zero".to_string(),
            port: 47989,
            encoder: "nvenc".to_string(),
            upnp: true,
            ..Default::default()
        };

        let saved = ensure_sunshine_config_files(&tmp, &settings).unwrap();
        assert!(!saved.api_pass.is_empty());

        let conf = fs::read_to_string(sunshine_conf_path(&tmp)).unwrap();
        assert!(conf.contains("sunshine_name = MeuPC-Zero"));
        assert!(conf.contains("encoder = nvenc"));
        assert!(conf.contains("upnp = enabled"));
        assert!(conf.contains("file_apps = "));

        let apps_raw = fs::read_to_string(sunshine_apps_path(&tmp)).unwrap();
        let apps_json: serde_json::Value = serde_json::from_str(&apps_raw).unwrap();
        let apps = apps_json.get("apps").unwrap().as_array().unwrap();
        assert!(apps
            .iter()
            .any(|a| a.get("name").and_then(|v| v.as_str()) == Some("ZeroLauncher")));
        assert!(apps
            .iter()
            .any(|a| a.get("name").and_then(|v| v.as_str()) == Some("Desktop")));
        assert!(sunshine_config_dir(&tmp)
            .join("zerolauncher-logo.png")
            .is_file());

        let _ = fs::remove_dir_all(&tmp);
    }
}
