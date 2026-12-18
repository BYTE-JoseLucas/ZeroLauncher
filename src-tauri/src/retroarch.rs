use crate::models::{
    DownloadProgressEvent, EmulatorCatalogEntry, InstalledEmulatorInfo, RetroAchievementsConfig,
    RetroArchCoreStatus, RetroArchProgressEvent, RetroArchStatus,
};
use crate::workspace::{
    console_dir, emulators_dir, ensure_console_directories, load_manifest, retroarch_dir,
    save_manifest, write_file_atomic,
};
use chrono::Utc;
use futures_util::StreamExt;
use std::fs::{self, File};
use std::io::{Read, Write};
use std::path::{Component, Path, PathBuf};
use std::sync::OnceLock;
use std::time::Duration;
use tauri::{AppHandle, Emitter};

static RETROARCH_BASE_LOCK: OnceLock<tokio::sync::Mutex<()>> = OnceLock::new();

fn base_install_lock() -> &'static tokio::sync::Mutex<()> {
    RETROARCH_BASE_LOCK.get_or_init(|| tokio::sync::Mutex::new(()))
}

const RETROARCH_7Z_URL: &str = "https://buildbot.libretro.com/nightly/windows/x86_64/RetroArch.7z";
const CORES_BASE_URL: &str = "https://buildbot.libretro.com/nightly/windows/x86_64/latest/";

pub struct RetroArchCoreSpec {
    pub console_id: &'static str,
    pub console_name: &'static str,
    pub core_name: &'static str,
    pub dll_name: &'static str,
}

/// The 6 retro consoles whose standalone emulators in ZeroLauncher lack native rcheevos,
/// mapped to their official Libretro cores for optional RetroAchievements playback.
pub const RETRO_CORES: &[RetroArchCoreSpec] = &[
    RetroArchCoreSpec {
        console_id: "snes",
        console_name: "SNES",
        core_name: "Snes9x",
        dll_name: "snes9x_libretro.dll",
    },
    RetroArchCoreSpec {
        console_id: "gba",
        console_name: "GBA / GB",
        core_name: "mGBA",
        dll_name: "mgba_libretro.dll",
    },
    RetroArchCoreSpec {
        console_id: "nes",
        console_name: "NES",
        core_name: "Mesen",
        dll_name: "mesen_libretro.dll",
    },
    RetroArchCoreSpec {
        console_id: "nds",
        console_name: "Nintendo DS",
        core_name: "melonDS",
        dll_name: "melonds_libretro.dll",
    },
    RetroArchCoreSpec {
        console_id: "n64",
        console_name: "Nintendo 64",
        core_name: "Mupen64Plus-Next",
        dll_name: "mupen64plus_next_libretro.dll",
    },
    RetroArchCoreSpec {
        console_id: "megadrive",
        console_name: "Mega Drive",
        core_name: "Genesis Plus GX",
        dll_name: "genesis_plus_gx_libretro.dll",
    },
];

pub fn core_for_console(console_id: &str) -> Option<&'static RetroArchCoreSpec> {
    RETRO_CORES.iter().find(|c| c.console_id == console_id)
}

pub fn retroarch_exe_path(workspace: &Path) -> Option<PathBuf> {
    let base = retroarch_dir(workspace);
    let direct = base.join("retroarch.exe");
    if direct.is_file() {
        return Some(direct);
    }
    let nested = base.join("RetroArch-Win64").join("retroarch.exe");
    if nested.is_file() {
        return Some(nested);
    }
    None
}

pub fn retroarch_root_dir(workspace: &Path) -> PathBuf {
    if let Some(exe) = retroarch_exe_path(workspace) {
        if let Some(parent) = exe.parent() {
            return parent.to_path_buf();
        }
    }
    retroarch_dir(workspace)
}

pub fn retroarch_cores_dir(workspace: &Path) -> PathBuf {
    retroarch_root_dir(workspace).join("cores")
}

pub fn core_dll_path(workspace: &Path, console_id: &str) -> Option<PathBuf> {
    let spec = core_for_console(console_id)?;
    let dll = retroarch_cores_dir(workspace).join(spec.dll_name);
    if dll.is_file() {
        Some(dll)
    } else {
        None
    }
}

pub fn get_retroarch_status(workspace: &Path) -> RetroArchStatus {
    let exe = retroarch_exe_path(workspace);
    let installed = exe.is_some();
    let cores_dir = retroarch_cores_dir(workspace);

    let cores: Vec<RetroArchCoreStatus> = RETRO_CORES
        .iter()
        .map(|spec| RetroArchCoreStatus {
            console_id: spec.console_id.to_string(),
            console_name: spec.console_name.to_string(),
            core_name: spec.core_name.to_string(),
            dll_name: spec.dll_name.to_string(),
            installed: cores_dir.join(spec.dll_name).is_file(),
        })
        .collect();

    let installed_cores_count = cores.iter().filter(|c| c.installed).count();

    RetroArchStatus {
        installed,
        executable_path: exe.map(|p| p.to_string_lossy().to_string()),
        install_dir: retroarch_dir(workspace).to_string_lossy().to_string(),
        total_cores_count: cores.len(),
        installed_cores_count,
        cores,
    }
}

/// Upserts key = "value" entries inside `retroarch.cfg` without erasing existing user settings.
pub fn upsert_retroarch_cfg(content: &str, entries: &[(&str, String)]) -> String {
    let mut lines: Vec<String> = content.lines().map(|l| l.to_string()).collect();
    let mut seen = vec![false; entries.len()];

    for line in lines.iter_mut() {
        let matched = {
            let trimmed = line.trim();
            if trimmed.is_empty() || trimmed.starts_with('#') {
                None
            } else if let Some(eq) = trimmed.find('=') {
                let key = trimmed[..eq].trim();
                entries
                    .iter()
                    .enumerate()
                    .find(|(_, (target_key, _))| key.eq_ignore_ascii_case(target_key))
                    .map(|(i, (target_key, target_val))| (i, *target_key, target_val.as_str()))
            } else {
                None
            }
        };
        if let Some((i, target_key, target_val)) = matched {
            let escaped = target_val.replace('"', "\\\"");
            *line = format!("{} = \"{}\"", target_key, escaped);
            seen[i] = true;
        }
    }

    for (i, (target_key, target_val)) in entries.iter().enumerate() {
        if !seen[i] {
            let escaped = target_val.replace('"', "\\\"");
            lines.push(format!("{} = \"{}\"", target_key, escaped));
        }
    }

    let mut out = lines.join("\r\n");
    if !out.ends_with("\r\n") {
        out.push_str("\r\n");
    }
    out
}

/// Applies RetroAchievements credentials and optional per-console save/BIOS paths to `retroarch.cfg`.
pub fn apply_retroarch_config(
    workspace: &Path,
    cfg: &RetroAchievementsConfig,
    console_id: Option<&str>,
) -> Result<bool, String> {
    if retroarch_exe_path(workspace).is_none() {
        return Ok(false);
    }

    let root = retroarch_root_dir(workspace);
    let cfg_path = root.join("retroarch.cfg");
    let existing = fs::read_to_string(&cfg_path).unwrap_or_default();

    let active = cfg.enabled && !cfg.username.trim().is_empty() && !cfg.token.trim().is_empty();
    let mut entries: Vec<(&str, String)> = vec![
        (
            "cheevos_enable",
            if active { "true" } else { "false" }.into(),
        ),
        (
            "cheevos_username",
            if active {
                cfg.username.trim().to_string()
            } else {
                String::new()
            },
        ),
        (
            "cheevos_token",
            if active {
                cfg.token.trim().to_string()
            } else {
                String::new()
            },
        ),
        ("cheevos_password", String::new()),
        (
            "cheevos_hardcore_mode_enable",
            if cfg.hardcore_mode { "true" } else { "false" }.into(),
        ),
        (
            "cheevos_richpresence_enable",
            if cfg.rich_presence { "true" } else { "false" }.into(),
        ),
        (
            "cheevos_badges_enable",
            if cfg.notifications_enabled {
                "true"
            } else {
                "false"
            }
            .into(),
        ),
        (
            "cheevos_unlock_sound_enable",
            if cfg.notifications_enabled {
                "true"
            } else {
                "false"
            }
            .into(),
        ),
        (
            "cheevos_challenge_indicators",
            if cfg.notifications_enabled {
                "true"
            } else {
                "false"
            }
            .into(),
        ),
        (
            "cheevos_start_active",
            if cfg.encore_mode { "true" } else { "false" }.into(),
        ),
        ("input_autodetect_enable", "true".into()),
        ("sort_savefiles_enable", "false".into()),
        ("sort_savestates_enable", "false".into()),
        ("savefiles_in_content_dir", "false".into()),
        ("savestates_in_content_dir", "false".into()),
        ("menu_show_load_content_animation", "false".into()),
    ];

    if let Some(cid) = console_id {
        let c_dir = console_dir(workspace, cid);
        let s_dir = c_dir.join("saves");
        let _ = fs::create_dir_all(&s_dir);
        let s_str = s_dir.to_string_lossy().to_string();
        entries.push(("savefile_directory", s_str.clone()));
        entries.push(("savestate_directory", s_str));

        // Share `<console>/bios/` (or fallback to RetroArch system dir) for NDS/Mega Drive/NES BIOS files
        let b_dir = c_dir.join("bios");
        let sys_dir = if b_dir.is_dir() {
            b_dir
        } else {
            let emu_sys = emulators_dir(workspace).join(cid);
            if emu_sys.is_dir() {
                emu_sys
            } else {
                root.join("system")
            }
        };
        let _ = fs::create_dir_all(&sys_dir);
        entries.push(("system_directory", sys_dir.to_string_lossy().to_string()));
    }

    let updated = upsert_retroarch_cfg(&existing, &entries);
    write_file_atomic(&cfg_path, updated.as_bytes())?;
    Ok(true)
}

/// Resolves a portable RetroArch launch for any RetroArch-backed console.
/// Works both with RetroAchievements enabled (logged in) and offline/without login.
/// Returns `(retroarch_exe, cli_args, display_emulator_name)` if RetroArch base and the console's core DLL are installed.
pub fn resolve_retroarch_launch(
    workspace: &Path,
    console_id: &str,
    rom_path: &Path,
    cfg: &RetroAchievementsConfig,
) -> Option<(PathBuf, Vec<String>, String)> {
    let spec = core_for_console(console_id)?;
    let exe = retroarch_exe_path(workspace)?;
    let dll = core_dll_path(workspace, console_id)?;

    let _ = apply_retroarch_config(workspace, cfg, Some(console_id));

    let args = vec![
        "-L".to_string(),
        dll.to_string_lossy().to_string(),
        rom_path.to_string_lossy().to_string(),
    ];
    let display = spec.core_name.to_string();
    Some((exe, args, display))
}

fn emit_core_download_progress(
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

fn emit_ra_progress(
    app: &AppHandle,
    phase: &str,
    current: usize,
    total: usize,
    percent: f64,
    message: &str,
) {
    let _ = app.emit(
        "ra-retroarch-progress",
        RetroArchProgressEvent {
            phase: phase.to_string(),
            current,
            total,
            percent,
            message: message.to_string(),
        },
    );
}

fn is_safe_7z_entry(entry_name: &str, dst_root: &Path, dest: &Path) -> bool {
    if entry_name.is_empty() || entry_name.starts_with('/') || entry_name.starts_with('\\') {
        return false;
    }
    let rel = Path::new(entry_name);
    let safe_components = rel
        .components()
        .all(|c| matches!(c, Component::Normal(_) | Component::CurDir));
    safe_components && dest.starts_with(dst_root)
}

const MAX_RETROARCH_DOWNLOAD_BYTES: u64 = 1024 * 1024 * 1024; // 1 GiB
const MAX_CORE_ZIP_BYTES: u64 = 64 * 1024 * 1024; // 64 MiB
const MAX_RETROARCH_EXTRACT_BYTES: u64 = 2 * 1024 * 1024 * 1024; // 2 GiB
const MAX_RETROARCH_ARCHIVE_ENTRIES: usize = 40_000;

fn extract_7z_safe(archive_path: &Path, dst_dir: &Path) -> Result<(), String> {
    fs::create_dir_all(dst_dir).map_err(|e| e.to_string())?;
    // Do NOT canonicalize `dst_dir` here: on Windows `canonicalize()` adds the `\\?\`
    // verbatim prefix while `sevenz_rust` builds `dest` directly from `dst_dir`,
    // causing `dest.starts_with(&dst_root)` to reject every legitimate archive entry.
    let dst_root = dst_dir.to_path_buf();
    let mut entry_count: usize = 0;
    let mut total_extracted: u64 = 0;

    sevenz_rust::decompress_file_with_extract_fn(archive_path, dst_dir, |entry, reader, dest| {
        if !is_safe_7z_entry(entry.name(), &dst_root, dest) {
            return Err(sevenz_rust::Error::other(format!(
                "Caminho inseguro no arquivo .7z: '{}'",
                entry.name()
            )));
        }
        entry_count += 1;
        if entry_count > MAX_RETROARCH_ARCHIVE_ENTRIES {
            return Err(sevenz_rust::Error::other(format!(
                "RetroArch.7z excedeu o limite máximo de {} arquivos.",
                MAX_RETROARCH_ARCHIVE_ENTRIES
            )));
        }
        if !entry.is_directory() {
            let remaining = MAX_RETROARCH_EXTRACT_BYTES.saturating_sub(total_extracted);
            if entry.size() > remaining {
                return Err(sevenz_rust::Error::other(
                    "RetroArch.7z excedeu o limite de extração permitido.",
                ));
            }
            let mut limited = reader.take(remaining.saturating_add(1));
            sevenz_rust::default_entry_extract_fn(entry, &mut limited, dest)?;
            let written = fs::metadata(dest).map(|m| m.len()).unwrap_or(entry.size());
            if written > remaining {
                let _ = fs::remove_file(dest);
                return Err(sevenz_rust::Error::other(
                    "RetroArch.7z excedeu o limite de extração permitido.",
                ));
            }
            total_extracted = total_extracted.saturating_add(written);
            Ok(true)
        } else {
            sevenz_rust::default_entry_extract_fn(entry, reader, dest)
        }
    })
    .map_err(|e| format!("Erro ao extrair RetroArch.7z: {}", e))
}

fn extract_core_zip_safe(zip_path: &Path, cores_dir: &Path) -> Result<(), String> {
    fs::create_dir_all(cores_dir).map_err(|e| e.to_string())?;
    let file = File::open(zip_path).map_err(|e| format!("Erro ao abrir zip do core: {}", e))?;
    let mut archive =
        zip::ZipArchive::new(file).map_err(|e| format!("Zip do core inválido: {}", e))?;
    for i in 0..archive.len() {
        let mut entry = archive.by_index(i).map_err(|e| e.to_string())?;
        if entry.is_dir() {
            continue;
        }
        let Some(enclosed) = entry.enclosed_name() else {
            continue;
        };
        let Some(fname) = enclosed.file_name().and_then(|n| n.to_str()) else {
            continue;
        };
        if !fname.to_lowercase().ends_with(".dll") {
            continue;
        }
        let dest = cores_dir.join(fname);
        let mut out = File::create(&dest).map_err(|e| e.to_string())?;
        let mut buf = Vec::with_capacity((entry.size() as usize).min(MAX_CORE_ZIP_BYTES as usize));
        (&mut entry)
            .take(MAX_CORE_ZIP_BYTES.saturating_add(1))
            .read_to_end(&mut buf)
            .map_err(|e| e.to_string())?;
        if buf.len() as u64 > MAX_CORE_ZIP_BYTES {
            let _ = fs::remove_file(&dest);
            return Err("Core do RetroArch excedeu o limite máximo de 64 MiB.".to_string());
        }
        out.write_all(&buf).map_err(|e| e.to_string())?;
    }
    Ok(())
}

fn shared_retroarch_client() -> Result<reqwest::Client, String> {
    static CLIENT: OnceLock<reqwest::Client> = OnceLock::new();
    if let Some(client) = CLIENT.get() {
        return Ok(client.clone());
    }
    let client = reqwest::Client::builder()
        .user_agent(concat!(
            "ZeroLauncher/",
            env!("CARGO_PKG_VERSION"),
            " (Windows; Portable RetroArch Installer)"
        ))
        .connect_timeout(Duration::from_secs(20))
        .timeout(Duration::from_secs(600))
        .build()
        .map_err(|e| format!("Erro ao iniciar cliente HTTP: {}", e))?;
    let _ = CLIENT.set(client.clone());
    Ok(client)
}

/// Downloads and installs portable RetroArch + the 6 retro Libretro cores into `.tools/retroarch/`.
pub async fn install_portable_retroarch(
    app: &AppHandle,
    workspace: &Path,
    ra_cfg: &RetroAchievementsConfig,
) -> Result<RetroArchStatus, String> {
    let client = shared_retroarch_client()?;

    let install_root = retroarch_dir(workspace);
    fs::create_dir_all(&install_root).map_err(|e| e.to_string())?;

    let tmp_dir = std::env::temp_dir().join(format!(
        "zerolauncher_retroarch_{}",
        chrono::Utc::now().timestamp_millis()
    ));
    fs::create_dir_all(&tmp_dir).map_err(|e| e.to_string())?;

    // Step 1: Download & extract RetroArch if not already installed
    if retroarch_exe_path(workspace).is_none() {
        emit_ra_progress(
            app,
            "downloading",
            0,
            RETRO_CORES.len() + 1,
            2.0,
            "Baixando RetroArch portátil (Windows x64)...",
        );

        let resp = client
            .get(RETROARCH_7Z_URL)
            .send()
            .await
            .map_err(|e| format!("Erro ao baixar RetroArch: {}", e))?;
        if !resp.status().is_success() {
            let _ = fs::remove_dir_all(&tmp_dir);
            return Err(format!(
                "Buildbot Libretro retornou HTTP {} ao baixar RetroArch.",
                resp.status().as_u16()
            ));
        }

        let total = resp.content_length();
        if total.is_some_and(|t| t > MAX_RETROARCH_DOWNLOAD_BYTES) {
            let _ = fs::remove_dir_all(&tmp_dir);
            return Err("RetroArch.7z excedeu o limite máximo permitido (1 GiB).".to_string());
        }
        let archive_path = tmp_dir.join("RetroArch.7z");
        let mut file = File::create(&archive_path).map_err(|e| e.to_string())?;
        let mut downloaded: u64 = 0;
        let mut stream = resp.bytes_stream();
        let mut last_emit = std::time::Instant::now();

        while let Some(chunk) = stream.next().await {
            let bytes = chunk.map_err(|e| {
                let _ = fs::remove_dir_all(&tmp_dir);
                format!("Erro no download do RetroArch: {}", e)
            })?;
            downloaded = downloaded.saturating_add(bytes.len() as u64);
            if downloaded > MAX_RETROARCH_DOWNLOAD_BYTES {
                drop(file);
                let _ = fs::remove_dir_all(&tmp_dir);
                return Err("RetroArch.7z excedeu o limite máximo permitido (1 GiB).".to_string());
            }
            file.write_all(&bytes).map_err(|e| e.to_string())?;
            if last_emit.elapsed().as_millis() >= 250 {
                let pct = total
                    .map(|t| (downloaded as f64 / t as f64) * 55.0)
                    .unwrap_or(25.0);
                emit_ra_progress(
                    app,
                    "downloading",
                    0,
                    RETRO_CORES.len() + 1,
                    pct,
                    &format!(
                        "Baixando RetroArch portátil ({:.1} MB)...",
                        downloaded as f64 / (1024.0 * 1024.0)
                    ),
                );
                last_emit = std::time::Instant::now();
            }
        }
        drop(file);

        emit_ra_progress(
            app,
            "extracting",
            1,
            RETRO_CORES.len() + 1,
            60.0,
            "Extraindo RetroArch portátil...",
        );

        let extract_target = install_root.clone();
        let archive_clone = archive_path.clone();
        let extract_res =
            tokio::task::spawn_blocking(move || extract_7z_safe(&archive_clone, &extract_target))
                .await
                .map_err(|e| format!("Erro interno na extração do RetroArch: {}", e));
        match extract_res {
            Ok(Ok(())) => {}
            Ok(Err(e)) | Err(e) => {
                let _ = fs::remove_dir_all(&tmp_dir);
                return Err(e);
            }
        }
    }

    // Step 2: Download & extract the 6 Libretro cores
    let cores_dir = retroarch_cores_dir(workspace);
    fs::create_dir_all(&cores_dir).map_err(|e| e.to_string())?;

    for (idx, spec) in RETRO_CORES.iter().enumerate() {
        let pct = 65.0 + ((idx as f64 / RETRO_CORES.len() as f64) * 30.0);
        if cores_dir.join(spec.dll_name).is_file() {
            continue;
        }
        emit_ra_progress(
            app,
            "cores",
            idx + 1,
            RETRO_CORES.len(),
            pct,
            &format!(
                "Instalando core {} ({}) [{}/{}]...",
                spec.core_name,
                spec.console_name,
                idx + 1,
                RETRO_CORES.len()
            ),
        );

        let url = format!("{}{}.zip", CORES_BASE_URL, spec.dll_name);
        let resp = client
            .get(&url)
            .send()
            .await
            .map_err(|e| format!("Erro ao baixar core {}: {}", spec.core_name, e))?;
        if !resp.status().is_success() {
            log::warn!(
                "Falha ao baixar core {} ({}): HTTP {}",
                spec.core_name,
                url,
                resp.status().as_u16()
            );
            continue;
        }
        if resp
            .content_length()
            .is_some_and(|n| n > MAX_CORE_ZIP_BYTES)
        {
            log::warn!("Core {} excedeu o limite de 64 MiB.", spec.core_name);
            continue;
        }
        let bytes = resp
            .bytes()
            .await
            .map_err(|e| format!("Erro ao ler bytes do core {}: {}", spec.core_name, e))?;
        if bytes.len() as u64 > MAX_CORE_ZIP_BYTES {
            log::warn!("Core {} excedeu o limite de 64 MiB.", spec.core_name);
            continue;
        }
        let zip_path = tmp_dir.join(format!("{}.zip", spec.dll_name));
        fs::write(&zip_path, &bytes).map_err(|e| e.to_string())?;
        let cdir = cores_dir.clone();
        tokio::task::spawn_blocking(move || extract_core_zip_safe(&zip_path, &cdir))
            .await
            .map_err(|e| format!("Erro interno ao extrair core: {}", e))??;
    }

    let _ = fs::remove_dir_all(&tmp_dir);

    emit_ra_progress(
        app,
        "configuring",
        RETRO_CORES.len(),
        RETRO_CORES.len(),
        96.0,
        "Configurando retroarch.cfg com RetroAchievements...",
    );

    let _ = apply_retroarch_config(workspace, ra_cfg, None);
    let status = get_retroarch_status(workspace);

    emit_ra_progress(
        app,
        "completed",
        status.installed_cores_count,
        status.total_cores_count,
        100.0,
        &format!(
            "RetroArch portátil pronto ({}/{} cores instalados)!",
            status.installed_cores_count, status.total_cores_count
        ),
    );

    Ok(status)
}

/// Installs or updates a SINGLE Libretro core individually (without downloading the other cores).
/// If the shared portable RetroArch runtime in `.tools/retroarch/` is not installed yet, it is
/// downloaded and extracted once automatically under a lock so concurrent core installs never race.
pub async fn install_single_core(
    app: &AppHandle,
    workspace: &Path,
    entry: &EmulatorCatalogEntry,
    ra_cfg: &RetroAchievementsConfig,
) -> Result<InstalledEmulatorInfo, String> {
    let spec = core_for_console(&entry.id).ok_or_else(|| {
        format!(
            "Core RetroArch não encontrado para o console '{}'.",
            entry.id
        )
    })?;

    let client = shared_retroarch_client()?;

    let install_root = retroarch_dir(workspace);
    fs::create_dir_all(&install_root).map_err(|e| e.to_string())?;

    let tmp_dir = std::env::temp_dir().join(format!(
        "zerolauncher_ra_core_{}_{}",
        entry.id,
        Utc::now().timestamp_millis()
    ));
    fs::create_dir_all(&tmp_dir).map_err(|e| e.to_string())?;

    let mut installed_base_now = false;

    // Step 1: Ensure shared portable RetroArch base runtime is installed (once)
    {
        let _guard = base_install_lock().lock().await;
        if retroarch_exe_path(workspace).is_none() {
            installed_base_now = true;
            emit_core_download_progress(
                app,
                &entry.id,
                "downloading",
                0,
                None,
                3.0,
                "Baixando base compartilhada do RetroArch portátil (apenas na 1ª vez)...",
            );

            let resp = client.get(RETROARCH_7Z_URL).send().await.map_err(|e| {
                let _ = fs::remove_dir_all(&tmp_dir);
                format!("Erro ao baixar RetroArch portátil: {}", e)
            })?;
            if !resp.status().is_success() {
                let _ = fs::remove_dir_all(&tmp_dir);
                return Err(format!(
                    "Buildbot Libretro retornou HTTP {} ao baixar RetroArch.",
                    resp.status().as_u16()
                ));
            }

            let total = resp.content_length();
            if total.is_some_and(|t| t > MAX_RETROARCH_DOWNLOAD_BYTES) {
                let _ = fs::remove_dir_all(&tmp_dir);
                return Err("RetroArch.7z excedeu o limite máximo permitido (1 GiB).".to_string());
            }
            let archive_path = tmp_dir.join("RetroArch.7z");
            let mut file = File::create(&archive_path).map_err(|e| e.to_string())?;
            let mut downloaded: u64 = 0;
            let mut stream = resp.bytes_stream();
            let mut last_emit = std::time::Instant::now();

            while let Some(chunk) = stream.next().await {
                let bytes = chunk.map_err(|e| {
                    let _ = fs::remove_dir_all(&tmp_dir);
                    format!("Erro no download do RetroArch: {}", e)
                })?;
                downloaded = downloaded.saturating_add(bytes.len() as u64);
                if downloaded > MAX_RETROARCH_DOWNLOAD_BYTES {
                    drop(file);
                    let _ = fs::remove_dir_all(&tmp_dir);
                    return Err(
                        "RetroArch.7z excedeu o limite máximo permitido (1 GiB).".to_string()
                    );
                }
                file.write_all(&bytes).map_err(|e| e.to_string())?;
                if last_emit.elapsed().as_millis() >= 200 {
                    let pct = total
                        .map(|t| 3.0 + (downloaded as f64 / t as f64) * 52.0)
                        .unwrap_or(28.0);
                    emit_core_download_progress(
                        app,
                        &entry.id,
                        "downloading",
                        downloaded,
                        total,
                        pct,
                        &format!(
                            "Baixando base RetroArch portátil ({:.1} MB)...",
                            downloaded as f64 / (1024.0 * 1024.0)
                        ),
                    );
                    last_emit = std::time::Instant::now();
                }
            }
            drop(file);

            emit_core_download_progress(
                app,
                &entry.id,
                "extracting",
                downloaded,
                total,
                60.0,
                "Extraindo base RetroArch portátil...",
            );

            let extract_target = install_root.clone();
            let archive_clone = archive_path.clone();
            let extract_res = tokio::task::spawn_blocking(move || {
                extract_7z_safe(&archive_clone, &extract_target)
            })
            .await
            .map_err(|e| format!("Erro interno na extração do RetroArch: {}", e));
            match extract_res {
                Ok(Ok(())) => {}
                Ok(Err(e)) | Err(e) => {
                    let _ = fs::remove_dir_all(&tmp_dir);
                    return Err(e);
                }
            }
        }
    }

    // Step 2: Download & extract ONLY the requested Libretro core DLL
    let core_pct_start = if installed_base_now { 72.0 } else { 15.0 };
    emit_core_download_progress(
        app,
        &entry.id,
        "downloading",
        0,
        None,
        core_pct_start,
        &format!(
            "Baixando core {} ({})...",
            spec.core_name, spec.console_name
        ),
    );

    let core_url = entry
        .download_url
        .as_deref()
        .filter(|u| u.starts_with("https://"))
        .map(|s| s.to_string())
        .unwrap_or_else(|| format!("{}{}.zip", CORES_BASE_URL, spec.dll_name));

    let resp = client.get(&core_url).send().await.map_err(|e| {
        let _ = fs::remove_dir_all(&tmp_dir);
        format!("Erro ao baixar core {}: {}", spec.core_name, e)
    })?;
    if !resp.status().is_success() {
        let _ = fs::remove_dir_all(&tmp_dir);
        return Err(format!(
            "Buildbot Libretro retornou HTTP {} ao baixar o core {}.",
            resp.status().as_u16(),
            spec.core_name
        ));
    }

    let core_version = resp
        .headers()
        .get(reqwest::header::LAST_MODIFIED)
        .and_then(|v| v.to_str().ok())
        .and_then(|s| chrono::DateTime::parse_from_rfc2822(s).ok())
        .map(|dt| dt.format("%Y-%m-%d").to_string())
        .unwrap_or_else(|| "libretro-latest".to_string());

    if resp
        .content_length()
        .is_some_and(|n| n > MAX_CORE_ZIP_BYTES)
    {
        let _ = fs::remove_dir_all(&tmp_dir);
        return Err(format!(
            "Core {} excedeu o limite máximo de 64 MiB.",
            spec.core_name
        ));
    }

    let core_bytes = resp.bytes().await.map_err(|e| {
        let _ = fs::remove_dir_all(&tmp_dir);
        format!("Erro ao ler dados do core {}: {}", spec.core_name, e)
    })?;
    if core_bytes.len() as u64 > MAX_CORE_ZIP_BYTES {
        let _ = fs::remove_dir_all(&tmp_dir);
        return Err(format!(
            "Core {} excedeu o limite máximo de 64 MiB.",
            spec.core_name
        ));
    }
    let zip_path = tmp_dir.join(format!("{}.zip", spec.dll_name));
    fs::write(&zip_path, &core_bytes).map_err(|e| e.to_string())?;

    emit_core_download_progress(
        app,
        &entry.id,
        "extracting",
        core_bytes.len() as u64,
        Some(core_bytes.len() as u64),
        85.0,
        &format!("Extraindo core {}...", spec.core_name),
    );

    let cores_dir = retroarch_cores_dir(workspace);
    fs::create_dir_all(&cores_dir).map_err(|e| e.to_string())?;
    let cdir_clone = cores_dir.clone();
    let zip_clone = zip_path.clone();
    let extract_core =
        tokio::task::spawn_blocking(move || extract_core_zip_safe(&zip_clone, &cdir_clone))
            .await
            .map_err(|e| format!("Erro interno ao extrair core: {}", e));
    let _ = fs::remove_dir_all(&tmp_dir);
    extract_core??;

    // Step 3: Create <console>/games, saves, bios & configure retroarch.cfg
    emit_core_download_progress(
        app,
        &entry.id,
        "configuring",
        core_bytes.len() as u64,
        Some(core_bytes.len() as u64),
        94.0,
        &format!(
            "Configurando pastas {}/games, {}/saves e retroarch.cfg...",
            entry.id, entry.id
        ),
    );

    ensure_console_directories(workspace, &entry.id)?;
    let _ = apply_retroarch_config(workspace, ra_cfg, Some(&entry.id));

    let dll_rel = core_dll_path(workspace, &entry.id).and_then(|p| {
        p.strip_prefix(workspace)
            .ok()
            .map(|r| r.to_string_lossy().to_string())
    });

    let info = InstalledEmulatorInfo {
        id: entry.id.clone(),
        version: core_version.clone(),
        installed_at: Utc::now().to_rfc3339(),
        executable_rel_path: dll_rel,
        saves_configured: true,
    };

    let mut manifest = load_manifest(workspace)?;
    manifest
        .installed_emulators
        .insert(entry.id.clone(), info.clone());
    manifest.updated_at = Utc::now().to_rfc3339();
    save_manifest(workspace, &manifest)?;

    emit_core_download_progress(
        app,
        &entry.id,
        "completed",
        core_bytes.len() as u64,
        Some(core_bytes.len() as u64),
        100.0,
        &format!("{} ({}) pronto!", entry.name, core_version),
    );

    Ok(info)
}

/// Removes ONLY the requested Libretro core DLL. If no RetroArch cores remain installed,
/// cleans up `.tools/retroarch/` to reclaim disk space while always preserving `<console>/games/`,
/// `<console>/saves/`, and `<console>/bios/`.
pub fn uninstall_single_core(workspace: &Path, console_id: &str) -> Result<(), String> {
    let Some(spec) = core_for_console(console_id) else {
        return Ok(());
    };
    let cores_dir = retroarch_cores_dir(workspace);
    let dll_path = cores_dir.join(spec.dll_name);
    if dll_path.is_file() {
        fs::remove_file(&dll_path).map_err(|e| {
            format!(
                "Não foi possível remover o core '{}' (verifique se o jogo está fechado): {}",
                spec.dll_name, e
            )
        })?;
    }

    // If no managed RetroArch cores remain installed, remove the shared runtime folder cleanly
    let remaining = RETRO_CORES
        .iter()
        .filter(|c| cores_dir.join(c.dll_name).is_file())
        .count();
    if remaining == 0 {
        let ra_dir = retroarch_dir(workspace);
        if ra_dir.is_dir() {
            let _ = fs::remove_dir_all(&ra_dir);
        }
    }

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_upsert_retroarch_cfg_preserves_existing_keys() {
        let initial =
            "# custom comment\r\nvideo_driver = \"vulkan\"\r\ncheevos_enable = \"false\"\r\n";
        let updated = upsert_retroarch_cfg(
            initial,
            &[
                ("cheevos_enable", "true".into()),
                ("cheevos_username", "Lucas".into()),
                ("cheevos_token", "tok123".into()),
            ],
        );
        assert!(updated.contains("# custom comment"));
        assert!(updated.contains("video_driver = \"vulkan\""));
        assert!(updated.contains("cheevos_enable = \"true\""));
        assert!(updated.contains("cheevos_username = \"Lucas\""));
        assert!(updated.contains("cheevos_token = \"tok123\""));
    }

    #[test]
    fn test_is_safe_7z_entry_accepts_retroarch_and_blocks_traversal() {
        let dst_root = Path::new(r"D:\PortableApps\ZeroLauncher\.tools\retroarch");
        let valid_name = "RetroArch-Win64/assets/COPYING";
        let valid_dest = dst_root.join(valid_name);
        assert!(is_safe_7z_entry(valid_name, dst_root, &valid_dest));

        // Traversal & absolute paths must always be blocked
        let traversal = "../evil.exe";
        assert!(!is_safe_7z_entry(
            traversal,
            dst_root,
            &dst_root.join(traversal)
        ));
        let nested_traversal = "RetroArch-Win64/../../evil.exe";
        assert!(!is_safe_7z_entry(
            nested_traversal,
            dst_root,
            &dst_root.join(nested_traversal)
        ));
        assert!(!is_safe_7z_entry(
            "/etc/passwd",
            dst_root,
            Path::new("/etc/passwd")
        ));
        assert!(!is_safe_7z_entry(
            r"\Windows\evil.exe",
            dst_root,
            Path::new(r"\Windows\evil.exe")
        ));
        assert!(!is_safe_7z_entry(
            r"C:\Windows\evil.exe",
            dst_root,
            Path::new(r"C:\Windows\evil.exe")
        ));
        assert!(!is_safe_7z_entry("", dst_root, dst_root));
        // Destination outside dst_root must be rejected
        assert!(!is_safe_7z_entry(
            valid_name,
            dst_root,
            Path::new(r"C:\Other\RetroArch-Win64\assets\COPYING")
        ));
    }

    #[test]
    fn test_uninstall_single_core_keeps_base_until_last_core() {
        let tmp = std::env::temp_dir().join(format!(
            "zl_ra_core_uninstall_{}",
            Utc::now().timestamp_nanos_opt().unwrap_or(0)
        ));
        let ra_root = retroarch_dir(&tmp).join("RetroArch-Win64");
        let cores = ra_root.join("cores");
        fs::create_dir_all(&cores).unwrap();
        fs::write(ra_root.join("retroarch.exe"), b"ra-exe").unwrap();
        fs::write(cores.join("snes9x_libretro.dll"), b"snes-core").unwrap();
        fs::write(cores.join("mgba_libretro.dll"), b"gba-core").unwrap();

        // Removing SNES keeps RetroArch base and GBA intact
        uninstall_single_core(&tmp, "snes").unwrap();
        assert!(!cores.join("snes9x_libretro.dll").exists());
        assert!(cores.join("mgba_libretro.dll").is_file());
        assert!(retroarch_exe_path(&tmp).is_some());

        // Removing last remaining core (GBA) also cleans up .tools/retroarch
        uninstall_single_core(&tmp, "gba").unwrap();
        assert!(!retroarch_dir(&tmp).exists());

        let _ = fs::remove_dir_all(&tmp);
    }
}
