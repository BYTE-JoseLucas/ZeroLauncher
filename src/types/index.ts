export type ConsoleId = "snes" | "ps1" | "ps2" | "gamecube" | "switch";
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

export interface GameSessionEvent {
  game_id: string;
  status: "launching" | "embedded" | "detached" | "ended" | "fallback";
  fullscreen: boolean;
  message: string | null;
}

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
