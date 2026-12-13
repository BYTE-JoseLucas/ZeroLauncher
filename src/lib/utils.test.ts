import { describe, expect, it } from "vitest";
import {
  formatBytes,
  formatPlayTime,
  formatRelativeLastPlayed,
  getGameInitials,
  parseRomFilenameMeta,
} from "@/lib/utils";

describe("formatBytes", () => {
  it("formats zero, bytes, KB, MB and GB cleanly", () => {
    expect(formatBytes(0)).toBe("0 B");
    expect(formatBytes(-10)).toBe("0 B");
    expect(formatBytes(512)).toBe("512 B");
    expect(formatBytes(1536)).toBe("1.5 KB");
    expect(formatBytes(1024 * 1024 * 4)).toBe("4.0 MB");
    expect(formatBytes(1024 * 1024 * 1024 * 6.2)).toBe("6.2 GB");
  });
});

describe("formatPlayTime", () => {
  it("returns em-dash for null, undefined, or zero", () => {
    expect(formatPlayTime(null)).toBe("—");
    expect(formatPlayTime(undefined)).toBe("—");
    expect(formatPlayTime(0)).toBe("—");
  });

  it("formats seconds, minutes, and hours", () => {
    expect(formatPlayTime(45)).toBe("45s");
    expect(formatPlayTime(60)).toBe("1 min");
    expect(formatPlayTime(1800)).toBe("30 min");
    expect(formatPlayTime(3600)).toBe("1h");
    expect(formatPlayTime(5400)).toBe("1h 30m");
  });
});

describe("formatRelativeLastPlayed", () => {
  it("handles missing or invalid dates gracefully", () => {
    expect(formatRelativeLastPlayed(null)).toBe("—");
    expect(formatRelativeLastPlayed("not-a-date")).toBe("—");
  });

  it("formats today and yesterday relative to now", () => {
    const now = new Date();
    expect(formatRelativeLastPlayed(now.toISOString())).toBe("Hoje");

    const yesterday = new Date(now.getTime() - 24 * 60 * 60 * 1000);
    expect(formatRelativeLastPlayed(yesterday.toISOString())).toBe("Ontem");
  });
});

describe("parseRomFilenameMeta", () => {
  it("extracts format, version and normalized region tags", () => {
    expect(
      parseRomFilenameMeta("Crash Team Racing (Europe) (v1.0.15).xci")
    ).toEqual({
      format: "XCI",
      version: "v1.0.15",
      region: "EUR",
    });

    expect(parseRomFilenameMeta("Donkey Kong Country (US) (Rev 2).sfc")).toEqual({
      format: "SFC",
      version: "Rev 2",
      region: "USA",
    });

    expect(parseRomFilenameMeta("UntitledRom")).toEqual({
      format: "ROM",
      version: null,
      region: null,
    });
  });
});

describe("getGameInitials", () => {
  it("strips stop words and builds uppercase initials", () => {
    expect(getGameInitials("The Legend of Zelda")).toBe("LZ");
    expect(getGameInitials("Super Mario World")).toBe("SMW");
    expect(getGameInitials("Sifu")).toBe("SIF");
    expect(getGameInitials("!!!")).toBe("GM");
  });
});
