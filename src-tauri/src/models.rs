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
    #[serde(default)]
    pub tier: Option<String>,
    #[serde(default)]
    pub rating: Option<f32>,
    #[serde(default)]
    pub pros: Option<String>,
    #[serde(default)]
    pub cons: Option<String>,
    #[serde(default)]
    pub sha256: Option<String>,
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
    #[serde(default)]
    pub play_time_seconds: u64,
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
    pub bios_dir: Option<String>,
    pub bios_label: Option<String>,
    pub bios_ready: bool,
    pub bios_files_count: usize,
    pub firmware_dir: Option<String>,
    pub firmware_ready: bool,
    pub firmware_files_count: usize,
    pub mods_dir: Option<String>,
    pub mods_count: usize,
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
pub struct GameSaveInfo {
    pub has_save: bool,
    pub has_savestate: bool,
    pub save_dir: String,
    pub saved_at: Option<String>,
    pub files_count: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GameAddonItem {
    pub name: String,
    pub kind: String,   // "mod" | "dlc" | "update"
    pub status: String, // "active" | "autoload" | "bundled" | "detected"
    pub source: String,
    pub path: String,
    pub size_bytes: u64,
    pub version: Option<String>,
    pub enabled: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GameAddonsReport {
    pub console_id: String,
    pub mods_dir: Option<String>,
    pub title_id: Option<String>,
    pub items: Vec<GameAddonItem>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GameSessionEvent {
    pub game_id: String,
    pub status: String, // "launching" | "embedded" | "detached" | "ended" | "fallback"
    pub fullscreen: bool,
    pub message: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ConnectedController {
    pub index: u32,
    pub vendor_id: u16,
    pub product_id: u16,
    pub controller_type: String, // "ps5" | "ps4" | "xbox" | "switch" | "generic"
    pub display_name: String,
    pub num_buttons: u32,
    pub num_axes: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct ControllerLiveState {
    pub connected: bool,
    pub index: u32,
    pub controller_type: String,
    /// Normalized canonical button names currently pressed:
    /// "south", "east", "west", "north", "l1", "r1", "l2", "r2",
    /// "select", "start", "l3", "r3", "home", "touchpad",
    /// "dpad_up", "dpad_down", "dpad_left", "dpad_right"
    pub pressed: Vec<String>,
    pub left_x: f32,   // -1.0 .. 1.0
    pub left_y: f32,   // -1.0 .. 1.0
    pub right_x: f32,  // -1.0 .. 1.0
    pub right_y: f32,  // -1.0 .. 1.0
    pub l2_value: f32, // 0.0 .. 1.0
    pub r2_value: f32, // 0.0 .. 1.0
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct KeyboardBindings {
    pub up: String,
    pub down: String,
    pub left: String,
    pub right: String,
    pub a: String,
    pub b: String,
    pub x: String,
    pub y: String,
    pub l: String,
    pub r: String,
    pub start: String,
    pub select: String,
}

impl Default for KeyboardBindings {
    fn default() -> Self {
        Self {
            up: "Up".to_string(),
            down: "Down".to_string(),
            left: "Left".to_string(),
            right: "Right".to_string(),
            a: "X".to_string(),
            b: "Z".to_string(),
            x: "S".to_string(),
            y: "A".to_string(),
            l: "Q".to_string(),
            r: "W".to_string(),
            start: "Return".to_string(),
            select: "RShift".to_string(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ControllerConfig {
    #[serde(default = "default_input_mode")]
    pub input_mode: String, // "auto" | "gamepad" | "keyboard"
    #[serde(default = "default_preferred_controller")]
    pub preferred_controller: String, // "auto" | "ps5" | "ps4" | "xbox" | "switch"
    #[serde(default = "default_snes_direction")]
    pub snes_direction: String, // "dpad" | "analog"
    #[serde(default)]
    pub joystick_index: Option<u32>,
    #[serde(default = "default_true")]
    pub enable_ui_gamepad: bool,
    #[serde(default)]
    pub keyboard: KeyboardBindings,
}

fn default_input_mode() -> String {
    "auto".to_string()
}

fn default_preferred_controller() -> String {
    "auto".to_string()
}

fn default_snes_direction() -> String {
    "dpad".to_string()
}

fn default_true() -> bool {
    true
}

impl Default for ControllerConfig {
    fn default() -> Self {
        Self {
            input_mode: default_input_mode(),
            preferred_controller: default_preferred_controller(),
            snes_direction: default_snes_direction(),
            joystick_index: None,
            enable_ui_gamepad: true,
            keyboard: KeyboardBindings::default(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SunshineSettings {
    #[serde(default = "default_sunshine_host_name")]
    pub host_name: String,
    #[serde(default = "default_sunshine_port")]
    pub port: u16,
    #[serde(default = "default_sunshine_encoder")]
    pub encoder: String, // "auto" | "nvenc" | "amf" | "quicksync" | "software"
    #[serde(default)]
    pub upnp: bool,
    #[serde(default = "default_true")]
    pub stop_on_exit: bool,
    #[serde(default)]
    pub auto_start: bool,
    #[serde(default = "default_true")]
    pub sync_favorites_to_moonlight: bool,
    #[serde(default = "default_sunshine_user")]
    pub api_user: String,
    #[serde(default)]
    pub api_pass: String,
}

fn default_sunshine_host_name() -> String {
    "ZeroLauncher".to_string()
}

fn default_sunshine_port() -> u16 {
    47989
}

fn default_sunshine_encoder() -> String {
    "auto".to_string()
}

fn default_sunshine_user() -> String {
    "zerolauncher".to_string()
}

impl Default for SunshineSettings {
    fn default() -> Self {
        Self {
            host_name: default_sunshine_host_name(),
            port: default_sunshine_port(),
            encoder: default_sunshine_encoder(),
            upnp: false,
            stop_on_exit: true,
            auto_start: false,
            sync_favorites_to_moonlight: true,
            api_user: default_sunshine_user(),
            api_pass: String::new(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SunshinePairedClient {
    pub uuid: String,
    pub name: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SunshineStatus {
    pub installed: bool,
    pub install_mode: String, // "portable" | "system" | "none"
    pub version: Option<String>,
    pub executable_path: Option<String>,
    pub config_dir: String,
    pub running: bool,
    pub managed_by_launcher: bool,
    pub pid: Option<u32>,
    pub web_ui_url: String,
    pub lan_ip: Option<String>,
    pub tailscale_ip: Option<String>,
    pub vigembus_installed: bool,
    pub synced_apps_count: usize,
    pub settings: SunshineSettings,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SunshineProgressEvent {
    pub phase: String, // "resolving" | "downloading" | "extracting" | "configuring" | "completed" | "error"
    pub downloaded_bytes: u64,
    pub total_bytes: Option<u64>,
    pub percent: f64,
    pub message: String,
}

// ---------------------------------------------------------------------------
// RetroAchievements + Portable RetroArch + Local Trophies (PS3 / PS4 / Vita)
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RetroAchievementsConfig {
    #[serde(default = "default_true")]
    pub enabled: bool,
    #[serde(default)]
    pub username: String,
    #[serde(default)]
    pub token: String,
    #[serde(default)]
    pub web_api_key: String,
    #[serde(default = "default_true")]
    pub hardcore_mode: bool,
    #[serde(default = "default_true")]
    pub rich_presence: bool,
    #[serde(default = "default_true")]
    pub notifications_enabled: bool,
    #[serde(default)]
    pub encore_mode: bool,
    #[serde(default)]
    pub use_retroarch_for_retro: bool,
}

impl Default for RetroAchievementsConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            username: String::new(),
            token: String::new(),
            web_api_key: String::new(),
            hardcore_mode: true,
            rich_presence: true,
            notifications_enabled: true,
            encore_mode: false,
            use_retroarch_for_retro: false,
        }
    }
}

/// Safe public settings view sent to the frontend (never exposes connect token or raw API key).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RetroAchievementsSettingsView {
    pub enabled: bool,
    pub username: String,
    pub has_token: bool,
    pub has_web_api_key: bool,
    pub hardcore_mode: bool,
    pub rich_presence: bool,
    pub notifications_enabled: bool,
    pub encore_mode: bool,
    pub use_retroarch_for_retro: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RetroAchievementsSettingsUpdate {
    pub enabled: bool,
    pub hardcore_mode: bool,
    pub rich_presence: bool,
    pub notifications_enabled: bool,
    pub encore_mode: bool,
    pub use_retroarch_for_retro: bool,
    #[serde(default)]
    pub web_api_key: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RaUserProfile {
    pub username: String,
    pub total_points: u64,
    pub total_softcore_points: u64,
    pub total_true_points: u64,
    pub rank: Option<u64>,
    pub total_ranked: Option<u64>,
    pub motto: Option<String>,
    pub member_since: Option<String>,
    pub avatar_full_path: Option<String>,
    pub last_synced_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RaEmulatorSupportItem {
    pub console_id: String,
    pub console_name: String,
    pub emulator_name: String,
    pub mode: String, // "native" | "retroarch" | "local_trophy" | "unsupported"
    pub installed: bool,
    pub core_installed: bool,
    pub configured: bool,
    pub note: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RetroArchCoreStatus {
    pub console_id: String,
    pub console_name: String,
    pub core_name: String,
    pub dll_name: String,
    pub installed: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RetroArchStatus {
    pub installed: bool,
    pub executable_path: Option<String>,
    pub install_dir: String,
    pub cores: Vec<RetroArchCoreStatus>,
    pub installed_cores_count: usize,
    pub total_cores_count: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RetroAchievementsStatus {
    pub connected: bool,
    pub settings: RetroAchievementsSettingsView,
    pub profile: Option<RaUserProfile>,
    pub retroarch: RetroArchStatus,
    pub emulators: Vec<RaEmulatorSupportItem>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RetroArchProgressEvent {
    pub phase: String, // "downloading" | "extracting" | "cores" | "configuring" | "completed" | "error"
    pub current: usize,
    pub total: usize,
    pub percent: f64,
    pub message: String,
}

/// Unified per-game achievement/trophy summary displayed in GameList and cached locally.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GameAchievementsSummary {
    pub game_id: String,
    pub provider: String, // "retroachievements" | "local_trophy"
    pub external_id: Option<String>,
    pub external_url: Option<String>,
    pub unlocked_count: u32,
    pub unlocked_hardcore_count: u32,
    pub total_count: u32,
    pub earned_points: u32,
    pub total_points: u32,
    pub completion_pct: f32,
    pub mastered: bool,
    pub beaten: bool,
    pub platinum_count: u32,
    pub gold_count: u32,
    pub silver_count: u32,
    pub bronze_count: u32,
    pub updated_at: String,
}

/// Individual achievement or PlayStation trophy item displayed inside GameDetailModal.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AchievementItem {
    pub id: String,
    pub title: String,
    pub description: String,
    pub points: u32,
    pub grade: Option<String>, // "platinum" | "gold" | "silver" | "bronze" | "missable" | "progression" | "win_condition"
    pub unlocked: bool,
    pub unlocked_hardcore: bool,
    pub unlocked_at: Option<String>,
    pub badge_full_path: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GameAchievementsDetail {
    pub summary: GameAchievementsSummary,
    pub rom_hash: Option<String>,
    pub match_method: String, // "hash" | "title" | "local_files" | "none"
    pub achievements: Vec<AchievementItem>,
    pub warning: Option<String>,
}

/// Non-sensitive UI layout preferences mirrored inside `.metadata/ui-prefs.json`
/// so view mode, density, visible columns, and sidebar layout follow the portable workspace.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct PortableUiPrefs {
    pub view_mode: Option<String>,
    pub list_density: Option<String>,
    pub visible_columns: Option<HashMap<String, bool>>,
    pub sidebar_collapsed: Option<bool>,
    pub sidebar_width: Option<u32>,
    pub locale: Option<String>,
}
