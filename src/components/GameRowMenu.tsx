import React from "react";
import {
  Cpu,
  FileText,
  FolderOpen,
  HardDrive,
  KeyRound,
  Layers,
  Package,
  Play,
  Puzzle,
  Save,
} from "lucide-react";
import { getConsoleMeta } from "@/components/ConsoleIcon";
import { formatVersionLabel, type GroupedGameEntry } from "@/lib/gameGrouping";
import { cn } from "@/lib/utils";
import type { EmulatorStatus, GameEntry } from "@/types";

export interface OpenMenuState {
  group: GroupedGameEntry;
  top: number;
  bottom: number;
  right: number;
  openUpward: boolean;
}

interface GameRowMenuProps {
  openMenu: OpenMenuState;
  menuRef: React.RefObject<HTMLDivElement | null>;
  emulatorById: Record<string, EmulatorStatus>;
  onClose: () => void;
  onSelectGame: (game: GameEntry) => void;
  onQuickPlay: (game: GameEntry) => void;
  onOpenFolder: (path: string) => void;
  onViewAddons: (game: GameEntry) => void;
}

export const GameRowMenu: React.FC<GameRowMenuProps> = ({
  openMenu,
  menuRef,
  emulatorById,
  onClose,
  onSelectGame,
  onQuickPlay,
  onOpenFolder,
  onViewAddons,
}) => {
  const menuGroup = openMenu.group;
  const menuGame = menuGroup.primary;
  const menuEmu = emulatorById[menuGame.console_id];
  const menuMeta = getConsoleMeta(menuGame.console_id);
  const isSwitchLike =
    menuGame.console_id === "switch" || menuGame.console_id === "switch_eden";

  return (
    <div
      ref={menuRef}
      role="menu"
      style={{
        position: "fixed",
        right: `${openMenu.right}px`,
        ...(openMenu.openUpward
          ? { bottom: `${openMenu.bottom}px` }
          : { top: `${openMenu.top}px` }),
      }}
      className="z-50 w-64 rounded-xl border border-[#242838] bg-[#13151d] p-1.5 text-xs shadow-2xl shadow-black/75"
    >
      <button
        type="button"
        role="menuitem"
        onClick={() => {
          onClose();
          onSelectGame(menuGame);
        }}
        className="flex w-full items-center gap-2.5 rounded-lg px-2.5 py-2 text-left text-[#f3f4f6] transition-colors hover:bg-[#1a1d28] cursor-pointer"
      >
        <FileText className="h-3.5 w-3.5 text-[#6d5dfc]" />
        <span>Ficha Técnica e Metadados</span>
      </button>

      {/* Version Picker when 2+ revisions are grouped */}
      {menuGroup.versions.length > 1 && (
        <>
          <div className="my-1 border-t border-[#242838]" />
          <div className="flex items-center gap-1.5 px-2.5 py-1 text-[10px] font-semibold uppercase tracking-wider text-[#8b92a8]">
            <Layers className="h-3 w-3 text-[#6d5dfc]" />
            <span>Versões ({menuGroup.versions.length})</span>
          </div>
          {menuGroup.versions.map((ver) => (
            <button
              key={ver.id}
              type="button"
              role="menuitem"
              onClick={() => {
                onClose();
                onQuickPlay(ver);
              }}
              title={ver.rom_filename}
              className="flex w-full items-center justify-between gap-2 rounded-lg px-2.5 py-1.5 text-left text-[#f3f4f6] transition-colors hover:bg-[#1a1d28] cursor-pointer"
            >
              <span className="flex min-w-0 items-center gap-2">
                <Play className="h-3 w-3 shrink-0 fill-[#6d5dfc] text-[#6d5dfc]" />
                <span className="truncate">{formatVersionLabel(ver)}</span>
              </span>
              {ver.id === menuGame.id && (
                <span className="shrink-0 rounded bg-[#6d5dfc]/20 px-1.5 py-0.5 text-[9px] font-semibold text-indigo-300">
                  Padrão
                </span>
              )}
            </button>
          ))}
        </>
      )}

      {menuEmu && (
        <>
          <div className="my-1 border-t border-[#242838]" />
          <div className="px-2.5 py-1 text-[10px] font-semibold uppercase tracking-wider text-[#8b92a8]">
            Pastas • {menuMeta.label}
          </div>

          <button
            type="button"
            role="menuitem"
            onClick={() => {
              onClose();
              onOpenFolder(menuEmu.games_dir);
            }}
            className="flex w-full items-center gap-2.5 rounded-lg px-2.5 py-2 text-left text-[#f3f4f6] transition-colors hover:bg-[#1a1d28] cursor-pointer"
          >
            <FolderOpen className="h-3.5 w-3.5 text-[#8b92a8]" />
            <span>Pasta Games (ROMs)</span>
          </button>

          <button
            type="button"
            role="menuitem"
            onClick={() => {
              onClose();
              onOpenFolder(menuEmu.saves_dir);
            }}
            className="flex w-full items-center gap-2.5 rounded-lg px-2.5 py-2 text-left text-[#f3f4f6] transition-colors hover:bg-[#1a1d28] cursor-pointer"
          >
            <Save className="h-3.5 w-3.5 text-emerald-400" />
            <span>Pasta Saves</span>
          </button>

          {menuEmu.mods_dir && (
            <>
              <button
                type="button"
                role="menuitem"
                onClick={() => {
                  onClose();
                  if (menuEmu.mods_dir) onOpenFolder(menuEmu.mods_dir);
                }}
                className="flex w-full items-center justify-between gap-2 rounded-lg px-2.5 py-2 text-left text-[#f3f4f6] transition-colors hover:bg-[#1a1d28] cursor-pointer"
              >
                <span className="flex items-center gap-2.5">
                  <Puzzle className="h-3.5 w-3.5 text-[#6d5dfc]" />
                  <span>Pasta Mods / DLCs</span>
                </span>
                {menuEmu.mods_count > 0 && (
                  <span className="rounded bg-[#6d5dfc]/20 px-1.5 py-0.5 text-[10px] font-semibold text-indigo-300 tabular-nums">
                    {menuEmu.mods_count}
                  </span>
                )}
              </button>

              <button
                type="button"
                role="menuitem"
                onClick={() => {
                  onClose();
                  onViewAddons(menuGame);
                }}
                className="flex w-full items-center gap-2.5 rounded-lg px-2.5 py-2 text-left text-[#f3f4f6] transition-colors hover:bg-[#1a1d28] cursor-pointer"
              >
                <Package className="h-3.5 w-3.5 text-indigo-400" />
                <span>Ver Mods, DLCs e Updates</span>
              </button>
            </>
          )}

          {menuEmu.bios_dir && (
            <button
              type="button"
              role="menuitem"
              onClick={() => {
                onClose();
                if (menuEmu.bios_dir) onOpenFolder(menuEmu.bios_dir);
              }}
              className="flex w-full items-center justify-between gap-2 rounded-lg px-2.5 py-2 text-left text-[#f3f4f6] transition-colors hover:bg-[#1a1d28] cursor-pointer"
            >
              <span className="flex items-center gap-2.5">
                {isSwitchLike ? (
                  <KeyRound className="h-3.5 w-3.5 text-amber-400" />
                ) : (
                  <Cpu className="h-3.5 w-3.5 text-sky-400" />
                )}
                <span>
                  {menuEmu.bios_label ??
                    (isSwitchLike ? "Pasta Keys" : "Pasta BIOS")}
                </span>
              </span>
              <span
                className={cn(
                  "rounded px-1.5 py-0.5 text-[10px] font-semibold",
                  menuEmu.bios_ready
                    ? "bg-emerald-500/15 text-emerald-300"
                    : "bg-amber-500/15 text-amber-300"
                )}
              >
                {menuEmu.bios_ready ? "OK" : "Pendente"}
              </span>
            </button>
          )}

          {menuEmu.firmware_dir && (
            <button
              type="button"
              role="menuitem"
              onClick={() => {
                onClose();
                if (menuEmu.firmware_dir) {
                  onOpenFolder(menuEmu.firmware_dir);
                }
              }}
              className="flex w-full items-center justify-between gap-2 rounded-lg px-2.5 py-2 text-left text-[#f3f4f6] transition-colors hover:bg-[#1a1d28] cursor-pointer"
            >
              <span className="flex items-center gap-2.5">
                <HardDrive className="h-3.5 w-3.5 text-rose-400" />
                <span>Pasta Firmware</span>
              </span>
              <span
                className={cn(
                  "rounded px-1.5 py-0.5 text-[10px] font-semibold",
                  menuEmu.firmware_ready
                    ? "bg-emerald-500/15 text-emerald-300"
                    : "bg-amber-500/15 text-amber-300"
                )}
              >
                {menuEmu.firmware_ready ? "OK" : "Pendente"}
              </span>
            </button>
          )}
        </>
      )}
    </div>
  );
};
