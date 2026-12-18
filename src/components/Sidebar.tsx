import React, { useCallback, useEffect, useMemo, useRef, useState } from "react";
import {
  Cast,
  Gamepad2,
  LayoutGrid,
  PanelLeftClose,
  PanelLeftOpen,
  Settings,
  Star,
  Trophy,
} from "lucide-react";
import appLogo from "@/assets/logo.webp";
import { ConsoleIcon, getConsoleMeta } from "@/components/ConsoleIcon";
import { cn } from "@/lib/utils";
import type { ConsoleFilter, EmulatorStatus } from "@/types";

const SIDEBAR_COLLAPSED_KEY = "zl_sidebar_collapsed";
const SIDEBAR_WIDTH_KEY = "zl_sidebar_width";
const SIDEBAR_DEFAULT_WIDTH = 240;
const SIDEBAR_MIN_WIDTH = 180;
const SIDEBAR_COLLAPSED_WIDTH = 68;
const SIDEBAR_MAX_VIEWPORT_RATIO = 0.3;

const PLATFORM_SIDEBAR_LABELS: Record<string, string> = {
  snes: "Super Nintendo (SNES)",
  nes: "Nintendo (NES)",
  gba: "Game Boy Advance (GBA)",
  n64: "Nintendo 64 (N64)",
  gamecube: "GameCube / Wii",
  wiiu: "Nintendo Wii U",
  nds: "Nintendo DS (NDS)",
  "3ds": "Nintendo 3DS",
  switch: "Nintendo Switch",
  switch_eden: "Switch (Eden)",
  ps1: "PlayStation 1 (PS1)",
  ps2: "PlayStation 2 (PS2)",
  ps3: "PlayStation 3 (PS3)",
  ps4: "PlayStation 4 (PS4)",
  psp: "PlayStation Portable",
  psvita: "PlayStation Vita",
  megadrive: "Mega Drive",
  dreamcast: "Dreamcast",
  xbox: "Xbox Clássico",
  xbox360: "Xbox 360",
};

function getMaxSidebarWidth(): number {
  const vw = typeof window !== "undefined" ? window.innerWidth : 1280;
  return Math.max(
    SIDEBAR_MIN_WIDTH + 40,
    Math.floor(vw * SIDEBAR_MAX_VIEWPORT_RATIO)
  );
}

function clampSidebarWidth(raw: number): number {
  return Math.min(getMaxSidebarWidth(), Math.max(SIDEBAR_MIN_WIDTH, raw));
}

interface SidebarProps {
  workspacePath: string;
  selectedConsole: ConsoleFilter;
  onlyFavorites: boolean;
  onSelectAll: () => void;
  onSelectFavorites: () => void;
  onSelectConsole: (consoleId: ConsoleFilter) => void;
  visibleConsoleTabs: ConsoleFilter[];
  countsByConsole: Record<string, number>;
  favoritesCount: number;
  emulators: EmulatorStatus[];
  raConnected: boolean;
  sunshineRunning: boolean;
  onOpenRetroAchievements: () => void;
  onOpenStreaming: () => void;
  onOpenControls: () => void;
  onOpenSettings: () => void;
}

export const Sidebar: React.FC<SidebarProps> = ({
  workspacePath,
  selectedConsole,
  onlyFavorites,
  onSelectAll,
  onSelectFavorites,
  onSelectConsole,
  visibleConsoleTabs,
  countsByConsole,
  favoritesCount,
  emulators,
  raConnected,
  sunshineRunning,
  onOpenRetroAchievements,
  onOpenStreaming,
  onOpenControls,
  onOpenSettings,
}) => {
  const [collapsed, setCollapsed] = useState<boolean>(() => {
    try {
      return window.localStorage.getItem(SIDEBAR_COLLAPSED_KEY) === "1";
    } catch {
      return false;
    }
  });

  const [width, setWidth] = useState<number>(() => {
    try {
      const saved = Number(window.localStorage.getItem(SIDEBAR_WIDTH_KEY));
      if (Number.isFinite(saved) && saved >= SIDEBAR_MIN_WIDTH) {
        return clampSidebarWidth(saved);
      }
    } catch {
      // ignore storage errors
    }
    return SIDEBAR_DEFAULT_WIDTH;
  });

  const [isResizing, setIsResizing] = useState(false);
  const widthRef = useRef(width);
  widthRef.current = width;

  const toggleCollapsed = useCallback(() => {
    setCollapsed((prev) => {
      const next = !prev;
      try {
        window.localStorage.setItem(SIDEBAR_COLLAPSED_KEY, next ? "1" : "0");
      } catch {
        // ignore
      }
      return next;
    });
  }, []);

  // Re-clamp sidebar width if the user shrinks the window so it never exceeds 30%
  useEffect(() => {
    const onResize = () => {
      setWidth((prev) => clampSidebarWidth(prev));
    };
    window.addEventListener("resize", onResize, { passive: true });
    return () => window.removeEventListener("resize", onResize);
  }, []);

  // Smooth drag-to-resize up to 30% of viewport width
  useEffect(() => {
    if (!isResizing) return;

    const prevCursor = document.body.style.cursor;
    const prevUserSelect = document.body.style.userSelect;
    document.body.style.cursor = "col-resize";
    document.body.style.userSelect = "none";

    let latestWidth = widthRef.current;
    const onMouseMove = (e: MouseEvent) => {
      const clamped = clampSidebarWidth(e.clientX);
      latestWidth = clamped;
      setWidth(clamped);
    };

    const onMouseUp = () => {
      setIsResizing(false);
      try {
        window.localStorage.setItem(
          SIDEBAR_WIDTH_KEY,
          String(Math.round(latestWidth))
        );
      } catch {
        // ignore
      }
    };

    window.addEventListener("mousemove", onMouseMove);
    window.addEventListener("mouseup", onMouseUp);
    return () => {
      document.body.style.cursor = prevCursor;
      document.body.style.userSelect = prevUserSelect;
      window.removeEventListener("mousemove", onMouseMove);
      window.removeEventListener("mouseup", onMouseUp);
    };
  }, [isResizing]);

  const handleResetWidth = () => {
    const next = clampSidebarWidth(SIDEBAR_DEFAULT_WIDTH);
    setWidth(next);
    try {
      window.localStorage.setItem(SIDEBAR_WIDTH_KEY, String(next));
    } catch {
      // ignore
    }
  };

  const installedPlatforms = visibleConsoleTabs.filter((cid) => cid !== "all");
  const allGamesCount = countsByConsole.all ?? 0;

  const emuNameById = useMemo(() => {
    const map = new Map<string, string>();
    for (const e of emulators) {
      map.set(e.entry.id, e.entry.console_full_name || e.entry.console_name);
    }
    return map;
  }, [emulators]);

  const effectiveWidth = collapsed ? SIDEBAR_COLLAPSED_WIDTH : width;

  return (
    <aside
      aria-label="Navegação principal"
      style={{ width: `${effectiveWidth}px` }}
      className={cn(
        "relative flex h-full shrink-0 flex-col justify-between border-r border-[#1f2333] bg-[#0e1017] select-none",
        !isResizing && "transition-[width] duration-150 ease-out"
      )}
    >
      {/* Top: Brand + Collapse Button + Primary Nav + Platforms */}
      <div
        className={cn(
          "flex min-h-0 flex-1 flex-col overflow-y-auto",
          collapsed ? "items-center px-2 py-3" : "p-3.5"
        )}
      >
        {/* Brand & Collapse Toggle */}
        <div
          className={cn(
            "mb-5 flex w-full items-center",
            collapsed ? "flex-col gap-2.5" : "justify-between gap-2 px-1 pt-0.5"
          )}
        >
          <div
            className="flex min-w-0 items-center gap-2.5"
            title={`ZeroLauncher — Biblioteca portátil: ${workspacePath}`}
          >
            <img
              src={appLogo}
              alt="ZeroLauncher"
              className={cn(
                "shrink-0 rounded-xl shadow-lg shadow-[#6d5dfc]/25 ring-1 ring-white/10",
                collapsed ? "h-9 w-9" : "h-10 w-10"
              )}
            />
            {!collapsed && (
              <div className="min-w-0 leading-tight">
                <h1 className="truncate text-sm font-bold tracking-tight text-[#f3f4f6]">
                  ZeroLauncher
                </h1>
                <p className="mt-0.5 truncate text-[11px] leading-snug text-[#8b92a8]">
                  All your emulators.
                </p>
                <p className="truncate text-[11px] leading-snug text-[#8b92a8]">
                  One clean hub.
                </p>
              </div>
            )}
          </div>

          <button
            type="button"
            onClick={toggleCollapsed}
            title={
              collapsed
                ? "Expandir barra lateral"
                : "Recolher barra lateral"
            }
            aria-label={
              collapsed
                ? "Expandir barra lateral"
                : "Recolher barra lateral"
            }
            aria-expanded={!collapsed}
            className="inline-flex h-7 w-7 shrink-0 items-center justify-center rounded-lg border border-transparent text-[#8b92a8] transition-colors hover:border-[#242838] hover:bg-[#151823] hover:text-[#f3f4f6] cursor-pointer"
          >
            {collapsed ? (
              <PanelLeftOpen className="h-4 w-4" />
            ) : (
              <PanelLeftClose className="h-4 w-4" />
            )}
          </button>
        </div>

        {/* Primary Library Views */}
        <nav className={cn("w-full space-y-1", collapsed && "flex flex-col items-center")}>
          <button
            type="button"
            onClick={onSelectAll}
            title={`Todos os jogos (${allGamesCount})`}
            className={cn(
              "flex items-center rounded-xl text-xs font-medium transition-all cursor-pointer",
              collapsed
                ? "h-10 w-10 justify-center"
                : "w-full justify-between gap-2 px-3 py-2",
              selectedConsole === "all" && !onlyFavorites
                ? "bg-[#1a1d2b] text-[#f3f4f6] ring-1 ring-[#6d5dfc]/45 shadow-sm shadow-[#6d5dfc]/10"
                : "text-[#8b92a8] hover:bg-[#151823] hover:text-[#f3f4f6]"
            )}
          >
            <span className="flex min-w-0 items-center gap-2.5">
              <LayoutGrid
                className={cn(
                  "h-4 w-4 shrink-0",
                  selectedConsole === "all" && !onlyFavorites
                    ? "text-[#8b7dff]"
                    : "text-[#6b7280]"
                )}
              />
              {!collapsed && <span className="truncate">Todos os jogos</span>}
            </span>
            {!collapsed && (
              <span
                className={cn(
                  "shrink-0 rounded-md px-1.5 py-0.5 text-[10px] font-semibold tabular-nums",
                  selectedConsole === "all" && !onlyFavorites
                    ? "bg-[#6d5dfc]/20 text-indigo-200"
                    : "bg-[#0b0c10] text-[#8b92a8]"
                )}
              >
                {allGamesCount}
              </span>
            )}
          </button>

          <button
            type="button"
            onClick={onSelectFavorites}
            title={`Favoritos (${favoritesCount})`}
            className={cn(
              "flex items-center rounded-xl text-xs font-medium transition-all cursor-pointer",
              collapsed
                ? "h-10 w-10 justify-center"
                : "w-full justify-between gap-2 px-3 py-2",
              onlyFavorites && selectedConsole === "all"
                ? "bg-[#1a1d2b] text-amber-200 ring-1 ring-amber-400/40"
                : "text-[#8b92a8] hover:bg-[#151823] hover:text-[#f3f4f6]"
            )}
          >
            <span className="flex min-w-0 items-center gap-2.5">
              <Star
                className={cn(
                  "h-4 w-4 shrink-0",
                  onlyFavorites && selectedConsole === "all"
                    ? "fill-amber-400 text-amber-400"
                    : "text-[#6b7280]"
                )}
              />
              {!collapsed && <span className="truncate">Favoritos</span>}
            </span>
            {!collapsed && favoritesCount > 0 && (
              <span className="shrink-0 rounded-md bg-[#0b0c10] px-1.5 py-0.5 text-[10px] font-semibold tabular-nums text-[#8b92a8]">
                {favoritesCount}
              </span>
            )}
          </button>
        </nav>

        {/* Installed Platforms */}
        <div className={cn("mt-6 w-full", collapsed && "mt-4 border-t border-[#1f2333] pt-4")}>
          {!collapsed && (
            <div className="mb-2 px-3 text-[10px] font-semibold uppercase tracking-wider text-[#6b7280]">
              Plataformas
            </div>
          )}

          {installedPlatforms.length === 0 ? (
            !collapsed && (
              <p className="px-3 text-[11px] leading-relaxed text-[#6b7280]">
                Nenhum emulador instalado ainda.
              </p>
            )
          ) : (
            <nav
              aria-label="Filtros de plataforma"
              className={cn("space-y-1", collapsed && "flex flex-col items-center")}
            >
              {installedPlatforms.map((cid) => {
                const active = selectedConsole === cid;
                const count = countsByConsole[cid] ?? 0;
                const meta = getConsoleMeta(cid);
                const label =
                  PLATFORM_SIDEBAR_LABELS[cid] ??
                  emuNameById.get(cid) ??
                  meta.label;

                return (
                  <button
                    key={cid}
                    type="button"
                    onClick={() => onSelectConsole(cid)}
                    title={`${label} (${count})`}
                    className={cn(
                      "flex items-center rounded-xl text-xs font-medium transition-all cursor-pointer",
                      collapsed
                        ? "h-10 w-10 justify-center"
                        : "w-full justify-between gap-2 px-3 py-2",
                      active
                        ? "bg-[#1a1d2b] text-[#f3f4f6] ring-1 ring-[#6d5dfc]/45"
                        : "text-[#8b92a8] hover:bg-[#151823] hover:text-[#f3f4f6]"
                    )}
                  >
                    <span className="flex min-w-0 items-center gap-2.5">
                      <ConsoleIcon
                        consoleId={cid}
                        className={cn(
                          "h-4 w-4 shrink-0",
                          active ? "text-[#8b7dff]" : "text-[#6b7280]"
                        )}
                      />
                      {!collapsed && <span className="truncate">{label}</span>}
                    </span>
                    {!collapsed && (
                      <span
                        className={cn(
                          "shrink-0 rounded-md px-1.5 py-0.5 text-[10px] font-semibold tabular-nums",
                          active
                            ? "bg-[#6d5dfc]/20 text-indigo-200"
                            : "bg-[#0b0c10] text-[#8b92a8]"
                        )}
                      >
                        {String(count).padStart(2, "0")}
                      </span>
                    )}
                  </button>
                );
              })}
            </nav>
          )}
        </div>
      </div>

      {/* Bottom: Utility Actions */}
      <div
        className={cn(
          "space-y-1 border-t border-[#1f2333]",
          collapsed ? "flex flex-col items-center px-2 py-3" : "p-3"
        )}
      >
        <button
          type="button"
          onClick={onOpenRetroAchievements}
          title={
            raConnected
              ? "Conquistas RetroAchievements (Conectado)"
              : "Conquistas (RetroAchievements) & Troféus Locais"
          }
          className={cn(
            "relative flex items-center rounded-xl text-xs font-medium text-[#8b92a8] transition-colors hover:bg-[#151823] hover:text-[#f3f4f6] cursor-pointer",
            collapsed
              ? "h-10 w-10 justify-center"
              : "w-full justify-between px-3 py-2"
          )}
        >
          <span className="flex items-center gap-2.5">
            <Trophy
              className={cn(
                "h-4 w-4 shrink-0",
                raConnected ? "text-amber-400" : "text-[#6b7280]"
              )}
            />
            {!collapsed && <span className="truncate">Conquistas (RA)</span>}
          </span>
          {raConnected && (
            <span
              className={cn(
                "h-2 w-2 rounded-full bg-amber-400 shadow-[0_0_6px_rgba(251,191,36,0.7)]",
                collapsed && "absolute right-2 top-2"
              )}
            />
          )}
        </button>

        <button
          type="button"
          onClick={onOpenStreaming}
          title={
            sunshineRunning
              ? "Streaming Sunshine (Online)"
              : "Streaming Remoto (Sunshine + Moonlight)"
          }
          className={cn(
            "relative flex items-center rounded-xl text-xs font-medium text-[#8b92a8] transition-colors hover:bg-[#151823] hover:text-[#f3f4f6] cursor-pointer",
            collapsed
              ? "h-10 w-10 justify-center"
              : "w-full justify-between px-3 py-2"
          )}
        >
          <span className="flex items-center gap-2.5">
            <Cast
              className={cn(
                "h-4 w-4 shrink-0",
                sunshineRunning ? "text-emerald-400" : "text-[#6b7280]"
              )}
            />
            {!collapsed && <span className="truncate">Streaming</span>}
          </span>
          {sunshineRunning && (
            <span
              className={cn(
                "h-2 w-2 rounded-full bg-emerald-400 shadow-[0_0_6px_rgba(52,211,153,0.7)]",
                collapsed && "absolute right-2 top-2"
              )}
            />
          )}
        </button>

        <button
          type="button"
          onClick={onOpenControls}
          title="Controles (PS5, PS4, Xbox, Switch, Teclado)"
          className={cn(
            "flex items-center rounded-xl text-xs font-medium text-[#8b92a8] transition-colors hover:bg-[#151823] hover:text-[#f3f4f6] cursor-pointer",
            collapsed ? "h-10 w-10 justify-center" : "w-full gap-2.5 px-3 py-2"
          )}
        >
          <Gamepad2 className="h-4 w-4 shrink-0 text-[#6d5dfc]" />
          {!collapsed && <span className="truncate">Controles</span>}
        </button>

        <button
          type="button"
          onClick={onOpenSettings}
          title="Configurações"
          className={cn(
            "flex items-center rounded-xl text-xs font-medium text-[#8b92a8] transition-colors hover:bg-[#151823] hover:text-[#f3f4f6] cursor-pointer",
            collapsed ? "h-10 w-10 justify-center" : "w-full gap-2.5 px-3 py-2"
          )}
        >
          <Settings className="h-4 w-4 shrink-0 text-[#6b7280]" />
          {!collapsed && <span className="truncate">Configurações</span>}
        </button>
      </div>

      {/* Right-Edge Drag Handle (Resize up to 30% of window width; double-click resets) */}
      {!collapsed && (
        <div
          role="separator"
          aria-orientation="vertical"
          aria-label="Redimensionar barra lateral"
          title="Arraste para redimensionar (até 30% da tela) • Duplo clique para restaurar"
          onMouseDown={(e) => {
            e.preventDefault();
            setIsResizing(true);
          }}
          onDoubleClick={handleResetWidth}
          className={cn(
            "group absolute bottom-0 right-0 top-0 z-30 w-1.5 translate-x-1/2 cursor-col-resize transition-colors",
            isResizing ? "bg-[#6d5dfc]/70" : "hover:bg-[#6d5dfc]/45"
          )}
        />
      )}
    </aside>
  );
};
