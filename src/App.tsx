import React, { useCallback, useEffect, useMemo, useRef, useState } from "react";
import { listen } from "@tauri-apps/api/event";
import { CheckCircle2, AlertTriangle, Info, Loader2, Sparkles } from "lucide-react";
import { WelcomeScreen } from "@/components/WelcomeScreen";
import { TopBar } from "@/components/TopBar";
import { GameGrid } from "@/components/GameGrid";
import { GameDetailModal } from "@/components/GameDetailModal";
import { EmulatorsDrawer } from "@/components/EmulatorsDrawer";
import { SettingsModal } from "@/components/SettingsModal";
import { ControlsModal } from "@/components/ControlsModal";
import {
  EMBEDDED_TOP_BAR_HEIGHT,
  EmbeddedGameBar,
} from "@/components/EmbeddedGameBar";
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
  type GameEntry,
  type GameSessionEvent,
  type MetadataProgressEvent,
  type MetadataSettings,
  type ReleaseCheckResult,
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
  const [selectedGameId, setSelectedGameId] = useState<string | null>(null);
  const [coverVersion, setCoverVersion] = useState<number>(() => Date.now());

  const [isScanning, setIsScanning] = useState(false);
  const [isScrapingAll, setIsScrapingAll] = useState(false);
  const [emulatorsOpen, setEmulatorsOpen] = useState(false);
  const [controlsOpen, setControlsOpen] = useState(false);
  const [settingsOpen, setSettingsOpen] = useState(false);

  const [downloads, setDownloads] = useState<Record<string, DownloadProgressEvent>>({});
  const [releaseChecks, setReleaseChecks] = useState<Record<string, ReleaseCheckResult>>({});
  const [scrapeProgress, setScrapeProgress] = useState<MetadataProgressEvent | null>(null);
  const [toast, setToast] = useState<ToastMessage | null>(null);

  const [activeSession, setActiveSession] = useState<ActiveGameSession | null>(null);
  const [sessionPhase, setSessionPhase] = useState<"launching" | "embedded">("launching");
  const [sessionStatusMsg, setSessionStatusMsg] = useState<string | null>(null);

  const searchInputRef = useRef<HTMLInputElement | null>(null);
  const toastTimerRef = useRef<number | null>(null);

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
      const [emuList, cachedGames, loadedCtrlCfg] = await Promise.all([
        api.getEmulatorsStatus(wsPath, currentSettings.catalog_url),
        api.getCachedGames(wsPath),
        api.getControllerConfig(wsPath).catch(() => DEFAULT_CONTROLLER_CONFIG),
      ]);
      setEmulators(emuList);
      setGames(cachedGames);
      setControllerConfig(loadedCtrlCfg);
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
        setCoverVersion(Date.now());
        if (!silent) {
          const withCovers = updated.filter((g) => !!g.cover_full_path).length;
          showToast(
            "success",
            `Busca de capas concluída (${withCovers}/${updated.length} jogos com capa).`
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

        if (savedPath) {
          const status = await api.validateWorkspace(savedPath);
          if (cancelled) return;
          if (status.valid) {
            setWorkspacePath(savedPath);
            const cachedGames = await refreshLibraryData(savedPath, loadedSettings);
            if (
              !cancelled &&
              cachedGames.length > 0 &&
              cachedGames.some((g) => !g.cover_full_path)
            ) {
              void runBatchScrape(savedPath, loadedSettings, true, false);
            }
          } else {
            setPreviousInvalidPath(savedPath);
            setWorkspaceError(
              status.error || "A pasta da biblioteca anterior não foi encontrada."
            );
          }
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
  }, [refreshLibraryData, runBatchScrape]);

  // Subscribe to Tauri real-time download & metadata scraping events
  useEffect(() => {
    const unlistenDownload = listen<DownloadProgressEvent>(
      "emulator-download-progress",
      (event) => {
        const payload = event.payload;
        setDownloads((prev) => ({ ...prev, [payload.emulator_id]: payload }));
      }
    );

    const unlistenScrape = listen<MetadataProgressEvent>(
      "metadata-scrape-progress",
      (event) => {
        const payload = event.payload;
        setScrapeProgress(payload);
        if (payload.updated_game) {
          const updatedGame = payload.updated_game;
          setGames((prev) =>
            prev.map((g) => (g.id === updatedGame.id ? updatedGame : g))
          );
        }
      }
    );

    const unlistenSession = listen<GameSessionEvent>(
      "game-session-event",
      (event) => {
        const payload = event.payload;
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
          // "ended" | "detached" | "fallback"
          setActiveSession(null);
          setSessionPhase("launching");
          setSessionStatusMsg(null);
          if (payload.message) {
            showToast("info", payload.message);
          }
        }
      }
    );

    return () => {
      unlistenDownload.then((fn) => fn());
      unlistenScrape.then((fn) => fn());
      unlistenSession.then((fn) => fn());
    };
  }, [showToast]);

  // Global keyboard shortcuts: `/` focuses search
  useEffect(() => {
    const onKeyDown = (e: KeyboardEvent) => {
      if (
        e.key === "/" &&
        !emulatorsOpen &&
        !settingsOpen &&
        !selectedGameId &&
        document.activeElement?.tagName !== "INPUT" &&
        document.activeElement?.tagName !== "TEXTAREA"
      ) {
        e.preventDefault();
        searchInputRef.current?.focus();
      }
    };
    window.addEventListener("keydown", onKeyDown);
    return () => window.removeEventListener("keydown", onKeyDown);
  }, [emulatorsOpen, settingsOpen, selectedGameId]);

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
        `Redirecionamento portátil de saves reaplicado para ${emulatorId.toUpperCase()}.`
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
      setCoverVersion(Date.now());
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
      setCoverVersion(Date.now());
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

  const countsByConsole = useMemo(() => {
    const counts: Record<string, number> = { all: games.length };
    for (const g of games) {
      counts[g.console_id] = (counts[g.console_id] ?? 0) + 1;
    }
    return counts;
  }, [games]);

  const filteredGames = useMemo(() => {
    const q = searchQuery.trim().toLowerCase();
    return games
      .filter((g) => {
        if (selectedConsole !== "all" && g.console_id !== selectedConsole) {
          return false;
        }
        if (q.length > 0) {
          return (
            g.title.toLowerCase().includes(q) ||
            g.clean_title.toLowerCase().includes(q) ||
            g.rom_filename.toLowerCase().includes(q)
          );
        }
        return true;
      })
      .sort((a, b) => {
        if (a.favorite !== b.favorite) return a.favorite ? -1 : 1;
        return a.title.localeCompare(b.title);
      });
  }, [games, selectedConsole, searchQuery]);

  const selectedGame = useMemo(
    () => games.find((g) => g.id === selectedGameId) ?? null,
    [games, selectedGameId]
  );

  const selectedGameEmulator = useMemo(() => {
    if (!selectedGame) return null;
    return emulators.find((e) => e.entry.id === selectedGame.console_id) ?? null;
  }, [emulators, selectedGame]);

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

  useGamepadNavigation({
    enabled:
      Boolean(workspacePath) &&
      !activeSession &&
      !emulatorsOpen &&
      !controlsOpen &&
      !settingsOpen &&
      controllerConfig.enable_ui_gamepad,
    hasOpenDetailModal: Boolean(selectedGame),
    selectedConsole,
    onSelectConsole: setSelectedConsole,
    onCloseDetailModal: () => setSelectedGameId(null),
    onPlaySelectedGame: () => {
      if (selectedGame && selectedGameEmulator?.installed) {
        void handleLaunchGame(selectedGame);
      }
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
    <div className="flex h-screen w-screen flex-col overflow-hidden bg-zinc-950 text-zinc-100">
      <TopBar
        workspacePath={workspacePath}
        selectedConsole={selectedConsole}
        onSelectConsole={setSelectedConsole}
        countsByConsole={countsByConsole}
        searchQuery={searchQuery}
        onSearchChange={setSearchQuery}
        searchInputRef={searchInputRef}
        isScanning={isScanning}
        onScanGames={handleScanGames}
        onOpenEmulators={() => setEmulatorsOpen(true)}
        onOpenControls={() => setControlsOpen(true)}
        onOpenSettings={() => setSettingsOpen(true)}
        installedEmulatorsCount={installedEmulatorsCount}
        activeDownloadCount={activeDownloadCount}
      />

      {/* Main Scrollable Library Canvas */}
      <main className="flex flex-1 flex-col overflow-y-auto">
        {isScrapingAll && scrapeProgress && (
          <div className="border-b border-violet-500/20 bg-violet-950/30 px-5 py-2 text-xs text-violet-200">
            <div className="mx-auto flex max-w-[1680px] items-center justify-between gap-4">
              <span className="flex items-center gap-2 truncate">
                <Loader2 className="h-3.5 w-3.5 animate-spin text-violet-400" />
                Buscando capas e metadados ({scrapeProgress.current}/
                {scrapeProgress.total}):{" "}
                <strong>{scrapeProgress.game_title}</strong>
              </span>
              <span className="font-mono text-[11px] text-violet-300">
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

        {!isScrapingAll && missingCoversCount > 0 && games.length > 0 && (
          <div className="border-b border-zinc-800/80 bg-zinc-900/40 px-5 py-2 text-xs text-zinc-300">
            <div className="mx-auto flex max-w-[1680px] items-center justify-between gap-4">
              <span className="truncate">
                {missingCoversCount}{" "}
                {missingCoversCount === 1
                  ? "jogo ainda está sem capa"
                  : "jogos ainda estão sem capa"}
                .
              </span>
              <button
                type="button"
                onClick={() => handleScrapeAllMissing(true)}
                className="inline-flex shrink-0 items-center gap-1.5 rounded-lg border border-violet-500/40 bg-violet-500/15 px-3 py-1 text-[11px] font-medium text-violet-200 transition-colors hover:bg-violet-500/25 cursor-pointer"
              >
                <Sparkles className="h-3.5 w-3.5 text-violet-300" />
                Buscar capas em outras fontes
              </button>
            </div>
          </div>
        )}

        <GameGrid
          games={filteredGames}
          totalGamesInLibrary={games.length}
          selectedConsole={selectedConsole}
          searchQuery={searchQuery}
          emulators={emulators}
          coverVersion={coverVersion}
          onSelectGame={(g) => setSelectedGameId(g.id)}
          onQuickPlay={handleLaunchGame}
          onOpenEmulators={() => setEmulatorsOpen(true)}
          onScanGames={handleScanGames}
          onOpenFolder={handleOpenFolder}
          onClearFilters={() => {
            setSearchQuery("");
            setSelectedConsole("all");
          }}
        />
      </main>

      {/* Modals & Drawers */}
      <GameDetailModal
        game={selectedGame}
        workspacePath={workspacePath}
        emulatorInstalled={selectedGameEmulator?.installed ?? false}
        emulatorName={selectedGameEmulator?.entry.name ?? "Emulador"}
        coverVersion={coverVersion}
        onClose={() => setSelectedGameId(null)}
        onPlay={handleLaunchGame}
        onOpenEmulators={() => setEmulatorsOpen(true)}
        onOpenFolder={handleOpenFolder}
        onSaveMetadata={handleSaveGameMetadata}
        onFetchOnlineMetadata={handleFetchSingleMetadata}
        onChangeLocalCover={handleChangeLocalCover}
      />

      <EmulatorsDrawer
        open={emulatorsOpen}
        onClose={() => setEmulatorsOpen(false)}
        emulators={emulators}
        downloads={downloads}
        releaseChecks={releaseChecks}
        onInstallOrUpdate={handleInstallEmulator}
        onCheckAllUpdates={handleCheckAllUpdates}
        onReconfigureSaves={handleReconfigureSaves}
        onOpenFolder={handleOpenFolder}
      />

      <ControlsModal
        open={controlsOpen}
        onClose={() => setControlsOpen(false)}
        workspacePath={workspacePath}
        config={controllerConfig}
        onSaveAndApply={handleSaveControllerConfig}
      />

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
