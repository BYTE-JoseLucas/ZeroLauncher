import React, { useEffect, useState } from "react";
import {
  Cpu,
  FolderOpen,
  Play,
  RefreshCw,
  SearchX,
  Star,
} from "lucide-react";
import { Button } from "@/components/ui/button";
import { ConsoleIcon, getConsoleMeta } from "@/components/ConsoleIcon";
import { getCoverImageUrl } from "@/services/api";
import { cn } from "@/lib/utils";
import type { ConsoleFilter, EmulatorStatus, GameEntry } from "@/types";

interface GameGridProps {
  games: GameEntry[];
  totalGamesInLibrary: number;
  selectedConsole: ConsoleFilter;
  searchQuery: string;
  emulators: EmulatorStatus[];
  coverVersion: number;
  onSelectGame: (game: GameEntry) => void;
  onQuickPlay: (game: GameEntry) => void;
  onOpenEmulators: () => void;
  onScanGames: () => void;
  onOpenFolder: (path: string) => void;
  onClearFilters: () => void;
}

export const GameGrid: React.FC<GameGridProps> = ({
  games,
  totalGamesInLibrary,
  selectedConsole,
  searchQuery,
  emulators,
  coverVersion,
  onSelectGame,
  onQuickPlay,
  onOpenEmulators,
  onScanGames,
  onOpenFolder,
  onClearFilters,
}) => {
  const [failedCovers, setFailedCovers] = useState<Record<string, true>>({});
  const installedCount = emulators.filter((e) => e.installed).length;

  useEffect(() => {
    setFailedCovers({});
  }, [coverVersion]);

  const activeEmu =
    selectedConsole !== "all"
      ? emulators.find((e) => e.entry.id === selectedConsole)
      : undefined;

  // Choose an ideal card aspect ratio based on the console(s) currently shown
  // while keeping object-contain so no box art (horizontal, square, or vertical) is ever cropped.
  const distinctConsoles = new Set(games.map((g) => g.console_id));
  const effectiveConsole =
    selectedConsole !== "all"
      ? selectedConsole
      : distinctConsoles.size === 1
        ? Array.from(distinctConsoles)[0]
        : "mixed";

  const cardAspectClass =
    effectiveConsole === "snes"
      ? "aspect-[4/3]"
      : effectiveConsole === "ps1" || effectiveConsole === "mixed"
        ? "aspect-square"
        : "aspect-[2/3]";

  const gridColsClass =
    effectiveConsole === "snes"
      ? "grid-cols-1 gap-4 sm:grid-cols-2 md:grid-cols-3 lg:grid-cols-4 xl:grid-cols-5"
      : effectiveConsole === "ps1" || effectiveConsole === "mixed"
        ? "grid-cols-2 gap-4 sm:grid-cols-3 md:grid-cols-4 lg:grid-cols-5 xl:grid-cols-6"
        : "grid-cols-2 gap-4 sm:grid-cols-3 md:grid-cols-4 lg:grid-cols-5 xl:grid-cols-6 2xl:grid-cols-7";

  if (games.length === 0) {
    // Empty state 1: Search or filter returned nothing while library has games
    if (searchQuery.trim().length > 0) {
      return (
        <div className="flex flex-1 flex-col items-center justify-center px-6 py-24 text-center">
          <div className="mb-4 flex h-14 w-14 items-center justify-center rounded-2xl border border-zinc-800 bg-zinc-900/80 text-zinc-400">
            <SearchX className="h-6 w-6" />
          </div>
          <h3 className="text-base font-semibold text-zinc-100">
            Nenhum jogo encontrado para "{searchQuery}"
          </h3>
          <p className="mt-1.5 max-w-md text-xs text-zinc-400">
            Verifique a ortografia ou limpe o filtro de console atual.
          </p>
          <Button variant="secondary" size="sm" onClick={onClearFilters} className="mt-5">
            Limpar busca e filtros
          </Button>
        </div>
      );
    }

    // Empty state 2: Specific console selected but emulator not installed yet
    if (activeEmu && !activeEmu.installed && !activeEmu.games_dir_exists) {
      return (
        <div className="flex flex-1 flex-col items-center justify-center px-6 py-24 text-center">
          <div className="mb-4 flex h-16 w-16 items-center justify-center rounded-2xl border border-zinc-800 bg-zinc-900/80 text-violet-400">
            <ConsoleIcon consoleId={activeEmu.entry.id} className="h-8 w-8" />
          </div>
          <h3 className="text-base font-semibold text-zinc-100">
            {activeEmu.entry.console_full_name} ainda não configurado
          </h3>
          <p className="mt-1.5 max-w-md text-xs leading-relaxed text-zinc-400">
            Instale o <strong>{activeEmu.entry.name}</strong> com 1 clique no
            gerenciador de Emuladores. As pastas{" "}
            <code className="rounded bg-zinc-800 px-1.5 py-0.5 text-zinc-200">
              {activeEmu.entry.id}/games
            </code>{" "}
            e{" "}
            <code className="rounded bg-zinc-800 px-1.5 py-0.5 text-zinc-200">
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

    // Empty state 3: No emulators installed and no games at all
    if (totalGamesInLibrary === 0 && installedCount === 0) {
      return (
        <div className="flex flex-1 flex-col items-center justify-center px-6 py-24 text-center">
          <div className="mb-4 flex h-16 w-16 items-center justify-center rounded-2xl border border-violet-500/30 bg-violet-500/10 text-violet-400">
            <Cpu className="h-8 w-8" />
          </div>
          <h3 className="text-lg font-semibold text-zinc-100">
            Sua biblioteca portátil está pronta!
          </h3>
          <p className="mt-2 max-w-md text-xs leading-relaxed text-zinc-400">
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

    // Empty state 4: Console directory exists (or emulators installed), waiting for ROMs
    const targetGamesDir =
      activeEmu?.games_dir ??
      emulators.find((e) => e.games_dir_exists)?.games_dir;

    return (
      <div className="flex flex-1 flex-col items-center justify-center px-6 py-24 text-center">
        <div className="mb-4 flex h-14 w-14 items-center justify-center rounded-2xl border border-zinc-800 bg-zinc-900/80 text-zinc-400">
          <FolderOpen className="h-6 w-6" />
        </div>
        <h3 className="text-base font-semibold text-zinc-100">
          Nenhum jogo encontrado
          {activeEmu ? ` em ${activeEmu.entry.console_name}` : ""}
        </h3>
        <p className="mt-1.5 max-w-md text-xs leading-relaxed text-zinc-400">
          Coloque suas ROMs / ISOs na pasta{" "}
          <code className="rounded bg-zinc-800 px-1.5 py-0.5 text-zinc-200">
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

  return (
    <div className="mx-auto w-full max-w-[1680px] px-5 py-6">
      <div className={cn("grid", gridColsClass)}>
        {games.map((game) => {
          const meta = getConsoleMeta(game.console_id);
          const coverSrc = getCoverImageUrl(game.cover_full_path, coverVersion);
          const showCover = Boolean(coverSrc) && !failedCovers[game.id];

          return (
            <div
              key={game.id}
              data-game-card="true"
              onClick={() => onSelectGame(game)}
              role="button"
              tabIndex={0}
              onKeyDown={(e) => {
                if (e.key === "Enter" || e.key === " ") {
                  e.preventDefault();
                  onSelectGame(game);
                }
              }}
              className="group flex flex-col text-left focus:outline-none cursor-pointer"
            >
              {/* Adaptive Cover Card (never crops horizontal, square, or vertical boxart) */}
              <div
                className={cn(
                  "relative w-full overflow-hidden rounded-xl border border-zinc-800/90 bg-zinc-900 shadow-lg shadow-black/40 transition-all duration-200 group-hover:-translate-y-1 group-hover:border-violet-500/60 group-hover:shadow-violet-950/40 group-focus-visible:ring-2 group-focus-visible:ring-violet-500",
                  cardAspectClass
                )}
              >
                {showCover && coverSrc ? (
                  <>
                    <img
                      src={coverSrc}
                      alt=""
                      aria-hidden="true"
                      loading="lazy"
                      className="pointer-events-none absolute inset-0 h-full w-full scale-110 object-cover opacity-40 blur-xl brightness-50"
                    />
                    <img
                      src={coverSrc}
                      alt={game.title}
                      loading="lazy"
                      onError={() =>
                        setFailedCovers((prev) => ({ ...prev, [game.id]: true }))
                      }
                      className="relative z-[1] h-full w-full object-contain p-1 drop-shadow-[0_6px_14px_rgba(0,0,0,0.65)] transition-transform duration-300 group-hover:scale-[1.03]"
                    />
                  </>
                ) : (
                  <div
                    className={cn(
                      "flex h-full w-full flex-col items-center justify-center bg-gradient-to-br p-4 text-center",
                      meta.gradient
                    )}
                  >
                    <div
                      className={cn(
                        "mb-3 flex h-12 w-12 items-center justify-center rounded-2xl border bg-zinc-950/60",
                        meta.accentBorder,
                        meta.accentText
                      )}
                    >
                      <ConsoleIcon consoleId={game.console_id} className="h-6 w-6" />
                    </div>
                    <span className="line-clamp-3 text-xs font-medium text-zinc-300/90">
                      {game.title}
                    </span>
                  </div>
                )}

                {/* Subtle bottom gradient for polish */}
                <div className="pointer-events-none absolute inset-x-0 bottom-0 z-[2] h-14 bg-gradient-to-t from-black/65 via-black/15 to-transparent opacity-60 transition-opacity group-hover:opacity-85" />

                {/* Discreet Console Badge (top-left) */}
                <div
                  className={cn(
                    "absolute left-2 top-2 z-10 flex items-center gap-1 rounded-md border px-1.5 py-0.5 text-[10px] font-semibold tracking-wide backdrop-blur-md",
                    "border-white/10 bg-zinc-950/75 text-zinc-100"
                  )}
                >
                  <ConsoleIcon
                    consoleId={game.console_id}
                    className={cn("h-3 w-3", meta.accentText)}
                  />
                  <span>{meta.label}</span>
                </div>

                {/* Favorite indicator (top-right) */}
                {game.favorite && (
                  <div className="absolute right-2 top-2 z-10 flex h-6 w-6 items-center justify-center rounded-full bg-zinc-950/75 text-amber-400 backdrop-blur-md">
                    <Star className="h-3.5 w-3.5 fill-amber-400" />
                  </div>
                )}

                {/* Quick Play floating button on hover */}
                <button
                  type="button"
                  title={`Jogar ${game.title}`}
                  onClick={(e) => {
                    e.stopPropagation();
                    onQuickPlay(game);
                  }}
                  className="absolute bottom-2.5 right-2.5 z-10 flex h-9 w-9 translate-y-1 items-center justify-center rounded-full bg-violet-600 text-white opacity-0 shadow-lg shadow-black/60 transition-all duration-150 hover:scale-105 hover:bg-violet-500 group-hover:translate-y-0 group-hover:opacity-100 cursor-pointer"
                >
                  <Play className="ml-0.5 h-4 w-4 fill-white" />
                </button>
              </div>

              {/* Game Title below card */}
              <div className="mt-2 px-0.5">
                <h3 className="line-clamp-2 text-[13px] font-medium leading-snug text-zinc-200 transition-colors group-hover:text-white">
                  {game.title}
                </h3>
                {game.release_year && (
                  <p className="mt-0.5 text-[11px] text-zinc-500">
                    {game.release_year}
                    {game.genre ? ` • ${game.genre}` : ""}
                  </p>
                )}
              </div>
            </div>
          );
        })}
      </div>
    </div>
  );
};
