import React from "react";
import {
  Cpu,
  Gamepad2,
  Loader2,
  RefreshCw,
  Search,
  Settings,
  X,
} from "lucide-react";
import { Button } from "@/components/ui/button";
import { Input } from "@/components/ui/input";
import { CONSOLE_ORDER, ConsoleIcon, getConsoleMeta } from "@/components/ConsoleIcon";
import { cn } from "@/lib/utils";
import type { ConsoleFilter } from "@/types";

interface TopBarProps {
  workspacePath: string;
  selectedConsole: ConsoleFilter;
  onSelectConsole: (consoleId: ConsoleFilter) => void;
  countsByConsole: Record<string, number>;
  searchQuery: string;
  onSearchChange: (value: string) => void;
  searchInputRef: React.RefObject<HTMLInputElement | null>;
  isScanning: boolean;
  onScanGames: () => void;
  onOpenEmulators: () => void;
  onOpenControls: () => void;
  onOpenSettings: () => void;
  installedEmulatorsCount: number;
  activeDownloadCount: number;
}

export const TopBar: React.FC<TopBarProps> = ({
  workspacePath,
  selectedConsole,
  onSelectConsole,
  countsByConsole,
  searchQuery,
  onSearchChange,
  searchInputRef,
  isScanning,
  onScanGames,
  onOpenEmulators,
  onOpenControls,
  onOpenSettings,
  installedEmulatorsCount,
  activeDownloadCount,
}) => {
  const folderName =
    workspacePath.split(/[\\/]/).filter(Boolean).pop() || workspacePath;

  return (
    <header className="sticky top-0 z-30 border-b border-zinc-800/80 bg-zinc-950/90 backdrop-blur-xl">
      <div className="mx-auto flex max-w-[1680px] flex-wrap items-center justify-between gap-3 px-5 py-3">
        {/* Left: Brand & Library Name */}
        <div className="flex items-center gap-3">
          <div className="flex h-9 w-9 items-center justify-center rounded-xl bg-gradient-to-br from-violet-600 to-indigo-700 shadow-md shadow-violet-950/60">
            <Gamepad2 className="h-5 w-5 text-white" />
          </div>
          <div className="leading-tight">
            <div className="text-sm font-bold tracking-tight text-white">
              ZeroLauncher
            </div>
            <div
              className="max-w-[160px] truncate text-[11px] text-zinc-500"
              title={workspacePath}
            >
              {folderName}
            </div>
          </div>
        </div>

        {/* Center: Console Filter Pills */}
        <nav
          aria-label="Filtrar por console"
          className="flex flex-wrap items-center gap-1 rounded-xl border border-zinc-800/80 bg-zinc-900/70 p-1"
        >
          {CONSOLE_ORDER.map((cid) => {
            const meta = getConsoleMeta(cid);
            const active = selectedConsole === cid;
            const count = countsByConsole[cid] ?? 0;
            return (
              <button
                key={cid}
                type="button"
                onClick={() => onSelectConsole(cid)}
                className={cn(
                  "flex items-center gap-1.5 rounded-lg px-3 py-1.5 text-xs font-medium transition-all duration-150 cursor-pointer",
                  active
                    ? "bg-zinc-100 text-zinc-950 shadow-sm"
                    : "text-zinc-400 hover:bg-zinc-800/80 hover:text-zinc-100"
                )}
              >
                <ConsoleIcon consoleId={cid} className="h-3.5 w-3.5" />
                <span>{meta.label}</span>
                {count > 0 && (
                  <span
                    className={cn(
                      "rounded-full px-1.5 py-0.2 text-[10px] font-semibold",
                      active
                        ? "bg-zinc-950/15 text-zinc-900"
                        : "bg-zinc-800 text-zinc-400"
                    )}
                  >
                    {count}
                  </span>
                )}
              </button>
            );
          })}
        </nav>

        {/* Right: Search & Quick Actions */}
        <div className="flex flex-1 items-center justify-end gap-2 sm:flex-initial">
          <div className="relative w-48 lg:w-64">
            <Search className="pointer-events-none absolute left-2.5 top-1/2 h-3.5 w-3.5 -translate-y-1/2 text-zinc-500" />
            <Input
              ref={searchInputRef}
              value={searchQuery}
              onChange={(e) => onSearchChange(e.target.value)}
              placeholder="Buscar jogo... (/)"
              className="h-9 bg-zinc-900/90 pl-8 pr-8 text-xs"
            />
            {searchQuery && (
              <button
                type="button"
                onClick={() => onSearchChange("")}
                className="absolute right-2 top-1/2 -translate-y-1/2 rounded p-0.5 text-zinc-500 hover:text-zinc-200 cursor-pointer"
                aria-label="Limpar busca"
              >
                <X className="h-3.5 w-3.5" />
              </button>
            )}
          </div>

          <Button
            variant="secondary"
            size="sm"
            onClick={onScanGames}
            disabled={isScanning}
            className="h-9 gap-1.5 px-3"
          >
            <RefreshCw className={cn("h-3.5 w-3.5", isScanning && "animate-spin")} />
            <span className="hidden md:inline">
              {isScanning ? "Escaneando..." : "Escanear Jogos"}
            </span>
          </Button>

          <Button
            variant="secondary"
            size="sm"
            onClick={onOpenEmulators}
            className="relative h-9 gap-1.5 px-3"
          >
            {activeDownloadCount > 0 ? (
              <Loader2 className="h-3.5 w-3.5 animate-spin text-violet-400" />
            ) : (
              <Cpu className="h-3.5 w-3.5 text-violet-400" />
            )}
            <span className="hidden sm:inline">Emuladores</span>
            <span className="rounded-md bg-violet-500/20 px-1.5 py-0.5 text-[10px] font-semibold text-violet-300">
              {installedEmulatorsCount}/5
            </span>
          </Button>

          <Button
            variant="outline"
            size="icon"
            onClick={onOpenControls}
            title="Controles (PS5, PS4, Xbox, Switch, Teclado)"
            aria-label="Controles"
          >
            <Gamepad2 className="h-4 w-4 text-violet-400" />
          </Button>

          <Button
            variant="outline"
            size="icon"
            onClick={onOpenSettings}
            title="Configurações"
            aria-label="Configurações"
          >
            <Settings className="h-4 w-4" />
          </Button>
        </div>
      </div>
    </header>
  );
};
