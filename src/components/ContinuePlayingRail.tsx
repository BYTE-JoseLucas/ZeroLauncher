import React from "react";
import { Clock, Play, Trophy } from "lucide-react";
import { getConsoleMeta } from "@/components/ConsoleIcon";
import {
  pickGroupAchievementSummary,
  type GroupedGameEntry,
} from "@/lib/gameGrouping";
import {
  cn,
  formatPlayTime,
  formatRelativeLastPlayed,
  getGameInitials,
} from "@/lib/utils";
import { getCoverImageUrl } from "@/services/api";
import type { GameAchievementsSummary, GameEntry } from "@/types";

interface ContinuePlayingRailProps {
  recentGroups: GroupedGameEntry[];
  totalLibraryPlayTimeSeconds: number;
  achievementsByGameId: Record<string, GameAchievementsSummary>;
  coverVersions: Record<string, number>;
  onQuickPlay: (game: GameEntry) => void;
  onSelectGame: (game: GameEntry) => void;
}

const CARD_GRADIENTS: Record<string, [string, string]> = {
  switch: ["#e11d48", "#881337"],
  switch_eden: ["#e11d48", "#581c87"],
  snes: ["#7c3aed", "#312e81"],
  nes: ["#dc2626", "#450a0a"],
  gba: ["#c026d3", "#4a044e"],
  n64: ["#d97706", "#064e3b"],
  wiiu: ["#0891b2", "#0c4a6e"],
  ps1: ["#475569", "#0f172a"],
  ps2: ["#2563eb", "#172554"],
  ps3: ["#1d4ed8", "#0f172a"],
  ps4: ["#0284c7", "#0c4a6e"],
  psp: ["#0d9488", "#134e4a"],
  gamecube: ["#4f46e5", "#1e1b4b"],
  dreamcast: ["#ea580c", "#431407"],
};

export const ContinuePlayingRail: React.FC<ContinuePlayingRailProps> = ({
  recentGroups,
  totalLibraryPlayTimeSeconds,
  achievementsByGameId,
  coverVersions,
  onQuickPlay,
  onSelectGame,
}) => {
  if (recentGroups.length === 0) return null;

  const totalTimeLabel = formatPlayTime(totalLibraryPlayTimeSeconds);

  return (
    <section className="mx-auto w-full max-w-[1680px] px-4 pt-4 sm:px-6">
      <div className="mb-2.5 flex flex-wrap items-center justify-between gap-2">
        <div className="flex items-center gap-2">
          <Play className="h-3.5 w-3.5 fill-[#6d5dfc] text-[#6d5dfc]" />
          <h2 className="text-xs font-semibold uppercase tracking-wider text-[#9ca3af]">
            Continuar Jogando
          </h2>
        </div>
        {totalTimeLabel !== "—" && (
          <span className="inline-flex items-center gap-1.5 text-[11px] text-[#8b92a8] tabular-nums">
            <Clock className="h-3 w-3 text-[#6b7280]" />
            Tempo total jogado:{" "}
            <strong className="font-semibold text-[#d1d5db]">
              {totalTimeLabel}
            </strong>
          </span>
        )}
      </div>

      <div className="grid grid-cols-1 gap-3 sm:grid-cols-2 xl:grid-cols-4">
        {recentGroups.map((group) => {
          const game = group.primary;
          const meta = getConsoleMeta(game.console_id);
          const coverSrc = getCoverImageUrl(
            game.cover_full_path,
            coverVersions[game.id]
          );
          const [gradFrom, gradTo] = CARD_GRADIENTS[game.console_id] ?? [
            "#6d5dfc",
            "#1e1b4b",
          ];
          const ach = pickGroupAchievementSummary(group, achievementsByGameId);
          const timeStr = formatPlayTime(group.totalPlayTimeSeconds);
          const lastStr = formatRelativeLastPlayed(group.latestLastPlayed);

          return (
            <div
              key={game.id}
              onClick={() => onSelectGame(game)}
              className="group relative flex cursor-pointer items-center gap-3.5 rounded-xl border border-[#242838] bg-[#13151d] p-3 transition-all hover:border-[#6d5dfc]/60 hover:bg-[#171a26]"
            >
              {/* Cover Thumb */}
              <div
                className="relative flex h-14 w-14 shrink-0 items-center justify-center overflow-hidden rounded-lg shadow-md ring-1 ring-white/10"
                style={{
                  background: `linear-gradient(135deg, ${gradFrom}, ${gradTo})`,
                }}
              >
                {coverSrc ? (
                  <img
                    src={coverSrc}
                    alt={game.title}
                    loading="lazy"
                    className="h-full w-full object-cover"
                  />
                ) : (
                  <span className="text-xs font-bold text-white drop-shadow">
                    {getGameInitials(game.title)}
                  </span>
                )}
              </div>

              {/* Info */}
              <div className="min-w-0 flex-1">
                <div className="flex items-center gap-1.5">
                  <h3 className="truncate text-xs font-bold text-[#f3f4f6] group-hover:text-white">
                    {game.title}
                  </h3>
                  {group.versions.length > 1 && (
                    <span className="shrink-0 rounded-full border border-[#2e344b] bg-[#0b0c10] px-1.5 py-0.5 text-[9px] font-medium text-[#8b92a8]">
                      {group.versions.length}v
                    </span>
                  )}
                </div>

                <div className="mt-0.5 truncate text-[11px] text-[#8b92a8]">
                  {meta.label}
                  {timeStr !== "—" ? ` • ${timeStr}` : ""}
                  {lastStr !== "—" ? ` • ${lastStr}` : ""}
                </div>

                <div className="mt-2 flex items-center justify-between gap-2">
                  {ach && ach.total_count > 0 ? (
                    <span
                      className={cn(
                        "inline-flex items-center gap-1 text-[10px] font-semibold tabular-nums",
                        ach.mastered ? "text-amber-300" : "text-amber-400/90"
                      )}
                    >
                      <Trophy className="h-3 w-3" />
                      {ach.unlocked_count}/{ach.total_count}
                    </span>
                  ) : (
                    <span className="text-[10px] text-[#6b7280] tabular-nums">
                      {group.totalPlayCount === 1
                        ? "1 sessão"
                        : `${group.totalPlayCount} sessões`}
                    </span>
                  )}

                  <button
                    type="button"
                    onClick={(e) => {
                      e.stopPropagation();
                      onQuickPlay(game);
                    }}
                    className="inline-flex items-center gap-1 rounded-lg bg-[#6d5dfc] px-2.5 py-1 text-[11px] font-semibold text-white shadow-sm shadow-[#6d5dfc]/30 transition-colors hover:bg-[#5b4be3] cursor-pointer"
                  >
                    <Play className="h-2.5 w-2.5 fill-current" />
                    Retomar
                  </button>
                </div>
              </div>
            </div>
          );
        })}
      </div>
    </section>
  );
};
