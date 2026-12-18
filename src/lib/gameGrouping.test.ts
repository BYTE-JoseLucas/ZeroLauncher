import { describe, expect, it } from "vitest";
import {
  formatActivitySummary,
  groupGameVersions,
  normalizeGroupTitle,
} from "@/lib/gameGrouping";
import type { GameEntry } from "@/types";

function makeGame(
  overrides: Partial<GameEntry> & { id: string; title: string }
): GameEntry {
  return {
    id: overrides.id,
    console_id: overrides.console_id ?? "snes",
    title: overrides.title,
    clean_title: overrides.title,
    rom_filename: overrides.rom_filename ?? `${overrides.title} (USA).sfc`,
    rom_rel_path: `snes/games/${overrides.id}.sfc`,
    rom_full_path: `C:/Lib/snes/games/${overrides.id}.sfc`,
    file_size_bytes: 4 * 1024 * 1024,
    cover_file: null,
    cover_full_path: null,
    description: null,
    release_year: "1994",
    developer: null,
    genre: "Plataforma",
    favorite: overrides.favorite ?? false,
    play_count: overrides.play_count ?? 0,
    play_time_seconds: overrides.play_time_seconds ?? 0,
    last_played: overrides.last_played ?? null,
    custom_edited: false,
    metadata_source: null,
  };
}

describe("groupGameVersions", () => {
  it("groups duplicate ROM revisions on the same console and keeps different consoles separate", () => {
    const games = [
      makeGame({
        id: "dkc-v1",
        title: "Donkey Kong Country",
        rom_filename: "Donkey Kong Country (USA) (v1.2).smc",
        play_count: 1,
        play_time_seconds: 120,
      }),
      makeGame({
        id: "dkc-v2",
        title: "Donkey Kong Country",
        rom_filename: "Donkey Kong Country (USA) (Rev 2).sfc",
        play_count: 5,
        play_time_seconds: 3600,
        last_played: "2026-12-18T12:00:00Z",
      }),
      makeGame({
        id: "dkc-gba",
        console_id: "gba",
        title: "Donkey Kong Country",
        rom_filename: "Donkey Kong Country (USA).gba",
      }),
    ];

    const grouped = groupGameVersions(games);
    expect(grouped).toHaveLength(2);

    const snesGroup = grouped.find((g) => g.primary.console_id === "snes")!;
    expect(snesGroup.versions).toHaveLength(2);
    expect(snesGroup.primary.id).toBe("dkc-v2");
    expect(snesGroup.totalPlayCount).toBe(6);
    expect(snesGroup.totalPlayTimeSeconds).toBe(3720);
  });

  it("normalizes punctuation and parenthetical tags consistently", () => {
    expect(normalizeGroupTitle("Donkey Kong Country (Rev 2)")).toBe(
      normalizeGroupTitle("Donkey Kong Country [USA]")
    );
  });
});

describe("formatActivitySummary", () => {
  it("formats never played and played activity cleanly", () => {
    expect(formatActivitySummary(0, 0, null)).toBe("Nunca jogado");
    const today = new Date().toISOString();
    expect(formatActivitySummary(3, 3900, today)).toBe("Hoje • 1h 5m (3x)");
    expect(formatActivitySummary(1, 0, today)).toBe("Hoje • 1 vez");
  });
});
