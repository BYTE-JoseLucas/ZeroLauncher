import {
  formatPlayTime,
  formatRelativeLastPlayed,
  parseRomFilenameMeta,
} from "@/lib/utils";
import type { GameAchievementsSummary, GameEntry } from "@/types";

export interface GroupedGameEntry {
  /** Primary representative game launched on click / quick-play. */
  primary: GameEntry;
  /** All ROM versions belonging to this logical game (primary is always included). */
  versions: GameEntry[];
  /** Aggregated stats across all versions in this group. */
  totalPlayCount: number;
  totalPlayTimeSeconds: number;
  latestLastPlayed: string | null;
  anyFavorite: boolean;
}

/** Normalizes a title into a deterministic grouping key within the same console. */
export function normalizeGroupTitle(title: string): string {
  return title
    .toLowerCase()
    .replace(/\s*\([^)]*\)\s*/g, " ")
    .replace(/\s*\[[^\]]*\]\s*/g, " ")
    .replace(/[^a-z0-9\s]/g, " ")
    .replace(/\s+/g, " ")
    .trim();
}

function scorePrimaryVersion(game: GameEntry): number {
  let score = 0;
  if (game.favorite) score += 100_000;
  if (game.play_time_seconds > 0) score += 10_000 + Math.min(game.play_time_seconds, 50_000);
  if (game.play_count > 0) score += 1_000 + Math.min(game.play_count * 10, 500);
  if (game.cover_full_path) score += 200;

  const meta = parseRomFilenameMeta(game.rom_filename);
  if (meta.region === "USA" || meta.region === "BR" || meta.region === "PT-BR") {
    score += 40;
  } else if (meta.region === "WORLD" || meta.region === "EUR") {
    score += 20;
  }
  // Prefer cleaner/newer formats (SFC over SMC, CHD/RVZ over BIN)
  if (["SFC", "CHD", "RVZ", "NSP", "XCI", "GBA"].includes(meta.format)) {
    score += 15;
  }
  return score;
}

/**
 * Groups duplicate ROM revisions/regions of the same game (same `console_id` + normalized title)
 * into a single logical library row while keeping all versions accessible.
 */
export function groupGameVersions(games: GameEntry[]): GroupedGameEntry[] {
  const buckets = new Map<string, GameEntry[]>();

  for (const game of games) {
    const base = normalizeGroupTitle(game.title || game.clean_title);
    const key = base.length > 0 ? `${game.console_id}::${base}` : `${game.console_id}::${game.id}`;
    const list = buckets.get(key);
    if (list) {
      list.push(game);
    } else {
      buckets.set(key, [game]);
    }
  }

  const grouped: GroupedGameEntry[] = [];
  for (const versions of buckets.values()) {
    const sorted = [...versions].sort((a, b) => {
      const diff = scorePrimaryVersion(b) - scorePrimaryVersion(a);
      if (diff !== 0) return diff;
      return a.rom_filename.localeCompare(b.rom_filename, "pt-BR", {
        sensitivity: "base",
      });
    });

    const primary = sorted[0];
    let totalPlayCount = 0;
    let totalPlayTimeSeconds = 0;
    let latestTs = 0;
    let latestLastPlayed: string | null = null;
    let anyFavorite = false;

    for (const v of sorted) {
      totalPlayCount += v.play_count;
      totalPlayTimeSeconds += v.play_time_seconds ?? 0;
      if (v.favorite) anyFavorite = true;
      if (v.last_played) {
        const ts = Date.parse(v.last_played) || 0;
        if (ts > latestTs) {
          latestTs = ts;
          latestLastPlayed = v.last_played;
        }
      }
    }

    grouped.push({
      primary,
      versions: sorted,
      totalPlayCount,
      totalPlayTimeSeconds,
      latestLastPlayed,
      anyFavorite,
    });
  }

  return grouped;
}

/** Picks the best achievement summary across all versions of a grouped game. */
export function pickGroupAchievementSummary(
  group: GroupedGameEntry,
  achievementsByGameId: Record<string, GameAchievementsSummary>
): GameAchievementsSummary | undefined {
  let best: GameAchievementsSummary | undefined;
  for (const v of group.versions) {
    const candidate = achievementsByGameId[v.id];
    if (!candidate) continue;
    if (
      !best ||
      candidate.unlocked_count > best.unlocked_count ||
      (candidate.unlocked_count === best.unlocked_count &&
        candidate.total_count > best.total_count)
    ) {
      best = candidate;
    }
  }
  return best;
}

/** Formats the unified Activity column: e.g. `Hoje • 1h 05m (7x)` or `Nunca jogado`. */
export function formatActivitySummary(
  playCount: number,
  playTimeSeconds: number,
  lastPlayed: string | null
): string {
  if (playCount <= 0 && playTimeSeconds <= 0) {
    return "Nunca jogado";
  }
  const parts: string[] = [];
  const rel = formatRelativeLastPlayed(lastPlayed);
  if (rel && rel !== "—") {
    parts.push(rel);
  }
  const pt = formatPlayTime(playTimeSeconds);
  if (pt && pt !== "—") {
    parts.push(playCount > 0 ? `${pt} (${playCount}x)` : pt);
  } else if (playCount > 0) {
    parts.push(playCount === 1 ? "1 vez" : `${playCount} vezes`);
  }
  return parts.length > 0 ? parts.join(" • ") : "Nunca jogado";
}

/** Builds a concise label for a ROM version inside the version switcher. */
export function formatVersionLabel(game: GameEntry): string {
  const meta = parseRomFilenameMeta(game.rom_filename);
  const parts = [meta.format, meta.version, meta.region].filter(Boolean);
  return parts.length > 0 ? parts.join(" • ") : game.rom_filename;
}
