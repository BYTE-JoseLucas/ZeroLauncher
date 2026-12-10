use serde::{Deserialize, Serialize};
use std::collections::HashMap;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Catalog {
    pub schema_version: u32,
    pub updated_at: String,
    pub emulators: Vec<EmulatorCatalogEntry>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EmulatorCatalogEntry {
    pub id: String,
    pub name: String,
    pub console_name: String,
    pub console_full_name: String,
    pub description: String,
    pub source_type: String,
    pub repo: String,
    pub api_base: Option<String>,
    pub asset_pattern: String,
    pub download_url: Option<String>,
    pub latest_version: Option<String>,
    pub executable_name: String,
    #[serde(default)]
    pub executable_fallbacks: Vec<String>,
    pub rom_extensions: Vec<String>,
    pub launch_args: Vec<String>,
    pub screenscraper_system_id: Option<u32>,
    pub rawg_platform_id: Option<u32>,
    pub libretro_system_name: Option<String>,
    #[serde(default)]
    pub requires_bios: bool,
    pub bios_note: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct InstalledEmulatorInfo {
    pub id: String,
    pub version: String,
    pub installed_at: String,
    pub executable_rel_path: Option<String>,
    pub saves_configured: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LibraryManifest {
    pub app: String,
    pub schema_version: u32,
    pub created_at: String,
    pub updated_at: String,
    #[serde(default)]
    pub installed_emulators: HashMap<String, InstalledEmulatorInfo>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WorkspaceStatus {
    pub valid: bool,
    pub path: String,
    pub manifest: Option<LibraryManifest>,
    pub existing_consoles: Vec<String>,
    pub game_count: usize,
    pub error: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GameEntry {
    pub id: String,
    pub console_id: String,
    pub rom_rel_path: String,
    pub rom_full_path: String,
    pub rom_filename: String,
    pub file_size_bytes: u64,
    pub clean_title: String,
    pub title: String,
    pub description: Option<String>,
    pub cover_file: Option<String>,
    pub cover_full_path: Option<String>,
    pub release_year: Option<String>,
    pub developer: Option<String>,
    pub genre: Option<String>,
    #[serde(default)]
    pub play_count: u32,
    pub last_played: Option<String>,
    #[serde(default)]
    pub favorite: bool,
    #[serde(default)]
    pub custom_edited: bool,
    pub metadata_source: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LibraryCache {
    pub schema_version: u32,
    pub updated_at: String,
    #[serde(default)]
    pub games: Vec<GameEntry>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EmulatorStatus {
    pub entry: EmulatorCatalogEntry,
    pub installed: bool,
    pub installed_version: Option<String>,
    pub executable_found: bool,
    pub executable_path: Option<String>,
    pub games_dir: String,
    pub saves_dir: String,
    pub games_dir_exists: bool,
    pub saves_configured: bool,
    pub games_count: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ScanResult {
    pub total_games: usize,
    pub added: usize,
    pub removed: usize,
    pub scanned_consoles: Vec<String>,
    pub games: Vec<GameEntry>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DownloadProgressEvent {
    pub emulator_id: String,
    pub phase: String,
    pub downloaded_bytes: u64,
    pub total_bytes: Option<u64>,
    pub percent: f64,
    pub message: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MetadataProgressEvent {
    pub current: usize,
    pub total: usize,
    pub game_id: String,
    pub game_title: String,
    pub found: bool,
    pub source: Option<String>,
    pub updated_game: Option<GameEntry>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct MetadataSettings {
    #[serde(default = "default_provider")]
    pub provider: String,
    #[serde(default)]
    pub screenscraper_user: String,
    #[serde(default)]
    pub screenscraper_pass: String,
    #[serde(default)]
    pub screenscraper_dev_id: String,
    #[serde(default)]
    pub screenscraper_dev_pass: String,
    #[serde(default)]
    pub rawg_api_key: String,
    #[serde(default)]
    pub catalog_url: String,
    #[serde(default)]
    pub github_token: String,
}

fn default_provider() -> String {
    "auto".to_string()
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UpdateGamePayload {
    pub game_id: String,
    pub title: String,
    pub description: Option<String>,
    pub release_year: Option<String>,
    pub developer: Option<String>,
    pub genre: Option<String>,
    pub favorite: Option<bool>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ReleaseCheckResult {
    pub emulator_id: String,
    pub latest_version: Option<String>,
    pub download_url: Option<String>,
    pub update_available: bool,
    pub error: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ActiveGameSession {
    pub game_id: String,
    pub game_title: String,
    pub console_id: String,
    pub emulator_name: String,
    pub embedded: bool,
    pub fullscreen: bool,
    pub started_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GameSessionEvent {
    pub game_id: String,
    pub status: String, // "launching" | "embedded" | "detached" | "ended" | "fallback"
    pub fullscreen: bool,
    pub message: Option<String>,
}
