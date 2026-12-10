import React, { useEffect, useState } from "react";
import {
  ExternalLink,
  Gamepad2,
  Loader2,
  Maximize2,
  Minimize2,
  MousePointerClick,
  Square,
} from "lucide-react";
import { Button } from "@/components/ui/button";
import { ConsoleIcon, getConsoleMeta } from "@/components/ConsoleIcon";
import { cn } from "@/lib/utils";
import type { ActiveGameSession } from "@/types";

export const EMBEDDED_TOP_BAR_HEIGHT = 48;

interface EmbeddedGameBarProps {
  session: ActiveGameSession;
  phase: "launching" | "embedded";
  statusMessage?: string | null;
  onFocusGame: () => void;
  onToggleFullscreen: () => void;
  onDetachGame: () => void;
  onStopGame: () => void;
}

function formatElapsed(startedAtIso: string): string {
  const startMs = Date.parse(startedAtIso);
  if (Number.isNaN(startMs)) return "00:00";
  const totalSec = Math.max(0, Math.floor((Date.now() - startMs) / 1000));
  const hrs = Math.floor(totalSec / 3600);
  const mins = Math.floor((totalSec % 3600) / 60);
  const secs = totalSec % 60;
  const pad = (n: number) => n.toString().padStart(2, "0");
  return hrs > 0 ? `${pad(hrs)}:${pad(mins)}:${pad(secs)}` : `${pad(mins)}:${pad(secs)}`;
}

export const EmbeddedGameBar: React.FC<EmbeddedGameBarProps> = ({
  session,
  phase,
  statusMessage,
  onFocusGame,
  onToggleFullscreen,
  onDetachGame,
  onStopGame,
}) => {
  const [elapsed, setElapsed] = useState(() => formatElapsed(session.started_at));
  const meta = getConsoleMeta(session.console_id);

  useEffect(() => {
    setElapsed(formatElapsed(session.started_at));
    const timer = window.setInterval(() => {
      setElapsed(formatElapsed(session.started_at));
    }, 1000);
    return () => window.clearInterval(timer);
  }, [session.started_at]);

  return (
    <div className="flex h-screen w-screen flex-col overflow-hidden bg-black text-zinc-100">
      {/* Fixed 48px control bar above the docked Win32 emulator HWND */}
      {!session.fullscreen && (
        <header
          style={{ height: `${EMBEDDED_TOP_BAR_HEIGHT}px` }}
          className="z-30 flex shrink-0 items-center justify-between gap-3 border-b border-zinc-800/90 bg-zinc-950 px-4 select-none"
        >
          {/* Left: Active game info */}
          <div className="flex min-w-0 items-center gap-2.5">
            <span
              className={cn(
                "inline-flex shrink-0 items-center gap-1.5 rounded-md border px-2 py-0.5 text-[11px] font-semibold",
                meta.accentBg,
                meta.accentBorder,
                meta.accentText
              )}
            >
              <ConsoleIcon consoleId={session.console_id} className="h-3.5 w-3.5" />
              {meta.label}
            </span>

            <span className="truncate text-sm font-semibold text-white" title={session.game_title}>
              {session.game_title}
            </span>

            <span className="hidden shrink-0 rounded bg-zinc-900 px-1.5 py-0.5 text-[10px] text-zinc-400 sm:inline-block">
              {session.emulator_name}
            </span>

            <div className="hidden shrink-0 items-center gap-1.5 pl-1 text-xs font-mono text-zinc-400 md:flex">
              {phase === "launching" ? (
                <Loader2 className="h-3 w-3 animate-spin text-violet-400" />
              ) : (
                <span className="h-2 w-2 rounded-full bg-emerald-400 shadow-[0_0_8px_rgba(52,211,153,0.75)]" />
              )}
              <span>{elapsed}</span>
            </div>
          </div>

          {/* Right: Session actions */}
          <div className="flex shrink-0 items-center gap-1.5">
            {phase === "embedded" && (
              <>
                <Button
                  type="button"
                  variant="ghost"
                  size="sm"
                  onClick={onFocusGame}
                  className="h-8 gap-1.5 px-2.5 text-xs text-zinc-300 hover:text-white"
                  title="Devolver foco de teclado ao jogo"
                >
                  <MousePointerClick className="h-3.5 w-3.5" />
                  <span className="hidden lg:inline">Focar</span>
                </Button>

                <Button
                  type="button"
                  variant="secondary"
                  size="sm"
                  onClick={onToggleFullscreen}
                  className="h-8 gap-1.5 px-2.5 text-xs"
                  title="Alternar tela cheia sem bordas (F11)"
                >
                  {session.fullscreen ? (
                    <Minimize2 className="h-3.5 w-3.5" />
                  ) : (
                    <Maximize2 className="h-3.5 w-3.5" />
                  )}
                  <span className="hidden sm:inline">Tela Cheia (F11)</span>
                </Button>

                <Button
                  type="button"
                  variant="outline"
                  size="sm"
                  onClick={onDetachGame}
                  className="h-8 gap-1.5 px-2.5 text-xs"
                  title="Desacoplar para janela externa (acesso aos menus do emulador)"
                >
                  <ExternalLink className="h-3.5 w-3.5" />
                  <span className="hidden md:inline">Desacoplar</span>
                </Button>
              </>
            )}

            <Button
              type="button"
              size="sm"
              onClick={onStopGame}
              className="h-8 gap-1.5 bg-red-600/90 px-3 text-xs text-white hover:bg-red-500"
              title="Encerrar jogo e voltar para a biblioteca"
            >
              <Square className="h-3 w-3 fill-white" />
              <span>Encerrar Jogo</span>
            </Button>
          </div>
        </header>
      )}

      {/* Viewport backdrop covered by the docked native Win32 emulator HWND */}
      <div className="relative flex flex-1 flex-col items-center justify-center bg-black">
        {phase === "launching" ? (
          <div className="flex flex-col items-center gap-3 text-center px-6">
            <div className="flex h-14 w-14 items-center justify-center rounded-2xl border border-violet-500/30 bg-violet-500/10 text-violet-400">
              <Gamepad2 className="h-7 w-7 animate-pulse" />
            </div>
            <div className="flex items-center gap-2 text-sm font-medium text-zinc-200">
              <Loader2 className="h-4 w-4 animate-spin text-violet-400" />
              <span>{statusMessage || `Iniciando ${session.emulator_name}...`}</span>
            </div>
            <p className="max-w-sm text-xs text-zinc-500">
              A janela do emulador será encaixada automaticamente aqui assim que abrir.
            </p>
          </div>
        ) : (
          <div className="flex flex-col items-center gap-2 text-center text-xs text-zinc-600 select-none">
            <span>{session.game_title} em execução</span>
            <span>Pressione F11 para alternar Tela Cheia</span>
          </div>
        )}
      </div>
    </div>
  );
};
