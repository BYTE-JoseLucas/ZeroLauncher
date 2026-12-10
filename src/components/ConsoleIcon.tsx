import React from "react";
import { LayoutGrid } from "lucide-react";

export interface ConsoleVisualMeta {
  id: string;
  label: string;
  fullName: string;
  accentBg: string;
  accentText: string;
  accentBorder: string;
  gradient: string;
}

export const CONSOLE_META: Record<string, ConsoleVisualMeta> = {
  all: {
    id: "all",
    label: "Todos",
    fullName: "Todos os Consoles",
    accentBg: "bg-violet-500/15",
    accentText: "text-violet-300",
    accentBorder: "border-violet-500/30",
    gradient: "from-violet-950/90 via-zinc-900 to-zinc-950",
  },
  snes: {
    id: "snes",
    label: "SNES",
    fullName: "Super Nintendo",
    accentBg: "bg-purple-500/15",
    accentText: "text-purple-300",
    accentBorder: "border-purple-500/35",
    gradient: "from-purple-950/85 via-indigo-950/60 to-zinc-950",
  },
  ps1: {
    id: "ps1",
    label: "PS1",
    fullName: "PlayStation 1",
    accentBg: "bg-sky-500/15",
    accentText: "text-sky-300",
    accentBorder: "border-sky-500/35",
    gradient: "from-sky-950/85 via-slate-900 to-zinc-950",
  },
  ps2: {
    id: "ps2",
    label: "PS2",
    fullName: "PlayStation 2",
    accentBg: "bg-blue-500/15",
    accentText: "text-blue-300",
    accentBorder: "border-blue-500/35",
    gradient: "from-blue-950/90 via-indigo-950/50 to-zinc-950",
  },
  gamecube: {
    id: "gamecube",
    label: "GameCube",
    fullName: "Nintendo GameCube",
    accentBg: "bg-indigo-500/15",
    accentText: "text-indigo-300",
    accentBorder: "border-indigo-500/35",
    gradient: "from-indigo-950/90 via-violet-950/50 to-zinc-950",
  },
  switch: {
    id: "switch",
    label: "Switch",
    fullName: "Nintendo Switch",
    accentBg: "bg-rose-500/15",
    accentText: "text-rose-300",
    accentBorder: "border-rose-500/35",
    gradient: "from-rose-950/85 via-red-950/40 to-zinc-950",
  },
};

export const CONSOLE_ORDER = ["all", "snes", "ps1", "ps2", "gamecube", "switch"] as const;

export function getConsoleMeta(consoleId: string): ConsoleVisualMeta {
  return CONSOLE_META[consoleId] ?? CONSOLE_META.all;
}

export const ConsoleIcon: React.FC<{
  consoleId: string;
  className?: string;
}> = ({ consoleId, className = "h-4 w-4" }) => {
  switch (consoleId) {
    case "all":
      return <LayoutGrid className={className} />;

    case "snes":
      // Classic SNES gamepad silhouette with 4 colored face buttons
      return (
        <svg viewBox="0 0 24 24" fill="none" className={className}>
          <rect
            x="2"
            y="7"
            width="20"
            height="10"
            rx="5"
            stroke="currentColor"
            strokeWidth="1.7"
          />
          <path
            d="M7.5 10v4M5.5 12h4"
            stroke="currentColor"
            strokeWidth="1.7"
            strokeLinecap="round"
          />
          <circle cx="16.5" cy="10.2" r="1.05" fill="#60a5fa" />
          <circle cx="18.3" cy="12" r="1.05" fill="#f87171" />
          <circle cx="16.5" cy="13.8" r="1.05" fill="#facc15" />
          <circle cx="14.7" cy="12" r="1.05" fill="#4ade80" />
        </svg>
      );

    case "ps1":
      // PS1 disc + geometric emblem
      return (
        <svg viewBox="0 0 24 24" fill="none" className={className}>
          <circle cx="12" cy="12" r="9" stroke="currentColor" strokeWidth="1.7" />
          <circle cx="12" cy="12" r="2.7" stroke="currentColor" strokeWidth="1.6" />
          <path
            d="M12 3.3v3M12 17.7v3"
            stroke="currentColor"
            strokeWidth="1.4"
            strokeLinecap="round"
            opacity="0.55"
          />
        </svg>
      );

    case "ps2":
      // Sleek monolithic PS2 vertical tower lines
      return (
        <svg viewBox="0 0 24 24" fill="none" className={className}>
          <rect
            x="5"
            y="3"
            width="14"
            height="18"
            rx="2"
            stroke="currentColor"
            strokeWidth="1.7"
          />
          <path
            d="M9 3v18M13 7h3M13 11h3M13 15h3"
            stroke="currentColor"
            strokeWidth="1.6"
            strokeLinecap="round"
          />
        </svg>
      );

    case "gamecube":
      // Isometric cube emblem
      return (
        <svg viewBox="0 0 24 24" fill="none" className={className}>
          <path
            d="M12 2.8 20 7.4v9.2l-8 4.6-8-4.6V7.4l8-4.6Z"
            stroke="currentColor"
            strokeWidth="1.7"
            strokeLinejoin="round"
          />
          <path
            d="M12 12 20 7.4M12 12 4 7.4M12 12v9.2"
            stroke="currentColor"
            strokeWidth="1.5"
            strokeLinejoin="round"
          />
        </svg>
      );

    case "switch":
      // Iconic dual Joy-Con silhouette
      return (
        <svg viewBox="0 0 24 24" fill="none" className={className}>
          <path
            d="M4 7.5A3.5 3.5 0 0 1 7.5 4H10v16H7.5A3.5 3.5 0 0 1 4 16.5v-9Z"
            stroke="currentColor"
            strokeWidth="1.7"
          />
          <path
            d="M20 7.5A3.5 3.5 0 0 0 16.5 4H14v16h2.5A3.5 3.5 0 0 0 20 16.5v-9Z"
            stroke="currentColor"
            strokeWidth="1.7"
          />
          <circle cx="7.2" cy="9.2" r="1.25" fill="currentColor" />
          <circle cx="16.8" cy="14.2" r="1.25" fill="currentColor" />
        </svg>
      );

    default:
      return <LayoutGrid className={className} />;
  }
};
