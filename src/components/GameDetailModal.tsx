import React, { useEffect, useState } from "react";
import {
  Cpu,
  Edit3,
  ExternalLink,
  FolderOpen,
  HardDrive,
  ImagePlus,
  KeyRound,
  Loader2,
  Lock,
  Package,
  Play,
  Puzzle,
  Save,
  Sparkles,
  Star,
  Trophy,
  X,
} from "lucide-react";
import { Button } from "@/components/ui/button";
import { Input, Textarea } from "@/components/ui/input";
import { ConsoleIcon, getConsoleMeta } from "@/components/ConsoleIcon";
import { formatVersionLabel } from "@/lib/gameGrouping";
import { api, getCoverImageUrl, pickCoverImageDialog } from "@/services/api";
import {
  cn,
  formatBytes,
  formatLastPlayed,
  formatPlayTime,
  formatRelativeLastPlayed,
  parseRomFilenameMeta,
} from "@/lib/utils";
import type {
  EmulatorStatus,
  GameAchievementsDetail,
  GameAchievementsSummary,
  GameEntry,
  GameSaveInfo,
  UpdateGamePayload,
} from "@/types";

const RA_SUPPORTED_CONSOLES = new Set([
  "snes",
  "nes",
  "gba",
  "gamecube",
  "ps1",
  "ps2",
  "psp",
  "nds",
  "n64",
  "megadrive",
  "dreamcast",
]);
const LOCAL_TROPHY_CONSOLES = new Set(["ps3", "ps4", "psvita"]);

interface GameDetailModalProps {
  game: GameEntry | null;
  gameVersions?: GameEntry[];
  onSelectVersion?: (gameId: string) => void;
  workspacePath: string;
  emulator: EmulatorStatus | null;
  coverVersion: number;
  raConnected: boolean;
  raHasWebApiKey: boolean;
  onOpenRetroAchievements: () => void;
  onAchievementSummaryUpdated?: (summary: GameAchievementsSummary) => void;
  onClose: () => void;
  onPlay: (game: GameEntry) => Promise<void>;
  onOpenEmulators: () => void;
  onOpenFolder: (path: string) => void;
  onViewAddons: (game: GameEntry) => void;
  onSaveMetadata: (payload: UpdateGamePayload) => Promise<void>;
  onFetchOnlineMetadata: (gameId: string) => Promise<void>;
  onChangeLocalCover: (gameId: string, imagePath: string) => Promise<void>;
}

const BANNER_GRADIENTS: Record<string, [string, string]> = {
  switch: ["#e11d48", "#881337"],
  snes: ["#7c3aed", "#312e81"],
  ps1: ["#475569", "#0f172a"],
  ps2: ["#2563eb", "#172554"],
  gamecube: ["#4f46e5", "#1e1b4b"],
};

export const GameDetailModal: React.FC<GameDetailModalProps> = ({
  game,
  gameVersions = [],
  onSelectVersion,
  workspacePath,
  emulator,
  coverVersion,
  raConnected,
  raHasWebApiKey,
  onOpenRetroAchievements,
  onAchievementSummaryUpdated,
  onClose,
  onPlay,
  onOpenEmulators,
  onOpenFolder,
  onViewAddons,
  onSaveMetadata,
  onFetchOnlineMetadata,
  onChangeLocalCover,
}) => {
  const [editing, setEditing] = useState(false);
  const [title, setTitle] = useState("");
  const [description, setDescription] = useState("");
  const [releaseYear, setReleaseYear] = useState("");
  const [developer, setDeveloper] = useState("");
  const [genre, setGenre] = useState("");
  const [busyAction, setBusyAction] = useState<
    "play" | "save" | "scrape" | "cover" | null
  >(null);
  const [coverLoadError, setCoverLoadError] = useState(false);
  const [saveInfo, setSaveInfo] = useState<GameSaveInfo | null>(null);
  const [achDetail, setAchDetail] = useState<GameAchievementsDetail | null>(null);
  const [achLoading, setAchLoading] = useState(false);
  const [achFilter, setAchFilter] = useState<"all" | "unlocked" | "locked">("all");

  useEffect(() => {
    if (game) {
      setTitle(game.title);
      setDescription(game.description ?? "");
      setReleaseYear(game.release_year ?? "");
      setDeveloper(game.developer ?? "");
      setGenre(game.genre ?? "");
      setEditing(false);
      setCoverLoadError(false);
      api
        .getGameSaveInfo(workspacePath, game.console_id, game.rom_filename)
        .then(setSaveInfo)
        .catch(() => setSaveInfo(null));
    } else {
      setSaveInfo(null);
    }
  }, [game, coverVersion, workspacePath]);

  useEffect(() => {
    if (!game) {
      setAchDetail(null);
      setAchLoading(false);
      return;
    }
    const isLocalTrophy = LOCAL_TROPHY_CONSOLES.has(game.console_id);
    const isRaConsole = RA_SUPPORTED_CONSOLES.has(game.console_id);
    if (!isLocalTrophy && !(isRaConsole && raConnected && raHasWebApiKey)) {
      setAchDetail(null);
      setAchLoading(false);
      return;
    }

    let cancelled = false;
    setAchLoading(true);
    setAchFilter("all");
    api
      .getGameAchievementsDetail(workspacePath, game.id)
      .then((detail) => {
        if (cancelled) return;
        setAchDetail(detail);
        if (detail && onAchievementSummaryUpdated) {
          onAchievementSummaryUpdated(detail.summary);
        }
      })
      .catch(() => {
        if (!cancelled) setAchDetail(null);
      })
      .finally(() => {
        if (!cancelled) setAchLoading(false);
      });
    return () => {
      cancelled = true;
    };
  }, [game, workspacePath, raConnected, raHasWebApiKey, onAchievementSummaryUpdated]);

  useEffect(() => {
    if (!game) return;
    const onKeyDown = (e: KeyboardEvent) => {
      if (e.key === "Escape") {
        e.preventDefault();
        onClose();
      }
    };
    window.addEventListener("keydown", onKeyDown);
    return () => window.removeEventListener("keydown", onKeyDown);
  }, [game, onClose]);

  if (!game) return null;

  const meta = getConsoleMeta(game.console_id);
  const coverSrc = getCoverImageUrl(game.cover_full_path, coverVersion);
  const hasCover = Boolean(coverSrc) && !coverLoadError;
  const romMeta = parseRomFilenameMeta(game.rom_filename);
  const emulatorInstalled = emulator?.installed ?? false;
  const emulatorName = emulator?.entry.name ?? "Emulador";
  const needsSystemFiles =
    emulatorInstalled &&
    ((emulator?.entry.requires_bios &&
      emulator.entry.id !== "nds" &&
      !emulator.bios_ready) ||
      (Boolean(emulator?.firmware_dir) && !emulator?.firmware_ready));
  const [gradFrom, gradTo] =
    BANNER_GRADIENTS[game.console_id] ?? ["#6d5dfc", "#1e1b4b"];

  const handlePlayClick = async () => {
    setBusyAction("play");
    try {
      await onPlay(game);
    } finally {
      setBusyAction(null);
    }
  };

  const handleToggleFavorite = async () => {
    await onSaveMetadata({
      game_id: game.id,
      title: game.title,
      description: game.description,
      release_year: game.release_year,
      developer: game.developer,
      genre: game.genre,
      favorite: !game.favorite,
    });
  };

  const handleSaveEdit = async (e: React.FormEvent) => {
    e.preventDefault();
    setBusyAction("save");
    try {
      await onSaveMetadata({
        game_id: game.id,
        title: title.trim() || game.clean_title,
        description: description.trim() || null,
        release_year: releaseYear.trim() || null,
        developer: developer.trim() || null,
        genre: genre.trim() || null,
        favorite: game.favorite,
      });
      setEditing(false);
    } finally {
      setBusyAction(null);
    }
  };

  const handlePickCover = async () => {
    const file = await pickCoverImageDialog();
    if (!file) return;
    setBusyAction("cover");
    try {
      await onChangeLocalCover(game.id, file);
    } finally {
      setBusyAction(null);
    }
  };

  const handleScrape = async () => {
    setBusyAction("scrape");
    try {
      await onFetchOnlineMetadata(game.id);
    } finally {
      setBusyAction(null);
    }
  };

  return (
    <>
      {/* Backdrop */}
      <div
        onClick={onClose}
        className="fixed inset-0 z-40 bg-black/60 backdrop-blur-[2px] transition-opacity"
      />

      {/* Right Slide-Over Drawer (Ficha Técnica) */}
      <aside
        role="dialog"
        aria-modal="true"
        aria-label={`Ficha Técnica de ${game.title}`}
        className="fixed right-0 top-0 z-50 flex h-full w-full max-w-md flex-col border-l border-[#242838] bg-[#13151d] shadow-2xl"
      >
        {/* Header */}
        <div className="flex items-center justify-between border-b border-[#242838] px-5 py-4">
          <div className="flex items-center gap-2">
            <span className="text-xs font-semibold uppercase tracking-wider text-[#8b92a8]">
              Ficha Técnica
            </span>
            {game.metadata_source && (
              <span className="rounded-md bg-[#1a1d28] px-2 py-0.5 text-[10px] text-[#8b92a8]">
                {game.metadata_source}
              </span>
            )}
          </div>
          <div className="flex items-center gap-1">
            <button
              type="button"
              onClick={handleToggleFavorite}
              title={
                game.favorite
                  ? "Remover dos favoritos"
                  : "Adicionar aos favoritos"
              }
              className={cn(
                "rounded-lg p-1.5 transition-colors hover:bg-[#1a1d28] cursor-pointer",
                game.favorite
                  ? "text-amber-400"
                  : "text-[#8b92a8] hover:text-amber-300"
              )}
            >
              <Star
                className={cn("h-4 w-4", game.favorite && "fill-current")}
              />
            </button>
            <button
              type="button"
              onClick={() => setEditing((v) => !v)}
              title={editing ? "Voltar para visualização" : "Editar metadados"}
              className={cn(
                "rounded-lg p-1.5 transition-colors hover:bg-[#1a1d28] cursor-pointer",
                editing
                  ? "bg-[#6d5dfc]/20 text-[#6d5dfc]"
                  : "text-[#8b92a8] hover:text-[#f3f4f6]"
              )}
            >
              <Edit3 className="h-4 w-4" />
            </button>
            <button
              type="button"
              onClick={onClose}
              title="Fechar (Esc)"
              className="rounded-lg p-1.5 text-[#8b92a8] transition-colors hover:bg-[#1a1d28] hover:text-[#f3f4f6] cursor-pointer"
            >
              <X className="h-5 w-5" />
            </button>
          </div>
        </div>

        {/* Body */}
        <div className="flex-1 space-y-5 overflow-y-auto p-5">
          {!editing ? (
            <>
              {/* Game Banner */}
              <div
                className="relative overflow-hidden rounded-2xl border border-white/10 p-5 shadow-lg"
                style={{
                  background: `linear-gradient(135deg, ${gradFrom}, ${gradTo})`,
                }}
              >
                {hasCover && coverSrc && (
                  <img
                    src={coverSrc}
                    alt=""
                    aria-hidden="true"
                    className="pointer-events-none absolute inset-0 h-full w-full scale-105 object-cover opacity-25 blur-md"
                  />
                )}
                <div className="relative z-10 flex items-center gap-4">
                  {hasCover && coverSrc && (
                    <div className="h-20 w-20 shrink-0 overflow-hidden rounded-xl border border-white/15 bg-black/40 shadow-lg">
                      <img
                        src={coverSrc}
                        alt={game.title}
                        onError={() => setCoverLoadError(true)}
                        className="h-full w-full object-cover"
                      />
                    </div>
                  )}
                  <div className="min-w-0 flex-1">
                    <span className="mb-1.5 inline-flex items-center gap-1 rounded-md border border-white/15 bg-black/40 px-2 py-0.5 text-[11px] font-bold text-white backdrop-blur-sm">
                      <ConsoleIcon
                        consoleId={game.console_id}
                        className="h-3 w-3"
                      />
                      {meta.label}
                    </span>
                    <h2 className="text-lg font-bold leading-tight text-white drop-shadow">
                      {game.title}
                    </h2>
                    <p className="mt-1 text-xs text-white/80">
                      {[game.genre || meta.fullName, romMeta.region, game.release_year]
                        .filter(Boolean)
                        .join(" • ")}
                    </p>
                  </div>
                </div>
              </div>

              {/* Version Switcher when 2+ ROM revisions are grouped */}
              {gameVersions.length > 1 && onSelectVersion && (
                <div className="rounded-xl border border-[#242838] bg-[#0b0c10]/70 p-3">
                  <div className="mb-2 flex items-center justify-between text-[11px] font-semibold text-[#8b92a8]">
                    <span>Versão da ROM ({gameVersions.length} disponíveis)</span>
                  </div>
                  <div className="flex flex-wrap gap-1.5">
                    {gameVersions.map((ver) => {
                      const active = ver.id === game.id;
                      return (
                        <button
                          key={ver.id}
                          type="button"
                          onClick={() => onSelectVersion(ver.id)}
                          title={ver.rom_filename}
                          className={cn(
                            "rounded-lg border px-2.5 py-1 text-[11px] font-medium transition-colors cursor-pointer",
                            active
                              ? "border-[#6d5dfc] bg-[#6d5dfc]/20 text-indigo-200"
                              : "border-[#242838] bg-[#13151d] text-[#8b92a8] hover:border-[#353b52] hover:text-[#f3f4f6]"
                          )}
                        >
                          {formatVersionLabel(ver)}
                        </button>
                      );
                    })}
                  </div>
                </div>
              )}

              {/* Cover Actions */}
              <div className="grid grid-cols-2 gap-2">
                <Button
                  variant="outline"
                  size="sm"
                  onClick={handlePickCover}
                  disabled={busyAction !== null}
                  className="h-8 border-[#242838] bg-[#0b0c10]/70 text-[11px] text-[#f3f4f6] hover:bg-[#1a1d28]"
                >
                  {busyAction === "cover" ? (
                    <Loader2 className="h-3.5 w-3.5 animate-spin" />
                  ) : (
                    <ImagePlus className="h-3.5 w-3.5" />
                  )}
                  Capa Local
                </Button>
                <Button
                  variant="outline"
                  size="sm"
                  onClick={handleScrape}
                  disabled={busyAction !== null}
                  className="h-8 border-[#242838] bg-[#0b0c10]/70 text-[11px] text-[#f3f4f6] hover:bg-[#1a1d28]"
                >
                  {busyAction === "scrape" ? (
                    <Loader2 className="h-3.5 w-3.5 animate-spin" />
                  ) : (
                    <Sparkles className="h-3.5 w-3.5 text-[#6d5dfc]" />
                  )}
                  Auto Capa
                </Button>
              </div>

              {/* Quick Stats (4 cards) */}
              <div className="grid grid-cols-2 gap-2.5 sm:grid-cols-4">
                <div className="rounded-xl border border-[#242838] bg-[#0b0c10]/70 p-3">
                  <div className="text-[10px] uppercase tracking-wider text-[#8b92a8]">
                    Tempo Jogado
                  </div>
                  <div className="mt-1 text-xs font-semibold text-indigo-200 tabular-nums">
                    {(game.play_time_seconds ?? 0) > 0
                      ? formatPlayTime(game.play_time_seconds)
                      : "0 min"}
                  </div>
                </div>
                <div className="rounded-xl border border-[#242838] bg-[#0b0c10]/70 p-3">
                  <div className="text-[10px] uppercase tracking-wider text-[#8b92a8]">
                    Execuções
                  </div>
                  <div className="mt-1 text-xs font-semibold text-[#f3f4f6] tabular-nums">
                    {game.play_count > 0
                      ? game.play_count === 1
                        ? "1 vez"
                        : `${game.play_count} vezes`
                      : "Nunca jogado"}
                  </div>
                </div>
                <div className="rounded-xl border border-[#242838] bg-[#0b0c10]/70 p-3">
                  <div className="text-[10px] uppercase tracking-wider text-[#8b92a8]">
                    Última Vez
                  </div>
                  <div className="mt-1 text-xs font-semibold text-[#f3f4f6] tabular-nums">
                    {formatRelativeLastPlayed(game.last_played)}
                  </div>
                </div>
                <div className="rounded-xl border border-[#242838] bg-[#0b0c10]/70 p-3">
                  <div className="text-[10px] uppercase tracking-wider text-[#8b92a8]">
                    Tamanho
                  </div>
                  <div className="mt-1 text-xs font-semibold text-[#f3f4f6] tabular-nums">
                    {formatBytes(game.file_size_bytes)}
                  </div>
                </div>
              </div>

              {/* Technical Spec Table */}
              <div className="divide-y divide-[#242838]/70 rounded-xl border border-[#242838] bg-[#0b0c10]/50 text-xs">
                <div className="flex items-center justify-between px-3.5 py-2.5">
                  <span className="text-[#8b92a8]">Emulador / Core</span>
                  <span className="font-medium text-[#f3f4f6]">
                    {emulatorName}
                  </span>
                </div>
                <div className="flex items-center justify-between px-3.5 py-2.5">
                  <span className="text-[#8b92a8]">Status</span>
                  {!emulatorInstalled ? (
                    <span className="inline-flex items-center gap-1.5 text-xs font-medium text-zinc-400">
                      <span className="h-2 w-2 rounded-full bg-zinc-500" />
                      Não instalado
                    </span>
                  ) : needsSystemFiles ? (
                    <span className="inline-flex items-center gap-1.5 text-xs font-medium text-amber-400">
                      <span className="h-2 w-2 rounded-full bg-amber-400" />
                      Requer BIOS / keys
                    </span>
                  ) : (
                    <span className="inline-flex items-center gap-1.5 text-xs font-medium text-emerald-400">
                      <span className="h-2 w-2 rounded-full bg-emerald-400" />
                      Pronto para jogar
                    </span>
                  )}
                </div>
                <div className="flex items-center justify-between px-3.5 py-2.5">
                  <span className="text-[#8b92a8]">Formato / Versão</span>
                  <span className="font-medium text-[#f3f4f6]">
                    {romMeta.format}
                    {romMeta.version ? ` (${romMeta.version})` : ""}
                  </span>
                </div>
                {romMeta.region && (
                  <div className="flex items-center justify-between px-3.5 py-2.5">
                    <span className="text-[#8b92a8]">Região</span>
                    <span className="font-medium text-[#f3f4f6]">
                      {romMeta.region}
                    </span>
                  </div>
                )}
                {game.release_year && (
                  <div className="flex items-center justify-between px-3.5 py-2.5">
                    <span className="text-[#8b92a8]">Ano</span>
                    <span className="font-medium text-[#f3f4f6] tabular-nums">
                      {game.release_year}
                    </span>
                  </div>
                )}
                {game.developer && (
                  <div className="flex items-center justify-between px-3.5 py-2.5">
                    <span className="text-[#8b92a8]">Estúdio</span>
                    <span className="font-medium text-[#f3f4f6]">
                      {game.developer}
                    </span>
                  </div>
                )}
              </div>

              {/* Emulator Folders Quick Access */}
              {emulator && (
                <div>
                  <div className="mb-1.5 text-[11px] font-semibold text-[#8b92a8]">
                    Pastas • {emulatorName}
                  </div>
                  <div className="flex flex-wrap gap-2">
                    <button
                      type="button"
                      onClick={() => onOpenFolder(emulator.games_dir)}
                      title={emulator.games_dir}
                      className="inline-flex items-center gap-1.5 rounded-lg border border-[#242838] bg-[#0b0c10]/70 px-2.5 py-1.5 text-[11px] font-medium text-[#f3f4f6] transition-colors hover:bg-[#1a1d28] cursor-pointer"
                    >
                      <FolderOpen className="h-3.5 w-3.5 text-[#8b92a8]" />
                      <span>Games</span>
                    </button>

                    <button
                      type="button"
                      onClick={() => onOpenFolder(emulator.saves_dir)}
                      title={emulator.saves_dir}
                      className="inline-flex items-center gap-1.5 rounded-lg border border-[#242838] bg-[#0b0c10]/70 px-2.5 py-1.5 text-[11px] font-medium text-[#f3f4f6] transition-colors hover:bg-[#1a1d28] cursor-pointer"
                    >
                      <Save className="h-3.5 w-3.5 text-emerald-400" />
                      <span>Saves</span>
                    </button>

                    {emulator.mods_dir && (
                      <button
                        type="button"
                        onClick={() => {
                          if (emulator.mods_dir) onOpenFolder(emulator.mods_dir);
                        }}
                        title={emulator.mods_dir}
                        className="inline-flex items-center gap-1.5 rounded-lg border border-[#242838] bg-[#0b0c10]/70 px-2.5 py-1.5 text-[11px] font-medium text-[#f3f4f6] transition-colors hover:bg-[#1a1d28] cursor-pointer"
                      >
                        <Puzzle className="h-3.5 w-3.5 text-[#6d5dfc]" />
                        <span>Mods / DLCs</span>
                      </button>
                    )}

                    {emulator.bios_dir && (
                      <button
                        type="button"
                        onClick={() => {
                          if (emulator.bios_dir) onOpenFolder(emulator.bios_dir);
                        }}
                        title={emulator.bios_dir}
                        className="inline-flex items-center gap-1.5 rounded-lg border border-[#242838] bg-[#0b0c10]/70 px-2.5 py-1.5 text-[11px] font-medium text-[#f3f4f6] transition-colors hover:bg-[#1a1d28] cursor-pointer"
                      >
                        {game.console_id === "switch" ||
                        game.console_id === "switch_eden" ? (
                          <KeyRound className="h-3.5 w-3.5 text-amber-400" />
                        ) : (
                          <Cpu className="h-3.5 w-3.5 text-sky-400" />
                        )}
                        <span>
                          {emulator.bios_label ??
                            (game.console_id === "switch" ||
                            game.console_id === "switch_eden"
                              ? "Keys"
                              : "BIOS")}
                        </span>
                        <span
                          className={cn(
                            "h-1.5 w-1.5 rounded-full",
                            emulator.bios_ready
                              ? "bg-emerald-400"
                              : "bg-amber-400"
                          )}
                        />
                      </button>
                    )}

                    {emulator.firmware_dir && (
                      <button
                        type="button"
                        onClick={() => {
                          if (emulator.firmware_dir) {
                            onOpenFolder(emulator.firmware_dir);
                          }
                        }}
                        title={emulator.firmware_dir}
                        className="inline-flex items-center gap-1.5 rounded-lg border border-[#242838] bg-[#0b0c10]/70 px-2.5 py-1.5 text-[11px] font-medium text-[#f3f4f6] transition-colors hover:bg-[#1a1d28] cursor-pointer"
                      >
                        <HardDrive className="h-3.5 w-3.5 text-rose-400" />
                        <span>Firmware</span>
                        <span
                          className={cn(
                            "h-1.5 w-1.5 rounded-full",
                            emulator.firmware_ready
                              ? "bg-emerald-400"
                              : "bg-amber-400"
                          )}
                        />
                      </button>
                    )}
                  </div>

                  {emulator.mods_dir && (
                    <button
                      type="button"
                      onClick={() => onViewAddons(game)}
                      className="mt-2 inline-flex w-full items-center justify-center gap-1.5 rounded-lg border border-[#6d5dfc]/35 bg-[#6d5dfc]/10 px-3 py-2 text-xs font-semibold text-indigo-200 transition-colors hover:bg-[#6d5dfc]/20 cursor-pointer"
                    >
                      <Package className="h-3.5 w-3.5 text-[#6d5dfc]" />
                      <span>Ver Mods, DLCs e Updates instalados</span>
                    </button>
                  )}
                </div>
              )}

              {/* Portable Save Status */}
              {saveInfo?.has_save && (
                <div className="flex items-center justify-between gap-2 rounded-xl border border-emerald-500/30 bg-emerald-950/25 px-3.5 py-2.5 text-xs text-emerald-300">
                  <span className="flex items-center gap-2 truncate">
                    <Save className="h-3.5 w-3.5 shrink-0 text-emerald-400" />
                    <span className="truncate">
                      Save portátil ({saveInfo.files_count} arquivo
                      {saveInfo.files_count > 1 ? "s" : ""})
                      {saveInfo.saved_at
                        ? ` • ${formatLastPlayed(saveInfo.saved_at)}`
                        : ""}
                    </span>
                  </span>
                  <button
                    type="button"
                    onClick={() => onOpenFolder(saveInfo.save_dir)}
                    className="inline-flex shrink-0 items-center gap-1 rounded-md bg-emerald-500/20 px-2 py-1 text-[10px] font-semibold text-emerald-200 hover:bg-emerald-500/30 cursor-pointer"
                    title={saveInfo.save_dir}
                  >
                    <FolderOpen className="h-3 w-3" />
                    Pasta
                  </button>
                </div>
              )}

              {/* Achievements / Local Trophies Section */}
              {(RA_SUPPORTED_CONSOLES.has(game.console_id) ||
                LOCAL_TROPHY_CONSOLES.has(game.console_id)) && (
                <div className="rounded-xl border border-[#242838] bg-[#0b0c10]/60 p-3.5">
                  <div className="flex items-center justify-between gap-2">
                    <div className="flex items-center gap-2 text-xs font-semibold text-[#f3f4f6]">
                      <Trophy
                        className={cn(
                          "h-3.5 w-3.5",
                          LOCAL_TROPHY_CONSOLES.has(game.console_id)
                            ? "text-sky-400"
                            : "text-amber-400"
                        )}
                      />
                      <span>
                        {LOCAL_TROPHY_CONSOLES.has(game.console_id)
                          ? "Troféus Locais (Offline)"
                          : "Conquistas (RetroAchievements)"}
                      </span>
                    </div>
                    {achDetail?.summary.external_url && (
                      <button
                        type="button"
                        onClick={() =>
                          api.openExternalUrl(achDetail.summary.external_url!)
                        }
                        className="inline-flex items-center gap-1 text-[11px] font-medium text-amber-400 hover:text-amber-300 cursor-pointer"
                      >
                        <ExternalLink className="h-3 w-3" />
                        Ver no site
                      </button>
                    )}
                  </div>

                  {achLoading ? (
                    <div className="mt-3 flex items-center gap-2 text-xs text-[#8b92a8]">
                      <Loader2 className="h-3.5 w-3.5 animate-spin text-amber-400" />
                      <span>Carregando conquistas...</span>
                    </div>
                  ) : achDetail ? (
                    <div className="mt-2.5 space-y-2.5">
                      <div className="flex flex-wrap items-center justify-between gap-2 text-xs">
                        <span className="font-semibold text-[#f3f4f6] tabular-nums">
                          {achDetail.summary.unlocked_count}/
                          {achDetail.summary.total_count} (
                          {achDetail.summary.completion_pct}%)
                          {achDetail.summary.total_points > 0 && (
                            <span className="ml-1.5 font-normal text-[#8b92a8]">
                              • {achDetail.summary.earned_points}/
                              {achDetail.summary.total_points} pts
                            </span>
                          )}
                        </span>
                        <div className="inline-flex rounded-lg border border-[#242838] bg-[#13151d] p-0.5 text-[10px]">
                          {(
                            [
                              { id: "all", label: "Todas" },
                              { id: "unlocked", label: "Obtidas" },
                              { id: "locked", label: "Pendentes" },
                            ] as const
                          ).map((tab) => (
                            <button
                              key={tab.id}
                              type="button"
                              onClick={() => setAchFilter(tab.id)}
                              className={cn(
                                "rounded px-2 py-0.5 font-medium transition-colors cursor-pointer",
                                achFilter === tab.id
                                  ? "bg-[#242838] text-[#f3f4f6]"
                                  : "text-[#8b92a8] hover:text-[#f3f4f6]"
                              )}
                            >
                              {tab.label}
                            </button>
                          ))}
                        </div>
                      </div>

                      <div className="h-1.5 overflow-hidden rounded-full bg-[#242838]">
                        <div
                          className={cn(
                            "h-full rounded-full transition-all",
                            achDetail.summary.provider === "local_trophy"
                              ? "bg-sky-400"
                              : "bg-amber-400"
                          )}
                          style={{
                            width: `${Math.min(100, achDetail.summary.completion_pct)}%`,
                          }}
                        />
                      </div>

                      {achDetail.warning && (
                        <p className="rounded-lg border border-amber-500/25 bg-amber-500/10 px-2.5 py-1.5 text-[11px] leading-relaxed text-amber-200">
                          {achDetail.warning}
                        </p>
                      )}

                      <div className="max-h-60 space-y-1.5 overflow-y-auto pr-1">
                        {achDetail.achievements
                          .filter((a) =>
                            achFilter === "all"
                              ? true
                              : achFilter === "unlocked"
                                ? a.unlocked
                                : !a.unlocked
                          )
                          .map((a) => {
                            const badgeSrc = getCoverImageUrl(a.badge_full_path);
                            return (
                              <div
                                key={a.id}
                                className={cn(
                                  "flex items-start gap-2.5 rounded-lg border px-2.5 py-2 text-xs",
                                  a.unlocked
                                    ? "border-amber-500/25 bg-[#13151d]"
                                    : "border-[#242838]/70 bg-[#13151d]/50 opacity-75"
                                )}
                              >
                                {badgeSrc ? (
                                  <img
                                    src={badgeSrc}
                                    alt={a.title}
                                    loading="lazy"
                                    className={cn(
                                      "h-9 w-9 shrink-0 rounded-md object-cover",
                                      !a.unlocked && "grayscale opacity-70"
                                    )}
                                  />
                                ) : (
                                  <div className="flex h-9 w-9 shrink-0 items-center justify-center rounded-md border border-[#242838] bg-[#0b0c10]">
                                    {a.unlocked ? (
                                      <Trophy className="h-4 w-4 text-amber-400" />
                                    ) : (
                                      <Lock className="h-3.5 w-3.5 text-[#8b92a8]" />
                                    )}
                                  </div>
                                )}
                                <div className="min-w-0 flex-1">
                                  <div className="flex items-center justify-between gap-2">
                                    <span className="truncate font-semibold text-[#f3f4f6]">
                                      {a.title}
                                    </span>
                                    <span className="shrink-0 text-[10px] font-semibold text-amber-300 tabular-nums">
                                      {a.points} pts
                                    </span>
                                  </div>
                                  {a.description && (
                                    <p className="mt-0.5 text-[11px] leading-snug text-[#8b92a8]">
                                      {a.description}
                                    </p>
                                  )}
                                  {a.unlocked && a.unlocked_at && (
                                    <div className="mt-1 text-[10px] text-emerald-400">
                                      Desbloqueada em{" "}
                                      {formatLastPlayed(a.unlocked_at)}
                                      {a.unlocked_hardcore &&
                                        achDetail.summary.provider ===
                                          "retroachievements" &&
                                        " • Hardcore"}
                                    </div>
                                  )}
                                </div>
                              </div>
                            );
                          })}
                      </div>
                    </div>
                  ) : LOCAL_TROPHY_CONSOLES.has(game.console_id) ? (
                    <p className="mt-2 text-[11px] text-[#8b92a8]">
                      Nenhum arquivo de troféus encontrado ainda para este jogo
                      no emulador. Inicie o jogo uma vez para gerar os dados de
                      troféus.
                    </p>
                  ) : !raConnected || !raHasWebApiKey ? (
                    <div className="mt-2 flex flex-wrap items-center justify-between gap-2">
                      <span className="text-[11px] text-[#8b92a8]">
                        {!raConnected
                          ? "Conecte sua conta RetroAchievements (opcional) para ver conquistas."
                          : "Adicione sua Web API Key no menu RetroAchievements para listar conquistas."}
                      </span>
                      <button
                        type="button"
                        onClick={onOpenRetroAchievements}
                        className="rounded-lg border border-amber-500/35 bg-amber-500/10 px-2.5 py-1 text-[11px] font-semibold text-amber-300 hover:bg-amber-500/20 cursor-pointer"
                      >
                        Configurar RA
                      </button>
                    </div>
                  ) : (
                    <p className="mt-2 text-[11px] text-[#8b92a8]">
                      Nenhuma correspondência encontrada no catálogo do
                      RetroAchievements para esta ROM.
                    </p>
                  )}
                </div>
              )}

              {/* Synopsis */}
              {game.description && (
                <div>
                  <div className="mb-1.5 text-[11px] font-semibold text-[#8b92a8]">
                    Sinopse
                  </div>
                  <p className="whitespace-pre-line rounded-xl border border-[#242838] bg-[#0b0c10]/50 p-3 text-xs leading-relaxed text-[#f3f4f6]/90">
                    {game.description}
                  </p>
                </div>
              )}

              {/* ROM Path */}
              <div>
                <div className="mb-1.5 text-[11px] font-semibold text-[#8b92a8]">
                  Caminho da ROM
                </div>
                <div className="select-all break-all rounded-xl border border-[#242838] bg-[#0b0c10] p-3 font-mono text-[11px] text-indigo-200">
                  {game.rom_full_path}
                </div>
              </div>
            </>
          ) : (
            /* Edit Metadata Form */
            <form onSubmit={handleSaveEdit} className="flex flex-col gap-3.5">
              <div className="text-sm font-semibold text-[#f3f4f6]">
                Editar Metadados
              </div>

              <div>
                <label className="mb-1 block text-xs font-medium text-[#8b92a8]">
                  Título Oficial
                </label>
                <Input
                  value={title}
                  onChange={(e) => setTitle(e.target.value)}
                  placeholder="Nome do jogo"
                  required
                />
              </div>

              <div className="grid grid-cols-2 gap-2.5">
                <div>
                  <label className="mb-1 block text-xs font-medium text-[#8b92a8]">
                    Gênero
                  </label>
                  <Input
                    value={genre}
                    onChange={(e) => setGenre(e.target.value)}
                    placeholder="Ação / RPG"
                  />
                </div>
                <div>
                  <label className="mb-1 block text-xs font-medium text-[#8b92a8]">
                    Ano
                  </label>
                  <Input
                    value={releaseYear}
                    onChange={(e) => setReleaseYear(e.target.value)}
                    placeholder="1994"
                  />
                </div>
              </div>

              <div>
                <label className="mb-1 block text-xs font-medium text-[#8b92a8]">
                  Estúdio
                </label>
                <Input
                  value={developer}
                  onChange={(e) => setDeveloper(e.target.value)}
                  placeholder="Nintendo"
                />
              </div>

              <div>
                <label className="mb-1 block text-xs font-medium text-[#8b92a8]">
                  Sinopse / Descrição
                </label>
                <Textarea
                  value={description}
                  onChange={(e) => setDescription(e.target.value)}
                  placeholder="Breve descrição do jogo..."
                  rows={5}
                />
              </div>

              <div className="flex items-center justify-end gap-2 pt-2">
                <Button
                  type="button"
                  variant="ghost"
                  size="sm"
                  onClick={() => setEditing(false)}
                >
                  <X className="h-3.5 w-3.5" />
                  Cancelar
                </Button>
                <Button
                  type="submit"
                  size="sm"
                  disabled={busyAction === "save"}
                >
                  {busyAction === "save" ? (
                    <Loader2 className="h-3.5 w-3.5 animate-spin" />
                  ) : (
                    <Save className="h-3.5 w-3.5" />
                  )}
                  Salvar Alterações
                </Button>
              </div>
            </form>
          )}
        </div>

        {/* Footer Primary Action */}
        <div className="flex items-center gap-2 border-t border-[#242838] bg-[#0b0c10]/60 p-4">
          {emulatorInstalled ? (
            <button
              type="button"
              onClick={handlePlayClick}
              disabled={busyAction !== null}
              className="inline-flex flex-1 items-center justify-center gap-2 rounded-xl bg-[#6d5dfc] px-4 py-2.5 text-sm font-semibold text-white shadow-lg shadow-[#6d5dfc]/25 transition-all hover:bg-[#5b4be3] disabled:opacity-60 cursor-pointer"
            >
              {busyAction === "play" ? (
                <Loader2 className="h-4 w-4 animate-spin" />
              ) : (
                <Play className="h-4 w-4 fill-current" />
              )}
              <span>Jogar Agora</span>
            </button>
          ) : (
            <button
              type="button"
              onClick={() => {
                onClose();
                onOpenEmulators();
              }}
              className="inline-flex flex-1 items-center justify-center gap-2 rounded-xl border border-[#6d5dfc]/40 bg-[#6d5dfc]/15 px-4 py-2.5 text-sm font-semibold text-indigo-200 transition-all hover:bg-[#6d5dfc]/25 cursor-pointer"
            >
              <Cpu className="h-4 w-4 text-[#6d5dfc]" />
              <span>Instalar {emulatorName}</span>
            </button>
          )}
        </div>
      </aside>
    </>
  );
};
