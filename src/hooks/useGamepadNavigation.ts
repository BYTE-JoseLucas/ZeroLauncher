import { useEffect, useRef, useState } from "react";
import { CONSOLE_ORDER } from "@/components/ConsoleIcon";
import type { ConsoleFilter } from "@/types";

interface UseGamepadNavigationOptions {
  enabled: boolean;
  hasOpenOverlay: boolean;
  hasOpenDetailModal: boolean;
  selectedConsole: ConsoleFilter;
  consoleTabs?: ConsoleFilter[];
  onSelectConsole: (consoleId: ConsoleFilter) => void;
  onCloseActiveOverlay: () => void;
  onPlaySelectedGame: () => void;
  onOpenGameDetails?: (gameId: string) => void;
  onToggleFavoriteById?: (gameId: string) => void;
  onToggleOnlyFavorites?: () => void;
}

export interface GamepadNavState {
  gamepadConnected: boolean;
  gamepadName: string | null;
}

/**
 * Enables native PS5 DualSense, PS4 DualShock 4, Xbox, Switch Pro & Moonlight virtual
 * controller navigation inside ZeroLauncher's UI using the Standard Gamepad API.
 */
export function useGamepadNavigation({
  enabled,
  hasOpenOverlay,
  hasOpenDetailModal,
  selectedConsole,
  consoleTabs,
  onSelectConsole,
  onCloseActiveOverlay,
  onPlaySelectedGame,
  onOpenGameDetails,
  onToggleFavoriteById,
  onToggleOnlyFavorites,
}: UseGamepadNavigationOptions): GamepadNavState {
  const [padState, setPadState] = useState<GamepadNavState>({
    gamepadConnected: false,
    gamepadName: null,
  });

  const stateRef = useRef({
    hasOpenOverlay,
    hasOpenDetailModal,
    selectedConsole,
    consoleTabs,
    onSelectConsole,
    onCloseActiveOverlay,
    onPlaySelectedGame,
    onOpenGameDetails,
    onToggleFavoriteById,
    onToggleOnlyFavorites,
  });
  stateRef.current = {
    hasOpenOverlay,
    hasOpenDetailModal,
    selectedConsole,
    consoleTabs,
    onSelectConsole,
    onCloseActiveOverlay,
    onPlaySelectedGame,
    onOpenGameDetails,
    onToggleFavoriteById,
    onToggleOnlyFavorites,
  };

  useEffect(() => {
    if (!enabled) return;

    let rafId = 0;
    let lastMoveTs = 0;
    let lastConnected = false;
    let lastPadId: string | null = null;
    const prevButtons: Record<number, boolean> = {};

    const getHighlightedRow = (): HTMLElement | null => {
      const activeEl = document.activeElement as HTMLElement | null;
      if (activeEl?.dataset.gameCard === "true") {
        return activeEl;
      }
      return (
        document.querySelector<HTMLElement>(
          "[data-game-card='true'].row-selected"
        ) ?? document.querySelector<HTMLElement>("[data-game-card='true']")
      );
    };

    const moveRowFocus = (delta: number) => {
      const rows = Array.from(
        document.querySelectorAll<HTMLElement>("[data-game-card='true']")
      );
      if (rows.length === 0) return;
      const currentRow = getHighlightedRow();
      const idx = currentRow ? rows.indexOf(currentRow) : -1;
      const nextIdx =
        idx === -1 ? 0 : (idx + delta + rows.length) % rows.length;
      rows[nextIdx]?.focus();
      rows[nextIdx]?.scrollIntoView({ block: "nearest", behavior: "smooth" });
    };

    const tick = (now: number) => {
      const pads = navigator.getGamepads ? navigator.getGamepads() : [];
      const pad = pads.find((p) => p && p.connected);
      const isConnected = Boolean(pad);
      const padId = pad?.id ?? null;

      if (isConnected !== lastConnected || padId !== lastPadId) {
        lastConnected = isConnected;
        lastPadId = padId;
        setPadState({
          gamepadConnected: isConnected,
          gamepadName: padId,
        });
      }

      if (pad) {
        const isPressed = (idx: number) => Boolean(pad.buttons[idx]?.pressed);
        const justPressed = (idx: number) => {
          const cur = isPressed(idx);
          const was = Boolean(prevButtons[idx]);
          prevButtons[idx] = cur;
          return cur && !was;
        };

        const st = stateRef.current;

        // Circle / B (1): close any open modal or drawer
        if (justPressed(1) && st.hasOpenOverlay) {
          st.onCloseActiveOverlay();
          rafId = window.requestAnimationFrame(tick);
          return;
        }

        // Cross / A (0): launch game inside detail modal OR highlighted row
        if (justPressed(0)) {
          if (st.hasOpenDetailModal) {
            st.onPlaySelectedGame();
          } else if (!st.hasOpenOverlay) {
            const row = getHighlightedRow();
            if (row) {
              row.focus();
              row.dispatchEvent(new MouseEvent("dblclick", { bubbles: true }));
            }
          }
        }

        if (!st.hasOpenOverlay) {
          // L1 (4) / R1 (5): cycle installed console tabs
          const tabs =
            st.consoleTabs && st.consoleTabs.length > 0
              ? st.consoleTabs
              : ([...CONSOLE_ORDER] as ConsoleFilter[]);
          if (justPressed(4)) {
            const curIdx = Math.max(0, tabs.indexOf(st.selectedConsole));
            const prevIdx = (curIdx - 1 + tabs.length) % tabs.length;
            st.onSelectConsole(tabs[prevIdx]);
          }
          if (justPressed(5)) {
            const curIdx = Math.max(0, tabs.indexOf(st.selectedConsole));
            const nextIdx = (curIdx + 1) % tabs.length;
            st.onSelectConsole(tabs[nextIdx]);
          }

          // Square / X (2): open Ficha Técnica (GameDetailModal) of highlighted row
          if (justPressed(2) && st.onOpenGameDetails) {
            const row = getHighlightedRow();
            const gid = row?.dataset.gameId;
            if (gid) {
              st.onOpenGameDetails(gid);
            }
          }

          // Triangle / Y (3): toggle favorite on highlighted row
          if (justPressed(3) && st.onToggleFavoriteById) {
            const row = getHighlightedRow();
            const gid = row?.dataset.gameId;
            if (gid) {
              st.onToggleFavoriteById(gid);
            }
          }

          // Select / View (8): toggle "Somente Favoritos"
          if (justPressed(8) && st.onToggleOnlyFavorites) {
            st.onToggleOnlyFavorites();
          }

          // D-Pad / Left Stick list navigation (throttled every 145ms)
          if (now - lastMoveTs > 145) {
            const axY = pad.axes[1] ?? 0;
            const up = isPressed(12) || axY < -0.55;
            const down = isPressed(13) || axY > 0.55;

            if (up) {
              moveRowFocus(-1);
              lastMoveTs = now;
            } else if (down) {
              moveRowFocus(1);
              lastMoveTs = now;
            }
          }
        }
      }
      rafId = window.requestAnimationFrame(tick);
    };

    rafId = window.requestAnimationFrame(tick);
    return () => window.cancelAnimationFrame(rafId);
  }, [enabled]);

  return padState;
}
