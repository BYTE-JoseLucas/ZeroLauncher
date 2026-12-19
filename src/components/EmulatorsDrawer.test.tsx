import { fireEvent, render, screen } from "@testing-library/react";
import { describe, expect, it, vi } from "vitest";
import { EmulatorsDrawer } from "@/components/EmulatorsDrawer";
import type { EmulatorStatus } from "@/types";

const snesCore: EmulatorStatus = {
  entry: {
    id: "snes",
    name: "Snes9x",
    console_name: "SNES",
    console_full_name: "Super Nintendo",
    description: "Core oficial Snes9x via RetroArch portátil",
    source_type: "retroarch_core",
    repo: "libretro/snes9x",
    api_base: null,
    asset_pattern: "(?i)^snes9x_libretro\\.dll\\.zip$",
    download_url:
      "https://buildbot.libretro.com/nightly/windows/x86_64/latest/snes9x_libretro.dll.zip",
    latest_version: "libretro-latest",
    executable_name: "snes9x_libretro.dll",
    executable_fallbacks: ["snes9x_libretro.dll"],
    rom_extensions: ["sfc", "smc"],
    launch_args: ["{rom_path}"],
    screenscraper_system_id: 4,
    rawg_platform_id: 79,
    libretro_system_name: "Nintendo - Super Nintendo Entertainment System",
    requires_bios: false,
    bios_note: null,
    tier: "S",
    rating: 9.6,
  },
  installed: true,
  installed_version: "2026-12-18",
  executable_found: true,
  executable_path: "D:/ZeroLauncher/.tools/retroarch/RetroArch-Win64/cores/snes9x_libretro.dll",
  games_dir: "D:/ZeroLauncher/snes/games",
  saves_dir: "D:/ZeroLauncher/snes/saves",
  games_dir_exists: true,
  saves_configured: true,
  games_count: 5,
  bios_dir: null,
  bios_label: null,
  bios_ready: true,
  bios_files_count: 0,
  firmware_dir: null,
  firmware_ready: true,
  firmware_files_count: 0,
  mods_dir: null,
  mods_count: 0,
};

const dolphinStandalone: EmulatorStatus = {
  entry: {
    id: "gamecube",
    name: "Dolphin",
    console_name: "GameCube / Wii",
    console_full_name: "Nintendo GameCube & Wii",
    description: "Emulador standalone de referência para GameCube e Wii",
    source_type: "dolphin",
    repo: "dolphin-emu/dolphin",
    api_base: "https://dolphin-emu.org/update/latest/beta",
    asset_pattern: "(?i)dolphin-.*-x64\\.7z$",
    download_url: "https://dl.dolphin-emu.org/releases/2609b/dolphin-2609b-x64.7z",
    latest_version: "2609b",
    executable_name: "Dolphin.exe",
    executable_fallbacks: ["Dolphin.exe"],
    rom_extensions: ["rvz", "iso"],
    launch_args: ["-b", "-e", "{rom_path}"],
    screenscraper_system_id: 13,
    rawg_platform_id: 105,
    libretro_system_name: "Nintendo - GameCube",
    requires_bios: false,
    bios_note: null,
    tier: "S",
    rating: 9.9,
  },
  installed: false,
  installed_version: null,
  executable_found: false,
  executable_path: null,
  games_dir: "D:/ZeroLauncher/gamecube/games",
  saves_dir: "D:/ZeroLauncher/gamecube/saves",
  games_dir_exists: false,
  saves_configured: false,
  games_count: 0,
  bios_dir: null,
  bios_label: null,
  bios_ready: true,
  bios_files_count: 0,
  firmware_dir: null,
  firmware_ready: true,
  firmware_files_count: 0,
  mods_dir: null,
  mods_count: 0,
};

describe("EmulatorsDrawer", () => {
  it("shows RetroArch Core badge, filters by search, and confirms core-only uninstall", () => {
    const onUninstall = vi.fn().mockResolvedValue(undefined);
    render(
      <EmulatorsDrawer
        open
        onClose={vi.fn()}
        emulators={[snesCore, dolphinStandalone]}
        downloads={{}}
        releaseChecks={{}}
        onInstallOrUpdate={vi.fn().mockResolvedValue(undefined)}
        onUninstall={onUninstall}
        onCheckAllUpdates={vi.fn().mockResolvedValue(undefined)}
        onReconfigureSaves={vi.fn().mockResolvedValue(undefined)}
        onOpenEmulatorGui={vi.fn().mockResolvedValue(undefined)}
        onRefreshStatus={vi.fn().mockResolvedValue(undefined)}
        onOpenFolder={vi.fn()}
      />
    );

    expect(screen.getByText("RetroArch Core")).toBeInTheDocument();
    expect(screen.getByText("Dolphin")).toBeInTheDocument();

    const search = screen.getByPlaceholderText(/Pesquisar emulador/i);
    fireEvent.change(search, { target: { value: "Snes9x" } });
    expect(screen.getByText("Snes9x")).toBeInTheDocument();
    expect(screen.queryByText("Dolphin")).not.toBeInTheDocument();

    fireEvent.click(screen.getByRole("button", { name: /Desinstalar/i }));
    expect(screen.getByText("snes9x_libretro.dll")).toBeInTheDocument();
    fireEvent.click(screen.getByRole("button", { name: /Confirmar/i }));
    expect(onUninstall).toHaveBeenCalledWith("snes");
  });
});
