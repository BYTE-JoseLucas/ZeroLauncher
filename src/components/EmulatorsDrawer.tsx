import React, { useState } from "react";
import {
  AlertCircle,
  CheckCircle2,
  Download,
  FolderOpen,
  HardDrive,
  Loader2,
  RefreshCw,
  ShieldAlert,
  Wrench,
  X,
} from "lucide-react";
import { Button } from "@/components/ui/button";
import { ConsoleIcon, getConsoleMeta } from "@/components/ConsoleIcon";
import { cn } from "@/lib/utils";
import type {
  DownloadProgressEvent,
  EmulatorStatus,
  ReleaseCheckResult,
} from "@/types";

interface EmulatorsDrawerProps {
  open: boolean;
  onClose: () => void;
  emulators: EmulatorStatus[];
  downloads: Record<string, DownloadProgressEvent>;
  releaseChecks: Record<string, ReleaseCheckResult>;
  onInstallOrUpdate: (emulatorId: string) => Promise<void>;
  onCheckAllUpdates: () => Promise<void>;
  onReconfigureSaves: (emulatorId: string) => Promise<void>;
  onOpenFolder: (path: string) => void;
}

export const EmulatorsDrawer: React.FC<EmulatorsDrawerProps> = ({
  open,
  onClose,
  emulators,
  downloads,
  releaseChecks,
  onInstallOrUpdate,
  onCheckAllUpdates,
  onReconfigureSaves,
  onOpenFolder,
}) => {
  const [checkingUpdates, setCheckingUpdates] = useState(false);
  const [reconfiguringId, setReconfiguringId] = useState<string | null>(null);

  if (!open) return null;

  const handleCheckAll = async () => {
    setCheckingUpdates(true);
    try {
      await onCheckAllUpdates();
    } finally {
      setCheckingUpdates(false);
    }
  };

  const handleReconfig = async (id: string) => {
    setReconfiguringId(id);
    try {
      await onReconfigureSaves(id);
    } finally {
      setReconfiguringId(null);
    }
  };

  return (
    <div className="fixed inset-0 z-50 flex justify-end">
      {/* Backdrop */}
      <div
        className="fixed inset-0 bg-black/70 backdrop-blur-sm"
        onClick={onClose}
      />

      {/* Slide-over Drawer Panel */}
      <aside className="relative z-10 flex h-full w-full max-w-xl flex-col border-l border-zinc-800 bg-zinc-950 shadow-2xl">
        {/* Header */}
        <div className="flex items-center justify-between border-b border-zinc-800/80 px-6 py-4">
          <div>
            <h2 className="text-lg font-semibold text-white">
              Gerenciador de Emuladores
            </h2>
            <p className="text-xs text-zinc-400">
              Instalação em 1 clique com modo portátil e criação sob demanda das
              pastas de jogos e saves.
            </p>
          </div>
          <button
            type="button"
            onClick={onClose}
            className="rounded-lg p-1.5 text-zinc-400 hover:bg-zinc-800 hover:text-white cursor-pointer"
          >
            <X className="h-4 w-4" />
          </button>
        </div>

        {/* Subheader Actions */}
        <div className="flex items-center justify-between border-b border-zinc-900 bg-zinc-900/40 px-6 py-2.5 text-xs">
          <span className="text-zinc-400">
            Binários isolados em{" "}
            <code className="rounded bg-zinc-800 px-1.5 py-0.5 text-zinc-200">
              .emulators/
            </code>
          </span>
          <Button
            variant="outline"
            size="sm"
            onClick={handleCheckAll}
            disabled={checkingUpdates}
            className="h-7 text-xs"
          >
            <RefreshCw
              className={cn("h-3 w-3", checkingUpdates && "animate-spin")}
            />
            Verificar Atualizações
          </Button>
        </div>

        {/* Emulator List */}
        <div className="flex-1 space-y-3 overflow-y-auto p-6">
          {emulators.map((emu) => {
            const meta = getConsoleMeta(emu.entry.id);
            const prog = downloads[emu.entry.id];
            const isWorking =
              prog &&
              prog.phase !== "completed" &&
              prog.phase !== "error";
            const check = releaseChecks[emu.entry.id];
            const hasUpdate = !!check?.update_available;

            return (
              <div
                key={emu.entry.id}
                className="rounded-xl border border-zinc-800/90 bg-zinc-900/60 p-4 transition-colors hover:border-zinc-700/80"
              >
                <div className="flex items-start justify-between gap-3">
                  <div className="flex items-start gap-3">
                    <div
                      className={cn(
                        "flex h-11 w-11 shrink-0 items-center justify-center rounded-xl border",
                        meta.accentBg,
                        meta.accentBorder,
                        meta.accentText
                      )}
                    >
                      <ConsoleIcon consoleId={emu.entry.id} className="h-5 w-5" />
                    </div>
                    <div>
                      <div className="flex flex-wrap items-center gap-2">
                        <h3 className="text-sm font-semibold text-white">
                          {emu.entry.name}
                        </h3>
                        <span className="rounded bg-zinc-800 px-1.5 py-0.5 text-[10px] font-medium text-zinc-300">
                          {emu.entry.console_name}
                        </span>
                        {emu.installed && (
                          <span className="inline-flex items-center gap-1 rounded bg-emerald-500/15 px-1.5 py-0.5 text-[10px] font-medium text-emerald-300">
                            <CheckCircle2 className="h-3 w-3" />
                            {emu.installed_version || "Instalado"}
                          </span>
                        )}
                        {hasUpdate && check?.latest_version && (
                          <span className="rounded bg-amber-500/20 px-1.5 py-0.5 text-[10px] font-semibold text-amber-300">
                            Novo: {check.latest_version}
                          </span>
                        )}
                      </div>
                      <p className="mt-1 text-xs leading-relaxed text-zinc-400">
                        {emu.entry.description}
                      </p>
                      <p className="mt-1.5 text-[11px] text-zinc-500">
                        ROMs: {emu.entry.rom_extensions.map((e) => `.${e}`).join(", ")}
                      </p>
                    </div>
                  </div>

                  {/* Install / Update 1-Click Button */}
                  <Button
                    size="sm"
                    variant={
                      !emu.installed || hasUpdate ? "default" : "secondary"
                    }
                    disabled={!!isWorking}
                    onClick={() => onInstallOrUpdate(emu.entry.id)}
                    className="shrink-0"
                  >
                    {isWorking ? (
                      <Loader2 className="h-3.5 w-3.5 animate-spin" />
                    ) : (
                      <Download className="h-3.5 w-3.5" />
                    )}
                    {isWorking
                      ? "Instalando..."
                      : !emu.installed
                        ? "Instalar"
                        : hasUpdate
                          ? "Atualizar"
                          : "Reinstalar"}
                  </Button>
                </div>

                {/* Live Download / Extraction Progress */}
                {prog && prog.phase !== "completed" && (
                  <div className="mt-3 rounded-lg border border-zinc-800 bg-zinc-950/80 p-2.5">
                    <div className="mb-1.5 flex items-center justify-between text-[11px]">
                      <span
                        className={cn(
                          "truncate pr-2",
                          prog.phase === "error"
                            ? "text-red-400"
                            : "text-zinc-300"
                        )}
                      >
                        {prog.message}
                      </span>
                      {prog.phase !== "error" && (
                        <span className="shrink-0 font-mono text-violet-300">
                          {Math.round(prog.percent)}%
                        </span>
                      )}
                    </div>
                    {prog.phase !== "error" && (
                      <div className="h-1.5 w-full overflow-hidden rounded-full bg-zinc-800">
                        <div
                          className="h-full rounded-full bg-gradient-to-r from-violet-600 to-indigo-400 transition-all duration-150"
                          style={{ width: `${Math.min(100, Math.max(2, prog.percent))}%` }}
                        />
                      </div>
                    )}
                  </div>
                )}

                {/* Release check error if any */}
                {check?.error && (
                  <div className="mt-2.5 flex items-center gap-1.5 text-[11px] text-amber-400">
                    <AlertCircle className="h-3.5 w-3.5 shrink-0" />
                    <span className="truncate" title={check.error}>
                      {check.error}
                    </span>
                  </div>
                )}

                {/* BIOS note for consoles that require user-supplied BIOS/keys */}
                {emu.entry.requires_bios && emu.entry.bios_note && (
                  <div className="mt-2.5 flex items-start gap-1.5 rounded-lg border border-zinc-800/80 bg-zinc-950/60 px-2.5 py-1.5 text-[11px] text-zinc-400">
                    <ShieldAlert className="mt-0.5 h-3.5 w-3.5 shrink-0 text-zinc-500" />
                    <span>{emu.entry.bios_note}</span>
                  </div>
                )}

                {/* Installed Quick Folder Actions */}
                {(emu.installed || emu.games_dir_exists) && (
                  <div className="mt-3 flex flex-wrap items-center gap-2 border-t border-zinc-800/70 pt-3">
                    <Button
                      variant="ghost"
                      size="sm"
                      className="h-7 px-2 text-[11px] text-zinc-300"
                      onClick={() => onOpenFolder(emu.games_dir)}
                    >
                      <FolderOpen className="h-3 w-3 text-violet-400" />
                      Pasta games/ ({emu.games_count})
                    </Button>
                    <Button
                      variant="ghost"
                      size="sm"
                      className="h-7 px-2 text-[11px] text-zinc-300"
                      onClick={() => onOpenFolder(emu.saves_dir)}
                    >
                      <HardDrive className="h-3 w-3 text-emerald-400" />
                      Pasta saves/
                    </Button>
                    {emu.installed && (
                      <Button
                        variant="ghost"
                        size="sm"
                        className="ml-auto h-7 px-2 text-[11px] text-zinc-400"
                        disabled={reconfiguringId === emu.entry.id}
                        onClick={() => handleReconfig(emu.entry.id)}
                        title="Reaplica portable.txt, .ini e Directory Junctions para saves"
                      >
                        {reconfiguringId === emu.entry.id ? (
                          <Loader2 className="h-3 w-3 animate-spin" />
                        ) : (
                          <Wrench className="h-3 w-3" />
                        )}
                        Reparar Saves
                      </Button>
                    )}
                  </div>
                )}
              </div>
            );
          })}
        </div>

        {/* Footer legal note */}
        <div className="border-t border-zinc-800/80 px-6 py-3 text-[11px] text-zinc-500">
          O ZeroLauncher baixa apenas emuladores oficiais de código aberto. ROMs
          e arquivos de BIOS devem ser fornecidos pelo usuário.
        </div>
      </aside>
    </div>
  );
};
