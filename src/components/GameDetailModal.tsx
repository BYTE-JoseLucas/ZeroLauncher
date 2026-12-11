import React, { useEffect, useState } from "react";
import {
  Calendar,
  Clock,
  Cpu,
  Edit3,
  FileCode2,
  FolderOpen,
  HardDrive,
  ImagePlus,
  Loader2,
  Play,
  Save,
  Sparkles,
  Star,
  Tag,
  User,
  X,
} from "lucide-react";
import { Button } from "@/components/ui/button";
import {
  Dialog,
  DialogContent,
  DialogDescription,
  DialogTitle,
} from "@/components/ui/dialog";
import { Input, Textarea } from "@/components/ui/input";
import { ConsoleIcon, getConsoleMeta } from "@/components/ConsoleIcon";
import { api, getCoverImageUrl, pickCoverImageDialog } from "@/services/api";
import { cn, formatBytes, formatLastPlayed } from "@/lib/utils";
import type { GameEntry, GameSaveInfo, UpdateGamePayload } from "@/types";

interface GameDetailModalProps {
  game: GameEntry | null;
  workspacePath: string;
  emulatorInstalled: boolean;
  emulatorName: string;
  coverVersion: number;
  onClose: () => void;
  onPlay: (game: GameEntry) => Promise<void>;
  onOpenEmulators: () => void;
  onOpenFolder: (path: string) => void;
  onSaveMetadata: (payload: UpdateGamePayload) => Promise<void>;
  onFetchOnlineMetadata: (gameId: string) => Promise<void>;
  onChangeLocalCover: (gameId: string, imagePath: string) => Promise<void>;
}

export const GameDetailModal: React.FC<GameDetailModalProps> = ({
  game,
  workspacePath,
  emulatorInstalled,
  emulatorName,
  coverVersion,
  onClose,
  onPlay,
  onOpenEmulators,
  onOpenFolder,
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

  if (!game) return null;

  const meta = getConsoleMeta(game.console_id);
  const coverSrc = getCoverImageUrl(game.cover_full_path, coverVersion);
  const coverColumnClass =
    game.console_id === "snes"
      ? "md:w-72"
      : game.console_id === "ps1"
        ? "md:w-60"
        : "md:w-52";
  const coverAspectClass =
    game.console_id === "snes"
      ? "aspect-[4/3]"
      : game.console_id === "ps1"
        ? "aspect-square"
        : "aspect-[2/3]";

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
    <Dialog open={!!game} onOpenChange={(open) => !open && onClose()}>
      <DialogContent className="max-w-3xl overflow-hidden p-0">
        {/* Subtle ambient header blur using cover art */}
        <div className="relative flex flex-col gap-6 p-6 md:flex-row">
          {coverSrc && (
            <div
              className="pointer-events-none absolute inset-x-0 top-0 h-44 bg-cover bg-center opacity-15 blur-2xl"
              style={{ backgroundImage: `url("${coverSrc}")` }}
            />
          )}

          {/* Left Column: Adaptive Featured Cover + Cover Actions */}
          <div className={cn("relative z-10 flex w-full shrink-0 flex-col gap-3", coverColumnClass)}>
            <div
              className={cn(
                "relative w-full overflow-hidden rounded-xl border border-zinc-800 bg-zinc-900 shadow-2xl shadow-black/70",
                coverAspectClass
              )}
            >
              {coverSrc && !coverLoadError ? (
                <>
                  <img
                    src={coverSrc}
                    alt=""
                    aria-hidden="true"
                    className="pointer-events-none absolute inset-0 h-full w-full scale-110 object-cover opacity-40 blur-xl brightness-50"
                  />
                  <img
                    src={coverSrc}
                    alt={game.title}
                    onError={() => setCoverLoadError(true)}
                    className="relative z-[1] h-full w-full object-contain p-1.5 drop-shadow-[0_8px_18px_rgba(0,0,0,0.7)]"
                  />
                </>
              ) : (
                <div
                  className={cn(
                    "flex h-full w-full flex-col items-center justify-center bg-gradient-to-br p-5 text-center",
                    meta.gradient
                  )}
                >
                  <ConsoleIcon
                    consoleId={game.console_id}
                    className={cn("mb-3 h-10 w-10", meta.accentText)}
                  />
                  <span className="text-xs font-medium text-zinc-300">
                    Sem capa
                  </span>
                </div>
              )}
            </div>

            <div className="grid grid-cols-2 gap-2">
              <Button
                variant="outline"
                size="sm"
                onClick={handlePickCover}
                disabled={busyAction !== null}
                className="h-8 text-[11px]"
                title="Escolher arquivo de imagem local"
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
                className="h-8 text-[11px]"
                title="Buscar capa e sinopse online"
              >
                {busyAction === "scrape" ? (
                  <Loader2 className="h-3.5 w-3.5 animate-spin" />
                ) : (
                  <Sparkles className="h-3.5 w-3.5 text-violet-400" />
                )}
                Auto Capa
              </Button>
            </div>
          </div>

          {/* Right Column: Info / Edit Form */}
          <div className="relative z-10 flex min-w-0 flex-1 flex-col">
            {/* Console Pill */}
            <div className="mb-2 flex items-center gap-2 pr-8">
              <span
                className={cn(
                  "inline-flex items-center gap-1.5 rounded-md border px-2 py-0.5 text-xs font-semibold",
                  meta.accentBg,
                  meta.accentBorder,
                  meta.accentText
                )}
              >
                <ConsoleIcon consoleId={game.console_id} className="h-3.5 w-3.5" />
                {meta.fullName}
              </span>
              {game.metadata_source && (
                <span className="rounded-md bg-zinc-800/80 px-2 py-0.5 text-[10px] text-zinc-400">
                  Fonte: {game.metadata_source}
                </span>
              )}
            </div>

            {!editing ? (
              <>
                <DialogTitle className="text-2xl font-bold leading-tight text-white">
                  {game.title}
                </DialogTitle>
                <DialogDescription className="sr-only">
                  Detalhes e opções de execução de {game.title}
                </DialogDescription>

                {/* Metadata chips */}
                <div className="mt-3 flex flex-wrap items-center gap-x-4 gap-y-1.5 text-xs text-zinc-400">
                  {game.release_year && (
                    <span className="inline-flex items-center gap-1.5">
                      <Calendar className="h-3.5 w-3.5 text-zinc-500" />
                      {game.release_year}
                    </span>
                  )}
                  {game.developer && (
                    <span className="inline-flex items-center gap-1.5">
                      <User className="h-3.5 w-3.5 text-zinc-500" />
                      {game.developer}
                    </span>
                  )}
                  {game.genre && (
                    <span className="inline-flex items-center gap-1.5">
                      <Tag className="h-3.5 w-3.5 text-zinc-500" />
                      {game.genre}
                    </span>
                  )}
                  <span className="inline-flex items-center gap-1.5">
                    <HardDrive className="h-3.5 w-3.5 text-zinc-500" />
                    {formatBytes(game.file_size_bytes)}
                  </span>
                  <span className="inline-flex items-center gap-1.5">
                    <Clock className="h-3.5 w-3.5 text-zinc-500" />
                    {game.play_count > 0
                      ? `${game.play_count}x • ${formatLastPlayed(game.last_played)}`
                      : "Nunca jogado"}
                  </span>
                </div>

                {/* Synopsis */}
                <div className="mt-4 max-h-40 overflow-y-auto pr-1 text-sm leading-relaxed text-zinc-300">
                  {game.description ? (
                    <p className="whitespace-pre-line">{game.description}</p>
                  ) : (
                    <p className="italic text-zinc-500">
                      Nenhuma descrição cadastrada. Clique em{" "}
                      <strong>Auto Capa</strong> para buscar metadados online ou
                      em <strong>Editar</strong> para personalizar manualmente.
                    </p>
                  )}
                </div>

                {/* ROM Path & Portable Save info */}
                <div className="mt-4 space-y-2">
                  <div className="flex items-center gap-2 rounded-lg border border-zinc-800/80 bg-zinc-900/60 px-3 py-2 text-[11px] text-zinc-400">
                    <FileCode2 className="h-3.5 w-3.5 shrink-0 text-zinc-500" />
                    <span className="truncate" title={game.rom_full_path}>
                      {game.rom_rel_path}
                    </span>
                  </div>

                  {saveInfo?.has_save && (
                    <div className="flex items-center justify-between gap-2 rounded-lg border border-emerald-500/30 bg-emerald-950/25 px-3 py-2 text-[11px] text-emerald-300">
                      <span className="flex items-center gap-1.5 truncate">
                        <Save className="h-3.5 w-3.5 shrink-0 text-emerald-400" />
                        <span className="truncate">
                          Save portátil disponível ({saveInfo.files_count} arquivo
                          {saveInfo.files_count > 1 ? "s" : ""})
                          {saveInfo.saved_at
                            ? ` • ${formatLastPlayed(saveInfo.saved_at)}`
                            : ""}
                        </span>
                      </span>
                      <button
                        type="button"
                        onClick={() => onOpenFolder(saveInfo.save_dir)}
                        className="inline-flex shrink-0 items-center gap-1 rounded bg-emerald-500/20 px-2 py-0.5 text-[10px] font-medium text-emerald-200 hover:bg-emerald-500/30 cursor-pointer"
                        title={saveInfo.save_dir}
                      >
                        <FolderOpen className="h-3 w-3" />
                        Pasta
                      </button>
                    </div>
                  )}
                </div>

                {/* Primary Actions */}
                <div className="mt-auto flex flex-wrap items-center gap-2.5 pt-5">
                  {emulatorInstalled ? (
                    <Button
                      size="lg"
                      onClick={handlePlayClick}
                      disabled={busyAction !== null}
                      className="min-w-[140px]"
                    >
                      {busyAction === "play" ? (
                        <Loader2 className="h-4 w-4 animate-spin" />
                      ) : (
                        <Play className="h-4 w-4 fill-white" />
                      )}
                      Jogar
                    </Button>
                  ) : (
                    <Button
                      size="lg"
                      variant="secondary"
                      onClick={() => {
                        onClose();
                        onOpenEmulators();
                      }}
                    >
                      <Cpu className="h-4 w-4 text-violet-400" />
                      Instalar {emulatorName}
                    </Button>
                  )}

                  <Button
                    variant="secondary"
                    size="lg"
                    onClick={() => setEditing(true)}
                  >
                    <Edit3 className="h-4 w-4" />
                    Editar
                  </Button>

                  <Button
                    variant="outline"
                    size="icon"
                    className="h-11 w-11 rounded-xl"
                    onClick={handleToggleFavorite}
                    title={
                      game.favorite
                        ? "Remover dos favoritos"
                        : "Marcar como favorito"
                    }
                  >
                    <Star
                      className={cn(
                        "h-4 w-4",
                        game.favorite
                          ? "fill-amber-400 text-amber-400"
                          : "text-zinc-400"
                      )}
                    />
                  </Button>
                </div>
              </>
            ) : (
              /* Inline Manual Edit Form */
              <form onSubmit={handleSaveEdit} className="flex flex-1 flex-col gap-3">
                <DialogTitle className="text-lg font-semibold text-white">
                  Editar Metadados
                </DialogTitle>
                <DialogDescription className="sr-only">
                  Edite título, descrição e detalhes de {game.title}
                </DialogDescription>

                <div>
                  <label className="mb-1 block text-xs font-medium text-zinc-400">
                    Título Oficial
                  </label>
                  <Input
                    value={title}
                    onChange={(e) => setTitle(e.target.value)}
                    placeholder="Nome do jogo"
                    required
                  />
                </div>

                <div className="grid grid-cols-3 gap-2">
                  <div>
                    <label className="mb-1 block text-xs font-medium text-zinc-400">
                      Ano
                    </label>
                    <Input
                      value={releaseYear}
                      onChange={(e) => setReleaseYear(e.target.value)}
                      placeholder="1994"
                    />
                  </div>
                  <div>
                    <label className="mb-1 block text-xs font-medium text-zinc-400">
                      Estúdio
                    </label>
                    <Input
                      value={developer}
                      onChange={(e) => setDeveloper(e.target.value)}
                      placeholder="Nintendo"
                    />
                  </div>
                  <div>
                    <label className="mb-1 block text-xs font-medium text-zinc-400">
                      Gênero
                    </label>
                    <Input
                      value={genre}
                      onChange={(e) => setGenre(e.target.value)}
                      placeholder="Ação / RPG"
                    />
                  </div>
                </div>

                <div>
                  <label className="mb-1 block text-xs font-medium text-zinc-400">
                    Sinopse / Descrição
                  </label>
                  <Textarea
                    value={description}
                    onChange={(e) => setDescription(e.target.value)}
                    placeholder="Breve descrição do jogo..."
                    rows={4}
                  />
                </div>

                <div className="mt-auto flex items-center justify-end gap-2 pt-2">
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
        </div>
      </DialogContent>
    </Dialog>
  );
};
