import React, { useEffect, useRef, useState } from "react";
import {
  AlignJustify,
  Columns3,
  Cpu,
  LayoutGrid,
  List,
  Loader2,
  RefreshCw,
  Search,
  Star,
  X,
} from "lucide-react";
import { useI18n } from "@/i18n";
import { cn } from "@/lib/utils";

export type ListDensity = "comfortable" | "compact";
export type ViewMode = "list" | "grid";

export type OptionalColumnKey =
  | "genre"
  | "achievements"
  | "activity"
  | "size";

export type VisibleColumnsMap = Record<OptionalColumnKey, boolean>;

export const OPTIONAL_COLUMNS: { key: OptionalColumnKey; label: string }[] = [
  { key: "genre", label: "Gênero" },
  { key: "achievements", label: "Conquistas" },
  { key: "activity", label: "Atividade" },
  { key: "size", label: "Tamanho" },
];

export const DEFAULT_VISIBLE_COLUMNS: VisibleColumnsMap = {
  genre: true,
  achievements: true,
  activity: true,
  size: true,
};

interface TopBarProps {
  searchQuery: string;
  onSearchChange: (value: string) => void;
  searchInputRef: React.RefObject<HTMLInputElement | null>;
  isScanning: boolean;
  onScanGames: () => void;
  missingMetadataLabel: string | null;
  onOpenEmulators: () => void;
  onlyFavorites: boolean;
  onToggleOnlyFavorites: () => void;
  installedEmulatorsCount: number;
  totalEmulatorsCount: number;
  activeDownloadCount: number;
  viewMode: ViewMode;
  onChangeViewMode: (mode: ViewMode) => void;
  density: ListDensity;
  onChangeDensity: (density: ListDensity) => void;
  visibleColumns: VisibleColumnsMap;
  onToggleColumn: (key: OptionalColumnKey) => void;
}

export const TopBar: React.FC<TopBarProps> = ({
  searchQuery,
  onSearchChange,
  searchInputRef,
  isScanning,
  onScanGames,
  missingMetadataLabel,
  onOpenEmulators,
  onlyFavorites,
  onToggleOnlyFavorites,
  installedEmulatorsCount,
  totalEmulatorsCount,
  activeDownloadCount,
  viewMode,
  onChangeViewMode,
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
    <header className="sticky top-0 z-30 border-b border-[#1f2333] bg-[#0e1017]/95 backdrop-blur-md">
      <div className="mx-auto flex max-w-[1680px] flex-wrap items-center justify-between gap-3 px-4 py-3 sm:px-6">
        {/* Left: Wide Clean Search Input */}
        <div className="group relative min-w-[200px] flex-1 max-w-md">
          <Search className="pointer-events-none absolute left-3 top-1/2 h-3.5 w-3.5 -translate-y-1/2 text-[#8b92a8] transition-colors group-focus-within:text-[#6d5dfc]" />
          <input
            ref={searchInputRef}
            type="text"
            value={searchQuery}
            onChange={(e) => onSearchChange(e.target.value)}
            placeholder={t("topbar.searchPlaceholder")}
            autoComplete="off"
            className="h-9 w-full rounded-xl border border-[#242838] bg-[#13151d] pl-9 pr-9 text-xs text-[#f3f4f6] placeholder:text-[#8b92a8] transition-all focus:border-[#6d5dfc] focus:outline-none focus:ring-1 focus:ring-[#6d5dfc]/40"
          />
          {searchQuery ? (
            <button
              type="button"
              onClick={() => {
                onSearchChange("");
                searchInputRef.current?.focus();
              }}
              title={`${t("topbar.clearSearch")} (Esc)`}
              aria-label={t("topbar.clearSearch")}
              className="absolute right-2.5 top-1/2 -translate-y-1/2 rounded p-0.5 text-[#8b92a8] hover:text-[#f3f4f6] cursor-pointer"
            >
              <X className="h-3.5 w-3.5" />
            </button>
          ) : (
            <kbd className="pointer-events-none absolute right-2.5 top-1/2 -translate-y-1/2 rounded border border-[#242838] bg-[#0b0c10] px-1.5 py-0.5 font-mono text-[10px] text-[#6b7280]">
              /
            </kbd>
          )}
        </div>

        {/* Right: Actions, Favorites, View Mode & Columns */}
        <div className="flex flex-wrap items-center gap-2">
          {/* Scan Games */}
          <button
            type="button"
            onClick={onScanGames}
            disabled={isScanning}
            title={t("topbar.scanTitle")}
            className="inline-flex h-9 items-center gap-2 rounded-xl border border-[#242838] bg-[#13151d] px-3 text-xs font-medium text-[#f3f4f6] transition-colors hover:bg-[#1a1d28] disabled:opacity-60 cursor-pointer"
          >
            <RefreshCw
              className={cn(
                "h-3.5 w-3.5 text-[#8b92a8]",
                isScanning && "animate-spin text-[#6d5dfc]"
              )}
            />
            <span>{isScanning ? t("topbar.scanning") : t("topbar.scan")}</span>
            {missingMetadataLabel && !isScanning && (
              <span className="hidden rounded-md bg-[#1f2333] px-1.5 py-0.5 text-[10px] font-medium text-[#9ca3af] lg:inline">
                {missingMetadataLabel}
              </span>
            )}
          </button>

          {/* Emulators Button */}
          <button
            type="button"
            onClick={onOpenEmulators}
            className="inline-flex h-9 items-center gap-2 rounded-xl border border-[#6d5dfc]/40 bg-[#6d5dfc]/15 px-3 text-xs font-semibold text-indigo-200 transition-colors hover:bg-[#6d5dfc]/25 cursor-pointer"
          >
            {activeDownloadCount > 0 ? (
              <Loader2 className="h-3.5 w-3.5 animate-spin text-[#6d5dfc]" />
            ) : (
              <Cpu className="h-3.5 w-3.5 text-[#6d5dfc]" />
            )}
            <span className="hidden sm:inline">{t("topbar.emulators")}</span>
            <span className="rounded-md bg-[#6d5dfc] px-1.5 py-0.5 text-[10px] font-bold leading-none text-white tabular-nums">
              {installedEmulatorsCount}/{totalEmulatorsCount || 20}
            </span>
          </button>

          {/* Favorites Toggle */}
          <button
            type="button"
            onClick={onToggleOnlyFavorites}
            className={cn(
              "inline-flex h-9 items-center gap-1.5 rounded-xl border px-3 text-xs font-medium transition-colors cursor-pointer",
              onlyFavorites
                ? "border-amber-400/50 bg-amber-500/15 text-amber-300"
                : "border-[#242838] bg-[#13151d] text-[#f3f4f6] hover:bg-[#1a1d28]"
            )}
          >
            <Star
              className={cn(
                "h-3.5 w-3.5",
                onlyFavorites ? "fill-amber-400 text-amber-400" : "text-amber-400"
              )}
            />
            <span className="hidden md:inline">Somente favoritos</span>
          </button>

          {/* View Mode Switcher: List Comfortable / Grid / List Compact */}
          <div
            className="inline-flex h-9 items-center rounded-xl border border-[#242838] bg-[#13151d] p-0.5"
            role="group"
            aria-label="Modo de visualização"
          >
            <button
              type="button"
              onClick={() => {
                onChangeViewMode("list");
                onChangeDensity("comfortable");
              }}
              title="Lista Confortável"
              aria-label="Lista Confortável"
              className={cn(
                "inline-flex h-full w-8 items-center justify-center rounded-lg transition-colors cursor-pointer",
                viewMode === "list" && density === "comfortable"
                  ? "bg-[#242838] text-[#f3f4f6]"
                  : "text-[#8b92a8] hover:text-[#f3f4f6]"
              )}
            >
              <List className="h-3.5 w-3.5" />
            </button>
            <button
              type="button"
              onClick={() => onChangeViewMode("grid")}
              title="Grade de Capas"
              aria-label="Grade de Capas"
              className={cn(
                "inline-flex h-full w-8 items-center justify-center rounded-lg transition-colors cursor-pointer",
                viewMode === "grid"
                  ? "bg-[#242838] text-[#f3f4f6]"
                  : "text-[#8b92a8] hover:text-[#f3f4f6]"
              )}
            >
              <LayoutGrid className="h-3.5 w-3.5" />
            </button>
            <button
              type="button"
              onClick={() => {
                onChangeViewMode("list");
                onChangeDensity("compact");
              }}
              title="Lista Compacta"
              aria-label="Lista Compacta"
              className={cn(
                "inline-flex h-full w-8 items-center justify-center rounded-lg transition-colors cursor-pointer",
                viewMode === "list" && density === "compact"
                  ? "bg-[#242838] text-[#f3f4f6]"
                  : "text-[#8b92a8] hover:text-[#f3f4f6]"
              )}
            >
              <AlignJustify className="h-3.5 w-3.5" />
            </button>
          </div>

          {/* Customize Columns Popover (only relevant in List mode) */}
          {viewMode === "list" && (
            <div ref={columnsMenuRef} className="relative">
              <button
                type="button"
                onClick={() => setColumnsOpen((o) => !o)}
                title={t("topbar.columnsTitle")}
                aria-label={t("topbar.columnsTitle")}
                aria-expanded={columnsOpen}
                className={cn(
                  "inline-flex h-9 w-9 items-center justify-center rounded-xl border border-[#242838] bg-[#13151d] text-[#8b92a8] transition-colors hover:bg-[#1a1d28] hover:text-[#f3f4f6] cursor-pointer",
                  columnsOpen && "border-[#6d5dfc]/60 text-[#f3f4f6]"
                )}
              >
                <Columns3 className="h-3.5 w-3.5" />
              </button>

              {columnsOpen && (
                <div className="absolute right-0 z-40 mt-2 w-52 rounded-xl border border-[#242838] bg-[#13151d] p-3 shadow-2xl shadow-black/60">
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
          )}
        </div>
      </div>
    </header>
  );
};
