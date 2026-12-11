import { useEffect, useRef } from "react";
import { CONSOLE_ORDER } from "@/components/ConsoleIcon";
import type { ConsoleFilter } from "@/types";

interface UseGamepadNavigationOptions {
  enabled: boolean;
  hasOpenDetailModal: boolean;
  selectedConsole: ConsoleFilter;
  consoleTabs?: ConsoleFilter[];
  onSelectConsole: (consoleId: ConsoleFilter) => void;
  onCloseDetailModal: () => void;
  onPlaySelectedGame: () => void;
}

/**
 * Enables native PS5 DualSense, PS4 DualShock 4, Xbox & Switch Pro navigation
 * inside ZeroLauncher's UI using the browser's Standard Gamepad API.
 */
export function useGamepadNavigation({
  enabled,
  hasOpenDetailModal,
  selectedConsole,
  consoleTabs,
  onSelectConsole,
  onCloseDetailModal,
  onPlaySelectedGame,
}: UseGamepadNavigationOptions) {
  const stateRef = useRef({
    hasOpenDetailModal,
    selectedConsole,
    consoleTabs,
    onSelectConsole,
    onCloseDetailModal,
    onPlaySelectedGame,
  });
  stateRef.current = {
    hasOpenDetailModal,
    selectedConsole,
    consoleTabs,
    onSelectConsole,
    onCloseDetailModal,
    onPlaySelectedGame,
  };

  useEffect(() => {
    if (!enabled) return;

    let rafId = 0;
    let lastMoveTs = 0;
    const prevButtons: Record<number, boolean> = {};

    const moveRowFocus = (delta: number) => {
      const rows = Array.from(
        document.querySelectorAll<HTMLElement>("[data-game-card='true']")
      );
      if (rows.length === 0) return;
      const activeEl = document.activeElement as HTMLElement | null;
      const idx = activeEl ? rows.indexOf(activeEl) : -1;
      const nextIdx =
        idx === -1
          ? 0
          : (idx + delta + rows.length) % rows.length;
      rows[nextIdx]?.focus();
      rows[nextIdx]?.scrollIntoView({ block: "nearest", behavior: "smooth" });
    };

    const tick = (now: number) => {
      const pads = navigator.getGamepads ? navigator.getGamepads() : [];
      const pad = pads.find((p) => p && p.connected);
      if (pad) {
        const isPressed = (idx: number) => Boolean(pad.buttons[idx]?.pressed);
        const justPressed = (idx: number) => {
          const cur = isPressed(idx);
          const was = Boolean(prevButtons[idx]);
          prevButtons[idx] = cur;
          return cur && !was;
        };

        const st = stateRef.current;

        // L1 (4) / R1 (5): cycle console tabs when no modal is open
        if (!st.hasOpenDetailModal) {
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
        }

        // Cross / A (0): launch highlighted row or launch game in drawer
        if (justPressed(0)) {
          if (st.hasOpenDetailModal) {
            st.onPlaySelectedGame();
          } else {
            const activeEl = document.activeElement as HTMLElement | null;
            if (activeEl?.dataset.gameCard === "true") {
              activeEl.dispatchEvent(new MouseEvent("dblclick", { bubbles: true }));
            } else {
              const first = document.querySelector<HTMLElement>("[data-game-card='true']");
              first?.focus();
            }
          }
        }

        // Circle / B (1): close detail drawer
        if (justPressed(1) && st.hasOpenDetailModal) {
          st.onCloseDetailModal();
        }

        // D-Pad / Left Stick list navigation (throttled every 160ms)
        if (!st.hasOpenDetailModal && now - lastMoveTs > 160) {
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
      rafId = window.requestAnimationFrame(tick);
    };

    rafId = window.requestAnimationFrame(tick);
    return () => window.cancelAnimationFrame(rafId);
  }, [enabled]);
}
