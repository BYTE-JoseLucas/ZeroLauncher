import { clsx, type ClassValue } from "clsx";
import { twMerge } from "tailwind-merge";

export function cn(...inputs: ClassValue[]) {
  return twMerge(clsx(inputs));
}

export function formatBytes(bytes: number): string {
  if (!bytes || bytes <= 0) return "0 B";
  const units = ["B", "KB", "MB", "GB", "TB"];
  const idx = Math.min(
    Math.floor(Math.log(bytes) / Math.log(1024)),
    units.length - 1
  );
  const val = bytes / Math.pow(1024, idx);
  return `${val >= 100 ? val.toFixed(0) : val.toFixed(1)} ${units[idx]}`;
}

export function formatPlayTime(seconds?: number | null): string {
  if (!seconds || seconds <= 0) return "—";
  const total = Math.floor(seconds);
  if (total < 60) {
    return `${total}s`;
  }
  const totalMins = Math.floor(total / 60);
  if (totalMins < 60) {
    return `${totalMins} min`;
  }
  const hours = Math.floor(totalMins / 60);
  const remMins = totalMins % 60;
  return remMins > 0 ? `${hours}h ${remMins}m` : `${hours}h`;
}

export function formatLastPlayed(iso?: string | null): string {
  if (!iso) return "Nunca jogado";
  try {
    const date = new Date(iso);
    return new Intl.DateTimeFormat("pt-BR", {
      day: "2-digit",
      month: "short",
      year: "numeric",
      hour: "2-digit",
      minute: "2-digit",
    }).format(date);
  } catch {
    return "Recente";
  }
}

export function formatRelativeLastPlayed(iso?: string | null): string {
  if (!iso) return "—";
  try {
    const date = new Date(iso);
    if (Number.isNaN(date.getTime())) return "—";
    const now = new Date();
    const startOfToday = new Date(now.getFullYear(), now.getMonth(), now.getDate()).getTime();
    const startOfDate = new Date(date.getFullYear(), date.getMonth(), date.getDate()).getTime();
    const diffDays = Math.round((startOfToday - startOfDate) / 86_400_000);

    if (diffDays <= 0) return "Hoje";
    if (diffDays === 1) return "Ontem";
    if (diffDays < 7) return `Há ${diffDays} dias`;
    if (diffDays < 14) return "Há 1 semana";
    return new Intl.DateTimeFormat("pt-BR", {
      day: "2-digit",
      month: "2-digit",
      year: "numeric",
    }).format(date);
  } catch {
    return "—";
  }
}

export interface ParsedRomMeta {
  format: string;
  version: string | null;
  region: string | null;
}

export function parseRomFilenameMeta(filename: string): ParsedRomMeta {
  const dotIdx = filename.lastIndexOf(".");
  const format =
    dotIdx >= 0 && dotIdx < filename.length - 1
      ? filename.slice(dotIdx + 1).toUpperCase()
      : "ROM";

  const versionMatch = filename.match(
    /\b(v\d+(?:\.\d+)+|rev\s*[a-z0-9]+|disc\s*\d+(?:-\d+)?)\b/i
  );
  const version = versionMatch ? versionMatch[1].replace(/\s+/g, " ") : null;

  const regionMatch = filename.match(
    /[\[(]\s*(USA|US|EUR|Europe|JPN|JP|Japan|World|Brazil|BR|PT-BR|Multi)\s*[\])]/i
  );
  let region: string | null = null;
  if (regionMatch) {
    const raw = regionMatch[1].toUpperCase();
    if (raw === "US") region = "USA";
    else if (raw === "EUROPE") region = "EUR";
    else if (raw === "JP" || raw === "JAPAN") region = "JPN";
    else if (raw === "BRAZIL") region = "BR";
    else region = raw;
  }

  return { format, version, region };
}

export function getGameInitials(title: string): string {
  const words = title
    .replace(/[^a-zA-Z0-9\s]/g, " ")
    .split(/\s+/)
    .filter((w) => w.length > 0 && !["the", "of", "and", "a", "an"].includes(w.toLowerCase()));
  if (words.length === 0) return "GM";
  if (words.length === 1) return words[0].slice(0, 3).toUpperCase();
  return words
    .slice(0, 3)
    .map((w) => w[0])
    .join("")
    .toUpperCase();
}
