import { fireEvent, render, screen } from "@testing-library/react";
import { beforeEach, describe, expect, it, vi } from "vitest";
import { Sidebar } from "@/components/Sidebar";
import type { EmulatorStatus } from "@/types";

const snesEmulator: EmulatorStatus = {
  entry: {
    id: "snes",
    name: "Snes9x",
    console_name: "SNES",
    console_full_name: "Super Nintendo",
    description: "Core Snes9x via RetroArch",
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
  installed_version: "libretro-latest",
  executable_found: true,
  executable_path: "D:/ZeroLauncher/.tools/retroarch/RetroArch-Win64/cores/snes9x_libretro.dll",
  games_dir: "D:/ZeroLauncher/snes/games",
  saves_dir: "D:/ZeroLauncher/snes/saves",
  games_dir_exists: true,
  saves_configured: true,
  games_count: 10,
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

function renderSidebar() {
  return render(
    <Sidebar
      workspacePath="D:/ZeroLauncher"
      selectedConsole="all"
      onlyFavorites={false}
      onSelectAll={vi.fn()}
      onSelectFavorites={vi.fn()}
      onSelectConsole={vi.fn()}
      visibleConsoleTabs={["all", "snes"]}
      countsByConsole={{ all: 10, snes: 10 }}
      favoritesCount={2}
      emulators={[snesEmulator]}
      raConnected={false}
      sunshineRunning={false}
      onOpenRetroAchievements={vi.fn()}
      onOpenStreaming={vi.fn()}
      onOpenControls={vi.fn()}
      onOpenSettings={vi.fn()}
    />
  );
}

describe("Sidebar", () => {
  beforeEach(() => {
    window.localStorage.clear();
  });

  it("toggles collapsed state and persists it to localStorage", () => {
    renderSidebar();
    const sidebar = screen.getByRole("complementary", {
      name: "Navegação principal",
    });
    expect(sidebar.style.width).toBe("240px");

    fireEvent.click(screen.getByTitle("Recolher barra lateral"));
    expect(sidebar.style.width).toBe("68px");
    expect(window.localStorage.getItem("zl_sidebar_collapsed")).toBe("1");

    fireEvent.click(screen.getByTitle("Expandir barra lateral"));
    expect(sidebar.style.width).toBe("240px");
    expect(window.localStorage.getItem("zl_sidebar_collapsed")).toBe("0");
  });

  it("clamps dragged width to 30% of viewport without reattaching listeners per frame", () => {
    Object.defineProperty(window, "innerWidth", {
      configurable: true,
      value: 1000,
    });
    const addSpy = vi.spyOn(window, "addEventListener");

    renderSidebar();
    const sidebar = screen.getByRole("complementary", {
      name: "Navegação principal",
    });
    const handle = screen.getByRole("separator", {
      name: "Redimensionar barra lateral",
    });

    addSpy.mockClear();
    fireEvent.mouseDown(handle);

    const mouseMoveAddsBefore = addSpy.mock.calls.filter(
      (c) => c[0] === "mousemove"
    ).length;
    expect(mouseMoveAddsBefore).toBe(1);

    // Drag well past 30% of 1000px (300px) across multiple frames
    fireEvent.mouseMove(window, { clientX: 250 });
    fireEvent.mouseMove(window, { clientX: 280 });
    fireEvent.mouseMove(window, { clientX: 600 });
    expect(sidebar.style.width).toBe("300px");

    // Listeners must NOT be re-attached on every mousemove frame (FE-01 regression check)
    const mouseMoveAddsAfter = addSpy.mock.calls.filter(
      (c) => c[0] === "mousemove"
    ).length;
    expect(mouseMoveAddsAfter).toBe(1);

    fireEvent.mouseUp(window);
    expect(window.localStorage.getItem("zl_sidebar_width")).toBe("300");
    addSpy.mockRestore();
  });
});
