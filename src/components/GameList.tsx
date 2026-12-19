import React, { useEffect, useMemo, useRef, useState } from "react";
import {
  Cpu,
  MoreHorizontal,
  Play,
  RefreshCw,
  SearchX,
  Star,
  Trophy,
} from "lucide-react";
import { Button } from "@/components/ui/button";
import { getConsoleMeta } from "@/components/ConsoleIcon";
import { GameGridView, PLATFORM_THUMB_GRADIENTS } from "@/components/GameGridView";
import { GameRowMenu, type OpenMenuState } from "@/components/GameRowMenu";
import { useI18n } from "@/i18n";
import { getCoverImageUrl } from "@/services/api";
import {
  formatActivitySummary,
  groupGameVersions,
  pickGroupAchievementSummary,
  type GroupedGameEntry,
} from "@/lib/gameGrouping";
import {
  cn,
  formatBytes,
  getGameInitials,
  parseRomFilenameMeta,
} from "@/lib/utils";
import type {
  ListDensity,
  ViewMode,
  VisibleColumnsMap,
} from "@/components/TopBar";
import type {
  ConsoleFilter,
  EmulatorStatus,
  GameAchievementsSummary,
  GameEntry,
} from "@/types";

export type SortColumn =
  | "title"
  | "console_id"
  | "genre"
  | "achievements"
  | "activity"
  | "file_size_bytes";

export type SortDirection = "asc" | "desc";

interface GameListProps {
  games: GameEntry[];
  totalGamesInLibrary: number;
  selectedConsole: ConsoleFilter;
  searchQuery: string;
  onlyFavorites: boolean;
  onToggleOnlyFavorites: () => void;
  emulators: EmulatorStatus[];
  achievementsByGameId?: Record<string, GameAchievementsSummary>;
  coverVersions: Record<string, number>;
  viewMode?: ViewMode;
  density: ListDensity;
  visibleColumns: VisibleColumnsMap;
  keyboardNavEnabled: boolean;
  gamepadConnected?: boolean;
  onSelectGame: (game: GameEntry) => void;
  onViewAddons: (game: GameEntry) => void;
  onQuickPlay: (game: GameEntry) => void;
  onToggleFavorite: (game: GameEntry) => void;
  onOpenEmulators: () => void;
  onScanGames: () => void;
  onOpenFolder: (path: string) => void;
  onClearFilters: () => void;
}

const PLATFORM_BADGE_STYLES: Record<string, string> = {
  switch: "bg-rose-500/15 text-rose-300 border-rose-500/30",
  switch_eden: "bg-rose-500/15 text-rose-300 border-rose-500/30",
  snes: "bg-violet-500/15 text-violet-300 border-violet-500/30",
  nes: "bg-red-500/15 text-red-300 border-red-500/30",
  gba: "bg-fuchsia-500/15 text-fuchsia-300 border-fuchsia-500/30",
  n64: "bg-amber-500/15 text-amber-300 border-amber-500/30",
  wiiu: "bg-cyan-500/15 text-cyan-300 border-cyan-500/30",
  nds: "bg-slate-500/20 text-slate-200 border-slate-500/30",
  "3ds": "bg-pink-500/15 text-pink-300 border-pink-500/30",
  ps1: "bg-slate-500/20 text-slate-300 border-slate-500/30",
  ps2: "bg-blue-500/15 text-blue-300 border-blue-500/30",
  ps3: "bg-blue-600/15 text-blue-200 border-blue-500/30",
  ps4: "bg-sky-500/15 text-sky-200 border-sky-500/30",
  psp: "bg-teal-500/15 text-teal-300 border-teal-500/30",
  psvita: "bg-sky-500/15 text-sky-300 border-sky-500/30",
  gamecube: "bg-indigo-500/15 text-indigo-300 border-indigo-500/30",
  megadrive: "bg-zinc-500/20 text-zinc-200 border-zinc-500/30",
  dreamcast: "bg-orange-500/15 text-orange-300 border-orange-500/30",
  xbox: "bg-emerald-500/15 text-emerald-300 border-emerald-500/30",
  xbox360: "bg-lime-500/15 text-lime-300 border-lime-500/30",
};

const VIRTUALIZE_THRESHOLD = 100;
const VIRTUALIZE_OVERSCAN = 10;

const GameListComponent: React.FC<GameListProps> = ({
  games,
  totalGamesInLibrary,
  selectedConsole,
  searchQuery,
  onlyFavorites,
  emulators,
  achievementsByGameId = {},
  coverVersions,
  viewMode = "list",
  density,
  visibleColumns,
  keyboardNavEnabled,
  gamepadConnected = false,
  onSelectGame,
  onViewAddons,
  onQuickPlay,
  onToggleFavorite,
  onOpenEmulators,
  onScanGames,
  onOpenFolder,
  onClearFilters,
}) => {
  const { t } = useI18n();
  const [failedCovers, setFailedCovers] = useState<Record<string, true>>({});
  const [sortBy, setSortBy] = useState<SortColumn>("title");
  const [sortDir, setSortDir] = useState<SortDirection>("asc");
  const [selectedIndex, setSelectedIndex] = useState(0);
  const [openMenu, setOpenMenu] = useState<OpenMenuState | null>(null);
  const tbodyRef = useRef<HTMLTableSectionElement | null>(null);
  const menuRef = useRef<HTMLDivElement | null>(null);
  const [visibleRange, setVisibleRange] = useState<{ start: number; end: number }>({
    start: 0,
    end: 60,
  });

  const installedCount = emulators.filter((e) => e.installed).length;

  const emulatorById = useMemo(() => {
    const map: Record<string, EmulatorStatus> = {};
    for (const emu of emulators) {
      map[emu.entry.id] = emu;
    }
    return map;
  }, [emulators]);

  useEffect(() => {
    setFailedCovers((prev) => {
      const keys = Object.keys(prev);
      if (keys.length === 0) return prev;
      let changed = false;
      const next: Record<string, true> = {};
      for (const id of keys) {
        if (coverVersions[id] !== undefined) {
          changed = true;
        } else {
          next[id] = true;
        }
      }
      return changed ? next : prev;
    });
  }, [coverVersions]);

  // Close row actions menu on outside click, Escape, or scroll
  useEffect(() => {
    if (!openMenu) return;
    const handlePointerDown = (e: MouseEvent) => {
      const target = e.target as HTMLElement | null;
      if (
        menuRef.current?.contains(target) ||
        target?.closest("[data-row-menu-trigger='true']")
      ) {
        return;
      }
      setOpenMenu(null);
    };
    const handleKey = (e: KeyboardEvent) => {
      if (e.key === "Escape") setOpenMenu(null);
    };
    const handleScroll = () => setOpenMenu(null);

    document.addEventListener("mousedown", handlePointerDown);
    document.addEventListener("keydown", handleKey);
    window.addEventListener("scroll", handleScroll, true);
    window.addEventListener("resize", handleScroll);
    return () => {
      document.removeEventListener("mousedown", handlePointerDown);
      document.removeEventListener("keydown", handleKey);
      window.removeEventListener("scroll", handleScroll, true);
      window.removeEventListener("resize", handleScroll);
    };
  }, [openMenu]);

  const handleToggleRowMenu = (
    e: React.MouseEvent<HTMLButtonElement>,
    group: GroupedGameEntry
  ) => {
    e.stopPropagation();
    if (openMenu?.group.primary.id === group.primary.id) {
      setOpenMenu(null);
      return;
    }
    const rect = e.currentTarget.getBoundingClientRect();
    const spaceBelow = window.innerHeight - rect.bottom;
    const openUpward = spaceBelow < 320 && rect.top > spaceBelow;
    setOpenMenu({
      group,
      top: rect.bottom + 6,
      bottom: window.innerHeight - rect.top + 6,
      right: Math.max(12, window.innerWidth - rect.right),
      openUpward,
    });
  };

  // Group duplicate ROM revisions into logical games (`2 versões`, etc.)
  const groupedGames = useMemo(() => groupGameVersions(games), [games]);

  const sortedGroups = useMemo(() => {
    const list = [...groupedGames];
    list.sort((ga, gb) => {
      const a = ga.primary;
      const b = gb.primary;
      let cmp = 0;
      switch (sortBy) {
        case "title":
          cmp = a.title.localeCompare(b.title, "pt-BR", { sensitivity: "base" });
          break;
        case "console_id": {
          const labelA = getConsoleMeta(a.console_id).label;
          const labelB = getConsoleMeta(b.console_id).label;
          cmp = labelA.localeCompare(labelB, "pt-BR", { sensitivity: "base" });
          if (cmp === 0) {
            cmp = a.title.localeCompare(b.title, "pt-BR", { sensitivity: "base" });
          }
          break;
        }
        case "genre": {
          const gA = a.genre ?? "";
          const gB = b.genre ?? "";
          cmp = gA.localeCompare(gB, "pt-BR", { sensitivity: "base" });
          if (cmp === 0) {
            cmp = a.title.localeCompare(b.title, "pt-BR", { sensitivity: "base" });
          }
          break;
        }
        case "achievements": {
          const aSum = pickGroupAchievementSummary(ga, achievementsByGameId);
          const bSum = pickGroupAchievementSummary(gb, achievementsByGameId);
          const pA = aSum ? aSum.completion_pct : -1;
          const pB = bSum ? bSum.completion_pct : -1;
          cmp = pA - pB;
          if (cmp === 0) {
            cmp = (aSum?.unlocked_count ?? 0) - (bSum?.unlocked_count ?? 0);
          }
          break;
        }
        case "activity": {
          const tA = ga.latestLastPlayed ? Date.parse(ga.latestLastPlayed) || 0 : 0;
          const tB = gb.latestLastPlayed ? Date.parse(gb.latestLastPlayed) || 0 : 0;
          cmp = tA - tB;
          if (cmp === 0) {
            cmp = ga.totalPlayTimeSeconds - gb.totalPlayTimeSeconds;
          }
          if (cmp === 0) {
            cmp = ga.totalPlayCount - gb.totalPlayCount;
          }
          break;
        }
        case "file_size_bytes":
          cmp = a.file_size_bytes - b.file_size_bytes;
          break;
      }
      return sortDir === "asc" ? cmp : -cmp;
    });
    return list;
  }, [groupedGames, sortBy, sortDir, achievementsByGameId]);

  const isVirtualized =
    viewMode === "list" && sortedGroups.length > VIRTUALIZE_THRESHOLD;
  const estimatedRowHeight = density === "compact" ? 52 : 66;

  // Lightweight windowing for large libraries (>100 games) in List mode
  useEffect(() => {
    if (!isVirtualized) {
      setVisibleRange({ start: 0, end: sortedGroups.length });
      return;
    }
    const tbody = tbodyRef.current;
    const scroller = tbody?.closest("main") ?? null;
    if (!tbody || !scroller) {
      setVisibleRange({
        start: 0,
        end: Math.min(sortedGroups.length, 60),
      });
      return;
    }

    let rafId: number | null = null;
    const updateRange = () => {
      rafId = null;
      const scrollerRect = scroller.getBoundingClientRect();
      const tbodyRect = tbody.getBoundingClientRect();
      const offsetIntoTable = Math.max(0, scrollerRect.top - tbodyRect.top);
      const viewportH = scroller.clientHeight || window.innerHeight;
      const start = Math.max(
        0,
        Math.floor(offsetIntoTable / estimatedRowHeight) - VIRTUALIZE_OVERSCAN
      );
      const visibleCount =
        Math.ceil(viewportH / estimatedRowHeight) + VIRTUALIZE_OVERSCAN * 2;
      const end = Math.min(sortedGroups.length, start + visibleCount);
      setVisibleRange((prev) =>
        prev.start === start && prev.end === end ? prev : { start, end }
      );
    };

    const scheduleUpdate = () => {
      if (rafId === null) {
        rafId = window.requestAnimationFrame(updateRange);
      }
    };

    updateRange();
    scroller.addEventListener("scroll", scheduleUpdate, { passive: true });
    window.addEventListener("resize", scheduleUpdate, { passive: true });
    return () => {
      scroller.removeEventListener("scroll", scheduleUpdate);
      window.removeEventListener("resize", scheduleUpdate);
      if (rafId !== null) window.cancelAnimationFrame(rafId);
    };
  }, [isVirtualized, sortedGroups.length, estimatedRowHeight]);

  const effectiveStart = isVirtualized
    ? Math.min(visibleRange.start, sortedGroups.length)
    : 0;
  const effectiveEnd = isVirtualized
    ? Math.min(visibleRange.end, sortedGroups.length)
    : sortedGroups.length;
  const renderedGroups = isVirtualized
    ? sortedGroups.slice(effectiveStart, effectiveEnd)
    : sortedGroups;
  const topSpacerHeight = isVirtualized
    ? effectiveStart * estimatedRowHeight
    : 0;
  const bottomSpacerHeight = isVirtualized
    ? Math.max(0, sortedGroups.length - effectiveEnd) * estimatedRowHeight
    : 0;
  const totalColumnCount =
    4 +
    (visibleColumns.genre ? 1 : 0) +
    (visibleColumns.achievements ? 1 : 0) +
    (visibleColumns.activity ? 1 : 0) +
    (visibleColumns.size ? 1 : 0);

  const romMetaById = useMemo(() => {
    const map: Record<string, ReturnType<typeof parseRomFilenameMeta>> = {};
    for (const group of renderedGroups) {
      map[group.primary.id] = parseRomFilenameMeta(group.primary.rom_filename);
    }
    return map;
  }, [renderedGroups]);

  // Reset or clamp selection when list changes
  useEffect(() => {
    setSelectedIndex((prev) => {
      if (sortedGroups.length === 0) return 0;
      return Math.min(prev, sortedGroups.length - 1);
    });
  }, [sortedGroups.length, selectedConsole, searchQuery, onlyFavorites]);

  // Keyboard navigation: ArrowUp / ArrowDown / Enter
  useEffect(() => {
    if (!keyboardNavEnabled || sortedGroups.length === 0) return;

    const handleKeyDown = (e: KeyboardEvent) => {
      const activeTag = document.activeElement?.tagName;
      if (
        activeTag === "INPUT" ||
        activeTag === "TEXTAREA" ||
        activeTag === "SELECT"
      ) {
        return;
      }

      const scrollToRowIndex = (next: number) => {
        requestAnimationFrame(() => {
          const row = tbodyRef.current?.querySelector<HTMLElement>(
            `tr[data-index="${next}"]`
          );
          if (row) {
            row.scrollIntoView({ block: "nearest", behavior: "smooth" });
          } else if (isVirtualized) {
            const scroller = tbodyRef.current?.closest("main");
            if (scroller) {
              const targetTop = Math.max(
                0,
                next * estimatedRowHeight - scroller.clientHeight / 3
              );
              scroller.scrollTo({ top: targetTop, behavior: "auto" });
            }
          }
        });
      };

      if (e.key === "ArrowDown") {
        e.preventDefault();
        setSelectedIndex((prev) => {
          const next = (prev + 1) % sortedGroups.length;
          scrollToRowIndex(next);
          return next;
        });
      } else if (e.key === "ArrowUp") {
        e.preventDefault();
        setSelectedIndex((prev) => {
          const next = (prev - 1 + sortedGroups.length) % sortedGroups.length;
          scrollToRowIndex(next);
          return next;
        });
      } else if (e.key === "Enter") {
        if (activeTag === "BUTTON") return;
        const current = sortedGroups[selectedIndex];
        if (current) {
          e.preventDefault();
          onQuickPlay(current.primary);
        }
      }
    };

    window.addEventListener("keydown", handleKeyDown);
    return () => window.removeEventListener("keydown", handleKeyDown);
  }, [
    keyboardNavEnabled,
    sortedGroups,
    selectedIndex,
    onQuickPlay,
    isVirtualized,
    estimatedRowHeight,
  ]);

  const handleSort = (col: SortColumn) => {
    if (sortBy === col) {
      setSortDir((d) => (d === "asc" ? "desc" : "asc"));
    } else {
      setSortBy(col);
      setSortDir(
        col === "title" || col === "console_id" || col === "genre"
          ? "asc"
          : "desc"
      );
    }
  };

  const renderSortIndicator = (col: SortColumn) => {
    if (sortBy === col) {
      return (
        <span className="text-[#6d5dfc]">{sortDir === "asc" ? "▲" : "▼"}</span>
      );
    }
    return <span className="opacity-30">⇅</span>;
  };

  const activeEmu =
    selectedConsole !== "all"
      ? emulators.find((e) => e.entry.id === selectedConsole)
      : undefined;

  // Empty library state
  if (totalGamesInLibrary === 0) {
    return (
      <div className="flex flex-1 flex-col items-center justify-center px-6 py-20 text-center">
        <div className="mb-5 flex h-16 w-16 items-center justify-center rounded-2xl border border-[#242838] bg-[#13151d]">
          <Cpu className="h-8 w-8 text-[#6d5dfc]" />
        </div>
        <h2 className="text-xl font-bold text-[#f3f4f6]">
          Sua biblioteca está pronta!
        </h2>
        <p className="mt-2 max-w-md text-sm leading-relaxed text-[#8b92a8]">
          {installedCount === 0
            ? "Instale um ou mais emuladores no Gerenciador (1 clique) para criar automaticamente as pastas de jogos e saves, coloque suas ROMs lá e escaneie."
            : "Coloque suas ROMs nas pastas <console>/games/ da biblioteca e clique em Escanear para indexar e baixar as capas automaticamente."}
        </p>
        <div className="mt-6 flex flex-wrap items-center justify-center gap-3">
          <Button
            onClick={onOpenEmulators}
            size="lg"
            className="bg-[#6d5dfc] text-white hover:bg-[#5b4be3]"
          >
            <Cpu className="h-4 w-4" />
            Abrir Gerenciador de Emuladores
          </Button>
          <Button onClick={onScanGames} variant="secondary" size="lg">
            <RefreshCw className="h-4 w-4" />
            Escanear Jogos
          </Button>
        </div>
      </div>
    );
  }

  const isCompact = density === "compact";
  const rowPad = isCompact ? "py-2" : "py-3";
  const thumbSize = isCompact ? "h-8 w-8" : "h-10 w-10";

  const headingLabel = onlyFavorites
    ? "Favoritos"
    : selectedConsole === "all"
      ? "Todos os jogos"
      : getConsoleMeta(selectedConsole).fullName;

  return (
    <div className="mx-auto flex w-full max-w-[1680px] flex-1 flex-col gap-3 px-4 py-4 sm:px-6">
      {/* Main Library Container */}
      <div className="flex flex-1 flex-col overflow-hidden rounded-2xl border border-[#242838] bg-[#13151d] shadow-xl shadow-black/30">
        {/* Container Header Bar */}
        <div className="flex flex-wrap items-center justify-between gap-2 border-b border-[#242838]/80 px-4 py-3 text-xs">
          <div className="flex items-center gap-2">
            <span className="font-semibold text-[#f3f4f6]">{headingLabel}</span>
            <span className="text-[#4b5563]">•</span>
            <span className="text-[#8b92a8] tabular-nums">
              {sortedGroups.length}{" "}
              {sortedGroups.length === 1 ? "jogo exibido" : "jogos exibidos"}
              {games.length > sortedGroups.length && (
                <span className="ml-1 text-[#6b7280]">
                  ({games.length} ROMs agrupadas)
                </span>
              )}
            </span>
          </div>

          {viewMode === "grid" && (
            <div className="flex items-center gap-2 text-[11px] text-[#8b92a8]">
              <span>Ordenar:</span>
              {(
                [
                  { id: "title", label: "Nome" },
                  { id: "activity", label: "Atividade" },
                  { id: "achievements", label: "Conquistas" },
                  { id: "file_size_bytes", label: "Tamanho" },
                ] as { id: SortColumn; label: string }[]
              ).map((opt) => (
                <button
                  key={opt.id}
                  type="button"
                  onClick={() => handleSort(opt.id)}
                  className={cn(
                    "rounded-md px-2 py-0.5 transition-colors cursor-pointer",
                    sortBy === opt.id
                      ? "bg-[#6d5dfc]/20 text-indigo-200 font-semibold"
                      : "hover:bg-[#1a1d28] hover:text-[#f3f4f6]"
                  )}
                >
                  {opt.label}{" "}
                  {sortBy === opt.id && (sortDir === "asc" ? "▲" : "▼")}
                </button>
              ))}
            </div>
          )}
        </div>

        {sortedGroups.length > 0 ? (
          viewMode === "grid" ? (
            <GameGridView
              groups={sortedGroups}
              selectedIndex={selectedIndex}
              emulatorById={emulatorById}
              achievementsByGameId={achievementsByGameId}
              coverVersions={coverVersions}
              failedCovers={failedCovers}
              onCoverError={(gameId) =>
                setFailedCovers((prev) => ({ ...prev, [gameId]: true }))
              }
              onSelectIndex={setSelectedIndex}
              onSelectGame={onSelectGame}
              onQuickPlay={onQuickPlay}
              onToggleFavorite={onToggleFavorite}
              onOpenEmulators={onOpenEmulators}
            />
          ) : (
            /* Refined Table View (Unified Platform+Emulator & Activity columns + Version Badges) */
            <div className="flex-1 overflow-x-auto">
              <table className="w-full min-w-[760px] border-collapse text-left">
                <thead className="sticky top-0 z-20 select-none border-b border-[#242838] bg-[#13151d]/95 text-[11px] font-semibold uppercase tracking-wider text-[#8b92a8] backdrop-blur">
                  <tr>
                    <th
                      className="w-10 py-3 pl-4 pr-1 text-center"
                      title="Favorito"
                    >
                      ★
                    </th>
                    <th
                      onClick={() => handleSort("title")}
                      className="cursor-pointer px-3 py-3 transition-colors hover:text-[#f3f4f6]"
                    >
                      <div className="inline-flex items-center gap-1">
                        <span>{t("list.colGame")}</span>
                        {renderSortIndicator("title")}
                      </div>
                    </th>
                    <th
                      onClick={() => handleSort("console_id")}
                      className="cursor-pointer px-3 py-3 transition-colors hover:text-[#f3f4f6]"
                    >
                      <div className="inline-flex items-center gap-1">
                        <span>{t("list.colPlatform")}</span>
                        {renderSortIndicator("console_id")}
                      </div>
                    </th>
                    {visibleColumns.genre && (
                      <th
                        onClick={() => handleSort("genre")}
                        className="cursor-pointer px-3 py-3 transition-colors hover:text-[#f3f4f6]"
                      >
                        <div className="inline-flex items-center gap-1">
                          <span>{t("list.colGenre")}</span>
                          {renderSortIndicator("genre")}
                        </div>
                      </th>
                    )}
                    {visibleColumns.achievements && (
                      <th
                        onClick={() => handleSort("achievements")}
                        className="cursor-pointer whitespace-nowrap px-3 py-3 transition-colors hover:text-[#f3f4f6]"
                      >
                        <div className="inline-flex items-center gap-1">
                          <span>{t("list.colAchievements")}</span>
                          {renderSortIndicator("achievements")}
                        </div>
                      </th>
                    )}
                    {visibleColumns.activity && (
                      <th
                        onClick={() => handleSort("activity")}
                        className="cursor-pointer whitespace-nowrap px-3 py-3 transition-colors hover:text-[#f3f4f6]"
                      >
                        <div className="inline-flex items-center gap-1">
                          <span>{t("list.colActivity")}</span>
                          {renderSortIndicator("activity")}
                        </div>
                      </th>
                    )}
                    {visibleColumns.size && (
                      <th
                        onClick={() => handleSort("file_size_bytes")}
                        className="cursor-pointer px-3 py-3 text-right transition-colors hover:text-[#f3f4f6]"
                      >
                        <div className="inline-flex items-center justify-end gap-1">
                          <span>{t("list.colSize")}</span>
                          {renderSortIndicator("file_size_bytes")}
                        </div>
                      </th>
                    )}
                    <th className="w-36 py-3 pl-3 pr-4 text-right">
                      {t("list.colActions")}
                    </th>
                  </tr>
                </thead>

                <tbody
                  ref={tbodyRef}
                  className="divide-y divide-[#242838]/60 text-sm"
                >
                  {topSpacerHeight > 0 && (
                    <tr aria-hidden="true">
                      <td
                        colSpan={totalColumnCount}
                        style={{
                          height: topSpacerHeight,
                          padding: 0,
                          border: 0,
                        }}
                      />
                    </tr>
                  )}
                  {renderedGroups.map((group, sliceIdx) => {
                    const idx = effectiveStart + sliceIdx;
                    const game = group.primary;
                    const isSelected = idx === selectedIndex;
                    const meta = getConsoleMeta(game.console_id);
                    const coverSrc = getCoverImageUrl(
                      game.cover_full_path,
                      coverVersions[game.id]
                    );
                    const showCover =
                      Boolean(coverSrc) && !failedCovers[game.id];
                    const romMeta = romMetaById[game.id];
                    const subtitleParts = [
                      romMeta?.format,
                      romMeta?.version ?? game.release_year,
                      romMeta?.region,
                    ].filter(Boolean);

                    const emu = emulatorById[game.console_id];
                    const emuName = emu?.entry.name ?? meta.label;
                    const emuInstalled = emu?.installed ?? false;
                    const needsSystemFiles =
                      emuInstalled &&
                      ((emu?.entry.requires_bios &&
                        emu.entry.id !== "nds" &&
                        !emu.bios_ready) ||
                        (Boolean(emu?.firmware_dir) && !emu?.firmware_ready));

                    const dotColor = !emuInstalled
                      ? "bg-zinc-500"
                      : needsSystemFiles
                        ? "bg-amber-400 shadow-[0_0_6px_rgba(251,191,36,0.6)]"
                        : "bg-emerald-400 shadow-[0_0_6px_rgba(52,211,153,0.6)]";

                    const dotTitle = !emuInstalled
                      ? `${emuName} não instalado`
                      : needsSystemFiles
                        ? "Requer BIOS / keys / firmware"
                        : `${emuName} pronto`;

                    const badgeStyle =
                      PLATFORM_BADGE_STYLES[game.console_id] ??
                      "bg-[#1a1d28] text-[#8b92a8] border-[#242838]";

                    const [gradFrom, gradTo] =
                      PLATFORM_THUMB_GRADIENTS[game.console_id] ?? [
                        "#6d5dfc",
                        "#1e1b4b",
                      ];

                    const ach = pickGroupAchievementSummary(
                      group,
                      achievementsByGameId
                    );
                    const isLocalTrophy = ach?.provider === "local_trophy";
                    const activityLabel = formatActivitySummary(
                      group.totalPlayCount,
                      group.totalPlayTimeSeconds,
                      group.latestLastPlayed
                    );
                    const neverPlayed =
                      group.totalPlayCount <= 0 &&
                      group.totalPlayTimeSeconds <= 0;

                    return (
                      <tr
                        key={game.id}
                        data-game-card="true"
                        data-game-id={game.id}
                        data-index={idx}
                        tabIndex={0}
                        onClick={() => setSelectedIndex(idx)}
                        onFocus={() => setSelectedIndex(idx)}
                        onDoubleClick={(e) => {
                          if ((e.target as HTMLElement).closest("button")) return;
                          onQuickPlay(game);
                        }}
                        className={cn(
                          "group cursor-pointer transition-colors hover:bg-[#1a1d28] focus:outline-none",
                          isSelected && "row-selected"
                        )}
                      >
                        {/* 1. Favorite */}
                        <td className={cn("pl-4 pr-1 text-center", rowPad)}>
                          <button
                            type="button"
                            onClick={(e) => {
                              e.stopPropagation();
                              onToggleFavorite(game);
                            }}
                            title={
                              group.anyFavorite
                                ? t("list.removeFavorite")
                                : t("list.addFavorite")
                            }
                            className={cn(
                              "rounded-lg p-1.5 transition-colors hover:bg-[#0b0c10]/60 cursor-pointer",
                              group.anyFavorite
                                ? "text-amber-400"
                                : "text-[#8b92a8]/35 hover:text-amber-300"
                            )}
                          >
                            <Star
                              className={cn(
                                "h-4 w-4",
                                group.anyFavorite && "fill-current"
                              )}
                            />
                          </button>
                        </td>

                        {/* 2. Game (Thumb + Title + Version Pill + ROM Meta) */}
                        <td
                          className={cn("max-w-[380px] px-3", rowPad)}
                          onClick={(e) => {
                            e.stopPropagation();
                            setSelectedIndex(idx);
                            onSelectGame(game);
                          }}
                        >
                          <div className="flex items-center gap-3">
                            {showCover ? (
                              <div
                                className={cn(
                                  thumbSize,
                                  "relative shrink-0 overflow-hidden rounded-lg bg-[#0b0c10] shadow-md ring-1 ring-white/10"
                                )}
                              >
                                <img
                                  src={coverSrc!}
                                  alt={game.title}
                                  loading="lazy"
                                  onError={() =>
                                    setFailedCovers((prev) => ({
                                      ...prev,
                                      [game.id]: true,
                                    }))
                                  }
                                  className="h-full w-full object-cover"
                                />
                              </div>
                            ) : (
                              <div
                                className={cn(
                                  thumbSize,
                                  "relative flex shrink-0 select-none items-center justify-center overflow-hidden rounded-lg shadow-md ring-1 ring-white/10"
                                )}
                                style={{
                                  background: `linear-gradient(135deg, ${gradFrom}, ${gradTo})`,
                                }}
                              >
                                <span className="relative z-10 text-[11px] font-bold tracking-tight text-white drop-shadow">
                                  {getGameInitials(game.title)}
                                </span>
                              </div>
                            )}

                            <div className="min-w-0">
                              <div className="flex items-center gap-2">
                                <span
                                  className={cn(
                                    "truncate font-semibold text-[#f3f4f6] transition-colors group-hover:text-white",
                                    isCompact ? "text-xs" : "text-sm"
                                  )}
                                >
                                  {game.title}
                                </span>
                                {group.versions.length > 1 && (
                                  <span
                                    title={`Contém ${group.versions.length} versões/revisões (abra Detalhes ou ••• para alternar)`}
                                    className="inline-flex shrink-0 items-center gap-1 rounded-full border border-[#2e344b] bg-[#1a1e2e] px-2 py-0.5 text-[10px] font-medium text-[#9ca3af]"
                                  >
                                    {group.versions.length} versões
                                  </span>
                                )}
                              </div>
                              <div className="mt-0.5 truncate text-[11px] text-[#8b92a8]">
                                {subtitleParts.join(" • ")}
                              </div>
                            </div>
                          </div>
                        </td>

                        {/* 3. Unified Platform + Emulator */}
                        <td className={cn("whitespace-nowrap px-3", rowPad)}>
                          <div
                            className="inline-flex flex-col items-start gap-0.5"
                            title={dotTitle}
                          >
                            <span
                              className={cn(
                                "inline-flex items-center gap-1.5 rounded-md border px-2 py-0.5 text-[11px] font-semibold",
                                badgeStyle
                              )}
                            >
                              <span
                                className={cn(
                                  "h-1.5 w-1.5 shrink-0 rounded-full",
                                  dotColor
                                )}
                              />
                              {meta.label}
                            </span>
                            {!isCompact && (
                              <span className="pl-1 text-[10px] text-[#8b92a8]">
                                {emuName}
                              </span>
                            )}
                          </div>
                        </td>

                        {/* 4. Genre */}
                        {visibleColumns.genre && (
                          <td
                            className={cn(
                              "whitespace-nowrap px-3 text-xs text-[#8b92a8]",
                              rowPad
                            )}
                          >
                            {game.genre || "—"}
                          </td>
                        )}

                        {/* 5. Achievements / Local Trophies */}
                        {visibleColumns.achievements && (
                          <td
                            className={cn(
                              "whitespace-nowrap px-3 text-xs tabular-nums",
                              rowPad
                            )}
                          >
                            {ach && ach.total_count > 0 ? (
                              <div
                                className="inline-flex flex-col items-start gap-1"
                                title={
                                  isLocalTrophy
                                    ? `Troféus locais: ${ach.unlocked_count}/${ach.total_count} (${ach.completion_pct}%)`
                                    : `RetroAchievements: ${ach.unlocked_count}/${ach.total_count} (${ach.completion_pct}%)`
                                }
                              >
                                <span
                                  className={cn(
                                    "inline-flex items-center gap-1 font-medium",
                                    ach.mastered
                                      ? "text-amber-300"
                                      : isLocalTrophy
                                        ? "text-sky-300"
                                        : "text-[#f3f4f6]"
                                  )}
                                >
                                  {ach.mastered && (
                                    <Trophy className="h-3 w-3 text-amber-400" />
                                  )}
                                  {ach.unlocked_count}/{ach.total_count}
                                </span>
                                <div className="h-1 w-14 overflow-hidden rounded-full bg-[#242838]">
                                  <div
                                    className={cn(
                                      "h-full rounded-full transition-all",
                                      ach.mastered
                                        ? "bg-amber-400"
                                        : isLocalTrophy
                                          ? "bg-sky-400"
                                          : "bg-amber-500/80"
                                    )}
                                    style={{
                                      width: `${Math.min(100, Math.max(0, ach.completion_pct))}%`,
                                    }}
                                  />
                                </div>
                              </div>
                            ) : (
                              <span className="text-[#8b92a8]/40">—</span>
                            )}
                          </td>
                        )}

                        {/* 6. Unified Activity (Last played • Play time • Count) */}
                        {visibleColumns.activity && (
                          <td
                            className={cn(
                              "whitespace-nowrap px-3 text-xs tabular-nums",
                              rowPad,
                              neverPlayed
                                ? "text-[#8b92a8]/60"
                                : "font-medium text-[#d1d5db]"
                            )}
                          >
                            {activityLabel}
                          </td>
                        )}

                        {/* 7. Size */}
                        {visibleColumns.size && (
                          <td
                            className={cn(
                              "whitespace-nowrap px-3 text-right text-xs tabular-nums text-[#8b92a8]",
                              rowPad
                            )}
                          >
                            {formatBytes(game.file_size_bytes)}
                          </td>
                        )}

                        {/* 8. Actions (Play button prominent on selected/hover row) */}
                        <td
                          className={cn(
                            "whitespace-nowrap pl-3 pr-4 text-right",
                            rowPad
                          )}
                        >
                          <div className="inline-flex items-center justify-end gap-1.5">
                            <button
                              type="button"
                              onClick={(e) => {
                                e.stopPropagation();
                                if (emuInstalled) {
                                  onQuickPlay(game);
                                } else {
                                  onOpenEmulators();
                                }
                              }}
                              title={
                                emuInstalled
                                  ? `Jogar ${game.title}`
                                  : `Instalar ${emuName}`
                              }
                              className={cn(
                                "inline-flex items-center gap-1.5 rounded-lg px-3 py-1.5 text-xs font-semibold transition-all cursor-pointer",
                                isSelected
                                  ? "bg-[#6d5dfc] text-white opacity-100 shadow-md shadow-[#6d5dfc]/25 hover:bg-[#5b4be3]"
                                  : "bg-[#6d5dfc] text-white opacity-0 shadow-md shadow-[#6d5dfc]/25 group-hover:opacity-100 hover:bg-[#5b4be3]"
                              )}
                            >
                              <Play className="h-3 w-3 fill-current" />
                              <span>
                                {emuInstalled
                                  ? t("list.play")
                                  : t("list.install")}
                              </span>
                            </button>

                            <button
                              type="button"
                              data-row-menu-trigger="true"
                              onClick={(e) => handleToggleRowMenu(e, group)}
                              title="Mais ações, versões e pastas do emulador"
                              aria-label={`Ações de ${game.title}`}
                              aria-expanded={
                                openMenu?.group.primary.id === game.id
                              }
                              className={cn(
                                "rounded-lg border p-1.5 transition-colors cursor-pointer",
                                openMenu?.group.primary.id === game.id
                                  ? "border-[#6d5dfc]/60 bg-[#0b0c10] text-[#f3f4f6]"
                                  : "border-transparent text-[#8b92a8] hover:border-[#242838] hover:bg-[#0b0c10]/80 hover:text-[#f3f4f6]"
                              )}
                            >
                              <MoreHorizontal className="h-4 w-4" />
                            </button>
                          </div>
                        </td>
                      </tr>
                    );
                  })}
                  {bottomSpacerHeight > 0 && (
                    <tr aria-hidden="true">
                      <td
                        colSpan={totalColumnCount}
                        style={{
                          height: bottomSpacerHeight,
                          padding: 0,
                          border: 0,
                        }}
                      />
                    </tr>
                  )}
                </tbody>
              </table>
            </div>
          )
        ) : (
          /* Empty filtered state */
          <div className="flex flex-1 flex-col items-center justify-center px-6 py-16 text-center">
            <div className="mb-4 flex h-12 w-12 items-center justify-center rounded-xl border border-[#242838] bg-[#0b0c10]">
              <SearchX className="h-6 w-6 text-[#8b92a8]" />
            </div>
            <h3 className="text-base font-semibold text-[#f3f4f6]">
              Nenhum jogo encontrado
            </h3>
            <p className="mt-1.5 max-w-md text-xs leading-relaxed text-[#8b92a8]">
              {searchQuery
                ? `Nenhum jogo corresponde a "${searchQuery}".`
                : onlyFavorites
                  ? "Você ainda não marcou nenhum jogo como favorito."
                  : activeEmu && !activeEmu.installed
                    ? `O emulador ${activeEmu.entry.name} ainda não está instalado.`
                    : "Nenhum arquivo de ROM compatível foi encontrado para este filtro."}
            </p>
            <div className="mt-4 flex flex-wrap justify-center gap-2">
              {(searchQuery || onlyFavorites || selectedConsole !== "all") && (
                <Button variant="secondary" size="sm" onClick={onClearFilters}>
                  Limpar filtros
                </Button>
              )}
              {activeEmu && !activeEmu.installed && (
                <Button
                  size="sm"
                  className="bg-[#6d5dfc] text-white hover:bg-[#5b4be3]"
                  onClick={onOpenEmulators}
                >
                  Instalar {activeEmu.entry.name}
                </Button>
              )}
            </div>
          </div>
        )}

        {/* Bottom Status & Shortcuts Bar (faithful to reference) */}
        <div className="flex flex-wrap items-center justify-between gap-2 border-t border-[#242838]/80 bg-[#0e1017]/60 px-4 py-2 text-[11px] text-[#8b92a8]">
          <span className="tabular-nums">
            {sortedGroups.length}{" "}
            {sortedGroups.length === 1 ? "jogo exibido" : "jogos exibidos"}
          </span>

          <div className="hidden items-center gap-3 md:flex">
            {gamepadConnected ? (
              <>
                <span className="inline-flex items-center gap-1">
                  <kbd className="rounded border border-[#242838] bg-[#13151d] px-1.5 py-0.5 font-mono text-[10px] text-[#f3f4f6]">
                    ↑↓
                  </kbd>
                  navegar
                </span>
                <span className="inline-flex items-center gap-1">
                  <kbd className="rounded border border-[#242838] bg-[#13151d] px-1.5 py-0.5 font-mono text-[10px] text-[#f3f4f6]">
                    A / ✕
                  </kbd>
                  jogar
                </span>
                <span className="inline-flex items-center gap-1">
                  <kbd className="rounded border border-[#242838] bg-[#13151d] px-1.5 py-0.5 font-mono text-[10px] text-[#f3f4f6]">
                    X / □
                  </kbd>
                  detalhes
                </span>
                <span className="inline-flex items-center gap-1">
                  <kbd className="rounded border border-[#242838] bg-[#13151d] px-1.5 py-0.5 font-mono text-[10px] text-[#f3f4f6]">
                    LB/RB
                  </kbd>
                  consoles
                </span>
              </>
            ) : (
              <>
                <span className="inline-flex items-center gap-1">
                  <kbd className="rounded border border-[#242838] bg-[#13151d] px-1.5 py-0.5 font-mono text-[10px] text-[#f3f4f6]">
                    ↑↓
                  </kbd>
                  navegar
                </span>
                <span className="inline-flex items-center gap-1">
                  <kbd className="rounded border border-[#242838] bg-[#13151d] px-1.5 py-0.5 font-mono text-[10px] text-[#f3f4f6]">
                    Enter
                  </kbd>
                  jogar
                </span>
                <span className="inline-flex items-center gap-1">
                  <kbd className="rounded border border-[#242838] bg-[#13151d] px-1.5 py-0.5 font-mono text-[10px] text-[#f3f4f6]">
                    /
                  </kbd>
                  buscar
                </span>
              </>
            )}
          </div>
        </div>
      </div>

      {/* Floating Row Actions Menu (Details, Version Switcher, Emulator Folders) */}
      {openMenu && (
        <GameRowMenu
          openMenu={openMenu}
          menuRef={menuRef}
          emulatorById={emulatorById}
          onClose={() => setOpenMenu(null)}
          onSelectGame={onSelectGame}
          onQuickPlay={onQuickPlay}
          onOpenFolder={onOpenFolder}
          onViewAddons={onViewAddons}
        />
      )}
    </div>
  );
};

export const GameList = React.memo(GameListComponent);
