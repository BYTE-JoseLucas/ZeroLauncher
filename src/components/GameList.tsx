import React, { useEffect, useMemo, useRef, useState } from "react";
import {
  Cpu,
  FileText,
  FolderOpen,
  HardDrive,
  KeyRound,
  MoreHorizontal,
  Package,
  Play,
  Puzzle,
  RefreshCw,
  Save,
  SearchX,
  Star,
} from "lucide-react";
import { Button } from "@/components/ui/button";
import { ConsoleIcon, getConsoleMeta } from "@/components/ConsoleIcon";
import { useI18n } from "@/i18n";
import { getCoverImageUrl } from "@/services/api";
import {
  cn,
  formatBytes,
  formatPlayTime,
  formatRelativeLastPlayed,
  getGameInitials,
  parseRomFilenameMeta,
} from "@/lib/utils";
import type { ListDensity, VisibleColumnsMap } from "@/components/TopBar";
import type { ConsoleFilter, EmulatorStatus, GameEntry } from "@/types";

export type SortColumn =
  | "title"
  | "console_id"
  | "genre"
  | "play_time_seconds"
  | "play_count"
  | "last_played"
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
  coverVersions: Record<string, number>;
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

const PLATFORM_THUMB_GRADIENTS: Record<string, [string, string]> = {
  switch: ["#e11d48", "#881337"],
  switch_eden: ["#e11d48", "#581c87"],
  snes: ["#7c3aed", "#312e81"],
  nes: ["#dc2626", "#450a0a"],
  gba: ["#c026d3", "#4a044e"],
  n64: ["#d97706", "#064e3b"],
  wiiu: ["#0891b2", "#0c4a6e"],
  nds: ["#475569", "#0f172a"],
  "3ds": ["#db2777", "#500724"],
  ps1: ["#475569", "#0f172a"],
  ps2: ["#2563eb", "#172554"],
  ps3: ["#1d4ed8", "#0f172a"],
  ps4: ["#0284c7", "#0c4a6e"],
  psp: ["#0d9488", "#134e4a"],
  psvita: ["#0284c7", "#1e1b4b"],
  gamecube: ["#4f46e5", "#1e1b4b"],
  megadrive: ["#52525b", "#18181b"],
  dreamcast: ["#ea580c", "#431407"],
  xbox: ["#16a34a", "#052e16"],
  xbox360: ["#65a30d", "#14532d"],
};

const VIRTUALIZE_THRESHOLD = 100;
const VIRTUALIZE_OVERSCAN = 10;

const GameListComponent: React.FC<GameListProps> = ({
  games,
  totalGamesInLibrary,
  selectedConsole,
  searchQuery,
  onlyFavorites,
  onToggleOnlyFavorites,
  emulators,
  coverVersions,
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
  const [openMenu, setOpenMenu] = useState<{
    game: GameEntry;
    top: number;
    bottom: number;
    right: number;
    openUpward: boolean;
  } | null>(null);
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
    game: GameEntry
  ) => {
    e.stopPropagation();
    if (openMenu?.game.id === game.id) {
      setOpenMenu(null);
      return;
    }
    const rect = e.currentTarget.getBoundingClientRect();
    const spaceBelow = window.innerHeight - rect.bottom;
    const openUpward = spaceBelow < 280 && rect.top > spaceBelow;
    setOpenMenu({
      game,
      top: rect.bottom + 6,
      bottom: window.innerHeight - rect.top + 6,
      right: Math.max(12, window.innerWidth - rect.right),
      openUpward,
    });
  };

  const sortedGames = useMemo(() => {
    const list = [...games];
    list.sort((a, b) => {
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
        case "play_time_seconds":
          cmp = (a.play_time_seconds ?? 0) - (b.play_time_seconds ?? 0);
          break;
        case "play_count":
          cmp = a.play_count - b.play_count;
          break;
        case "last_played": {
          const tA = a.last_played ? Date.parse(a.last_played) || 0 : 0;
          const tB = b.last_played ? Date.parse(b.last_played) || 0 : 0;
          cmp = tA - tB;
          break;
        }
        case "file_size_bytes":
          cmp = a.file_size_bytes - b.file_size_bytes;
          break;
      }
      return sortDir === "asc" ? cmp : -cmp;
    });
    return list;
  }, [games, sortBy, sortDir]);

  const isVirtualized = sortedGames.length > VIRTUALIZE_THRESHOLD;
  const estimatedRowHeight = density === "compact" ? 52 : 64;

  // Lightweight windowing for large libraries (>100 games) using the parent <main> scroller
  useEffect(() => {
    if (!isVirtualized) {
      setVisibleRange({ start: 0, end: sortedGames.length });
      return;
    }
    const tbody = tbodyRef.current;
    const scroller = tbody?.closest("main") ?? null;
    if (!tbody || !scroller) {
      setVisibleRange({
        start: 0,
        end: Math.min(sortedGames.length, 60),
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
      const end = Math.min(sortedGames.length, start + visibleCount);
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
  }, [isVirtualized, sortedGames.length, estimatedRowHeight]);

  const effectiveStart = isVirtualized
    ? Math.min(visibleRange.start, sortedGames.length)
    : 0;
  const effectiveEnd = isVirtualized
    ? Math.min(visibleRange.end, sortedGames.length)
    : sortedGames.length;
  const renderedGames = isVirtualized
    ? sortedGames.slice(effectiveStart, effectiveEnd)
    : sortedGames;
  const topSpacerHeight = isVirtualized ? effectiveStart * estimatedRowHeight : 0;
  const bottomSpacerHeight = isVirtualized
    ? Math.max(0, sortedGames.length - effectiveEnd) * estimatedRowHeight
    : 0;
  const totalColumnCount =
    4 +
    (visibleColumns.emulator ? 1 : 0) +
    (visibleColumns.genre ? 1 : 0) +
    (visibleColumns.playTime ? 1 : 0) +
    (visibleColumns.playCount ? 1 : 0) +
    (visibleColumns.lastPlayed ? 1 : 0) +
    (visibleColumns.size ? 1 : 0);

  const romMetaById = useMemo(() => {
    const map: Record<string, ReturnType<typeof parseRomFilenameMeta>> = {};
    for (const game of renderedGames) {
      map[game.id] = parseRomFilenameMeta(game.rom_filename);
    }
    return map;
  }, [renderedGames]);

  // Reset or clamp selection when list changes
  useEffect(() => {
    setSelectedIndex((prev) => {
      if (sortedGames.length === 0) return 0;
      return Math.min(prev, sortedGames.length - 1);
    });
  }, [sortedGames.length, selectedConsole, searchQuery, onlyFavorites]);

  // Keyboard navigation: ArrowUp / ArrowDown / Enter
  useEffect(() => {
    if (!keyboardNavEnabled || sortedGames.length === 0) return;

    const handleKeyDown = (e: KeyboardEvent) => {
      const activeTag = document.activeElement?.tagName;
      if (activeTag === "INPUT" || activeTag === "TEXTAREA" || activeTag === "SELECT") {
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
          const next = (prev + 1) % sortedGames.length;
          scrollToRowIndex(next);
          return next;
        });
      } else if (e.key === "ArrowUp") {
        e.preventDefault();
        setSelectedIndex((prev) => {
          const next = (prev - 1 + sortedGames.length) % sortedGames.length;
          scrollToRowIndex(next);
          return next;
        });
      } else if (e.key === "Enter") {
        // Avoid double-triggering if user focused a specific button inside a row
        if (activeTag === "BUTTON") return;
        const current = sortedGames[selectedIndex];
        if (current) {
          e.preventDefault();
          onQuickPlay(current);
        }
      }
    };

    window.addEventListener("keydown", handleKeyDown);
    return () => window.removeEventListener("keydown", handleKeyDown);
  }, [
    keyboardNavEnabled,
    sortedGames,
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
        col === "title" || col === "console_id" || col === "genre" ? "asc" : "desc"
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

  const isFilteredEmpty =
    sortedGames.length === 0 &&
    (searchQuery.trim().length > 0 || onlyFavorites);

  // Full-canvas empty states when no games exist yet in this console / library
  if (sortedGames.length === 0 && !isFilteredEmpty) {
    if (activeEmu && !activeEmu.installed && !activeEmu.games_dir_exists) {
      return (
        <div className="flex flex-1 flex-col items-center justify-center px-6 py-24 text-center">
          <div className="mb-4 flex h-16 w-16 items-center justify-center rounded-2xl border border-[#242838] bg-[#13151d] text-[#6d5dfc]">
            <ConsoleIcon consoleId={activeEmu.entry.id} className="h-8 w-8" />
          </div>
          <h3 className="text-base font-semibold text-[#f3f4f6]">
            {activeEmu.entry.console_full_name} ainda não configurado
          </h3>
          <p className="mt-1.5 max-w-md text-xs leading-relaxed text-[#8b92a8]">
            Instale o <strong>{activeEmu.entry.name}</strong> com 1 clique no
            gerenciador de Emuladores. As pastas{" "}
            <code className="rounded bg-[#1a1d28] px-1.5 py-0.5 text-[#f3f4f6]">
              {activeEmu.entry.id}/games
            </code>{" "}
            e{" "}
            <code className="rounded bg-[#1a1d28] px-1.5 py-0.5 text-[#f3f4f6]">
              {activeEmu.entry.id}/saves
            </code>{" "}
            serão criadas automaticamente.
          </p>
          <Button onClick={onOpenEmulators} className="mt-5">
            <Cpu className="h-4 w-4" />
            Instalar {activeEmu.entry.name}
          </Button>
        </div>
      );
    }

    if (totalGamesInLibrary === 0 && installedCount === 0) {
      return (
        <div className="flex flex-1 flex-col items-center justify-center px-6 py-24 text-center">
          <div className="mb-4 flex h-16 w-16 items-center justify-center rounded-2xl border border-[#6d5dfc]/30 bg-[#6d5dfc]/10 text-[#6d5dfc]">
            <Cpu className="h-8 w-8" />
          </div>
          <h3 className="text-lg font-semibold text-[#f3f4f6]">
            Sua biblioteca portátil está pronta!
          </h3>
          <p className="mt-2 max-w-md text-xs leading-relaxed text-[#8b92a8]">
            Comece instalando um ou mais emuladores com 1 clique. O ZeroLauncher
            cria automaticamente as pastas de jogos e saves apenas para os
            consoles que você escolher.
          </p>
          <div className="mt-6 flex items-center gap-3">
            <Button onClick={onOpenEmulators}>
              <Cpu className="h-4 w-4" />
              Abrir Gerenciador de Emuladores
            </Button>
            <Button variant="secondary" onClick={onScanGames}>
              <RefreshCw className="h-4 w-4" />
              Escanear Biblioteca
            </Button>
          </div>
        </div>
      );
    }

    const targetGamesDir =
      activeEmu?.games_dir ??
      emulators.find((e) => e.games_dir_exists)?.games_dir;

    return (
      <div className="flex flex-1 flex-col items-center justify-center px-6 py-24 text-center">
        <div className="mb-4 flex h-14 w-14 items-center justify-center rounded-2xl border border-[#242838] bg-[#13151d] text-[#8b92a8]">
          <FolderOpen className="h-6 w-6" />
        </div>
        <h3 className="text-base font-semibold text-[#f3f4f6]">
          Nenhum jogo encontrado
          {activeEmu ? ` em ${activeEmu.entry.console_name}` : ""}
        </h3>
        <p className="mt-1.5 max-w-md text-xs leading-relaxed text-[#8b92a8]">
          Coloque suas ROMs / ISOs na pasta{" "}
          <code className="rounded bg-[#1a1d28] px-1.5 py-0.5 text-[#f3f4f6]">
            {activeEmu ? `${activeEmu.entry.id}/games/` : "<console>/games/"}
          </code>{" "}
          e clique em <strong>Escanear Jogos</strong>.
        </p>
        <div className="mt-5 flex items-center gap-2.5">
          {targetGamesDir && (
            <Button
              variant="secondary"
              size="sm"
              onClick={() => onOpenFolder(targetGamesDir)}
            >
              <FolderOpen className="h-4 w-4" />
              Abrir pasta games/
            </Button>
          )}
          <Button size="sm" onClick={onScanGames}>
            <RefreshCw className="h-4 w-4" />
            Escanear Jogos
          </Button>
        </div>
      </div>
    );
  }

  const isCompact = density === "compact";
  const rowPad = isCompact ? "py-2" : "py-3";
  const thumbSize = isCompact ? "h-8 w-8" : "h-11 w-11";

  const totalLabel =
    sortedGames.length === 1
      ? "1 jogo exibido"
      : `${sortedGames.length} jogos exibidos`;
  const platInfo =
    selectedConsole === "all"
      ? "em todas as plataformas"
      : `em ${getConsoleMeta(selectedConsole).label}`;

  return (
    <div className="mx-auto flex w-full max-w-[1680px] flex-1 flex-col gap-3 px-4 py-4 sm:px-6">
      {/* Secondary Bar: Results Count, Favorites Filter & Keyboard Hints */}
      <div className="flex flex-wrap items-center justify-between gap-3 px-1">
        <div className="flex flex-wrap items-center gap-3">
          <span className="text-xs font-medium text-[#8b92a8] tabular-nums sm:text-sm">
            {totalLabel} {platInfo}
          </span>

          <span className="hidden h-3.5 w-px bg-[#242838] sm:inline-block" />

          <button
            type="button"
            onClick={onToggleOnlyFavorites}
            className={cn(
              "inline-flex items-center gap-1.5 rounded-lg border px-2.5 py-1 text-xs font-medium transition-colors cursor-pointer",
              onlyFavorites
                ? "border-amber-400/50 bg-amber-400/10 text-amber-300"
                : "border-[#242838] bg-[#13151d] text-[#8b92a8] hover:bg-[#1a1d28] hover:text-[#f3f4f6]"
            )}
          >
            <Star
              className={cn("h-3.5 w-3.5", onlyFavorites && "fill-current")}
            />
            <span>Somente Favoritos</span>
          </button>
        </div>

        <div className="hidden items-center gap-3 text-[11px] text-[#8b92a8] md:flex">
          {gamepadConnected ? (
            <>
              <span className="inline-flex items-center gap-1 text-emerald-300">
                <span className="h-1.5 w-1.5 rounded-full bg-emerald-400" />
                Controle ativo:
              </span>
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
                  Y / △
                </kbd>
                favorito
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
                  ↑
                </kbd>
                <kbd className="rounded border border-[#242838] bg-[#13151d] px-1.5 py-0.5 font-mono text-[10px] text-[#f3f4f6]">
                  ↓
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

      {/* Table / Row List Container */}
      <div className="flex flex-1 flex-col overflow-hidden rounded-2xl border border-[#242838] bg-[#13151d] shadow-xl shadow-black/30">
        {sortedGames.length > 0 ? (
          <div className="flex-1 overflow-x-auto">
            <table className="w-full min-w-[780px] border-collapse text-left">
              <thead className="sticky top-0 z-20 select-none border-b border-[#242838] bg-[#13151d]/95 text-[11px] font-semibold uppercase tracking-wider text-[#8b92a8] backdrop-blur">
                <tr>
                  <th
                    className="w-11 py-3 pl-4 pr-2 text-center"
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
                  {visibleColumns.emulator && (
                    <th className="px-3 py-3">
                      <span>{t("list.colEmulator")}</span>
                    </th>
                  )}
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
                  {visibleColumns.playTime && (
                    <th
                      onClick={() => handleSort("play_time_seconds")}
                      className="cursor-pointer whitespace-nowrap px-3 py-3 text-right transition-colors hover:text-[#f3f4f6]"
                    >
                      <div className="inline-flex items-center justify-end gap-1">
                        <span>{t("list.colPlayTime")}</span>
                        {renderSortIndicator("play_time_seconds")}
                      </div>
                    </th>
                  )}
                  {visibleColumns.playCount && (
                    <th
                      onClick={() => handleSort("play_count")}
                      className="cursor-pointer px-3 py-3 text-right transition-colors hover:text-[#f3f4f6]"
                    >
                      <div className="inline-flex items-center justify-end gap-1">
                        <span>{t("list.colPlayCount")}</span>
                        {renderSortIndicator("play_count")}
                      </div>
                    </th>
                  )}
                  {visibleColumns.lastPlayed && (
                    <th
                      onClick={() => handleSort("last_played")}
                      className="cursor-pointer px-3 py-3 text-right transition-colors hover:text-[#f3f4f6]"
                    >
                      <div className="inline-flex items-center justify-end gap-1">
                        <span>{t("list.colLastPlayed")}</span>
                        {renderSortIndicator("last_played")}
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
                      style={{ height: topSpacerHeight, padding: 0, border: 0 }}
                    />
                  </tr>
                )}
                {renderedGames.map((game, sliceIdx) => {
                  const idx = effectiveStart + sliceIdx;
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
                    romMeta.format,
                    romMeta.version ?? game.release_year,
                    romMeta.region,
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

                  const neverPlayed = game.play_count <= 0;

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
                      <td className={cn("pl-4 pr-2 text-center", rowPad)}>
                        <button
                          type="button"
                          onClick={(e) => {
                            e.stopPropagation();
                            onToggleFavorite(game);
                          }}
                          title={
                            game.favorite
                              ? t("list.removeFavorite")
                              : t("list.addFavorite")
                          }
                          className={cn(
                            "rounded-lg p-1.5 transition-colors hover:bg-[#0b0c10]/60 cursor-pointer",
                            game.favorite
                              ? "text-amber-400"
                              : "text-[#8b92a8]/40 hover:text-amber-300"
                          )}
                        >
                          <Star
                            className={cn(
                              "h-4 w-4",
                              game.favorite && "fill-current"
                            )}
                          />
                        </button>
                      </td>

                      {/* 2. Game (Thumbnail + Title + Metadata) */}
                      <td className={cn("px-3", rowPad)}>
                        <div className="flex min-w-[220px] items-center gap-3">
                          {showCover && coverSrc ? (
                            <div
                              className={cn(
                                thumbSize,
                                "relative shrink-0 overflow-hidden rounded-lg bg-[#0b0c10] shadow-md ring-1 ring-white/10"
                              )}
                            >
                              <img
                                src={coverSrc}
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
                            <div
                              className={cn(
                                "truncate font-semibold text-[#f3f4f6] transition-colors group-hover:text-white",
                                isCompact ? "text-xs" : "text-sm"
                              )}
                            >
                              {game.title}
                            </div>
                            <div className="mt-0.5 truncate text-[11px] text-[#8b92a8]">
                              {subtitleParts.join(" • ")}
                            </div>
                          </div>
                        </div>
                      </td>

                      {/* 3. Platform */}
                      <td className={cn("whitespace-nowrap px-3", rowPad)}>
                        <span
                          className={cn(
                            "inline-flex items-center gap-1.5 rounded-md border px-2 py-0.5 text-[11px] font-semibold",
                            badgeStyle
                          )}
                        >
                          <ConsoleIcon
                            consoleId={game.console_id}
                            className="h-3 w-3"
                          />
                          {meta.label}
                        </span>
                      </td>

                      {/* 4. Emulator */}
                      {visibleColumns.emulator && (
                        <td className={cn("whitespace-nowrap px-3", rowPad)}>
                          <div
                            className="inline-flex items-center gap-2 text-xs text-[#f3f4f6]"
                            title={dotTitle}
                          >
                            <span
                              className={cn(
                                "h-2 w-2 shrink-0 rounded-full",
                                dotColor
                              )}
                            />
                            <span>{emuName}</span>
                          </div>
                        </td>
                      )}

                      {/* 5. Genre */}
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

                      {/* 5b. Play Time */}
                      {visibleColumns.playTime && (
                        <td
                          className={cn(
                            "whitespace-nowrap px-3 text-right text-xs tabular-nums",
                            rowPad,
                            (game.play_time_seconds ?? 0) > 0
                              ? "font-medium text-indigo-200"
                              : "text-[#8b92a8]/60"
                          )}
                        >
                          {formatPlayTime(game.play_time_seconds)}
                        </td>
                      )}

                      {/* 6. Play Count */}
                      {visibleColumns.playCount && (
                        <td
                          className={cn(
                            "whitespace-nowrap px-3 text-right text-xs tabular-nums",
                            rowPad,
                            neverPlayed
                              ? "italic text-[#8b92a8]/60"
                              : "font-medium text-[#f3f4f6]"
                          )}
                        >
                          {neverPlayed
                            ? "Nunca jogado"
                            : game.play_count === 1
                              ? "1 vez"
                              : `${game.play_count} vezes`}
                        </td>
                      )}

                      {/* 7. Last Played */}
                      {visibleColumns.lastPlayed && (
                        <td
                          className={cn(
                            "whitespace-nowrap px-3 text-right text-xs text-[#8b92a8] tabular-nums",
                            rowPad
                          )}
                        >
                          {formatRelativeLastPlayed(game.last_played)}
                        </td>
                      )}

                      {/* 8. Size */}
                      {visibleColumns.size && (
                        <td
                          className={cn(
                            "whitespace-nowrap px-3 text-right text-xs text-[#8b92a8] tabular-nums",
                            rowPad
                          )}
                        >
                          {formatBytes(game.file_size_bytes)}
                        </td>
                      )}

                      {/* 9. Actions */}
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
                                ? "bg-[#6d5dfc] text-white shadow-md shadow-[#6d5dfc]/25 hover:bg-[#5b4be3]"
                                : "border border-[#242838] bg-[#0b0c10]/80 text-[#f3f4f6] group-hover:border-[#6d5dfc] group-hover:bg-[#6d5dfc] group-hover:text-white group-hover:shadow-md group-hover:shadow-[#6d5dfc]/25"
                            )}
                          >
                            <Play className="h-3 w-3 fill-current" />
                            <span>
                              {emuInstalled ? t("list.play") : t("list.install")}
                            </span>
                          </button>

                          <button
                            type="button"
                            data-row-menu-trigger="true"
                            onClick={(e) => handleToggleRowMenu(e, game)}
                            title="Mais ações e pastas do emulador"
                            aria-label={`Ações de ${game.title}`}
                            aria-expanded={openMenu?.game.id === game.id}
                            className={cn(
                              "rounded-lg border p-1.5 transition-colors cursor-pointer",
                              openMenu?.game.id === game.id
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
        ) : (
          /* Filtered Empty State */
          <div className="px-6 py-16 text-center">
            <div className="mx-auto mb-3 flex h-12 w-12 items-center justify-center rounded-2xl border border-[#242838] bg-[#1a1d28] text-[#8b92a8]">
              <SearchX className="h-6 w-6" />
            </div>
            <h3 className="text-sm font-semibold text-[#f3f4f6]">
              Nenhum jogo encontrado
            </h3>
            <p className="mt-1 text-xs text-[#8b92a8]">
              Tente ajustar a busca, trocar de plataforma ou desativar o filtro
              de favoritos.
            </p>
            <Button
              variant="secondary"
              size="sm"
              onClick={onClearFilters}
              className="mt-4"
            >
              Limpar busca e filtros
            </Button>
          </div>
        )}
      </div>
      {/* Row Actions Floating Popover Menu */}
      {openMenu && (() => {
        const menuGame = openMenu.game;
        const menuEmu = emulatorById[menuGame.console_id];
        const menuMeta = getConsoleMeta(menuGame.console_id);
        const isSwitch =
          menuGame.console_id === "switch" ||
          menuGame.console_id === "switch_eden";
        const biosLabel = menuEmu?.bios_label ?? (isSwitch ? "Keys" : "BIOS");

        return (
          <div
            ref={menuRef}
            role="menu"
            style={{
              right: `${openMenu.right}px`,
              ...(openMenu.openUpward
                ? { bottom: `${openMenu.bottom}px` }
                : { top: `${openMenu.top}px` }),
            }}
            className="fixed z-50 w-64 rounded-xl border border-[#242838] bg-[#13151d] p-1.5 text-xs shadow-2xl shadow-black/80"
          >
            <button
              type="button"
              role="menuitem"
              onClick={() => {
                setOpenMenu(null);
                onSelectGame(menuGame);
              }}
              className="flex w-full items-center gap-2.5 rounded-lg px-2.5 py-2 text-left text-[#f3f4f6] transition-colors hover:bg-[#1a1d28] cursor-pointer"
            >
              <FileText className="h-3.5 w-3.5 text-[#6d5dfc]" />
              <div className="min-w-0 flex-1">
                <div className="font-medium">Ficha Técnica</div>
                <div className="truncate text-[10px] text-[#8b92a8]">
                  Capa, metadados e detalhes da ROM
                </div>
              </div>
            </button>

            {menuEmu?.mods_dir && (
              <button
                type="button"
                role="menuitem"
                onClick={() => {
                  setOpenMenu(null);
                  onViewAddons(menuGame);
                }}
                className="flex w-full items-center gap-2.5 rounded-lg px-2.5 py-2 text-left text-[#f3f4f6] transition-colors hover:bg-[#1a1d28] cursor-pointer"
              >
                <Package className="h-3.5 w-3.5 text-emerald-400" />
                <div className="min-w-0 flex-1">
                  <div className="font-medium">Mods, DLCs e Updates</div>
                  <div className="truncate text-[10px] text-[#8b92a8]">
                    Ver complementos instalados neste jogo
                  </div>
                </div>
              </button>
            )}

            {menuEmu && (
              <>
                <div className="my-1.5 border-t border-[#242838]" />
                <div className="px-2.5 pb-1 text-[10px] font-semibold uppercase tracking-wider text-[#8b92a8]">
                  Pastas • {menuEmu.entry.name} ({menuMeta.label})
                </div>

                {/* Games Folder */}
                <button
                  type="button"
                  role="menuitem"
                  onClick={() => {
                    setOpenMenu(null);
                    onOpenFolder(menuEmu.games_dir);
                  }}
                  className="flex w-full items-center justify-between gap-2 rounded-lg px-2.5 py-2 text-left text-[#f3f4f6] transition-colors hover:bg-[#1a1d28] cursor-pointer"
                >
                  <span className="flex items-center gap-2.5">
                    <FolderOpen className="h-3.5 w-3.5 text-[#8b92a8]" />
                    <span>Pasta Games</span>
                  </span>
                  <span className="font-mono text-[10px] text-[#8b92a8]">
                    games/
                  </span>
                </button>

                {/* Saves Folder */}
                <button
                  type="button"
                  role="menuitem"
                  onClick={() => {
                    setOpenMenu(null);
                    onOpenFolder(menuEmu.saves_dir);
                  }}
                  className="flex w-full items-center justify-between gap-2 rounded-lg px-2.5 py-2 text-left text-[#f3f4f6] transition-colors hover:bg-[#1a1d28] cursor-pointer"
                >
                  <span className="flex items-center gap-2.5">
                    <Save className="h-3.5 w-3.5 text-emerald-400" />
                    <span>Pasta Saves</span>
                  </span>
                  <span className="font-mono text-[10px] text-[#8b92a8]">
                    saves/
                  </span>
                </button>

                {/* Mods / DLCs / Updates Folder */}
                {menuEmu.mods_dir && (
                  <button
                    type="button"
                    role="menuitem"
                    onClick={() => {
                      setOpenMenu(null);
                      if (menuEmu.mods_dir) onOpenFolder(menuEmu.mods_dir);
                    }}
                    title={menuEmu.mods_dir}
                    className="flex w-full items-center justify-between gap-2 rounded-lg px-2.5 py-2 text-left text-[#f3f4f6] transition-colors hover:bg-[#1a1d28] cursor-pointer"
                  >
                    <span className="flex items-center gap-2.5">
                      <Puzzle className="h-3.5 w-3.5 text-[#6d5dfc]" />
                      <span>Pasta Mods / DLCs</span>
                    </span>
                    <span className="font-mono text-[10px] text-[#8b92a8]">
                      mods/
                    </span>
                  </button>
                )}

                {/* BIOS (PS1/PS2) or Keys (Switch) Folder */}
                {menuEmu.bios_dir && (
                  <button
                    type="button"
                    role="menuitem"
                    onClick={() => {
                      setOpenMenu(null);
                      if (menuEmu.bios_dir) onOpenFolder(menuEmu.bios_dir);
                    }}
                    className="flex w-full items-center justify-between gap-2 rounded-lg px-2.5 py-2 text-left text-[#f3f4f6] transition-colors hover:bg-[#1a1d28] cursor-pointer"
                  >
                    <span className="flex items-center gap-2.5">
                      {isSwitch ? (
                        <KeyRound className="h-3.5 w-3.5 text-amber-400" />
                      ) : (
                        <Cpu className="h-3.5 w-3.5 text-sky-400" />
                      )}
                      <span>Pasta {biosLabel}</span>
                    </span>
                    <span
                      className={cn(
                        "rounded px-1.5 py-0.5 text-[10px] font-semibold",
                        menuEmu.bios_ready
                          ? "bg-emerald-500/15 text-emerald-300"
                          : "bg-amber-500/15 text-amber-300"
                      )}
                    >
                      {menuEmu.bios_ready ? "OK" : "Pendente"}
                    </span>
                  </button>
                )}

                {/* Firmware Folder (Switch / Ryujinx) */}
                {menuEmu.firmware_dir && (
                  <button
                    type="button"
                    role="menuitem"
                    onClick={() => {
                      setOpenMenu(null);
                      if (menuEmu.firmware_dir) {
                        onOpenFolder(menuEmu.firmware_dir);
                      }
                    }}
                    className="flex w-full items-center justify-between gap-2 rounded-lg px-2.5 py-2 text-left text-[#f3f4f6] transition-colors hover:bg-[#1a1d28] cursor-pointer"
                  >
                    <span className="flex items-center gap-2.5">
                      <HardDrive className="h-3.5 w-3.5 text-rose-400" />
                      <span>Pasta Firmware</span>
                    </span>
                    <span
                      className={cn(
                        "rounded px-1.5 py-0.5 text-[10px] font-semibold",
                        menuEmu.firmware_ready
                          ? "bg-emerald-500/15 text-emerald-300"
                          : "bg-amber-500/15 text-amber-300"
                      )}
                    >
                      {menuEmu.firmware_ready ? "OK" : "Pendente"}
                    </span>
                  </button>
                )}
              </>
            )}
          </div>
        );
      })()}
    </div>
  );
};

export const GameList = React.memo(GameListComponent);
