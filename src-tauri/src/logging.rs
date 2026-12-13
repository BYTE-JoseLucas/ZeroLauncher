use chrono::Utc;
use log::{LevelFilter, Log, Metadata, Record};
use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, OnceLock};

const MAX_LOG_BYTES: u64 = 512 * 1024; // 512 KiB rotation threshold
const LOG_FILENAME: &str = "zerolauncher.log";
const LOG_PREV_FILENAME: &str = "zerolauncher.log.prev";

struct ZeroLogger {
    log_path: Mutex<Option<PathBuf>>,
}

static LOGGER: OnceLock<ZeroLogger> = OnceLock::new();

fn logger_instance() -> &'static ZeroLogger {
    LOGGER.get_or_init(|| ZeroLogger {
        log_path: Mutex::new(None),
    })
}

/// Initializes the global structured logger once per process.
/// Logs `zerolauncher*` targets to stderr (in debug) and `<workspace>/.metadata/zerolauncher.log`.
pub fn init() {
    let instance = logger_instance();
    if log::set_logger(instance).is_ok() {
        let level = if cfg!(debug_assertions) {
            LevelFilter::Debug
        } else {
            LevelFilter::Info
        };
        log::set_max_level(level);
    }
}

/// Attaches the portable log file path inside the active workspace (`.metadata/zerolauncher.log`).
pub fn set_workspace_log_dir(workspace: &Path) {
    let path = crate::workspace::metadata_dir(workspace).join(LOG_FILENAME);
    if let Ok(mut guard) = logger_instance().log_path.lock() {
        *guard = Some(path);
    }
}

fn append_log_line(path: &Path, line: &str) {
    if let Some(parent) = path.parent() {
        let _ = fs::create_dir_all(parent);
    }

    if let Ok(meta) = fs::metadata(path) {
        if meta.len() >= MAX_LOG_BYTES {
            let prev = path.with_file_name(LOG_PREV_FILENAME);
            let _ = fs::remove_file(&prev);
            if fs::rename(path, &prev).is_err() {
                let _ = fs::write(path, b"");
            }
        }
    }

    if let Ok(mut file) = OpenOptions::new().create(true).append(true).open(path) {
        let _ = writeln!(file, "{}", line);
    }
}

impl Log for ZeroLogger {
    fn enabled(&self, metadata: &Metadata) -> bool {
        metadata.target().starts_with("zerolauncher")
    }

    fn log(&self, record: &Record) {
        if !self.enabled(record.metadata()) {
            return;
        }
        let line = format!(
            "[{} {} {}] {}",
            Utc::now().to_rfc3339_opts(chrono::SecondsFormat::Secs, true),
            record.level(),
            record.target(),
            record.args()
        );

        #[cfg(debug_assertions)]
        {
            eprintln!("{}", line);
        }

        if let Ok(guard) = self.log_path.lock() {
            if let Some(ref path) = *guard {
                append_log_line(path, &line);
            }
        }
    }

    fn flush(&self) {}
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_append_log_line_writes_and_rotates() {
        let tmp = std::env::temp_dir().join(format!(
            "zerolauncher_log_test_{}",
            Utc::now().timestamp_nanos_opt().unwrap_or(0)
        ));
        let log_file = tmp.join(".metadata").join(LOG_FILENAME);
        let prev_file = tmp.join(".metadata").join(LOG_PREV_FILENAME);

        append_log_line(&log_file, "[test INFO] first line");
        let content = fs::read_to_string(&log_file).unwrap();
        assert!(content.contains("first line"));

        // Pre-fill beyond MAX_LOG_BYTES to trigger rotation on next append
        fs::write(&log_file, vec![b'x'; (MAX_LOG_BYTES as usize) + 16]).unwrap();
        append_log_line(&log_file, "[test INFO] after rotation");

        let rotated_content = fs::read_to_string(&log_file).unwrap();
        assert!(rotated_content.contains("after rotation"));
        assert!(rotated_content.len() < 128);
        assert!(prev_file.exists());

        let _ = fs::remove_dir_all(&tmp);
    }
}
