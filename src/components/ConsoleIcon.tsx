import React from "react";
import { Gamepad2, LayoutGrid } from "lucide-react";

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
  nes: {
    id: "nes",
    label: "NES",
    fullName: "NES / Multi-Retrô",
    accentBg: "bg-red-500/15",
    accentText: "text-red-300",
    accentBorder: "border-red-500/35",
    gradient: "from-red-950/85 via-zinc-900 to-zinc-950",
  },
  gba: {
    id: "gba",
    label: "GBA",
    fullName: "Game Boy Advance",
    accentBg: "bg-fuchsia-500/15",
    accentText: "text-fuchsia-300",
    accentBorder: "border-fuchsia-500/35",
    gradient: "from-fuchsia-950/85 via-purple-950/60 to-zinc-950",
  },
  n64: {
    id: "n64",
    label: "N64",
    fullName: "Nintendo 64",
    accentBg: "bg-amber-500/15",
    accentText: "text-amber-300",
    accentBorder: "border-amber-500/35",
    gradient: "from-amber-950/85 via-emerald-950/50 to-zinc-950",
  },
  gamecube: {
    id: "gamecube",
    label: "GameCube",
    fullName: "Nintendo GameCube & Wii",
    accentBg: "bg-indigo-500/15",
    accentText: "text-indigo-300",
    accentBorder: "border-indigo-500/35",
    gradient: "from-indigo-950/90 via-violet-950/50 to-zinc-950",
  },
  wiiu: {
    id: "wiiu",
    label: "Wii U",
    fullName: "Nintendo Wii U",
    accentBg: "bg-cyan-500/15",
    accentText: "text-cyan-300",
    accentBorder: "border-cyan-500/35",
    gradient: "from-cyan-950/85 via-sky-950/60 to-zinc-950",
  },
  nds: {
    id: "nds",
    label: "NDS",
    fullName: "Nintendo DS",
    accentBg: "bg-slate-500/20",
    accentText: "text-slate-200",
    accentBorder: "border-slate-500/35",
    gradient: "from-slate-900 via-zinc-900 to-zinc-950",
  },
  "3ds": {
    id: "3ds",
    label: "3DS",
    fullName: "Nintendo 3DS",
    accentBg: "bg-pink-500/15",
    accentText: "text-pink-300",
    accentBorder: "border-pink-500/35",
    gradient: "from-pink-950/85 via-rose-950/50 to-zinc-950",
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
  switch_eden: {
    id: "switch_eden",
    label: "Switch (Eden)",
    fullName: "Nintendo Switch (Eden)",
    accentBg: "bg-rose-500/15",
    accentText: "text-rose-300",
    accentBorder: "border-rose-500/35",
    gradient: "from-rose-950/85 via-purple-950/50 to-zinc-950",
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
  ps3: {
    id: "ps3",
    label: "PS3",
    fullName: "PlayStation 3",
    accentBg: "bg-blue-600/15",
    accentText: "text-blue-200",
    accentBorder: "border-blue-500/35",
    gradient: "from-blue-950/90 via-slate-950 to-zinc-950",
  },
  ps4: {
    id: "ps4",
    label: "PS4",
    fullName: "PlayStation 4",
    accentBg: "bg-blue-500/20",
    accentText: "text-sky-200",
    accentBorder: "border-sky-500/40",
    gradient: "from-sky-950/90 via-blue-950/60 to-zinc-950",
  },
  psp: {
    id: "psp",
    label: "PSP",
    fullName: "PlayStation Portable",
    accentBg: "bg-teal-500/15",
    accentText: "text-teal-300",
    accentBorder: "border-teal-500/35",
    gradient: "from-teal-950/85 via-slate-900 to-zinc-950",
  },
  psvita: {
    id: "psvita",
    label: "PS Vita",
    fullName: "PlayStation Vita",
    accentBg: "bg-sky-500/15",
    accentText: "text-sky-300",
    accentBorder: "border-sky-500/35",
    gradient: "from-sky-950/85 via-indigo-950/60 to-zinc-950",
  },
  megadrive: {
    id: "megadrive",
    label: "Mega Drive",
    fullName: "Sega Mega Drive / Multi",
    accentBg: "bg-zinc-500/20",
    accentText: "text-zinc-200",
    accentBorder: "border-zinc-500/35",
    gradient: "from-zinc-900 via-slate-900 to-zinc-950",
  },
  dreamcast: {
    id: "dreamcast",
    label: "Dreamcast",
    fullName: "Sega Dreamcast",
    accentBg: "bg-orange-500/15",
    accentText: "text-orange-300",
    accentBorder: "border-orange-500/35",
    gradient: "from-orange-950/85 via-amber-950/50 to-zinc-950",
  },
  xbox: {
    id: "xbox",
    label: "Xbox",
    fullName: "Microsoft Xbox Clássico",
    accentBg: "bg-emerald-500/15",
    accentText: "text-emerald-300",
    accentBorder: "border-emerald-500/35",
    gradient: "from-emerald-950/85 via-green-950/50 to-zinc-950",
  },
  xbox360: {
    id: "xbox360",
    label: "Xbox 360",
    fullName: "Microsoft Xbox 360",
    accentBg: "bg-lime-500/15",
    accentText: "text-lime-300",
    accentBorder: "border-lime-500/35",
    gradient: "from-lime-950/85 via-emerald-950/50 to-zinc-950",
  },
};

export const CORE_CONSOLE_TABS = [
  "all",
  "snes",
  "ps1",
  "ps2",
  "gamecube",
  "switch",
] as const;

export const CONSOLE_ORDER = [
  "all",
  "snes",
  "nes",
  "gba",
  "n64",
  "gamecube",
  "wiiu",
  "nds",
  "3ds",
  "switch",
  "switch_eden",
  "ps1",
  "ps2",
  "ps3",
  "ps4",
  "psp",
  "psvita",
  "megadrive",
  "dreamcast",
  "xbox",
  "xbox360",
] as const;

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
    case "nes":
    case "megadrive":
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
    case "dreamcast":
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
    case "ps3":
    case "ps4":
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
    case "n64":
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
    case "switch_eden":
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

    case "gba":
    case "psp":
    case "psvita":
    case "wiiu":
      // Wide handheld / GamePad silhouette
      return (
        <svg viewBox="0 0 24 24" fill="none" className={className}>
          <rect
            x="2"
            y="6"
            width="20"
            height="12"
            rx="4"
            stroke="currentColor"
            strokeWidth="1.7"
          />
          <rect
            x="7"
            y="8.5"
            width="10"
            height="7"
            rx="1"
            stroke="currentColor"
            strokeWidth="1.4"
          />
          <circle cx="4.7" cy="12" r="0.9" fill="currentColor" />
          <circle cx="19.3" cy="12" r="0.9" fill="currentColor" />
        </svg>
      );

    case "nds":
    case "3ds":
      // Dual-screen clamshell silhouette
      return (
        <svg viewBox="0 0 24 24" fill="none" className={className}>
          <rect
            x="5"
            y="3"
            width="14"
            height="8"
            rx="1.5"
            stroke="currentColor"
            strokeWidth="1.6"
          />
          <rect
            x="5"
            y="13"
            width="14"
            height="8"
            rx="1.5"
            stroke="currentColor"
            strokeWidth="1.6"
          />
          <line
            x1="7"
            y1="12"
            x2="17"
            y2="12"
            stroke="currentColor"
            strokeWidth="1.4"
            opacity="0.6"
          />
        </svg>
      );

    case "xbox":
    case "xbox360":
      return (
        <svg viewBox="0 0 24 24" fill="none" className={className}>
          <circle cx="12" cy="12" r="9" stroke="currentColor" strokeWidth="1.7" />
          <path
            d="M7.5 7.5 16.5 16.5M16.5 7.5 7.5 16.5"
            stroke="currentColor"
            strokeWidth="1.8"
            strokeLinecap="round"
          />
        </svg>
      );

    default:
      return <Gamepad2 className={className} />;
  }
};
