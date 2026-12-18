import { describe, expect, it, vi } from "vitest";
import { fireEvent, render, screen } from "@testing-library/react";
import { GameList } from "@/components/GameList";
import { DEFAULT_VISIBLE_COLUMNS } from "@/components/TopBar";
import type { EmulatorStatus, GameEntry } from "@/types";

vi.mock("@tauri-apps/api/core", () => ({
  convertFileSrc: (p: string) => `asset://localhost/${encodeURIComponent(p)}`,
  invoke: vi.fn(),
}));

function makeGame(overrides: Partial<GameEntry> & { id: string; title: string }): GameEntry {
  return {
    id: overrides.id,
    console_id: overrides.console_id ?? "snes",
    title: overrides.title,
    clean_title: overrides.title,
    rom_filename: overrides.rom_filename ?? `${overrides.title} (USA).sfc`,
    rom_rel_path: overrides.rom_rel_path ?? `snes/games/${overrides.title}.sfc`,
    rom_full_path: overrides.rom_full_path ?? `C:/Library/snes/games/${overrides.title}.sfc`,
    file_size_bytes: overrides.file_size_bytes ?? 2 * 1024 * 1024,
    cover_file: overrides.cover_file ?? null,
    cover_full_path: overrides.cover_full_path ?? null,
    description: null,
    release_year: "1994",
    developer: null,
    genre: overrides.genre ?? "Plataforma",
    favorite: overrides.favorite ?? false,
    play_count: overrides.play_count ?? 0,
    play_time_seconds: overrides.play_time_seconds ?? 0,
    last_played: overrides.last_played ?? null,
    custom_edited: false,
    metadata_source: null,
  };
}

const snesEmulator: EmulatorStatus = {
  entry: {
    id: "snes",
    name: "Snes9x",
    console_name: "SNES",
    console_full_name: "Super Nintendo",
    description: "Emulador preciso de SNES",
    source_type: "github",
    repo: "snes9xgit/snes9x",
    api_base: null,
    asset_pattern: ".*\\.zip$",
    download_url: null,
    latest_version: "1.63",
    executable_name: "snes9x-x64.exe",
    executable_fallbacks: [],
    rom_extensions: ["sfc", "smc"],
    launch_args: ["{rom}"],
    screenscraper_system_id: 4,
    rawg_platform_id: 79,
    libretro_system_name: "Nintendo - Super Nintendo Entertainment System",
    requires_bios: false,
    bios_note: null,
    tier: "S",
    rating: 9.7,
    pros: "Precisão alta",
    cons: null,
  },
  installed: true,
  installed_version: "1.63",
  executable_found: true,
  executable_path: "C:/Library/.emulators/snes/snes9x-x64.exe",
  games_dir: "C:/Library/snes/games",
  saves_dir: "C:/Library/snes/saves",
  games_dir_exists: true,
  saves_configured: true,
  games_count: 2,
  bios_dir: null,
  bios_label: null,
  bios_ready: true,
  bios_files_count: 0,
  firmware_dir: null,
  firmware_ready: true,
  firmware_files_count: 0,
  mods_dir: null,
  mods_count: 0,
};

describe("GameList", () => {
  it("renders games sorted alphabetically and fires favorite & quick-play callbacks", () => {
    const onQuickPlay = vi.fn();
    const onToggleFavorite = vi.fn();
    const games = [
      makeGame({ id: "g2", title: "Super Metroid", play_time_seconds: 5400 }),
      makeGame({ id: "g1", title: "Chrono Trigger", play_time_seconds: 900, genre: "RPG" }),
    ];

    render(
      <GameList
        games={games}
        totalGamesInLibrary={2}
        selectedConsole="all"
        searchQuery=""
        onlyFavorites={false}
        onToggleOnlyFavorites={vi.fn()}
        emulators={[snesEmulator]}
        coverVersions={{}}
        density="comfortable"
        visibleColumns={DEFAULT_VISIBLE_COLUMNS}
        keyboardNavEnabled={false}
        onSelectGame={vi.fn()}
        onViewAddons={vi.fn()}
        onQuickPlay={onQuickPlay}
        onToggleFavorite={onToggleFavorite}
        onOpenEmulators={vi.fn()}
        onScanGames={vi.fn()}
        onOpenFolder={vi.fn()}
        onClearFilters={vi.fn()}
      />
    );

    const rows = screen.getAllByRole("row").slice(1);
    expect(rows).toHaveLength(2);
    expect(rows[0]).toHaveTextContent("Chrono Trigger");
    expect(rows[0]).toHaveTextContent("15 min");
    expect(rows[1]).toHaveTextContent("Super Metroid");
    expect(rows[1]).toHaveTextContent("1h 30m");

    // Click "Atividade" header to sort descending by activity / play time
    fireEvent.click(screen.getByText("Atividade"));
    const sortedRows = screen.getAllByRole("row").slice(1);
    expect(sortedRows[0]).toHaveTextContent("Super Metroid");

    // Trigger quick play & favorite on first row
    fireEvent.click(screen.getByTitle("Jogar Super Metroid"));
    expect(onQuickPlay).toHaveBeenCalledWith(expect.objectContaining({ id: "g2" }));

    fireEvent.click(screen.getAllByTitle("Adicionar aos favoritos")[0]);
    expect(onToggleFavorite).toHaveBeenCalledWith(expect.objectContaining({ id: "g2" }));
  });

  it("window-virtualizes libraries with more than 100 games", () => {
    const manyGames = Array.from({ length: 250 }, (_, i) =>
      makeGame({ id: `game-${i}`, title: `Game ${String(i).padStart(3, "0")}` })
    );

    const { container } = render(
      <main style={{ height: 600, overflowY: "auto" }}>
        <GameList
          games={manyGames}
          totalGamesInLibrary={250}
          selectedConsole="all"
          searchQuery=""
          onlyFavorites={false}
          onToggleOnlyFavorites={vi.fn()}
          emulators={[snesEmulator]}
          coverVersions={{}}
          density="comfortable"
          visibleColumns={DEFAULT_VISIBLE_COLUMNS}
          keyboardNavEnabled={false}
          onSelectGame={vi.fn()}
          onViewAddons={vi.fn()}
          onQuickPlay={vi.fn()}
          onToggleFavorite={vi.fn()}
          onOpenEmulators={vi.fn()}
          onScanGames={vi.fn()}
          onOpenFolder={vi.fn()}
          onClearFilters={vi.fn()}
        />
      </main>
    );

    const renderedCards = container.querySelectorAll("tr[data-game-card='true']");
    expect(renderedCards.length).toBeGreaterThan(0);
    expect(renderedCards.length).toBeLessThan(100);
  });

  it("renders and sorts by the Achievements / Local Trophies column", () => {
    const games = [
      makeGame({ id: "g1", title: "Chrono Trigger" }),
      makeGame({ id: "g2", title: "Super Metroid" }),
    ];

    render(
      <GameList
        games={games}
        totalGamesInLibrary={2}
        selectedConsole="all"
        searchQuery=""
        onlyFavorites={false}
        onToggleOnlyFavorites={vi.fn()}
        emulators={[snesEmulator]}
        achievementsByGameId={{
          g1: {
            game_id: "g1",
            provider: "retroachievements",
            external_id: "319",
            external_url: "https://retroachievements.org/game/319",
            unlocked_count: 5,
            unlocked_hardcore_count: 5,
            total_count: 50,
            earned_points: 40,
            total_points: 500,
            completion_pct: 10,
            mastered: false,
            beaten: false,
            platinum_count: 0,
            gold_count: 0,
            silver_count: 0,
            bronze_count: 0,
            updated_at: "2026-12-18T00:00:00Z",
          },
          g2: {
            game_id: "g2",
            provider: "retroachievements",
            external_id: "446",
            external_url: "https://retroachievements.org/game/446",
            unlocked_count: 40,
            unlocked_hardcore_count: 40,
            total_count: 40,
            earned_points: 400,
            total_points: 400,
            completion_pct: 100,
            mastered: true,
            beaten: true,
            platinum_count: 0,
            gold_count: 0,
            silver_count: 0,
            bronze_count: 0,
            updated_at: "2026-12-18T00:00:00Z",
          },
        }}
        coverVersions={{}}
        density="comfortable"
        visibleColumns={DEFAULT_VISIBLE_COLUMNS}
        keyboardNavEnabled={false}
        onSelectGame={vi.fn()}
        onViewAddons={vi.fn()}
        onQuickPlay={vi.fn()}
        onToggleFavorite={vi.fn()}
        onOpenEmulators={vi.fn()}
        onScanGames={vi.fn()}
        onOpenFolder={vi.fn()}
        onClearFilters={vi.fn()}
      />
    );

    expect(screen.getByText("5/50")).toBeInTheDocument();
    expect(screen.getByText("40/40")).toBeInTheDocument();

    fireEvent.click(screen.getByText("Conquistas"));
    const rows = screen.getAllByRole("row").slice(1);
    expect(rows[0]).toHaveTextContent("Super Metroid");
  });
});
