import { convertFileSrc, invoke } from "@tauri-apps/api/core";
import { open } from "@tauri-apps/plugin-dialog";
import { load } from "@tauri-apps/plugin-store";
import {
  DEFAULT_METADATA_SETTINGS,
  type ActiveGameSession,
  type ConnectedController,
  type ControllerConfig,
  type ControllerLiveState,
  type EmulatorStatus,
  type GameAchievementsDetail,
  type GameAchievementsSummary,
  type GameAddonsReport,
  type GameEntry,
  type GameSaveInfo,
  type InstalledEmulatorInfo,
  type MetadataSettings,
  type PortableUiPrefs,
  type ReleaseCheckResult,
  type RetroAchievementsSettingsUpdate,
  type RetroAchievementsStatus,
  type RetroArchStatus,
  type ScanResult,
  type SunshinePairedClient,
  type SunshineSettings,
  type SunshineStatus,
  type UpdateGamePayload,
  type WorkspaceStatus,
} from "@/types";

const STORE_FILE = "settings.json";

async function getStore() {
  return load(STORE_FILE, { autoSave: true });
}

export async function getSavedWorkspacePath(): Promise<string | null> {
  try {
    const store = await getStore();
    const val = await store.get<string>("workspace_path");
    return val && val.trim().length > 0 ? val : null;
  } catch {
    return null;
  }
}

export async function saveWorkspacePath(path: string | null): Promise<void> {
  const store = await getStore();
  if (path) {
    await store.set("workspace_path", path);
  } else {
    await store.delete("workspace_path");
  }
  await store.save();
}

export async function loadMetadataSettings(): Promise<MetadataSettings> {
  try {
    const store = await getStore();
    const saved = await store.get<Partial<MetadataSettings>>("metadata_settings");
    return { ...DEFAULT_METADATA_SETTINGS, ...(saved ?? {}) };
  } catch {
    return { ...DEFAULT_METADATA_SETTINGS };
  }
}

export async function saveMetadataSettings(settings: MetadataSettings): Promise<void> {
  const store = await getStore();
  await store.set("metadata_settings", settings);
  await store.save();
}

export async function pickFolderDialog(title: string): Promise<string | null> {
  const selected = await open({
    directory: true,
    multiple: false,
    title,
  });
  return typeof selected === "string" ? selected : null;
}

export async function pickCoverImageDialog(): Promise<string | null> {
  const selected = await open({
    directory: false,
    multiple: false,
    title: "Selecionar imagem de capa",
    filters: [
      {
        name: "Imagens",
        extensions: ["png", "jpg", "jpeg", "webp"],
      },
    ],
  });
  return typeof selected === "string" ? selected : null;
}

export function getCoverImageUrl(coverFullPath: string | null, cacheBust?: number): string | null {
  if (!coverFullPath) return null;
  const base = convertFileSrc(coverFullPath);
  return cacheBust ? `${base}?v=${cacheBust}` : base;
}

export const api = {
  detectPortableWorkspace: () =>
    invoke<string | null>("detect_portable_workspace"),

  validateWorkspace: (workspacePath: string) =>
    invoke<WorkspaceStatus>("validate_workspace", { workspacePath }),

  createWorkspace: (workspacePath: string) =>
    invoke<WorkspaceStatus>("create_workspace", { workspacePath }),

  loadWorkspace: (workspacePath: string) =>
    invoke<WorkspaceStatus>("load_workspace", { workspacePath }),

  getEmulatorsStatus: (workspacePath: string, catalogUrl?: string) =>
    invoke<EmulatorStatus[]>("get_emulators_status", {
      workspacePath,
      catalogUrl: catalogUrl || null,
    }),

  checkEmulatorUpdate: (
    workspacePath: string,
    emulatorId: string,
    catalogUrl?: string,
    githubToken?: string
  ) =>
    invoke<ReleaseCheckResult>("check_emulator_update", {
      workspacePath,
      emulatorId,
      catalogUrl: catalogUrl || null,
      githubToken: githubToken || null,
    }),

  installEmulator: (
    workspacePath: string,
    emulatorId: string,
    catalogUrl?: string,
    githubToken?: string
  ) =>
    invoke<InstalledEmulatorInfo>("install_emulator", {
      workspacePath,
      emulatorId,
      catalogUrl: catalogUrl || null,
      githubToken: githubToken || null,
    }),

  uninstallEmulator: (workspacePath: string, emulatorId: string) =>
    invoke<void>("uninstall_emulator", { workspacePath, emulatorId }),

  reconfigureSaves: (workspacePath: string, emulatorId: string) =>
    invoke<void>("reconfigure_saves", { workspacePath, emulatorId }),

  getCachedGames: (workspacePath: string) =>
    invoke<GameEntry[]>("get_cached_games", { workspacePath }),

  scanGames: (workspacePath: string, catalogUrl?: string) =>
    invoke<ScanResult>("scan_games", {
      workspacePath,
      catalogUrl: catalogUrl || null,
    }),

  launchGame: (
    workspacePath: string,
    gameId: string,
    consoleId: string,
    catalogUrl?: string,
    embed = true,
    topBarHeight = 48
  ) =>
    invoke<ActiveGameSession | null>("launch_game", {
      workspacePath,
      gameId,
      consoleId,
      catalogUrl: catalogUrl || null,
      embed,
      topBarHeight,
    }),

  getActiveGameSession: () =>
    invoke<ActiveGameSession | null>("get_active_game_session"),

  stopEmbeddedGame: () => invoke<void>("stop_embedded_game"),

  saveEmbeddedGame: () => invoke<GameSaveInfo>("save_embedded_game"),

  loadEmbeddedGame: () => invoke<string>("load_embedded_game"),

  saveAndStopEmbeddedGame: () =>
    invoke<GameSaveInfo>("save_and_stop_embedded_game"),

  getGameSaveInfo: (
    workspacePath: string,
    consoleId: string,
    romFilename: string
  ) =>
    invoke<GameSaveInfo>("get_game_save_info", {
      workspacePath,
      consoleId,
      romFilename,
    }),

  getGameAddons: (
    workspacePath: string,
    consoleId: string,
    gameTitle: string,
    romFilename: string,
    romFullPath: string
  ) =>
    invoke<GameAddonsReport>("get_game_addons", {
      workspacePath,
      consoleId,
      gameTitle,
      romFilename,
      romFullPath,
    }),

  detachEmbeddedGame: () => invoke<void>("detach_embedded_game"),

  toggleEmbeddedFullscreen: () => invoke<boolean>("toggle_embedded_fullscreen"),

  focusEmbeddedGame: () => invoke<void>("focus_embedded_game"),

  fetchGameMetadata: (
    workspacePath: string,
    gameId: string,
    settings: MetadataSettings
  ) =>
    invoke<GameEntry>("fetch_game_metadata", {
      workspacePath,
      gameId,
      settings,
    }),

  fetchAllMetadata: (
    workspacePath: string,
    settings: MetadataSettings,
    onlyMissing: boolean
  ) =>
    invoke<GameEntry[]>("fetch_all_metadata", {
      workspacePath,
      settings,
      onlyMissing,
    }),

  updateGameMetadata: (workspacePath: string, payload: UpdateGamePayload) =>
    invoke<GameEntry>("update_game_metadata", { workspacePath, payload }),

  setGameCover: (workspacePath: string, gameId: string, sourceImagePath: string) =>
    invoke<GameEntry>("set_game_cover", {
      workspacePath,
      gameId,
      sourceImagePath,
    }),

  listConnectedControllers: () =>
    invoke<ConnectedController[]>("list_connected_controllers"),

  pollControllerState: (joystickIndex?: number | null) =>
    invoke<ControllerLiveState>("poll_controller_state", {
      joystickIndex: joystickIndex ?? null,
    }),

  getControllerConfig: (workspacePath: string) =>
    invoke<ControllerConfig>("get_controller_config", { workspacePath }),

  saveAndApplyControllerConfig: (workspacePath: string, config: ControllerConfig) =>
    invoke<string[]>("save_and_apply_controller_config", { workspacePath, config }),

  openEmulatorGui: (
    workspacePath: string,
    emulatorId: string,
    catalogUrl?: string
  ) =>
    invoke<void>("open_emulator_gui", {
      workspacePath,
      emulatorId,
      catalogUrl: catalogUrl || null,
    }),

  openPathInExplorer: (path: string) =>
    invoke<void>("open_path_in_explorer", { path }),

  getSunshineStatus: (workspacePath: string, includeNetworkProbes = true) =>
    invoke<SunshineStatus>("get_sunshine_status", {
      workspacePath,
      includeNetworkProbes,
    }),

  installSunshine: (workspacePath: string, githubToken?: string) =>
    invoke<SunshineStatus>("install_sunshine", {
      workspacePath,
      githubToken: githubToken || null,
    }),

  startSunshine: (workspacePath: string) =>
    invoke<SunshineStatus>("start_sunshine", { workspacePath }),

  stopSunshine: (workspacePath: string) =>
    invoke<SunshineStatus>("stop_sunshine", { workspacePath }),

  saveSunshineSettings: (workspacePath: string, settings: SunshineSettings) =>
    invoke<SunshineStatus>("save_sunshine_settings", {
      workspacePath,
      settings,
    }),

  syncSunshineApps: (workspacePath: string) =>
    invoke<SunshineStatus>("sync_sunshine_apps", { workspacePath }),

  pairSunshinePin: (
    workspacePath: string,
    pin: string,
    clientName?: string
  ) =>
    invoke<string>("pair_sunshine_pin", {
      workspacePath,
      pin,
      clientName: clientName || null,
    }),

  listSunshineClients: (workspacePath: string) =>
    invoke<SunshinePairedClient[]>("list_sunshine_clients", { workspacePath }),

  unpairSunshineClient: (workspacePath: string, uuid: string) =>
    invoke<void>("unpair_sunshine_client", { workspacePath, uuid }),

  installVigembus: (githubToken?: string) =>
    invoke<string>("install_vigembus", { githubToken: githubToken || null }),

  getRaStatus: (workspacePath: string) =>
    invoke<RetroAchievementsStatus>("get_ra_status", { workspacePath }),

  raLogin: (
    workspacePath: string,
    username: string,
    password: string,
    webApiKey?: string
  ) =>
    invoke<RetroAchievementsStatus>("ra_login", {
      workspacePath,
      username,
      password,
      webApiKey: webApiKey || null,
    }),

  raLogout: (workspacePath: string, clearEmulators = true) =>
    invoke<RetroAchievementsStatus>("ra_logout", {
      workspacePath,
      clearEmulators,
    }),

  saveRaSettings: (
    workspacePath: string,
    update: RetroAchievementsSettingsUpdate
  ) =>
    invoke<RetroAchievementsStatus>("save_ra_settings", {
      workspacePath,
      update,
    }),

  applyRaToEmulators: (workspacePath: string) =>
    invoke<string[]>("apply_ra_to_emulators", { workspacePath }),

  installPortableRetroArch: (workspacePath: string) =>
    invoke<RetroArchStatus>("install_portable_retroarch", { workspacePath }),

  getCachedAchievementsSummaries: (workspacePath: string) =>
    invoke<Record<string, GameAchievementsSummary>>(
      "get_cached_achievements_summaries",
      { workspacePath }
    ),

  syncAllAchievements: (workspacePath: string) =>
    invoke<[RetroAchievementsStatus, Record<string, GameAchievementsSummary>]>(
      "sync_all_achievements",
      { workspacePath }
    ),

  getGameAchievementsDetail: (workspacePath: string, gameId: string) =>
    invoke<GameAchievementsDetail | null>("get_game_achievements_detail", {
      workspacePath,
      gameId,
    }),

  getUiPrefs: (workspacePath: string) =>
    invoke<PortableUiPrefs>("get_ui_prefs", { workspacePath }),

  saveUiPrefs: (workspacePath: string, prefs: PortableUiPrefs) =>
    invoke<void>("save_ui_prefs", { workspacePath, prefs }),

  openExternalUrl: (url: string) =>
    invoke<void>("open_external_url", { url }),
};
