import React, { useCallback, useEffect, useMemo, useState } from "react";
import {
  CheckCircle2,
  FolderOpen,
  Layers,
  Loader2,
  Package,
  Puzzle,
  RefreshCw,
  Sparkles,
  Wrench,
  X,
} from "lucide-react";
import { Button } from "@/components/ui/button";
import { ConsoleIcon, getConsoleMeta } from "@/components/ConsoleIcon";
import { api } from "@/services/api";
import { cn, formatBytes } from "@/lib/utils";
import type { EmulatorStatus, GameAddonsReport, GameEntry } from "@/types";

interface GameAddonsModalProps {
  game: GameEntry | null;
  workspacePath: string;
  emulator: EmulatorStatus | null;
  onClose: () => void;
  onOpenFolder: (path: string) => void;
  onSyncEmulator: (emulatorId: string) => Promise<void>;
}

type KindFilter = "all" | "update" | "dlc" | "mod";

const KIND_META: Record<
  string,
  { label: string; badge: string }
> = {
  update: {
    label: "UPDATE",
    badge: "border-sky-500/35 bg-sky-500/15 text-sky-300",
  },
  dlc: {
    label: "DLC",
    badge: "border-emerald-500/35 bg-emerald-500/15 text-emerald-300",
  },
  mod: {
    label: "MOD",
    badge: "border-[#6d5dfc]/45 bg-[#6d5dfc]/15 text-indigo-300",
  },
};

const STATUS_META: Record<
  string,
  { label: string; className: string }
> = {
  active: {
    label: "Ativo no emulador",
    className: "bg-emerald-500/15 text-emerald-300",
  },
  autoload: {
    label: "Autoload (mods/)",
    className: "bg-[#6d5dfc]/20 text-indigo-200",
  },
  bundled: {
    label: "Embutido na ROM",
    className: "bg-sky-500/15 text-sky-300",
  },
  detected: {
    label: "Detectado na pasta",
    className: "bg-amber-500/15 text-amber-300",
  },
};

export const GameAddonsModal: React.FC<GameAddonsModalProps> = ({
  game,
  workspacePath,
  emulator,
  onClose,
  onOpenFolder,
  onSyncEmulator,
}) => {
  const [loading, setLoading] = useState(false);
  const [syncing, setSyncing] = useState(false);
  const [report, setReport] = useState<GameAddonsReport | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [filter, setFilter] = useState<KindFilter>("all");

  const loadAddons = useCallback(async () => {
    if (!game) return;
    setLoading(true);
    setError(null);
    try {
      const res = await api.getGameAddons(
        workspacePath,
        game.console_id,
        game.title,
        game.rom_filename,
        game.rom_full_path
      );
      setReport(res);
    } catch (err) {
      setError(String(err));
    } finally {
      setLoading(false);
    }
  }, [game, workspacePath]);

  useEffect(() => {
    if (game) {
      setFilter("all");
      void loadAddons();
    } else {
      setReport(null);
    }
  }, [game, loadAddons]);

  useEffect(() => {
    if (!game) return;
    const onKey = (e: KeyboardEvent) => {
      if (e.key === "Escape") {
        e.preventDefault();
        onClose();
      }
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [game, onClose]);

  const counts = useMemo(() => {
    const items = report?.items ?? [];
    return {
      all: items.length,
      update: items.filter((i) => i.kind === "update").length,
      dlc: items.filter((i) => i.kind === "dlc").length,
      mod: items.filter((i) => i.kind === "mod").length,
    };
  }, [report]);

  const filteredItems = useMemo(() => {
    const items = report?.items ?? [];
    if (filter === "all") return items;
    return items.filter((i) => i.kind === filter);
  }, [report, filter]);

  if (!game) return null;

  const meta = getConsoleMeta(game.console_id);
  const modsDir = report?.mods_dir ?? emulator?.mods_dir ?? null;
  const isSwitch =
    game.console_id === "switch" || game.console_id === "switch_eden";

  const handleSync = async () => {
    setSyncing(true);
    try {
      await onSyncEmulator(game.console_id);
      await loadAddons();
    } finally {
      setSyncing(false);
    }
  };

  return (
    <div className="fixed inset-0 z-50 flex items-center justify-center p-4">
      <div
        className="fixed inset-0 bg-black/70 backdrop-blur-sm"
        onClick={onClose}
      />

      <div
        role="dialog"
        aria-modal="true"
        aria-label={`Mods, DLCs e Updates de ${game.title}`}
        className="relative z-10 flex max-h-[86vh] w-full max-w-2xl flex-col overflow-hidden rounded-2xl border border-[#242838] bg-[#13151d] shadow-2xl"
      >
        {/* Header */}
        <div className="flex items-start justify-between gap-4 border-b border-[#242838] bg-[#0b0c10]/70 px-6 py-4">
          <div className="min-w-0">
            <div className="flex flex-wrap items-center gap-2">
              <span className="inline-flex items-center gap-1 rounded-md border border-[#242838] bg-[#13151d] px-2 py-0.5 text-[10px] font-semibold text-[#f3f4f6]">
                <ConsoleIcon consoleId={game.console_id} className="h-3 w-3" />
                {meta.label}
              </span>
              {report?.title_id && (
                <span
                  className="select-all rounded-md border border-[#242838] bg-[#0b0c10] px-2 py-0.5 font-mono text-[10px] text-indigo-300"
                  title="Title ID detectado no emulador"
                >
                  ID: {report.title_id.toUpperCase()}
                </span>
              )}
            </div>
            <h2 className="mt-1.5 truncate text-base font-bold text-[#f3f4f6]">
              Mods, DLCs e Updates — {game.title}
            </h2>
            <p className="mt-0.5 text-xs text-[#8b92a8]">
              {isSwitch
                ? "Arquivos em switch/mods/ são lidos automaticamente pelo Ryujinx via autoload_dirs e mods/contents."
                : "Gerencie pacotes, texturas e modificações dedicadas deste emulador."}
            </p>
          </div>
          <button
            type="button"
            onClick={onClose}
            className="rounded-lg p-1.5 text-[#8b92a8] hover:bg-[#1a1d28] hover:text-[#f3f4f6] cursor-pointer"
          >
            <X className="h-4 w-4" />
          </button>
        </div>

        {/* Dedicated Mods Folder Path Bar */}
        {modsDir && (
          <div className="flex flex-wrap items-center justify-between gap-2 border-b border-[#242838] bg-[#13151d] px-6 py-3">
            <div className="min-w-0 flex-1">
              <div className="text-[10px] font-semibold uppercase tracking-wider text-[#8b92a8]">
                Pasta dedicada de Mods / DLCs / Updates
              </div>
              <div
                className="mt-0.5 truncate font-mono text-[11px] text-indigo-200 select-all"
                title={modsDir}
              >
                {modsDir}
              </div>
            </div>
            <div className="flex shrink-0 items-center gap-1.5">
              <Button
                variant="outline"
                size="sm"
                onClick={() => onOpenFolder(modsDir)}
                className="h-8 border-[#242838] bg-[#0b0c10] text-xs text-[#f3f4f6] hover:bg-[#1a1d28]"
              >
                <FolderOpen className="h-3.5 w-3.5 text-[#6d5dfc]" />
                Abrir Pasta mods/
              </Button>
              {emulator?.installed && (
                <Button
                  variant="outline"
                  size="sm"
                  onClick={handleSync}
                  disabled={syncing || loading}
                  title="Sincroniza autoload_dirs e pastas de mods com o emulador"
                  className="h-8 border-[#242838] bg-[#0b0c10] text-xs text-[#f3f4f6] hover:bg-[#1a1d28]"
                >
                  {syncing ? (
                    <Loader2 className="h-3.5 w-3.5 animate-spin text-[#6d5dfc]" />
                  ) : (
                    <Wrench className="h-3.5 w-3.5 text-emerald-400" />
                  )}
                  Sincronizar
                </Button>
              )}
              <Button
                variant="ghost"
                size="sm"
                onClick={() => void loadAddons()}
                disabled={loading}
                title="Recarregar lista"
                className="h-8 w-8 p-0 text-[#8b92a8] hover:text-[#f3f4f6]"
              >
                <RefreshCw className={cn("h-3.5 w-3.5", loading && "animate-spin")} />
              </Button>
            </div>
          </div>
        )}

        {/* Filter Bar */}
        <div className="flex items-center justify-between gap-2 border-b border-[#242838] bg-[#0b0c10]/40 px-6 py-2.5">
          <div className="inline-flex items-center gap-1 rounded-xl border border-[#242838] bg-[#0b0c10] p-0.5">
            {(
              [
                { id: "all", label: "Todos", count: counts.all },
                { id: "update", label: "Updates", count: counts.update },
                { id: "dlc", label: "DLCs", count: counts.dlc },
                { id: "mod", label: "Mods", count: counts.mod },
              ] as const
            ).map((tab) => {
              const active = filter === tab.id;
              return (
                <button
                  key={tab.id}
                  type="button"
                  onClick={() => setFilter(tab.id)}
                  className={cn(
                    "inline-flex items-center gap-1.5 rounded-lg px-2.5 py-1 text-[11px] font-semibold transition-colors cursor-pointer",
                    active
                      ? "bg-[#f3f4f6] text-[#0b0c10]"
                      : "text-[#8b92a8] hover:bg-[#1a1d28] hover:text-[#f3f4f6]"
                  )}
                >
                  <span>{tab.label}</span>
                  <span
                    className={cn(
                      "rounded px-1 text-[10px] tabular-nums",
                      active
                        ? "bg-[#0b0c10]/15 text-[#0b0c10]"
                        : "bg-[#13151d] text-[#8b92a8]"
                    )}
                  >
                    {tab.count}
                  </span>
                </button>
              );
            })}
          </div>
          <span className="text-[11px] text-[#8b92a8] tabular-nums">
            {counts.all === 0
              ? "Nenhum complemento detectado"
              : `${counts.all} item(ns) encontrado(s)`}
          </span>
        </div>

        {/* Content List */}
        <div className="flex-1 overflow-y-auto p-6">
          {loading ? (
            <div className="flex flex-col items-center justify-center gap-2 py-12 text-xs text-[#8b92a8]">
              <Loader2 className="h-5 w-5 animate-spin text-[#6d5dfc]" />
              <span>Verificando mods, DLCs e updates instalados...</span>
            </div>
          ) : error ? (
            <div className="rounded-xl border border-red-500/30 bg-red-500/10 p-4 text-xs text-red-300">
              {error}
            </div>
          ) : filteredItems.length === 0 ? (
            <div className="rounded-xl border border-[#242838] bg-[#0b0c10]/60 p-8 text-center">
              <div className="mx-auto mb-3 flex h-11 w-11 items-center justify-center rounded-xl border border-[#242838] bg-[#13151d] text-[#8b92a8]">
                <Package className="h-5 w-5" />
              </div>
              <h3 className="text-sm font-semibold text-[#f3f4f6]">
                Nenhum {filter === "all" ? "mod, DLC ou update" : filter} encontrado para este jogo
              </h3>
              <p className="mx-auto mt-1.5 max-w-md text-xs leading-relaxed text-[#8b92a8]">
                {isSwitch
                  ? "Coloque arquivos .nsp/.xci de Updates e DLCs ou pastas de Mods (com romfs/exefs) dentro da pasta switch/mods/ e clique em Sincronizar."
                  : "Adicione seus arquivos de mods ou texturas na pasta mods/ acima e clique em Recarregar."}
              </p>
              {modsDir && (
                <Button
                  variant="secondary"
                  size="sm"
                  onClick={() => onOpenFolder(modsDir)}
                  className="mt-4"
                >
                  <FolderOpen className="h-3.5 w-3.5" />
                  Abrir pasta mods/
                </Button>
              )}
            </div>
          ) : (
            <div className="space-y-2.5">
              {filteredItems.map((item, idx) => {
                const km = KIND_META[item.kind] ?? KIND_META.mod;
                const sm = STATUS_META[item.status] ?? STATUS_META.detected;
                return (
                  <div
                    key={`${item.path}-${idx}`}
                    className="flex items-start justify-between gap-3 rounded-xl border border-[#242838] bg-[#0b0c10]/70 p-3.5 transition-colors hover:border-[#353b52]"
                  >
                    <div className="flex min-w-0 items-start gap-3">
                      <div className="mt-0.5 flex h-8 w-8 shrink-0 items-center justify-center rounded-lg border border-[#242838] bg-[#13151d] text-[#6d5dfc]">
                        {item.kind === "update" ? (
                          <Sparkles className="h-4 w-4 text-sky-400" />
                        ) : item.kind === "dlc" ? (
                          <Layers className="h-4 w-4 text-emerald-400" />
                        ) : (
                          <Puzzle className="h-4 w-4 text-[#6d5dfc]" />
                        )}
                      </div>
                      <div className="min-w-0">
                        <div className="flex flex-wrap items-center gap-1.5">
                          <span
                            className={cn(
                              "rounded border px-1.5 py-0.5 text-[10px] font-bold tracking-wide",
                              km.badge
                            )}
                          >
                            {km.label}
                          </span>
                          <span
                            className={cn(
                              "inline-flex items-center gap-1 rounded px-1.5 py-0.5 text-[10px] font-semibold",
                              sm.className
                            )}
                          >
                            {item.enabled && <CheckCircle2 className="h-2.5 w-2.5" />}
                            {sm.label}
                          </span>
                          {item.version && (
                            <span className="rounded bg-[#1a1d28] px-1.5 py-0.5 font-mono text-[10px] text-[#f3f4f6]">
                              {item.version}
                            </span>
                          )}
                        </div>
                        <div className="mt-1 truncate text-xs font-semibold text-[#f3f4f6]">
                          {item.name}
                        </div>
                        <div className="mt-0.5 flex flex-wrap items-center gap-2 text-[11px] text-[#8b92a8]">
                          <span>Origem: {item.source}</span>
                          {item.size_bytes > 0 && (
                            <>
                              <span>•</span>
                              <span className="tabular-nums">
                                {formatBytes(item.size_bytes)}
                              </span>
                            </>
                          )}
                        </div>
                      </div>
                    </div>

                    <button
                      type="button"
                      onClick={() => onOpenFolder(item.path)}
                      title={`Abrir local: ${item.path}`}
                      className="inline-flex shrink-0 items-center gap-1 rounded-lg border border-[#242838] bg-[#13151d] px-2.5 py-1.5 text-[11px] font-medium text-[#f3f4f6] transition-colors hover:bg-[#1a1d28] cursor-pointer"
                    >
                      <FolderOpen className="h-3.5 w-3.5 text-[#8b92a8]" />
                      Local
                    </button>
                  </div>
                );
              })}
            </div>
          )}
        </div>
      </div>
    </div>
  );
};
