import React, {
  Suspense,
  lazy,
  useCallback,
  useDeferredValue,
  useEffect,
  useMemo,
  useRef,
  useState,
} from "react";
import { listen } from "@tauri-apps/api/event";
import { CheckCircle2, AlertTriangle, Info, Loader2, Sparkles } from "lucide-react";
import { WelcomeScreen } from "@/components/WelcomeScreen";
import {
  DEFAULT_VISIBLE_COLUMNS,
  TopBar,
  type ListDensity,
  type OptionalColumnKey,
  type ViewMode,
  type VisibleColumnsMap,
} from "@/components/TopBar";
import { Sidebar } from "@/components/Sidebar";
import { ContinuePlayingRail } from "@/components/ContinuePlayingRail";
import { CONSOLE_ORDER } from "@/components/ConsoleIcon";
import { GameList } from "@/components/GameList";
import { groupGameVersions } from "@/lib/gameGrouping";
import {
  EMBEDDED_TOP_BAR_HEIGHT,
  EmbeddedGameBar,
} from "@/components/EmbeddedGameBar";

const GameDetailModal = lazy(() =>
  import("@/components/GameDetailModal").then((m) => ({ default: m.GameDetailModal }))
);
const GameAddonsModal = lazy(() =>
  import("@/components/GameAddonsModal").then((m) => ({ default: m.GameAddonsModal }))
);
const EmulatorsDrawer = lazy(() =>
  import("@/components/EmulatorsDrawer").then((m) => ({ default: m.EmulatorsDrawer }))
);
const SettingsModal = lazy(() =>
  import("@/components/SettingsModal").then((m) => ({ default: m.SettingsModal }))
);
const ControlsModal = lazy(() =>
  import("@/components/ControlsModal").then((m) => ({ default: m.ControlsModal }))
);
const SunshineModal = lazy(() =>
  import("@/components/SunshineModal").then((m) => ({ default: m.SunshineModal }))
);
const RetroAchievementsModal = lazy(() =>
  import("@/components/RetroAchievementsModal").then((m) => ({
    default: m.RetroAchievementsModal,
  }))
);
import { useGamepadNavigation } from "@/hooks/useGamepadNavigation";
import {
  api,
  getSavedWorkspacePath,
  loadMetadataSettings,
  saveMetadataSettings,
  saveWorkspacePath,
} from "@/services/api";
import {
  DEFAULT_CONTROLLER_CONFIG,
  DEFAULT_METADATA_SETTINGS,
  type ActiveGameSession,
  type ConsoleFilter,
  type ControllerConfig,
  type DownloadProgressEvent,
  type EmulatorStatus,
  type GameAchievementsSummary,
  type GameEntry,
  type GameSessionEvent,
  type MetadataProgressEvent,
  type MetadataSettings,
  type ReleaseCheckResult,
  type RetroAchievementsStatus,
  type SunshineStatus,
  type UpdateGamePayload,
} from "@/types";

interface ToastMessage {
  id: number;
  kind: "success" | "error" | "info";
  text: string;
}

export const App: React.FC = () => {
  const [booting, setBooting] = useState(true);
  const [workspacePath, setWorkspacePath] = useState<string | null>(null);
  const [previousInvalidPath, setPreviousInvalidPath] = useState<string | null>(null);
  const [workspaceError, setWorkspaceError] = useState<string | null>(null);

  const [settings, setSettings] = useState<MetadataSettings>(DEFAULT_METADATA_SETTINGS);
  const [controllerConfig, setControllerConfig] = useState<ControllerConfig>(
    DEFAULT_CONTROLLER_CONFIG
  );
  const [games, setGames] = useState<GameEntry[]>([]);
  const [emulators, setEmulators] = useState<EmulatorStatus[]>([]);
  const [selectedConsole, setSelectedConsole] = useState<ConsoleFilter>("all");
  const [searchQuery, setSearchQuery] = useState("");
  const [onlyFavorites, setOnlyFavorites] = useState(false);
  const [viewMode, setViewMode] = useState<ViewMode>(() => {
    try {
      const saved = window.localStorage.getItem("zl_view_mode");
      return saved === "grid" ? "grid" : "list";
    } catch {
      return "list";
    }
  });
  const [density, setDensity] = useState<ListDensity>(() => {
    try {
      const saved = window.localStorage.getItem("zl_list_density");
      return saved === "compact" ? "compact" : "comfortable";
    } catch {
      return "comfortable";
    }
  });
  const [visibleColumns, setVisibleColumns] = useState<VisibleColumnsMap>(() => {
    try {
      const raw = window.localStorage.getItem("zl_visible_columns");
      if (raw) {
        return { ...DEFAULT_VISIBLE_COLUMNS, ...JSON.parse(raw) };
      }
    } catch {
      // ignore storage errors
    }
    return DEFAULT_VISIBLE_COLUMNS;
  });
  const [selectedGameId, setSelectedGameId] = useState<string | null>(null);
  const [addonsGameId, setAddonsGameId] = useState<string | null>(null);
  const [coverVersions, setCoverVersions] = useState<Record<string, number>>({});

  const [isScanning, setIsScanning] = useState(false);
  const [isScrapingAll, setIsScrapingAll] = useState(false);
  const [emulatorsOpen, setEmulatorsOpen] = useState(false);
  const [streamingOpen, setStreamingOpen] = useState(false);
  const [raOpen, setRaOpen] = useState(false);
  const [controlsOpen, setControlsOpen] = useState(false);
  const [settingsOpen, setSettingsOpen] = useState(false);
  const [sunshineStatus, setSunshineStatus] = useState<SunshineStatus | null>(null);
  const [raStatus, setRaStatus] = useState<RetroAchievementsStatus | null>(null);
  const [achievementsByGameId, setAchievementsByGameId] = useState<
    Record<string, GameAchievementsSummary>
  >({});

  const [downloads, setDownloads] = useState<Record<string, DownloadProgressEvent>>({});
  const [releaseChecks, setReleaseChecks] = useState<Record<string, ReleaseCheckResult>>({});
  const [scrapeProgress, setScrapeProgress] = useState<MetadataProgressEvent | null>(null);
  const [toast, setToast] = useState<ToastMessage | null>(null);

  const [activeSession, setActiveSession] = useState<ActiveGameSession | null>(null);
  const [sessionPhase, setSessionPhase] = useState<"launching" | "embedded">("launching");
  const [sessionStatusMsg, setSessionStatusMsg] = useState<string | null>(null);

  const searchInputRef = useRef<HTMLInputElement | null>(null);
  const toastTimerRef = useRef<number | null>(null);
  const workspacePathRef = useRef<string | null>(workspacePath);
  workspacePathRef.current = workspacePath;

  const showToast = useCallback((kind: ToastMessage["kind"], text: string) => {
    if (toastTimerRef.current) {
      window.clearTimeout(toastTimerRef.current);
    }
    setToast({ id: Date.now(), kind, text });
    toastTimerRef.current = window.setTimeout(() => {
      setToast(null);
    }, 4200);
  }, []);

  const refreshLibraryData = useCallback(
    async (wsPath: string, currentSettings: MetadataSettings) => {
      const [
        emuList,
        cachedGames,
        loadedCtrlCfg,
        loadedSunshine,
        loadedRaStatus,
        loadedAchievements,
        loadedUiPrefs,
      ] = await Promise.all([
        api.getEmulatorsStatus(wsPath, currentSettings.catalog_url),
        api.getCachedGames(wsPath),
        api.getControllerConfig(wsPath).catch(() => DEFAULT_CONTROLLER_CONFIG),
        api.getSunshineStatus(wsPath, false).catch(() => null),
        api.getRaStatus(wsPath).catch(() => null),
        api.getCachedAchievementsSummaries(wsPath).catch(() => ({})),
        api.getUiPrefs(wsPath).catch(() => null),
      ]);
      setEmulators(emuList);
      setGames(cachedGames);
      setControllerConfig(loadedCtrlCfg);
      if (loadedRaStatus) {
        setRaStatus(loadedRaStatus);
      }
      setAchievementsByGameId(loadedAchievements);
      if (loadedUiPrefs) {
        if (
          loadedUiPrefs.view_mode === "list" ||
          loadedUiPrefs.view_mode === "grid"
        ) {
          setViewMode(loadedUiPrefs.view_mode);
          try {
            window.localStorage.setItem("zl_view_mode", loadedUiPrefs.view_mode);
          } catch {
            // ignore
          }
        }
        if (
          loadedUiPrefs.list_density === "comfortable" ||
          loadedUiPrefs.list_density === "compact"
        ) {
          setDensity(loadedUiPrefs.list_density);
          try {
            window.localStorage.setItem(
              "zl_list_density",
              loadedUiPrefs.list_density
            );
          } catch {
            // ignore
          }
        }
        if (loadedUiPrefs.visible_columns) {
          const mergedCols: VisibleColumnsMap = {
            ...DEFAULT_VISIBLE_COLUMNS,
            ...loadedUiPrefs.visible_columns,
          };
          setVisibleColumns(mergedCols);
          try {
            window.localStorage.setItem(
              "zl_visible_columns",
              JSON.stringify(mergedCols)
            );
          } catch {
            // ignore
          }
        }
      }
      if (loadedSunshine) {
        setSunshineStatus(loadedSunshine);
        if (
          loadedSunshine.installed &&
          loadedSunshine.settings.auto_start &&
          !loadedSunshine.running
        ) {
          api
            .startSunshine(wsPath)
            .then((started) => setSunshineStatus(started))
            .catch(() => {
              // ignore silent auto-start failure
            });
        }
      }
      return cachedGames;
    },
    []
  );

  const runBatchScrape = useCallback(
    async (
      wsPath: string,
      activeSettings: MetadataSettings,
      onlyMissing: boolean,
      silent = false
    ) => {
      setIsScrapingAll(true);
      try {
        const updated = await api.fetchAllMetadata(
          wsPath,
          activeSettings,
          onlyMissing
        );
        setGames(updated);
        if (!onlyMissing) {
          const now = Date.now();
          setCoverVersions((prev) => {
            const next = { ...prev };
            for (const g of updated) {
              if (g.cover_full_path) next[g.id] = now;
            }
            return next;
          });
        }
        if (!silent) {
          const withCovers = updated.filter((g) => !!g.cover_full_path).length;
          const withGenres = updated.filter((g) => !!g.genre).length;
          showToast(
            "success",
            `Metadados atualizados: ${withCovers}/${updated.length} com capa • ${withGenres}/${updated.length} com gênero.`
          );
        }
      } catch (err) {
        showToast("error", String(err));
      } finally {
        setIsScrapingAll(false);
        setScrapeProgress(null);
      }
    },
    [showToast]
  );

  // Boot: load stored settings and validate saved workspace_path
  useEffect(() => {
    let cancelled = false;
    (async () => {
      try {
        const [savedPath, loadedSettings] = await Promise.all([
          getSavedWorkspacePath(),
          loadMetadataSettings(),
        ]);
        if (cancelled) return;
        setSettings(loadedSettings);

        let resolvedPath: string | null = null;
        let autoDetectedPortable = false;
        let invalidPrevious: { path: string; error: string } | null = null;

        if (savedPath) {
          const status = await api.validateWorkspace(savedPath);
          if (cancelled) return;
          if (status.valid) {
            resolvedPath = savedPath;
          } else {
            invalidPrevious = {
              path: savedPath,
              error: status.error || "A pasta da biblioteca anterior não foi encontrada.",
            };
          }
        }

        // Portable fallback: if no saved workspace or drive letter changed, look next to the executable
        if (!resolvedPath) {
          const portablePath = await api.detectPortableWorkspace().catch(() => null);
          if (cancelled) return;
          if (portablePath) {
            const status = await api.loadWorkspace(portablePath);
            if (cancelled) return;
            if (status.valid) {
              resolvedPath = portablePath;
              autoDetectedPortable = true;
              await saveWorkspacePath(portablePath);
            }
          }
        }

        if (resolvedPath) {
          setWorkspacePath(resolvedPath);
          setPreviousInvalidPath(null);
          setWorkspaceError(null);
          const cachedGames = await refreshLibraryData(resolvedPath, loadedSettings);
          if (!cancelled && autoDetectedPortable && invalidPrevious) {
            showToast(
              "info",
              "Biblioteca portátil reconectada automaticamente ao lado do ZeroLauncher."
            );
          }
          if (
            !cancelled &&
            cachedGames.length > 0 &&
            cachedGames.some((g) => !g.cover_full_path)
          ) {
            void runBatchScrape(resolvedPath, loadedSettings, true, false);
          }
        } else if (invalidPrevious) {
          setPreviousInvalidPath(invalidPrevious.path);
          setWorkspaceError(invalidPrevious.error);
        }
      } catch (err) {
        if (!cancelled) {
          setWorkspaceError(String(err));
        }
      } finally {
        if (!cancelled) {
          setBooting(false);
        }
      }
    })();

    return () => {
      cancelled = true;
    };
  }, [refreshLibraryData, runBatchScrape, showToast]);

  // Subscribe to Tauri real-time download, metadata, session & playtime events (safe async cleanup)
  useEffect(() => {
    let disposed = false;
    const unlisteners: Array<() => void> = [];

    const register = <T,>(event: string, handler: (payload: T) => void) => {
      listen<T>(event, (ev) => {
        if (!disposed) handler(ev.payload);
      }).then((fn) => {
        if (disposed) {
          fn();
        } else {
          unlisteners.push(fn);
        }
      });
    };

    register<DownloadProgressEvent>("emulator-download-progress", (payload) => {
      setDownloads((prev) => ({ ...prev, [payload.emulator_id]: payload }));
    });

    register<MetadataProgressEvent>("metadata-scrape-progress", (payload) => {
      setScrapeProgress(payload);
      if (payload.updated_game) {
        const updatedGame = payload.updated_game;
        setGames((prev) =>
          prev.map((g) => (g.id === updatedGame.id ? updatedGame : g))
        );
        if (updatedGame.cover_full_path) {
          setCoverVersions((prev) => ({
            ...prev,
            [updatedGame.id]: Date.now(),
          }));
        }
      }
    });

    register<GameSessionEvent>("game-session-event", (payload) => {
      if (payload.status === "launching") {
        setSessionPhase("launching");
        setSessionStatusMsg(payload.message);
      } else if (payload.status === "embedded") {
        setSessionPhase("embedded");
        setSessionStatusMsg(null);
        setActiveSession((prev) =>
          prev ? { ...prev, fullscreen: payload.fullscreen } : prev
        );
      } else {
        setActiveSession(null);
        setSessionPhase("launching");
        setSessionStatusMsg(null);
        if (payload.message) {
          showToast("info", payload.message);
        }
      }
    });

    register<string>("game-playtime-updated", (updatedGameId) => {
      const ws = workspacePathRef.current;
      if (ws) {
        api
          .getCachedGames(ws)
          .then((refreshed) => setGames(refreshed))
          .catch(() => {
            // ignore silent refresh error
          });
        api
          .getCachedAchievementsSummaries(ws)
          .then((summaries) => setAchievementsByGameId(summaries))
          .catch(() => {});
        if (updatedGameId) {
          api
            .getGameAchievementsDetail(ws, updatedGameId)
            .then((detail) => {
              if (detail) {
                setAchievementsByGameId((prev) => ({
                  ...prev,
                  [detail.summary.game_id]: detail.summary,
                }));
              }
            })
            .catch(() => {});
        }
      }
    });

    return () => {
      disposed = true;
      for (const fn of unlisteners) {
        fn();
      }
    };
  }, [showToast]);

  // Global keyboard shortcuts: `/` focuses search, `Escape` clears search
  useEffect(() => {
    const onKeyDown = (e: KeyboardEvent) => {
      if (
        e.key === "/" &&
        !emulatorsOpen &&
        !streamingOpen &&
        !raOpen &&
        !controlsOpen &&
        !settingsOpen &&
        !selectedGameId &&
        document.activeElement?.tagName !== "INPUT" &&
        document.activeElement?.tagName !== "TEXTAREA"
      ) {
        e.preventDefault();
        searchInputRef.current?.focus();
      } else if (
        e.key === "Escape" &&
        !emulatorsOpen &&
        !streamingOpen &&
        !raOpen &&
        !controlsOpen &&
        !settingsOpen &&
        !selectedGameId &&
        searchQuery.length > 0
      ) {
        setSearchQuery("");
        searchInputRef.current?.blur();
      }
    };
    window.addEventListener("keydown", onKeyDown);
    return () => window.removeEventListener("keydown", onKeyDown);
  }, [emulatorsOpen, streamingOpen, raOpen, controlsOpen, settingsOpen, selectedGameId, searchQuery]);

  const persistUiPrefsToWorkspace = useCallback(
    (nextView: ViewMode, nextDensity: ListDensity, nextCols: VisibleColumnsMap) => {
      const ws = workspacePathRef.current;
      if (!ws) return;
      void api
        .saveUiPrefs(ws, {
          view_mode: nextView,
          list_density: nextDensity,
          visible_columns: nextCols,
        })
        .catch(() => {
          // non-fatal portable mirror error
        });
    },
    []
  );

  const handleChangeViewMode = useCallback(
    (next: ViewMode) => {
      setViewMode(next);
      try {
        window.localStorage.setItem("zl_view_mode", next);
      } catch {
        // ignore
      }
      persistUiPrefsToWorkspace(next, density, visibleColumns);
    },
    [density, visibleColumns, persistUiPrefsToWorkspace]
  );

  const handleChangeDensity = useCallback(
    (next: ListDensity) => {
      setDensity(next);
      try {
        window.localStorage.setItem("zl_list_density", next);
      } catch {
        // ignore
      }
      persistUiPrefsToWorkspace(viewMode, next, visibleColumns);
    },
    [viewMode, visibleColumns, persistUiPrefsToWorkspace]
  );

  const handleToggleColumn = useCallback(
    (key: OptionalColumnKey) => {
      setVisibleColumns((prev) => {
        const next = { ...prev, [key]: !prev[key] };
        try {
          window.localStorage.setItem("zl_visible_columns", JSON.stringify(next));
        } catch {
          // ignore
        }
        persistUiPrefsToWorkspace(viewMode, density, next);
        return next;
      });
    },
    [viewMode, density, persistUiPrefsToWorkspace]
  );

  const handleCreateLibrary = async (path: string) => {
    const status = await api.createWorkspace(path);
    if (!status.valid) {
      throw new Error(status.error || "Falha ao criar biblioteca.");
    }
    await saveWorkspacePath(path);
    setWorkspacePath(path);
    setWorkspaceError(null);
    setPreviousInvalidPath(null);
    await refreshLibraryData(path, settings);
    showToast("success", "Nova biblioteca portátil criada com sucesso!");
  };

  const handleLoadLibrary = async (path: string) => {
    const status = await api.loadWorkspace(path);
    if (!status.valid) {
      throw new Error(status.error || "Falha ao carregar biblioteca.");
    }
    await saveWorkspacePath(path);
    setWorkspacePath(path);
    setWorkspaceError(null);
    setPreviousInvalidPath(null);
    await refreshLibraryData(path, settings);
    const scanned = await api.scanGames(path, settings.catalog_url);
    setGames(scanned.games);
    showToast(
      "success",
      `Biblioteca carregada (${scanned.total_games} jogos encontrados).`
    );
    if (scanned.games.some((g) => !g.cover_full_path)) {
      void runBatchScrape(path, settings, true, false);
    }
  };

  const handleScanGames = async () => {
    if (!workspacePath || isScanning) return;
    setIsScanning(true);
    try {
      const res = await api.scanGames(workspacePath, settings.catalog_url);
      setGames(res.games);
      const emuList = await api.getEmulatorsStatus(
        workspacePath,
        settings.catalog_url
      );
      setEmulators(emuList);

      showToast(
        "success",
        `Varredura concluída: ${res.total_games} jogos (${res.added} novos, ${res.removed} removidos).`
      );

      // Automatically fetch missing boxart/metadata when games are added or missing covers
      const hasMissingCovers = res.games.some((g) => !g.cover_full_path);
      if ((res.added > 0 || hasMissingCovers) && !isScrapingAll) {
        await runBatchScrape(workspacePath, settings, true, false);
      }
    } catch (err) {
      showToast("error", String(err));
    } finally {
      setIsScanning(false);
    }
  };

  const handleInstallEmulator = async (emulatorId: string) => {
    if (!workspacePath) return;
    try {
      const info = await api.installEmulator(
        workspacePath,
        emulatorId,
        settings.catalog_url,
        settings.github_token
      );
      await refreshLibraryData(workspacePath, settings);
      showToast(
        "success",
        `Emulador ${emulatorId.toUpperCase()} (${info.version}) instalado com saves portáteis configurados!`
      );
    } catch (err) {
      const msg = String(err);
      setDownloads((prev) => ({
        ...prev,
        [emulatorId]: {
          emulator_id: emulatorId,
          phase: "error",
          downloaded_bytes: 0,
          total_bytes: null,
          percent: 0,
          message: msg,
        },
      }));
      showToast("error", msg);
    }
  };

  const handleUninstallEmulator = async (emulatorId: string) => {
    if (!workspacePath) return;
    try {
      await api.uninstallEmulator(workspacePath, emulatorId);
      setDownloads((prev) => {
        const next = { ...prev };
        delete next[emulatorId];
        return next;
      });
      setReleaseChecks((prev) => {
        const next = { ...prev };
        delete next[emulatorId];
        return next;
      });
      await refreshLibraryData(workspacePath, settings);
      showToast(
        "success",
        `Emulador ${emulatorId.toUpperCase()} desinstalado (jogos, saves, mods e BIOS preservados).`
      );
    } catch (err) {
      showToast("error", String(err));
    }
  };

  const handleCheckAllUpdates = async () => {
    if (!workspacePath) return;
    const results = await Promise.all(
      emulators.map((emu) =>
        api.checkEmulatorUpdate(
          workspacePath,
          emu.entry.id,
          settings.catalog_url,
          settings.github_token
        )
      )
    );
    const map: Record<string, ReleaseCheckResult> = {};
    let updatesCount = 0;
    for (const r of results) {
      map[r.emulator_id] = r;
      if (r.update_available) updatesCount += 1;
    }
    setReleaseChecks(map);
    showToast(
      "info",
      updatesCount > 0
        ? `${updatesCount} atualização(ões) disponível(is)!`
        : "Todos os emuladores instalados estão atualizados."
    );
  };

  const handleReconfigureSaves = async (emulatorId: string) => {
    if (!workspacePath) return;
    try {
      await api.reconfigureSaves(workspacePath, emulatorId);
      await refreshLibraryData(workspacePath, settings);
      showToast(
        "success",
        `Saves, keys/BIOS e caminhos portáteis sincronizados para ${emulatorId.toUpperCase()}.`
      );
    } catch (err) {
      showToast("error", String(err));
    }
  };

  const handleOpenEmulatorGui = async (emulatorId: string) => {
    if (!workspacePath) return;
    try {
      await api.openEmulatorGui(workspacePath, emulatorId, settings.catalog_url);
      showToast(
        "info",
        `Abrindo interface do emulador ${emulatorId.toUpperCase()}...`
      );
    } catch (err) {
      showToast("error", String(err));
    }
  };

  const handleLaunchGame = async (game: GameEntry) => {
    if (!workspacePath) return;
    try {
      setSelectedGameId(null);
      const shouldEmbed = settings.embed_games !== false;
      const session = await api.launchGame(
        workspacePath,
        game.id,
        game.console_id,
        settings.catalog_url,
        shouldEmbed,
        EMBEDDED_TOP_BAR_HEIGHT
      );
      if (session) {
        setActiveSession(session);
        setSessionPhase("launching");
        setSessionStatusMsg(`Iniciando ${session.emulator_name}...`);
      } else {
        showToast("info", `Iniciando ${game.title}...`);
      }
      const refreshed = await api.getCachedGames(workspacePath);
      setGames(refreshed);
    } catch (err) {
      showToast("error", String(err));
    }
  };

  const handleSaveEmbeddedGame = async () => {
    try {
      const info = await api.saveEmbeddedGame();
      return info.files_count > 0
        ? `Salvo (${info.files_count} arq.) na pasta do jogo!`
        : "Save enviado ao emulador!";
    } catch (err) {
      showToast("error", String(err));
      return "Erro ao salvar";
    }
  };

  const handleLoadEmbeddedGame = async () => {
    try {
      return await api.loadEmbeddedGame();
    } catch (err) {
      showToast("error", String(err));
      return "Erro ao carregar";
    }
  };

  const handleSaveAndStopEmbeddedGame = async () => {
    try {
      await api.saveAndStopEmbeddedGame();
      setActiveSession(null);
      showToast("success", "Progresso salvo na pasta portátil do jogo!");
    } catch (err) {
      showToast("error", String(err));
    }
  };

  const handleStopEmbeddedGame = async () => {
    try {
      await api.stopEmbeddedGame();
      setActiveSession(null);
    } catch (err) {
      showToast("error", String(err));
    }
  };

  const handleDetachEmbeddedGame = async () => {
    try {
      await api.detachEmbeddedGame();
      setActiveSession(null);
    } catch (err) {
      showToast("error", String(err));
    }
  };

  const handleToggleEmbeddedFullscreen = async () => {
    try {
      const isFs = await api.toggleEmbeddedFullscreen();
      setActiveSession((prev) => (prev ? { ...prev, fullscreen: isFs } : prev));
    } catch (err) {
      showToast("error", String(err));
    }
  };

  const handleFocusEmbeddedGame = async () => {
    try {
      await api.focusEmbeddedGame();
    } catch {
      // ignore focus error
    }
  };

  const handleToggleFavorite = async (game: GameEntry) => {
    if (!workspacePath) return;
    try {
      const updated = await api.updateGameMetadata(workspacePath, {
        game_id: game.id,
        title: game.title,
        description: game.description,
        release_year: game.release_year,
        developer: game.developer,
        genre: game.genre,
        favorite: !game.favorite,
      });
      setGames((prev) => prev.map((g) => (g.id === updated.id ? updated : g)));
    } catch (err) {
      showToast("error", String(err));
    }
  };

  const handleSaveGameMetadata = async (payload: UpdateGamePayload) => {
    if (!workspacePath) return;
    try {
      const updated = await api.updateGameMetadata(workspacePath, payload);
      setGames((prev) => prev.map((g) => (g.id === updated.id ? updated : g)));
      showToast("success", "Metadados do jogo atualizados.");
    } catch (err) {
      showToast("error", String(err));
    }
  };

  const handleFetchSingleMetadata = async (gameId: string) => {
    if (!workspacePath) return;
    try {
      const updated = await api.fetchGameMetadata(workspacePath, gameId, settings);
      setGames((prev) => prev.map((g) => (g.id === updated.id ? updated : g)));
      if (updated.cover_full_path) {
        setCoverVersions((prev) => ({ ...prev, [updated.id]: Date.now() }));
      }
      showToast(
        "success",
        updated.metadata_source
          ? `Metadados atualizados via ${updated.metadata_source}!`
          : "Busca concluída (nenhum novo dado encontrado)."
      );
    } catch (err) {
      showToast("error", String(err));
    }
  };

  const handleChangeLocalCover = async (gameId: string, imagePath: string) => {
    if (!workspacePath) return;
    try {
      const updated = await api.setGameCover(workspacePath, gameId, imagePath);
      setGames((prev) => prev.map((g) => (g.id === updated.id ? updated : g)));
      setCoverVersions((prev) => ({ ...prev, [updated.id]: Date.now() }));
      showToast("success", "Capa personalizada salva em .metadata/covers/.");
    } catch (err) {
      showToast("error", String(err));
    }
  };

  const handleScrapeAllMissing = async (
    onlyMissing: boolean,
    overrideSettings?: MetadataSettings
  ) => {
    if (!workspacePath || isScrapingAll) return;
    const activeSettings = overrideSettings ?? settings;
    if (overrideSettings) {
      await saveMetadataSettings(overrideSettings);
      setSettings(overrideSettings);
    }
    await runBatchScrape(workspacePath, activeSettings, onlyMissing, false);
  };

  const handleSaveSettings = async (newSettings: MetadataSettings) => {
    await saveMetadataSettings(newSettings);
    setSettings(newSettings);
    showToast("success", "Configurações salvas.");
  };

  const handleSaveControllerConfig = async (newConfig: ControllerConfig) => {
    if (!workspacePath) return;
    try {
      const applied = await api.saveAndApplyControllerConfig(
        workspacePath,
        newConfig
      );
      setControllerConfig(newConfig);
      showToast(
        "success",
        applied.length > 0
          ? `Controles salvos e aplicados em: ${applied.map((c) => c.toUpperCase()).join(", ")}.`
          : "Configuração de controles salva."
      );
    } catch (err) {
      showToast("error", String(err));
    }
  };

  const handleOpenFolder = async (path: string) => {
    try {
      await api.openPathInExplorer(path);
    } catch (err) {
      showToast("error", String(err));
    }
  };

  const allGroupedGames = useMemo(() => groupGameVersions(games), [games]);

  const countsByConsole = useMemo(() => {
    const counts: Record<string, number> = { all: allGroupedGames.length };
    for (const grp of allGroupedGames) {
      const cid = grp.primary.console_id;
      counts[cid] = (counts[cid] ?? 0) + 1;
    }
    return counts;
  }, [allGroupedGames]);

  const favoritesGroupedCount = useMemo(
    () => allGroupedGames.filter((g) => g.anyFavorite).length,
    [allGroupedGames]
  );

  const recentGroups = useMemo(() => {
    return allGroupedGames
      .filter((g) => g.totalPlayCount > 0 || g.totalPlayTimeSeconds > 0)
      .sort((a, b) => {
        const tA = a.latestLastPlayed ? Date.parse(a.latestLastPlayed) || 0 : 0;
        const tB = b.latestLastPlayed ? Date.parse(b.latestLastPlayed) || 0 : 0;
        if (tB !== tA) return tB - tA;
        return b.totalPlayTimeSeconds - a.totalPlayTimeSeconds;
      })
      .slice(0, 4);
  }, [allGroupedGames]);

  const totalLibraryPlayTimeSeconds = useMemo(
    () => games.reduce((sum, g) => sum + (g.play_time_seconds ?? 0), 0),
    [games]
  );

  const selectedGameVersions = useMemo(() => {
    if (!selectedGameId) return [];
    const found = allGroupedGames.find((grp) =>
      grp.versions.some((v) => v.id === selectedGameId)
    );
    return found ? found.versions : [];
  }, [allGroupedGames, selectedGameId]);

  const visibleConsoleTabs = useMemo<ConsoleFilter[]>(() => {
    const installedIds = new Set<string>(["all"]);
    for (const emu of emulators) {
      if (emu.installed) {
        installedIds.add(emu.entry.id);
      }
    }
    const ordered: ConsoleFilter[] = [];
    for (const cid of CONSOLE_ORDER) {
      if (installedIds.has(cid)) {
        ordered.push(cid);
      }
    }
    for (const cid of installedIds) {
      if (!ordered.includes(cid as ConsoleFilter)) {
        ordered.push(cid as ConsoleFilter);
      }
    }
    return ordered;
  }, [emulators]);

  useEffect(() => {
    if (
      selectedConsole !== "all" &&
      !visibleConsoleTabs.includes(selectedConsole)
    ) {
      setSelectedConsole("all");
    }
  }, [selectedConsole, visibleConsoleTabs]);

  const [debouncedSearchQuery, setDebouncedSearchQuery] = useState("");
  useEffect(() => {
    if (searchQuery.trim().length === 0) {
      setDebouncedSearchQuery("");
      return;
    }
    const timer = window.setTimeout(() => {
      setDebouncedSearchQuery(searchQuery);
    }, 120);
    return () => window.clearTimeout(timer);
  }, [searchQuery]);

  const deferredSearchQuery = useDeferredValue(debouncedSearchQuery);

  const emulatorNameById = useMemo(() => {
    const map = new Map<string, string>();
    for (const e of emulators) {
      map.set(e.entry.id, e.entry.name);
    }
    return map;
  }, [emulators]);

  const filteredGames = useMemo(() => {
    const q = deferredSearchQuery.trim().toLowerCase();
    return games.filter((g) => {
      if (selectedConsole !== "all" && g.console_id !== selectedConsole) {
        return false;
      }
      if (onlyFavorites && !g.favorite) {
        return false;
      }
      if (q.length > 0) {
        const emuName = emulatorNameById.get(g.console_id) ?? "";
        const hay = `${g.title} ${g.clean_title} ${g.rom_filename} ${g.genre ?? ""} ${emuName} ${g.console_id}`.toLowerCase();
        return hay.includes(q);
      }
      return true;
    });
  }, [games, selectedConsole, onlyFavorites, deferredSearchQuery, emulatorNameById]);

  const selectedGame = useMemo(
    () => games.find((g) => g.id === selectedGameId) ?? null,
    [games, selectedGameId]
  );

  const addonsGame = useMemo(
    () => games.find((g) => g.id === addonsGameId) ?? null,
    [games, addonsGameId]
  );

  const selectedGameEmulator = useMemo(() => {
    if (!selectedGame) return null;
    return emulators.find((e) => e.entry.id === selectedGame.console_id) ?? null;
  }, [emulators, selectedGame]);

  const addonsGameEmulator = useMemo(() => {
    if (!addonsGame) return null;
    return emulators.find((e) => e.entry.id === addonsGame.console_id) ?? null;
  }, [emulators, addonsGame]);

  const installedEmulatorsCount = useMemo(
    () => emulators.filter((e) => e.installed).length,
    [emulators]
  );

  const activeDownloadCount = useMemo(
    () =>
      Object.values(downloads).filter(
        (d) => d.phase !== "completed" && d.phase !== "error"
      ).length,
    [downloads]
  );

  const missingCoversCount = useMemo(
    () => games.filter((g) => !g.cover_full_path).length,
    [games]
  );

  const missingGenresCount = useMemo(
    () => games.filter((g) => !g.genre).length,
    [games]
  );

  const missingMetadataLabel = useMemo(() => {
    if (missingCoversCount > 0 && missingGenresCount > 0) {
      return `${missingCoversCount} sem capa • ${missingGenresCount} sem gênero`;
    }
    if (missingGenresCount > 0) {
      return `${missingGenresCount} sem gênero`;
    }
    if (missingCoversCount > 0) {
      return `${missingCoversCount} sem capa`;
    }
    return null;
  }, [missingCoversCount, missingGenresCount]);

  const hasOpenOverlay =
    Boolean(selectedGame) ||
    Boolean(addonsGameId) ||
    emulatorsOpen ||
    streamingOpen ||
    raOpen ||
    settingsOpen;

  const { gamepadConnected } = useGamepadNavigation({
    enabled:
      Boolean(workspacePath) &&
      !activeSession &&
      !controlsOpen &&
      controllerConfig.enable_ui_gamepad,
    hasOpenOverlay,
    hasOpenDetailModal: Boolean(selectedGame),
    selectedConsole,
    consoleTabs: visibleConsoleTabs,
    onSelectConsole: setSelectedConsole,
    onCloseActiveOverlay: () => {
      if (addonsGameId) setAddonsGameId(null);
      else if (selectedGameId) setSelectedGameId(null);
      else if (streamingOpen) setStreamingOpen(false);
      else if (emulatorsOpen) setEmulatorsOpen(false);
      else if (settingsOpen) setSettingsOpen(false);
    },
    onPlaySelectedGame: () => {
      if (selectedGame && selectedGameEmulator?.installed) {
        void handleLaunchGame(selectedGame);
      }
    },
    onOpenGameDetails: (gameId) => {
      setSelectedGameId(gameId);
    },
    onToggleFavoriteById: (gameId) => {
      const target = games.find((g) => g.id === gameId);
      if (target) {
        void handleToggleFavorite(target);
      }
    },
    onToggleOnlyFavorites: () => {
      setOnlyFavorites((v) => !v);
    },
  });

  if (booting) {
    return (
      <div className="flex h-screen w-screen flex-col items-center justify-center gap-3 bg-zinc-950 text-zinc-400">
        <Loader2 className="h-7 w-7 animate-spin text-violet-500" />
        <span className="text-xs tracking-wide">Carregando ZeroLauncher...</span>
      </div>
    );
  }

  if (!workspacePath) {
    return (
      <WelcomeScreen
        previousError={workspaceError}
        previousPath={previousInvalidPath}
        onCreateLibrary={handleCreateLibrary}
        onLoadLibrary={handleLoadLibrary}
      />
    );
  }

  if (activeSession) {
    return (
      <EmbeddedGameBar
        session={activeSession}
        phase={sessionPhase}
        statusMessage={sessionStatusMsg}
        onSaveGame={handleSaveEmbeddedGame}
        onLoadGame={handleLoadEmbeddedGame}
        onFocusGame={handleFocusEmbeddedGame}
        onToggleFullscreen={handleToggleEmbeddedFullscreen}
        onDetachGame={handleDetachEmbeddedGame}
        onSaveAndStopGame={handleSaveAndStopEmbeddedGame}
        onStopGameWithoutSaving={handleStopEmbeddedGame}
      />
    );
  }

  return (
    <div className="flex h-screen w-screen overflow-hidden bg-[#0b0c10] text-[#f3f4f6]">
      {/* Left Navigation Sidebar */}
      <Sidebar
        workspacePath={workspacePath}
        selectedConsole={selectedConsole}
        onlyFavorites={onlyFavorites}
        onSelectAll={() => {
          setSelectedConsole("all");
          setOnlyFavorites(false);
        }}
        onSelectFavorites={() => {
          setSelectedConsole("all");
          setOnlyFavorites(true);
        }}
        onSelectConsole={(cid) => {
          setSelectedConsole(cid);
          setOnlyFavorites(false);
        }}
        visibleConsoleTabs={visibleConsoleTabs}
        countsByConsole={countsByConsole}
        favoritesCount={favoritesGroupedCount}
        emulators={emulators}
        raConnected={Boolean(raStatus?.connected)}
        sunshineRunning={Boolean(sunshineStatus?.running)}
        onOpenRetroAchievements={() => setRaOpen(true)}
        onOpenStreaming={() => setStreamingOpen(true)}
        onOpenControls={() => setControlsOpen(true)}
        onOpenSettings={() => setSettingsOpen(true)}
      />

      {/* Right Main Column */}
      <div className="flex min-w-0 flex-1 flex-col overflow-hidden">
        <TopBar
          searchQuery={searchQuery}
          onSearchChange={setSearchQuery}
          searchInputRef={searchInputRef}
          isScanning={isScanning}
          onScanGames={handleScanGames}
          missingMetadataLabel={missingMetadataLabel}
          onOpenEmulators={() => setEmulatorsOpen(true)}
          onlyFavorites={onlyFavorites}
          onToggleOnlyFavorites={() => setOnlyFavorites((v) => !v)}
          installedEmulatorsCount={installedEmulatorsCount}
          totalEmulatorsCount={emulators.length}
          activeDownloadCount={activeDownloadCount}
          viewMode={viewMode}
          onChangeViewMode={handleChangeViewMode}
          density={density}
          onChangeDensity={handleChangeDensity}
          visibleColumns={visibleColumns}
          onToggleColumn={handleToggleColumn}
        />

        {/* Main Scrollable Library Canvas */}
        <main className="flex flex-1 flex-col overflow-y-auto">
          {isScrapingAll && scrapeProgress && (
            <div className="border-b border-[#6d5dfc]/25 bg-[#6d5dfc]/10 px-4 py-2 text-xs text-indigo-200 sm:px-6">
              <div className="mx-auto flex max-w-[1680px] items-center justify-between gap-4">
                <span className="flex items-center gap-2 truncate">
                  <Loader2 className="h-3.5 w-3.5 animate-spin text-[#6d5dfc]" />
                  Buscando capas e metadados ({scrapeProgress.current}/
                  {scrapeProgress.total}):{" "}
                  <strong>{scrapeProgress.game_title}</strong>
                </span>
                <span className="font-mono text-[11px] tabular-nums text-indigo-300">
                  {Math.round(
                    scrapeProgress.total > 0
                      ? (scrapeProgress.current / scrapeProgress.total) * 100
                      : 0
                  )}
                  %
                </span>
              </div>
            </div>
          )}

          {!isScrapingAll &&
            (missingCoversCount > 0 || missingGenresCount > 0) &&
            games.length > 0 && (
              <div className="border-b border-[#242838] bg-[#13151d]/70 px-4 py-2 text-xs text-[#8b92a8] sm:px-6">
                <div className="mx-auto flex max-w-[1680px] items-center justify-between gap-4">
                  <span className="truncate">
                    {[
                      missingCoversCount > 0
                        ? `${missingCoversCount} ${
                            missingCoversCount === 1
                              ? "jogo sem capa"
                              : "jogos sem capa"
                          }`
                        : null,
                      missingGenresCount > 0
                        ? `${missingGenresCount} ${
                            missingGenresCount === 1
                              ? "jogo sem gênero"
                              : "jogos sem gênero"
                          }`
                        : null,
                    ]
                      .filter(Boolean)
                      .join(" • ")}
                    .
                  </span>
                  <button
                    type="button"
                    onClick={() => handleScrapeAllMissing(true)}
                    className="inline-flex shrink-0 items-center gap-1.5 rounded-lg border border-[#6d5dfc]/40 bg-[#6d5dfc]/15 px-3 py-1 text-[11px] font-medium text-indigo-200 transition-colors hover:bg-[#6d5dfc]/25 cursor-pointer"
                  >
                    <Sparkles className="h-3.5 w-3.5 text-[#6d5dfc]" />
                    {missingCoversCount > 0 && missingGenresCount > 0
                      ? "Buscar capas e gêneros na web"
                      : missingGenresCount > 0
                        ? "Buscar gêneros na web"
                        : "Buscar capas em outras fontes"}
                  </button>
                </div>
              </div>
            )}

          {/* Option 2: Continue Playing Rail on main overview */}
          {selectedConsole === "all" &&
            !onlyFavorites &&
            searchQuery.trim().length === 0 && (
              <ContinuePlayingRail
                recentGroups={recentGroups}
                totalLibraryPlayTimeSeconds={totalLibraryPlayTimeSeconds}
                achievementsByGameId={achievementsByGameId}
                coverVersions={coverVersions}
                onQuickPlay={handleLaunchGame}
                onSelectGame={(g) => setSelectedGameId(g.id)}
              />
            )}

          <GameList
            games={filteredGames}
            totalGamesInLibrary={games.length}
            selectedConsole={selectedConsole}
            searchQuery={searchQuery}
            onlyFavorites={onlyFavorites}
            onToggleOnlyFavorites={() => setOnlyFavorites((v) => !v)}
            emulators={emulators}
            achievementsByGameId={achievementsByGameId}
            coverVersions={coverVersions}
            viewMode={viewMode}
            density={density}
            visibleColumns={visibleColumns}
            keyboardNavEnabled={
              !activeSession &&
              !emulatorsOpen &&
              !streamingOpen &&
              !raOpen &&
              !controlsOpen &&
              !settingsOpen &&
              !selectedGameId &&
              !addonsGameId
            }
            gamepadConnected={gamepadConnected}
            onSelectGame={(g) => setSelectedGameId(g.id)}
            onViewAddons={(g) => setAddonsGameId(g.id)}
            onQuickPlay={handleLaunchGame}
            onToggleFavorite={handleToggleFavorite}
            onOpenEmulators={() => setEmulatorsOpen(true)}
            onScanGames={handleScanGames}
            onOpenFolder={handleOpenFolder}
            onClearFilters={() => {
              setSearchQuery("");
              setOnlyFavorites(false);
              setSelectedConsole("all");
            }}
          />
        </main>
      </div>

      {/* Modals & Drawers (lazy-loaded on demand to keep initial JS chunk lean) */}
      <Suspense fallback={null}>
        {selectedGame && (
          <GameDetailModal
            game={selectedGame}
            gameVersions={selectedGameVersions}
            onSelectVersion={(id) => setSelectedGameId(id)}
            workspacePath={workspacePath}
            emulator={selectedGameEmulator}
            coverVersion={coverVersions[selectedGame.id] ?? 0}
            raConnected={Boolean(raStatus?.connected)}
            raHasWebApiKey={Boolean(raStatus?.settings.has_web_api_key)}
            onOpenRetroAchievements={() => {
              setSelectedGameId(null);
              setRaOpen(true);
            }}
            onAchievementSummaryUpdated={(summary) =>
              setAchievementsByGameId((prev) => ({
                ...prev,
                [summary.game_id]: summary,
              }))
            }
            onClose={() => setSelectedGameId(null)}
            onPlay={handleLaunchGame}
            onOpenEmulators={() => setEmulatorsOpen(true)}
            onOpenFolder={handleOpenFolder}
            onViewAddons={(g) => {
              setSelectedGameId(null);
              setAddonsGameId(g.id);
            }}
            onSaveMetadata={handleSaveGameMetadata}
            onFetchOnlineMetadata={handleFetchSingleMetadata}
            onChangeLocalCover={handleChangeLocalCover}
          />
        )}

        {addonsGame && (
          <GameAddonsModal
            game={addonsGame}
            workspacePath={workspacePath}
            emulator={addonsGameEmulator}
            onClose={() => setAddonsGameId(null)}
            onOpenFolder={handleOpenFolder}
            onSyncEmulator={handleReconfigureSaves}
          />
        )}

        {emulatorsOpen && (
          <EmulatorsDrawer
            open={emulatorsOpen}
            onClose={() => setEmulatorsOpen(false)}
            emulators={emulators}
            downloads={downloads}
            releaseChecks={releaseChecks}
            onInstallOrUpdate={handleInstallEmulator}
            onUninstall={handleUninstallEmulator}
            onCheckAllUpdates={handleCheckAllUpdates}
            onReconfigureSaves={handleReconfigureSaves}
            onOpenEmulatorGui={handleOpenEmulatorGui}
            onRefreshStatus={async () => {
              if (workspacePath) {
                await refreshLibraryData(workspacePath, settings);
                showToast("info", "Status dos emuladores e BIOS/keys atualizado.");
              }
            }}
            onOpenFolder={handleOpenFolder}
          />
        )}

        {raOpen && (
          <RetroAchievementsModal
            open={raOpen}
            onClose={() => setRaOpen(false)}
            workspacePath={workspacePath}
            status={raStatus}
            downloads={downloads}
            onInstallEmulator={handleInstallEmulator}
            onOpenEmulators={() => {
              setRaOpen(false);
              setEmulatorsOpen(true);
            }}
            onStatusUpdated={(next, summaries) => {
              setRaStatus(next);
              if (summaries) {
                setAchievementsByGameId(summaries);
              }
            }}
            onNotify={showToast}
          />
        )}

        {streamingOpen && (
          <SunshineModal
            open={streamingOpen}
            onClose={() => setStreamingOpen(false)}
            workspacePath={workspacePath}
            githubToken={settings.github_token}
            status={sunshineStatus}
            onStatusChange={setSunshineStatus}
            onOpenFolder={handleOpenFolder}
            onNotify={showToast}
          />
        )}

        {controlsOpen && (
          <ControlsModal
            open={controlsOpen}
            onClose={() => setControlsOpen(false)}
            workspacePath={workspacePath}
            config={controllerConfig}
            onSaveAndApply={handleSaveControllerConfig}
          />
        )}

        {settingsOpen && (
          <SettingsModal
            open={settingsOpen}
            onClose={() => setSettingsOpen(false)}
            workspacePath={workspacePath}
            settings={settings}
            scrapeProgress={scrapeProgress}
            isScrapingAll={isScrapingAll}
            onSaveSettings={handleSaveSettings}
            onSwitchWorkspace={(mode, newPath) =>
              mode === "create"
                ? handleCreateLibrary(newPath)
                : handleLoadLibrary(newPath)
            }
            onOpenFolder={handleOpenFolder}
            onScrapeAllMissing={handleScrapeAllMissing}
          />
        )}
      </Suspense>

      {/* Toast Notification */}
      {toast && (
        <div
          key={toast.id}
          className="fixed bottom-5 right-5 z-[60] flex max-w-md items-center gap-2.5 rounded-xl border border-zinc-800 bg-zinc-900/95 px-4 py-3 text-xs font-medium text-zinc-100 shadow-2xl shadow-black/70 backdrop-blur-md"
        >
          {toast.kind === "success" && (
            <CheckCircle2 className="h-4 w-4 shrink-0 text-emerald-400" />
          )}
          {toast.kind === "error" && (
            <AlertTriangle className="h-4 w-4 shrink-0 text-red-400" />
          )}
          {toast.kind === "info" && (
            <Info className="h-4 w-4 shrink-0 text-violet-400" />
          )}
          <span className="leading-snug">{toast.text}</span>
        </div>
      )}
    </div>
  );
};

export default App;
