import { useEffect, useRef } from "react";
import { CONSOLE_ORDER } from "@/components/ConsoleIcon";
import type { ConsoleFilter } from "@/types";

interface UseGamepadNavigationOptions {
  enabled: boolean;
  hasOpenDetailModal: boolean;
  selectedConsole: ConsoleFilter;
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
  onSelectConsole,
  onCloseDetailModal,
  onPlaySelectedGame,
}: UseGamepadNavigationOptions) {
  const stateRef = useRef({
    hasOpenDetailModal,
    selectedConsole,
    onSelectConsole,
    onCloseDetailModal,
    onPlaySelectedGame,
  });
  stateRef.current = {
    hasOpenDetailModal,
    selectedConsole,
    onSelectConsole,
    onCloseDetailModal,
    onPlaySelectedGame,
  };

  useEffect(() => {
    if (!enabled) return;

    let rafId = 0;
    let lastMoveTs = 0;
    const prevButtons: Record<number, boolean> = {};

    const moveCardFocus = (delta: number) => {
      const cards = Array.from(
        document.querySelectorAll<HTMLElement>("[data-game-card='true']")
      );
      if (cards.length === 0) return;
      const activeEl = document.activeElement as HTMLElement | null;
      const idx = activeEl ? cards.indexOf(activeEl) : -1;
      let nextIdx = idx === -1 ? 0 : idx + delta;
      nextIdx = Math.max(0, Math.min(cards.length - 1, nextIdx));
      cards[nextIdx]?.focus();
      cards[nextIdx]?.scrollIntoView({ block: "nearest", behavior: "smooth" });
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
          if (justPressed(4)) {
            const curIdx = CONSOLE_ORDER.indexOf(st.selectedConsole);
            const prevIdx = (curIdx - 1 + CONSOLE_ORDER.length) % CONSOLE_ORDER.length;
            st.onSelectConsole(CONSOLE_ORDER[prevIdx]);
          }
          if (justPressed(5)) {
            const curIdx = CONSOLE_ORDER.indexOf(st.selectedConsole);
            const nextIdx = (curIdx + 1) % CONSOLE_ORDER.length;
            st.onSelectConsole(CONSOLE_ORDER[nextIdx]);
          }
        }

        // Cross / A (0): open highlighted card or launch game in modal
        if (justPressed(0)) {
          if (st.hasOpenDetailModal) {
            st.onPlaySelectedGame();
          } else {
            const activeEl = document.activeElement as HTMLElement | null;
            if (activeEl?.dataset.gameCard === "true") {
              activeEl.click();
            } else {
              const first = document.querySelector<HTMLElement>("[data-game-card='true']");
              first?.focus();
            }
          }
        }

        // Circle / B (1): close detail modal
        if (justPressed(1) && st.hasOpenDetailModal) {
          st.onCloseDetailModal();
        }

        // D-Pad / Left Stick grid navigation (throttled every 170ms)
        if (!st.hasOpenDetailModal && now - lastMoveTs > 170) {
          const axX = pad.axes[0] ?? 0;
          const axY = pad.axes[1] ?? 0;
          const left = isPressed(14) || axX < -0.55;
          const right = isPressed(15) || axX > 0.55;
          const up = isPressed(12) || axY < -0.55;
          const down = isPressed(13) || axY > 0.55;

          if (left) {
            moveCardFocus(-1);
            lastMoveTs = now;
          } else if (right) {
            moveCardFocus(1);
            lastMoveTs = now;
          } else if (up) {
            moveCardFocus(-4);
            lastMoveTs = now;
          } else if (down) {
            moveCardFocus(4);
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
