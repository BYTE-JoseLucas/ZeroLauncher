import React, { useEffect, useRef, useState } from "react";
import { Play, Star, Trophy } from "lucide-react";
import { getConsoleMeta } from "@/components/ConsoleIcon";
import { useI18n } from "@/i18n";
import { getCoverImageUrl } from "@/services/api";
import {
  pickGroupAchievementSummary,
  type GroupedGameEntry,
} from "@/lib/gameGrouping";
import { cn, formatBytes, formatPlayTime, getGameInitials } from "@/lib/utils";
import type {
  EmulatorStatus,
  GameAchievementsSummary,
  GameEntry,
} from "@/types";

export const GRID_PAGE_SIZE = 48;

export const PLATFORM_THUMB_GRADIENTS: Record<string, [string, string]> = {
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

interface GameGridViewProps {
  groups: GroupedGameEntry[];
  selectedIndex: number;
  emulatorById: Record<string, EmulatorStatus>;
  achievementsByGameId: Record<string, GameAchievementsSummary>;
  coverVersions: Record<string, number>;
  failedCovers: Record<string, true>;
  onCoverError: (gameId: string) => void;
  onSelectIndex: (idx: number) => void;
  onSelectGame: (game: GameEntry) => void;
  onQuickPlay: (game: GameEntry) => void;
  onToggleFavorite: (game: GameEntry) => void;
  onOpenEmulators: () => void;
}

export const GameGridView: React.FC<GameGridViewProps> = ({
  groups,
  selectedIndex,
  emulatorById,
  achievementsByGameId,
  coverVersions,
  failedCovers,
  onCoverError,
  onSelectIndex,
  onSelectGame,
  onQuickPlay,
  onToggleFavorite,
  onOpenEmulators,
}) => {
  const { t } = useI18n();
  const [gridVisibleCount, setGridVisibleCount] = useState(GRID_PAGE_SIZE);
  const gridSentinelRef = useRef<HTMLDivElement | null>(null);

  useEffect(() => {
    setGridVisibleCount(GRID_PAGE_SIZE);
  }, [groups]);

  useEffect(() => {
    if (selectedIndex >= gridVisibleCount) {
      setGridVisibleCount(
        Math.min(
          groups.length,
          Math.ceil((selectedIndex + 1) / GRID_PAGE_SIZE) * GRID_PAGE_SIZE
        )
      );
    }
  }, [selectedIndex, gridVisibleCount, groups.length]);

  useEffect(() => {
    if (gridVisibleCount >= groups.length) return;
    if (typeof IntersectionObserver === "undefined") return;
    const sentinel = gridSentinelRef.current;
    if (!sentinel) return;
    const observer = new IntersectionObserver(
      (entries) => {
        if (entries.some((entry) => entry.isIntersecting)) {
          setGridVisibleCount((prev) =>
            Math.min(groups.length, prev + GRID_PAGE_SIZE)
          );
        }
      },
      { rootMargin: "320px" }
    );
    observer.observe(sentinel);
    return () => observer.disconnect();
  }, [gridVisibleCount, groups.length]);

  return (
    <>
      <div className="grid grid-cols-1 gap-4 p-4 sm:grid-cols-2 md:grid-cols-3 lg:grid-cols-4 xl:grid-cols-5">
        {groups.slice(0, gridVisibleCount).map((group, idx) => {
          const game = group.primary;
          const isSelected = idx === selectedIndex;
          const meta = getConsoleMeta(game.console_id);
          const coverSrc = getCoverImageUrl(
            game.cover_full_path,
            coverVersions[game.id]
          );
          const showCover = Boolean(coverSrc) && !failedCovers[game.id];
          const [gradFrom, gradTo] = PLATFORM_THUMB_GRADIENTS[
            game.console_id
          ] ?? ["#6d5dfc", "#1e1b4b"];
          const emu = emulatorById[game.console_id];
          const emuInstalled = emu?.installed ?? false;
          const ach = pickGroupAchievementSummary(group, achievementsByGameId);
          const playTimeStr = formatPlayTime(group.totalPlayTimeSeconds);

          return (
            <div
              key={game.id}
              data-game-card="true"
              data-game-id={game.id}
              data-index={idx}
              tabIndex={0}
              onClick={() => {
                onSelectIndex(idx);
                onSelectGame(game);
              }}
              onDoubleClick={() => onQuickPlay(game)}
              className={cn(
                "group relative flex cursor-pointer flex-col overflow-hidden rounded-xl border bg-[#0e1017] transition-all hover:border-[#6d5dfc]/60 focus:outline-none",
                isSelected
                  ? "border-[#6d5dfc] ring-1 ring-[#6d5dfc]/50 shadow-lg shadow-[#6d5dfc]/15"
                  : "border-[#242838]"
              )}
            >
              {/* 16:9 Art Area without cropping */}
              <div
                className="relative aspect-video w-full overflow-hidden"
                style={{
                  background: `linear-gradient(135deg, ${gradFrom}, ${gradTo})`,
                }}
              >
                {showCover ? (
                  <>
                    <img
                      src={coverSrc!}
                      alt=""
                      aria-hidden="true"
                      loading="lazy"
                      className="absolute inset-0 h-full w-full scale-110 object-cover opacity-35 blur-md"
                    />
                    <img
                      src={coverSrc!}
                      alt={game.title}
                      loading="lazy"
                      onError={() => onCoverError(game.id)}
                      className="relative z-10 h-full w-full object-contain p-1.5 drop-shadow-md"
                    />
                  </>
                ) : (
                  <div className="flex h-full w-full items-center justify-center">
                    <span className="text-2xl font-black tracking-tight text-white/90 drop-shadow">
                      {getGameInitials(game.title)}
                    </span>
                  </div>
                )}

                {/* Top Badges */}
                <span className="absolute left-2 top-2 z-20 rounded-md border border-white/15 bg-[#0b0c10]/75 px-2 py-0.5 text-[10px] font-semibold text-white backdrop-blur">
                  {meta.label}
                </span>

                <div className="absolute right-2 top-2 z-20 flex items-center gap-1">
                  {ach && ach.total_count > 0 && (
                    <span className="inline-flex items-center gap-1 rounded-md bg-[#0b0c10]/75 px-1.5 py-0.5 text-[10px] font-semibold text-amber-300 backdrop-blur tabular-nums">
                      <Trophy className="h-2.5 w-2.5" />
                      {ach.unlocked_count}/{ach.total_count}
                    </span>
                  )}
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
                    className="rounded-md bg-[#0b0c10]/70 p-1 text-amber-400 backdrop-blur hover:bg-[#0b0c10] cursor-pointer"
                  >
                    <Star
                      className={cn(
                        "h-3 w-3",
                        group.anyFavorite
                          ? "fill-amber-400 text-amber-400"
                          : "text-white/50"
                      )}
                    />
                  </button>
                </div>

                {/* Quick Play Hover Overlay */}
                <button
                  type="button"
                  onClick={(e) => {
                    e.stopPropagation();
                    if (emuInstalled) onQuickPlay(game);
                    else onOpenEmulators();
                  }}
                  className="absolute bottom-2 right-2 z-20 inline-flex items-center gap-1 rounded-lg bg-[#6d5dfc] px-2.5 py-1.5 text-[11px] font-semibold text-white opacity-0 shadow-lg shadow-black/50 transition-opacity group-hover:opacity-100 hover:bg-[#5b4be3] cursor-pointer"
                >
                  <Play className="h-3 w-3 fill-current" />
                  {emuInstalled ? t("list.play") : t("list.install")}
                </button>
              </div>

              {/* Footer Info */}
              <div className="flex flex-1 flex-col justify-between p-3">
                <div className="flex items-start justify-between gap-1.5">
                  <h3 className="line-clamp-1 text-xs font-semibold text-[#f3f4f6]">
                    {game.title}
                  </h3>
                  {group.versions.length > 1 && (
                    <span className="shrink-0 rounded-full border border-[#2e344b] bg-[#1a1e2e] px-1.5 py-0.5 text-[9px] font-medium text-[#9ca3af]">
                      {group.versions.length}v
                    </span>
                  )}
                </div>
                <div className="mt-1.5 flex items-center justify-between text-[11px] text-[#8b92a8]">
                  <span className="truncate">
                    {playTimeStr !== "—"
                      ? playTimeStr
                      : game.genre || meta.label}
                  </span>
                  <span className="shrink-0 tabular-nums">
                    {formatBytes(game.file_size_bytes)}
                  </span>
                </div>
              </div>
            </div>
          );
        })}
      </div>
      {gridVisibleCount < groups.length && (
        <div
          ref={gridSentinelRef}
          className="flex items-center justify-center pb-5 pt-1"
        >
          <button
            type="button"
            onClick={() =>
              setGridVisibleCount((prev) =>
                Math.min(groups.length, prev + GRID_PAGE_SIZE)
              )
            }
            className="rounded-lg border border-[#242838] bg-[#13151d] px-4 py-1.5 text-xs font-medium text-[#d1d5db] transition-colors hover:border-[#6d5dfc]/60 hover:text-white cursor-pointer"
          >
            Carregar mais jogos ({groups.length - gridVisibleCount} restantes)
          </button>
        </div>
      )}
    </>
  );
};
