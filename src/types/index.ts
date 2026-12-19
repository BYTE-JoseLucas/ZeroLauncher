export type ConsoleId =
  | "snes"
  | "ps1"
  | "ps2"
  | "gamecube"
  | "switch"
  | "psp"
  | "gba"
  | "nes"
  | "wiiu"
  | "ps3"
  | "nds"
  | "3ds"
  | "dreamcast"
  | "n64"
  | "megadrive"
  | "switch_eden"
  | "xbox360"
  | "xbox"
  | "psvita"
  | "ps4"
  | (string & {});
export type ConsoleFilter = "all" | ConsoleId;

export interface EmulatorCatalogEntry {
  id: string;
  name: string;
  console_name: string;
  console_full_name: string;
  description: string;
  source_type: string;
  repo: string;
  api_base: string | null;
  asset_pattern: string;
  download_url: string | null;
  latest_version: string | null;
  executable_name: string;
  executable_fallbacks: string[];
  rom_extensions: string[];
  launch_args: string[];
  screenscraper_system_id: number | null;
  rawg_platform_id: number | null;
  libretro_system_name: string | null;
  requires_bios: boolean;
  bios_note: string | null;
  tier?: "S" | "A" | "B" | string | null;
  rating?: number | null;
  pros?: string | null;
  cons?: string | null;
  sha256?: string | null;
}

export interface InstalledEmulatorInfo {
  id: string;
  version: string;
  installed_at: string;
  executable_rel_path: string | null;
  saves_configured: boolean;
}

export interface LibraryManifest {
  app: string;
  schema_version: number;
  created_at: string;
  updated_at: string;
  installed_emulators: Record<string, InstalledEmulatorInfo>;
}

export interface WorkspaceStatus {
  valid: boolean;
  path: string;
  manifest: LibraryManifest | null;
  existing_consoles: string[];
  game_count: number;
  error: string | null;
}

export interface GameEntry {
  id: string;
  console_id: string;
  rom_rel_path: string;
  rom_full_path: string;
  rom_filename: string;
  file_size_bytes: number;
  clean_title: string;
  title: string;
  description: string | null;
  cover_file: string | null;
  cover_full_path: string | null;
  release_year: string | null;
  developer: string | null;
  genre: string | null;
  play_count: number;
  play_time_seconds: number;
  last_played: string | null;
  favorite: boolean;
  custom_edited: boolean;
  metadata_source: string | null;
}

export interface EmulatorStatus {
  entry: EmulatorCatalogEntry;
  installed: boolean;
  installed_version: string | null;
  executable_found: boolean;
  executable_path: string | null;
  games_dir: string;
  saves_dir: string;
  games_dir_exists: boolean;
  saves_configured: boolean;
  games_count: number;
  bios_dir: string | null;
  bios_label: string | null;
  bios_ready: boolean;
  bios_files_count: number;
  firmware_dir: string | null;
  firmware_ready: boolean;
  firmware_files_count: number;
  mods_dir: string | null;
  mods_count: number;
}

export interface ScanResult {
  total_games: number;
  added: number;
  removed: number;
  scanned_consoles: string[];
  games: GameEntry[];
}

export interface DownloadProgressEvent {
  emulator_id: string;
  phase: "resolving" | "downloading" | "extracting" | "configuring" | "completed" | "error";
  downloaded_bytes: number;
  total_bytes: number | null;
  percent: number;
  message: string;
}

export interface MetadataProgressEvent {
  current: number;
  total: number;
  game_id: string;
  game_title: string;
  found: boolean;
  source: string | null;
  updated_game?: GameEntry | null;
}

export interface MetadataSettings {
  provider: "auto" | "screenscraper" | "rawg" | "libretro";
  screenscraper_user: string;
  screenscraper_pass: string;
  screenscraper_dev_id: string;
  screenscraper_dev_pass: string;
  rawg_api_key: string;
  catalog_url: string;
  github_token: string;
  embed_games: boolean;
}

export interface ActiveGameSession {
  game_id: string;
  game_title: string;
  console_id: string;
  emulator_name: string;
  embedded: boolean;
  fullscreen: boolean;
  started_at: string;
}

export interface GameSaveInfo {
  has_save: boolean;
  has_savestate: boolean;
  save_dir: string;
  saved_at: string | null;
  files_count: number;
}

export interface GameAddonItem {
  name: string;
  kind: "mod" | "dlc" | "update" | string;
  status: "active" | "autoload" | "bundled" | "detected" | string;
  source: string;
  path: string;
  size_bytes: number;
  version: string | null;
  enabled: boolean;
}

export interface GameAddonsReport {
  console_id: string;
  mods_dir: string | null;
  title_id: string | null;
  items: GameAddonItem[];
}

export interface GameSessionEvent {
  game_id: string;
  status: "launching" | "embedded" | "detached" | "ended" | "fallback";
  fullscreen: boolean;
  message: string | null;
}

export interface ConnectedController {
  index: number;
  vendor_id: number;
  product_id: number;
  controller_type: "ps5" | "ps4" | "xbox" | "switch" | "generic";
  display_name: string;
  num_buttons: number;
  num_axes: number;
}

export interface ControllerLiveState {
  connected: boolean;
  index: number;
  controller_type: string;
  pressed: string[];
  left_x: number;
  left_y: number;
  right_x: number;
  right_y: number;
  l2_value: number;
  r2_value: number;
}

export interface KeyboardBindings {
  up: string;
  down: string;
  left: string;
  right: string;
  a: string;
  b: string;
  x: string;
  y: string;
  l: string;
  r: string;
  start: string;
  select: string;
}

export interface ControllerConfig {
  input_mode: "auto" | "gamepad" | "keyboard";
  preferred_controller: "auto" | "ps5" | "ps4" | "xbox" | "switch";
  snes_direction: "dpad" | "analog";
  joystick_index: number | null;
  enable_ui_gamepad: boolean;
  keyboard: KeyboardBindings;
}

export const DEFAULT_KEYBOARD_BINDINGS: KeyboardBindings = {
  up: "Up",
  down: "Down",
  left: "Left",
  right: "Right",
  a: "X",
  b: "Z",
  x: "S",
  y: "A",
  l: "Q",
  r: "W",
  start: "Return",
  select: "RShift",
};

export const DEFAULT_CONTROLLER_CONFIG: ControllerConfig = {
  input_mode: "auto",
  preferred_controller: "auto",
  snes_direction: "dpad",
  joystick_index: null,
  enable_ui_gamepad: true,
  keyboard: DEFAULT_KEYBOARD_BINDINGS,
};

export interface UpdateGamePayload {
  game_id: string;
  title: string;
  description: string | null;
  release_year: string | null;
  developer: string | null;
  genre: string | null;
  favorite?: boolean;
}

export interface ReleaseCheckResult {
  emulator_id: string;
  latest_version: string | null;
  download_url: string | null;
  update_available: boolean;
  error: string | null;
}

export const DEFAULT_METADATA_SETTINGS: MetadataSettings = {
  provider: "auto",
  screenscraper_user: "",
  screenscraper_pass: "",
  screenscraper_dev_id: "",
  screenscraper_dev_pass: "",
  rawg_api_key: "",
  catalog_url: "",
  github_token: "",
  embed_games: true,
};

export interface SunshineSettings {
  host_name: string;
  port: number;
  encoder: "auto" | "nvenc" | "amf" | "quicksync" | "software" | string;
  upnp: boolean;
  stop_on_exit: boolean;
  auto_start: boolean;
  sync_favorites_to_moonlight: boolean;
  api_user: string;
  api_pass: string;
}

export interface SunshinePairedClient {
  uuid: string;
  name: string;
}

export interface SunshineStatus {
  installed: boolean;
  install_mode: "portable" | "system" | "none" | string;
  version: string | null;
  executable_path: string | null;
  config_dir: string;
  running: boolean;
  managed_by_launcher: boolean;
  pid: number | null;
  web_ui_url: string;
  lan_ip: string | null;
  tailscale_ip: string | null;
  vigembus_installed: boolean;
  synced_apps_count: number;
  settings: SunshineSettings;
}

export interface SunshineProgressEvent {
  phase:
    | "resolving"
    | "downloading"
    | "extracting"
    | "configuring"
    | "completed"
    | "error"
    | string;
  downloaded_bytes: number;
  total_bytes: number | null;
  percent: number;
  message: string;
}

export interface RetroAchievementsSettingsView {
  enabled: boolean;
  username: string;
  has_token: boolean;
  has_web_api_key: boolean;
  hardcore_mode: boolean;
  rich_presence: boolean;
  notifications_enabled: boolean;
  encore_mode: boolean;
  use_retroarch_for_retro: boolean;
}

export interface RetroAchievementsSettingsUpdate {
  enabled: boolean;
  hardcore_mode: boolean;
  rich_presence: boolean;
  notifications_enabled: boolean;
  encore_mode: boolean;
  use_retroarch_for_retro: boolean;
  web_api_key?: string | null;
}

export interface RaUserProfile {
  username: string;
  total_points: number;
  total_softcore_points: number;
  total_true_points: number;
  rank: number | null;
  total_ranked: number | null;
  motto: string | null;
  member_since: string | null;
  avatar_full_path: string | null;
  last_synced_at: string;
}

export interface RaEmulatorSupportItem {
  console_id: string;
  console_name: string;
  emulator_name: string;
  mode: "native" | "retroarch" | "local_trophy" | "unsupported" | string;
  installed: boolean;
  core_installed: boolean;
  configured: boolean;
  note: string;
}

export interface RetroArchCoreStatus {
  console_id: string;
  console_name: string;
  core_name: string;
  dll_name: string;
  installed: boolean;
}

export interface RetroArchStatus {
  installed: boolean;
  executable_path: string | null;
  install_dir: string;
  cores: RetroArchCoreStatus[];
  installed_cores_count: number;
  total_cores_count: number;
}

export interface RetroAchievementsStatus {
  connected: boolean;
  settings: RetroAchievementsSettingsView;
  profile: RaUserProfile | null;
  retroarch: RetroArchStatus;
  emulators: RaEmulatorSupportItem[];
}

export interface RetroArchProgressEvent {
  phase: "downloading" | "extracting" | "cores" | "configuring" | "completed" | "error" | string;
  current: number;
  total: number;
  percent: number;
  message: string;
}

export interface GameAchievementsSummary {
  game_id: string;
  provider: "retroachievements" | "local_trophy" | string;
  external_id: string | null;
  external_url: string | null;
  unlocked_count: number;
  unlocked_hardcore_count: number;
  total_count: number;
  earned_points: number;
  total_points: number;
  completion_pct: number;
  mastered: boolean;
  beaten: boolean;
  platinum_count: number;
  gold_count: number;
  silver_count: number;
  bronze_count: number;
  updated_at: string;
}

export interface AchievementItem {
  id: string;
  title: string;
  description: string;
  points: number;
  grade: string | null;
  unlocked: boolean;
  unlocked_hardcore: boolean;
  unlocked_at: string | null;
  badge_full_path: string | null;
}

export interface GameAchievementsDetail {
  summary: GameAchievementsSummary;
  rom_hash: string | null;
  match_method: string;
  achievements: AchievementItem[];
  warning: string | null;
}

export interface PortableUiPrefs {
  view_mode?: string | null;
  list_density?: string | null;
  visible_columns?: Record<string, boolean> | null;
  sidebar_collapsed?: boolean | null;
  sidebar_width?: number | null;
  locale?: string | null;
}
