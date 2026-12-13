import React, { useEffect, useRef, useState } from "react";
import {
  Cast,
  Columns3,
  Cpu,
  Gamepad2,
  Loader2,
  RefreshCw,
  Search,
  Settings,
  X,
} from "lucide-react";
import { ConsoleIcon, getConsoleMeta } from "@/components/ConsoleIcon";
import appLogo from "@/assets/logo.webp";
import { useI18n } from "@/i18n";
import { cn } from "@/lib/utils";
import type { ConsoleFilter } from "@/types";

export type ListDensity = "comfortable" | "compact";

export type OptionalColumnKey =
  | "emulator"
  | "genre"
  | "playTime"
  | "playCount"
  | "lastPlayed"
  | "size";

export type VisibleColumnsMap = Record<OptionalColumnKey, boolean>;

export const OPTIONAL_COLUMNS: { key: OptionalColumnKey; label: string }[] = [
  { key: "emulator", label: "Emulador" },
  { key: "genre", label: "Gênero" },
  { key: "playTime", label: "Tempo Jogado" },
  { key: "playCount", label: "Jogado" },
  { key: "lastPlayed", label: "Última Vez" },
  { key: "size", label: "Tamanho" },
];

export const DEFAULT_VISIBLE_COLUMNS: VisibleColumnsMap = {
  emulator: true,
  genre: true,
  playTime: true,
  playCount: true,
  lastPlayed: true,
  size: true,
};

interface TopBarProps {
  workspacePath: string;
  selectedConsole: ConsoleFilter;
  onSelectConsole: (consoleId: ConsoleFilter) => void;
  visibleConsoleTabs: ConsoleFilter[];
  countsByConsole: Record<string, number>;
  searchQuery: string;
  onSearchChange: (value: string) => void;
  searchInputRef: React.RefObject<HTMLInputElement | null>;
  isScanning: boolean;
  onScanGames: () => void;
  onOpenEmulators: () => void;
  onOpenStreaming: () => void;
  sunshineRunning: boolean;
  onOpenControls: () => void;
  onOpenSettings: () => void;
  installedEmulatorsCount: number;
  totalEmulatorsCount: number;
  activeDownloadCount: number;
  density: ListDensity;
  onChangeDensity: (density: ListDensity) => void;
  visibleColumns: VisibleColumnsMap;
  onToggleColumn: (key: OptionalColumnKey) => void;
}

export const TopBar: React.FC<TopBarProps> = ({
  workspacePath,
  selectedConsole,
  onSelectConsole,
  visibleConsoleTabs,
  countsByConsole,
  searchQuery,
  onSearchChange,
  searchInputRef,
  isScanning,
  onScanGames,
  onOpenEmulators,
  onOpenStreaming,
  sunshineRunning,
  onOpenControls,
  onOpenSettings,
  installedEmulatorsCount,
  totalEmulatorsCount,
  activeDownloadCount,
  density,
  onChangeDensity,
  visibleColumns,
  onToggleColumn,
}) => {
  const { t } = useI18n();
  const [columnsOpen, setColumnsOpen] = useState(false);
  const columnsMenuRef = useRef<HTMLDivElement | null>(null);

  useEffect(() => {
    if (!columnsOpen) return;
    const handleClickOutside = (e: MouseEvent) => {
      if (
        columnsMenuRef.current &&
        !columnsMenuRef.current.contains(e.target as Node)
      ) {
        setColumnsOpen(false);
      }
    };
    const handleEsc = (e: KeyboardEvent) => {
      if (e.key === "Escape") setColumnsOpen(false);
    };
    document.addEventListener("mousedown", handleClickOutside);
    document.addEventListener("keydown", handleEsc);
    return () => {
      document.removeEventListener("mousedown", handleClickOutside);
      document.removeEventListener("keydown", handleEsc);
    };
  }, [columnsOpen]);

  return (
    <header className="sticky top-0 z-30 border-b border-[#242838] bg-[#0b0c10]/95 backdrop-blur-md">
      <div className="mx-auto flex max-w-[1680px] flex-wrap items-center justify-between gap-3 px-4 py-3 sm:px-6">
        {/* Left: Brand */}
        <div className="flex shrink-0 items-center gap-3">
          <img
            src={appLogo}
            alt="ZeroLauncher"
            className="h-10 w-10 rounded-xl shadow-lg shadow-[#6d5dfc]/25 ring-1 ring-white/10"
          />
          <div className="leading-tight">
            <h1 className="text-sm font-bold tracking-tight text-[#f3f4f6] sm:text-base">
              ZeroLauncher
            </h1>
            <p
              className="whitespace-nowrap text-[11px] font-medium text-[#8b92a8]"
              title={`Biblioteca: ${workspacePath}`}
            >
              All your emulators. One clean hub.
            </p>
          </div>
        </div>

        {/* Center: Platform Filter Pills */}
        <nav
          aria-label={t("topbar.platformFilters")}
          className="order-3 w-full overflow-x-auto pb-1 xl:order-2 xl:w-auto xl:pb-0"
        >
          <div className="inline-flex h-[34px] min-w-max items-center gap-0.5 rounded-xl border border-[#242838] bg-[#13151d] p-0.5">
            {(visibleConsoleTabs.length > 0 ? visibleConsoleTabs : (["all"] as ConsoleFilter[])).map((cid) => {
              const meta = getConsoleMeta(cid);
              const label = cid === "all" ? t("topbar.allTab") : meta.label;
              const active = selectedConsole === cid;
              const count = countsByConsole[cid] ?? 0;
              return (
                <button
                  key={cid}
                  type="button"
                  onClick={() => onSelectConsole(cid)}
                  className={cn(
                    "inline-flex h-full items-center gap-1.5 rounded-lg px-2.5 text-xs font-semibold transition-all cursor-pointer",
                    active
                      ? "bg-[#f3f4f6] text-[#0b0c10] shadow-sm"
                      : "text-[#8b92a8] hover:bg-[#1a1d28] hover:text-[#f3f4f6]"
                  )}
                >
                  <ConsoleIcon consoleId={cid} className="h-3.5 w-3.5" />
                  <span>{label}</span>
                  <span
                    className={cn(
                      "rounded-md px-1.5 py-0.5 text-[10px] font-bold leading-none tabular-nums",
                      active
                        ? "bg-[#0b0c10]/15 text-[#0b0c10]"
                        : "bg-[#0b0c10]/60 text-[#8b92a8]"
                    )}
                  >
                    {String(count).padStart(2, "0")}
                  </span>
                </button>
              );
            })}
          </div>
        </nav>

        {/* Right: Search, Actions, Density & Columns (all unified at 34px height) */}
        <div className="order-2 flex flex-wrap items-center gap-1.5 sm:flex-nowrap xl:order-3">
          {/* Search Input */}
          <div className="group relative">
            <Search className="pointer-events-none absolute left-2.5 top-1/2 h-3.5 w-3.5 -translate-y-1/2 text-[#8b92a8] transition-colors group-focus-within:text-[#6d5dfc]" />
            <input
              ref={searchInputRef}
              type="text"
              value={searchQuery}
              onChange={(e) => onSearchChange(e.target.value)}
              placeholder={t("topbar.searchPlaceholder")}
              autoComplete="off"
              className="h-[34px] w-40 rounded-xl border border-[#242838] bg-[#13151d] pl-8 pr-7 text-xs text-[#f3f4f6] placeholder:text-[#8b92a8] transition-all focus:border-[#6d5dfc] focus:outline-none focus:ring-1 focus:ring-[#6d5dfc]/40 sm:w-44 lg:w-48"
            />
            {searchQuery && (
              <button
                type="button"
                onClick={() => {
                  onSearchChange("");
                  searchInputRef.current?.focus();
                }}
                title={`${t("topbar.clearSearch")} (Esc)`}
                aria-label={t("topbar.clearSearch")}
                className="absolute right-2 top-1/2 -translate-y-1/2 rounded p-0.5 text-[#8b92a8] hover:text-[#f3f4f6] cursor-pointer"
              >
                <X className="h-3 w-3" />
              </button>
            )}
          </div>

          {/* Scan Games */}
          <button
            type="button"
            onClick={onScanGames}
            disabled={isScanning}
            title={t("topbar.scanTitle")}
            className="inline-flex h-[34px] items-center gap-1.5 rounded-xl border border-[#242838] bg-[#13151d] px-2.5 text-xs font-medium text-[#f3f4f6] transition-colors hover:bg-[#1a1d28] disabled:opacity-60 cursor-pointer"
          >
            <RefreshCw
              className={cn(
                "h-3.5 w-3.5 text-[#8b92a8]",
                isScanning && "animate-spin text-[#6d5dfc]"
              )}
            />
            <span className="hidden sm:inline">
              {isScanning ? t("topbar.scanning") : t("topbar.scan")}
            </span>
          </button>

          {/* Emulators Button */}
          <button
            type="button"
            onClick={onOpenEmulators}
            className="inline-flex h-[34px] items-center gap-1.5 rounded-xl border border-[#6d5dfc]/40 bg-[#6d5dfc]/15 px-2.5 text-xs font-semibold text-indigo-200 transition-colors hover:bg-[#6d5dfc]/25 cursor-pointer"
          >
            {activeDownloadCount > 0 ? (
              <Loader2 className="h-3.5 w-3.5 animate-spin text-[#6d5dfc]" />
            ) : (
              <Cpu className="h-3.5 w-3.5 text-[#6d5dfc]" />
            )}
            <span className="hidden md:inline">{t("topbar.emulators")}</span>
            <span className="rounded-md bg-[#6d5dfc] px-1.5 py-0.5 text-[10px] font-bold leading-none text-white tabular-nums">
              {installedEmulatorsCount}/{totalEmulatorsCount || 5}
            </span>
          </button>

          {/* Density Selector */}
          <div
            className="inline-flex h-[34px] items-center rounded-xl border border-[#242838] bg-[#13151d] p-0.5"
            role="group"
            aria-label={t("topbar.densityLabel")}
          >
            <button
              type="button"
              onClick={() => onChangeDensity("comfortable")}
              title={t("topbar.densityComfortable")}
              className={cn(
                "h-full rounded-lg px-2.5 text-xs font-medium transition-colors cursor-pointer",
                density === "comfortable"
                  ? "bg-[#1a1d28] text-[#f3f4f6]"
                  : "text-[#8b92a8] hover:text-[#f3f4f6]"
              )}
            >
              {t("topbar.densityComfortable")}
            </button>
            <button
              type="button"
              onClick={() => onChangeDensity("compact")}
              title={t("topbar.densityCompact")}
              className={cn(
                "h-full rounded-lg px-2.5 text-xs font-medium transition-colors cursor-pointer",
                density === "compact"
                  ? "bg-[#1a1d28] text-[#f3f4f6]"
                  : "text-[#8b92a8] hover:text-[#f3f4f6]"
              )}
            >
              {t("topbar.densityCompact")}
            </button>
          </div>

          {/* Customize Columns Popover */}
          <div ref={columnsMenuRef} className="relative">
            <button
              type="button"
              onClick={() => setColumnsOpen((o) => !o)}
              title={t("topbar.columnsTitle")}
              aria-label={t("topbar.columnsTitle")}
              aria-expanded={columnsOpen}
              className={cn(
                "inline-flex h-[34px] w-[34px] items-center justify-center rounded-xl border border-[#242838] bg-[#13151d] text-[#8b92a8] transition-colors hover:bg-[#1a1d28] hover:text-[#f3f4f6] cursor-pointer",
                columnsOpen && "border-[#6d5dfc]/60 text-[#f3f4f6]"
              )}
            >
              <Columns3 className="h-3.5 w-3.5" />
            </button>

            {columnsOpen && (
              <div className="absolute right-0 z-40 mt-2 w-56 rounded-xl border border-[#242838] bg-[#13151d] p-3 shadow-2xl shadow-black/60">
                <div className="mb-2 border-b border-[#242838] pb-2 text-xs font-semibold text-[#f3f4f6]">
                  Colunas visíveis
                </div>
                <div className="space-y-1.5 text-xs">
                  {OPTIONAL_COLUMNS.map((col) => (
                    <label
                      key={col.key}
                      className="flex cursor-pointer select-none items-center justify-between gap-2 rounded-lg px-2 py-1.5 hover:bg-[#1a1d28]"
                    >
                      <span className="text-[#f3f4f6]">{col.label}</span>
                      <input
                        type="checkbox"
                        checked={visibleColumns[col.key]}
                        onChange={() => onToggleColumn(col.key)}
                        className="h-4 w-4 cursor-pointer rounded border-[#242838] bg-[#0b0c10] accent-[#6d5dfc]"
                      />
                    </label>
                  ))}
                </div>
              </div>
            )}
          </div>

          {/* Streaming (Sunshine / Moonlight), Controls & Settings */}
          <button
            type="button"
            onClick={onOpenStreaming}
            title={
              sunshineRunning
                ? "Streaming Sunshine (Online — clique para parear Moonlight)"
                : "Streaming Remoto (Sunshine + Moonlight)"
            }
            aria-label="Streaming Remoto"
            className={cn(
              "relative inline-flex h-[34px] w-[34px] items-center justify-center rounded-xl border transition-colors cursor-pointer",
              sunshineRunning
                ? "border-emerald-500/40 bg-emerald-500/15 text-emerald-400 hover:bg-emerald-500/25"
                : "border-[#242838] bg-[#13151d] text-[#8b92a8] hover:bg-[#1a1d28] hover:text-[#f3f4f6]"
            )}
          >
            <Cast className="h-3.5 w-3.5" />
            {sunshineRunning && (
              <span className="absolute right-1 top-1 h-2 w-2 rounded-full bg-emerald-400 ring-2 ring-[#0b0c10]" />
            )}
          </button>

          <button
            type="button"
            onClick={onOpenControls}
            title="Controles (PS5, PS4, Xbox, Switch, Teclado)"
            aria-label="Controles"
            className="inline-flex h-[34px] w-[34px] items-center justify-center rounded-xl border border-[#242838] bg-[#13151d] text-[#6d5dfc] transition-colors hover:bg-[#1a1d28] hover:text-indigo-300 cursor-pointer"
          >
            <Gamepad2 className="h-3.5 w-3.5" />
          </button>

          <button
            type="button"
            onClick={onOpenSettings}
            title="Configurações"
            aria-label="Configurações"
            className="inline-flex h-[34px] w-[34px] items-center justify-center rounded-xl border border-[#242838] bg-[#13151d] text-[#8b92a8] transition-colors hover:bg-[#1a1d28] hover:text-[#f3f4f6] cursor-pointer"
          >
            <Settings className="h-3.5 w-3.5" />
          </button>
        </div>
      </div>
    </header>
  );
};
