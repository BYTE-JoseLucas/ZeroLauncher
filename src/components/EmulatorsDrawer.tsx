import React, { useEffect, useMemo, useState } from "react";
import {
  AlertCircle,
  CheckCircle2,
  Cpu,
  Download,
  ExternalLink,
  FolderOpen,
  HardDrive,
  KeyRound,
  Loader2,
  MinusCircle,
  PlusCircle,
  Puzzle,
  RefreshCw,
  Search,
  ShieldAlert,
  Star,
  Trash2,
  Wrench,
  X,
} from "lucide-react";
import { Button } from "@/components/ui/button";
import { ConsoleIcon, getConsoleMeta } from "@/components/ConsoleIcon";
import { useI18n } from "@/i18n";
import { cn } from "@/lib/utils";
import type {
  DownloadProgressEvent,
  EmulatorStatus,
  ReleaseCheckResult,
} from "@/types";

interface EmulatorsDrawerProps {
  open: boolean;
  onClose: () => void;
  emulators: EmulatorStatus[];
  downloads: Record<string, DownloadProgressEvent>;
  releaseChecks: Record<string, ReleaseCheckResult>;
  onInstallOrUpdate: (emulatorId: string) => Promise<void>;
  onUninstall: (emulatorId: string) => Promise<void>;
  onCheckAllUpdates: () => Promise<void>;
  onReconfigureSaves: (emulatorId: string) => Promise<void>;
  onOpenEmulatorGui: (emulatorId: string) => Promise<void>;
  onRefreshStatus: () => Promise<void>;
  onOpenFolder: (path: string) => void;
}

type TierFilter = "all" | "S" | "A" | "B" | "installed";
type BrandFilter = "all" | "nintendo" | "sony" | "sega" | "microsoft";
type SortMode = "rating" | "name" | "console";

function getEmulatorBrand(consoleId: string): Exclude<BrandFilter, "all"> {
  if (
    ["snes", "nes", "gba", "n64", "gamecube", "wiiu", "nds", "3ds", "switch", "switch_eden"].includes(
      consoleId
    )
  ) {
    return "nintendo";
  }
  if (["ps1", "ps2", "ps3", "ps4", "psp", "psvita"].includes(consoleId)) {
    return "sony";
  }
  if (["megadrive", "dreamcast"].includes(consoleId)) {
    return "sega";
  }
  return "microsoft";
}

const TIER_STYLES: Record<string, { badge: string; label: string }> = {
  S: {
    badge: "border-amber-400/40 bg-amber-500/15 text-amber-300",
    label: "Tier S",
  },
  A: {
    badge: "border-[#6d5dfc]/45 bg-[#6d5dfc]/15 text-indigo-300",
    label: "Tier A",
  },
  B: {
    badge: "border-sky-500/35 bg-sky-500/15 text-sky-300",
    label: "Tier B",
  },
};

export const EmulatorsDrawer: React.FC<EmulatorsDrawerProps> = ({
  open,
  onClose,
  emulators,
  downloads,
  releaseChecks,
  onInstallOrUpdate,
  onUninstall,
  onCheckAllUpdates,
  onReconfigureSaves,
  onOpenEmulatorGui,
  onRefreshStatus,
  onOpenFolder,
}) => {
  const { t } = useI18n();
  const [checkingUpdates, setCheckingUpdates] = useState(false);
  const [reconfiguringId, setReconfiguringId] = useState<string | null>(null);
  const [openingGuiId, setOpeningGuiId] = useState<string | null>(null);
  const [confirmUninstallId, setConfirmUninstallId] = useState<string | null>(null);
  const [uninstallingId, setUninstallingId] = useState<string | null>(null);
  const [tierFilter, setTierFilter] = useState<TierFilter>("all");
  const [brandFilter, setBrandFilter] = useState<BrandFilter>("all");
  const [noBiosOnly, setNoBiosOnly] = useState(false);
  const [sortMode, setSortMode] = useState<SortMode>("rating");
  const [searchQuery, setSearchQuery] = useState("");

  const tierCounts = useMemo(() => {
    const counts = {
      all: emulators.length,
      S: 0,
      A: 0,
      B: 0,
      installed: 0,
    };
    for (const emu of emulators) {
      if (emu.installed) counts.installed += 1;
      const t = (emu.entry.tier ?? "").toUpperCase();
      if (t === "S") counts.S += 1;
      else if (t === "A") counts.A += 1;
      else if (t === "B") counts.B += 1;
    }
    return counts;
  }, [emulators]);

  const filteredEmulators = useMemo(() => {
    const q = searchQuery.trim().toLowerCase();
    const list = emulators.filter((emu) => {
      if (tierFilter === "installed" && !emu.installed) return false;
      if (
        tierFilter !== "all" &&
        tierFilter !== "installed" &&
        (emu.entry.tier ?? "").toUpperCase() !== tierFilter
      ) {
        return false;
      }
      if (
        brandFilter !== "all" &&
        getEmulatorBrand(emu.entry.id) !== brandFilter
      ) {
        return false;
      }
      if (noBiosOnly && emu.entry.requires_bios) {
        return false;
      }
      if (q.length > 0) {
        const hay = [
          emu.entry.id,
          emu.entry.name,
          emu.entry.console_name,
          emu.entry.console_full_name,
          emu.entry.description,
          emu.entry.pros ?? "",
          emu.entry.cons ?? "",
          emu.entry.tier ? `tier ${emu.entry.tier}` : "",
          ...emu.entry.rom_extensions.map((ext) => `.${ext}`),
        ]
          .join(" ")
          .toLowerCase();
        if (!hay.includes(q)) return false;
      }
      return true;
    });

    list.sort((a, b) => {
      if (sortMode === "name") {
        return a.entry.name.localeCompare(b.entry.name, "pt-BR", {
          sensitivity: "base",
        });
      }
      if (sortMode === "console") {
        return a.entry.console_name.localeCompare(
          b.entry.console_name,
          "pt-BR",
          { sensitivity: "base" }
        );
      }
      return (b.entry.rating ?? 0) - (a.entry.rating ?? 0);
    });

    return list;
  }, [emulators, tierFilter, brandFilter, noBiosOnly, sortMode, searchQuery]);

  const hasActiveFilters =
    tierFilter !== "all" ||
    brandFilter !== "all" ||
    noBiosOnly ||
    searchQuery.trim().length > 0;

  const clearFilters = () => {
    setTierFilter("all");
    setBrandFilter("all");
    setNoBiosOnly(false);
    setSearchQuery("");
  };

  useEffect(() => {
    if (!open) return;
    const onEsc = (e: KeyboardEvent) => {
      if (e.key === "Escape") onClose();
    };
    window.addEventListener("keydown", onEsc);
    return () => window.removeEventListener("keydown", onEsc);
  }, [open, onClose]);

  if (!open) return null;

  const handleCheckAll = async () => {
    setCheckingUpdates(true);
    try {
      await onCheckAllUpdates();
    } finally {
      setCheckingUpdates(false);
    }
  };

  const handleReconfig = async (id: string) => {
    setReconfiguringId(id);
    try {
      await onReconfigureSaves(id);
    } finally {
      setReconfiguringId(null);
    }
  };

  const handleOpenGui = async (id: string) => {
    setOpeningGuiId(id);
    try {
      await onOpenEmulatorGui(id);
    } finally {
      setOpeningGuiId(null);
    }
  };

  const handleConfirmUninstall = async (id: string) => {
    setUninstallingId(id);
    try {
      await onUninstall(id);
      setConfirmUninstallId(null);
    } finally {
      setUninstallingId(null);
    }
  };

  return (
    <div className="fixed inset-0 z-50 flex justify-end">
      {/* Backdrop */}
      <div
        className="fixed inset-0 bg-black/70 backdrop-blur-sm"
        onClick={onClose}
      />

      {/* Slide-over Drawer Panel */}
      <aside
        role="dialog"
        aria-modal="true"
        aria-label={t("emulators.title")}
        className="relative z-10 flex h-full w-full max-w-2xl flex-col border-l border-[#242838] bg-[#0b0c10] shadow-2xl"
      >
        {/* Header */}
        <div className="flex items-center justify-between border-b border-[#242838] bg-[#13151d] px-6 py-4">
          <div>
            <h2 className="text-lg font-semibold text-[#f3f4f6]">
              {t("emulators.title")}
            </h2>
            <p className="text-xs text-[#8b92a8]">{t("emulators.subtitle")}</p>
          </div>
          <button
            type="button"
            onClick={onClose}
            title="Fechar (Esc)"
            aria-label={t("emulators.close")}
            className="rounded-lg p-1.5 text-[#8b92a8] hover:bg-[#1a1d28] hover:text-[#f3f4f6] cursor-pointer"
          >
            <X className="h-4 w-4" />
          </button>
        </div>

        {/* Search, Tier & Brand Filters + Quick Actions */}
        <div className="space-y-2.5 border-b border-[#242838] bg-[#13151d]/70 px-6 py-3 text-xs">
          {/* Row 1: Search Input + Sort + Refresh Actions */}
          <div className="flex flex-wrap items-center gap-2">
            <div className="group relative min-w-[200px] flex-1">
              <Search className="pointer-events-none absolute left-2.5 top-1/2 h-3.5 w-3.5 -translate-y-1/2 text-[#8b92a8] transition-colors group-focus-within:text-[#6d5dfc]" />
              <input
                type="text"
                value={searchQuery}
                onChange={(e) => setSearchQuery(e.target.value)}
                placeholder={t("emulators.searchPlaceholder")}
                autoComplete="off"
                className="h-[34px] w-full rounded-xl border border-[#242838] bg-[#0b0c10] pl-8 pr-7 text-xs text-[#f3f4f6] placeholder:text-[#8b92a8] transition-all focus:border-[#6d5dfc] focus:outline-none focus:ring-1 focus:ring-[#6d5dfc]/40"
              />
              {searchQuery && (
                <button
                  type="button"
                  onClick={() => setSearchQuery("")}
                  title={t("emulators.clearSearch")}
                  className="absolute right-2 top-1/2 -translate-y-1/2 rounded p-0.5 text-[#8b92a8] hover:text-[#f3f4f6] cursor-pointer"
                >
                  <X className="h-3 w-3" />
                </button>
              )}
            </div>

            <select
              value={sortMode}
              onChange={(e) => setSortMode(e.target.value as SortMode)}
              aria-label={t("emulators.sortLabel")}
              className="h-[34px] rounded-xl border border-[#242838] bg-[#0b0c10] px-2.5 text-xs text-[#f3f4f6] focus:border-[#6d5dfc] focus:outline-none cursor-pointer"
            >
              <option value="rating">{t("emulators.sortRating")}</option>
              <option value="name">{t("emulators.sortName")}</option>
              <option value="console">{t("emulators.sortConsole")}</option>
            </select>

            <Button
              variant="ghost"
              size="sm"
              onClick={() => void onRefreshStatus()}
              className="h-[34px] px-2 text-xs text-[#8b92a8] hover:text-[#f3f4f6]"
              title={t("emulators.refresh")}
            >
              <RefreshCw className="h-3.5 w-3.5" />
            </Button>
            <Button
              variant="outline"
              size="sm"
              onClick={handleCheckAll}
              disabled={checkingUpdates}
              className="h-[34px] border-[#242838] bg-[#0b0c10] px-2.5 text-xs text-[#f3f4f6] hover:bg-[#1a1d28]"
            >
              <RefreshCw
                className={cn("h-3 w-3", checkingUpdates && "animate-spin")}
              />
              {t("emulators.checkUpdates")}
            </Button>
          </div>

          {/* Row 2: Tier Filter Pills + Brand & No-BIOS Filters */}
          <div className="flex flex-wrap items-center justify-between gap-2">
            <div className="inline-flex flex-wrap items-center gap-0.5 rounded-xl border border-[#242838] bg-[#0b0c10] p-0.5">
              {(
                [
                  { id: "all", label: t("emulators.filterAll"), count: tierCounts.all },
                  { id: "S", label: "Tier S", count: tierCounts.S },
                  { id: "A", label: "Tier A", count: tierCounts.A },
                  { id: "B", label: "Tier B", count: tierCounts.B },
                  {
                    id: "installed",
                    label: t("emulators.filterInstalled"),
                    count: tierCounts.installed,
                  },
                ] as const
              ).map((tab) => {
                const active = tierFilter === tab.id;
                return (
                  <button
                    key={tab.id}
                    type="button"
                    onClick={() => setTierFilter(tab.id)}
                    className={cn(
                      "inline-flex items-center gap-1 rounded-lg px-2 py-1 text-[11px] font-semibold transition-colors cursor-pointer",
                      active
                        ? "bg-[#f3f4f6] text-[#0b0c10]"
                        : "text-[#8b92a8] hover:bg-[#1a1d28] hover:text-[#f3f4f6]"
                    )}
                  >
                    <span>{tab.label}</span>
                    <span
                      className={cn(
                        "rounded px-1 text-[10px] tabular-nums",
                        active
                          ? "bg-[#0b0c10]/15 text-[#0b0c10]"
                          : "bg-[#13151d] text-[#8b92a8]"
                      )}
                    >
                      {tab.count}
                    </span>
                  </button>
                );
              })}
            </div>

            <div className="flex flex-wrap items-center gap-1">
              {(
                [
                  { id: "all", label: "Todas" },
                  { id: "nintendo", label: "Nintendo" },
                  { id: "sony", label: "Sony" },
                  { id: "sega", label: "Sega" },
                  { id: "microsoft", label: "Xbox" },
                ] as const
              ).map((brand) => {
                const active = brandFilter === brand.id;
                return (
                  <button
                    key={brand.id}
                    type="button"
                    onClick={() => setBrandFilter(brand.id)}
                    className={cn(
                      "rounded-lg border px-2 py-1 text-[11px] font-medium transition-colors cursor-pointer",
                      active
                        ? "border-[#6d5dfc]/60 bg-[#6d5dfc]/20 text-indigo-200"
                        : "border-[#242838] bg-[#0b0c10] text-[#8b92a8] hover:bg-[#1a1d28] hover:text-[#f3f4f6]"
                    )}
                  >
                    {brand.label}
                  </button>
                );
              })}

              <button
                type="button"
                onClick={() => setNoBiosOnly((v) => !v)}
                title="Mostrar apenas emuladores que funcionam sem precisar de BIOS ou keys"
                className={cn(
                  "rounded-lg border px-2 py-1 text-[11px] font-medium transition-colors cursor-pointer",
                  noBiosOnly
                    ? "border-emerald-500/50 bg-emerald-500/15 text-emerald-300"
                    : "border-[#242838] bg-[#0b0c10] text-[#8b92a8] hover:bg-[#1a1d28] hover:text-[#f3f4f6]"
                )}
              >
                {t("emulators.filterNoBios")}
              </button>
            </div>
          </div>
        </div>

        {/* Emulator List */}
        <div className="flex-1 space-y-3 overflow-y-auto p-6">
          {filteredEmulators.length === 0 ? (
            <div className="rounded-xl border border-[#242838] bg-[#13151d] p-8 text-center text-xs text-[#8b92a8]">
              <p>{t("emulators.noResults")}</p>
              {hasActiveFilters && (
                <Button
                  variant="secondary"
                  size="sm"
                  onClick={clearFilters}
                  className="mt-3 h-8 text-xs"
                >
                  {t("emulators.clearFilters")}
                </Button>
              )}
            </div>
          ) : (
            filteredEmulators.map((emu) => {
              const meta = getConsoleMeta(emu.entry.id);
              const prog = downloads[emu.entry.id];
              const isWorking =
                prog &&
                prog.phase !== "completed" &&
                prog.phase !== "error";
              const check = releaseChecks[emu.entry.id];
              const hasUpdate = !!check?.update_available;
              const tierKey = (emu.entry.tier ?? "").toUpperCase();
              const tierInfo = TIER_STYLES[tierKey];
              const isSwitchLike =
                emu.entry.id === "switch" || emu.entry.id === "switch_eden";
              const isFirmwareOnly =
                emu.entry.id === "ps3" || emu.entry.id === "psvita";

              return (
                <div
                  key={emu.entry.id}
                  className="rounded-xl border border-[#242838] bg-[#13151d] p-4 transition-colors hover:border-[#353b52]"
                >
                  <div className="flex items-start justify-between gap-3">
                    <div className="flex min-w-0 items-start gap-3">
                      <div
                        className={cn(
                          "flex h-11 w-11 shrink-0 items-center justify-center rounded-xl border",
                          meta.accentBg,
                          meta.accentBorder,
                          meta.accentText
                        )}
                      >
                        <ConsoleIcon consoleId={emu.entry.id} className="h-5 w-5" />
                      </div>
                      <div className="min-w-0">
                        <div className="flex flex-wrap items-center gap-1.5">
                          <h3 className="text-sm font-semibold text-[#f3f4f6]">
                            {emu.entry.name}
                          </h3>
                          <span className="rounded bg-[#1a1d28] px-1.5 py-0.5 text-[10px] font-medium text-[#f3f4f6]">
                            {emu.entry.console_name}
                          </span>

                          {emu.entry.source_type === "retroarch_core" && (
                            <span
                              className="rounded border border-[#6d5dfc]/40 bg-[#6d5dfc]/15 px-1.5 py-0.5 text-[10px] font-semibold text-indigo-300"
                              title="Core individual via RetroArch portátil — baixa somente este emulador sem precisar do pacote completo"
                            >
                              {t("emulators.retroarchCoreBadge")}
                            </span>
                          )}

                          {tierInfo && (
                            <span
                              className={cn(
                                "rounded border px-1.5 py-0.5 text-[10px] font-bold tracking-wide",
                                tierInfo.badge
                              )}
                            >
                              {tierInfo.label}
                            </span>
                          )}

                          {typeof emu.entry.rating === "number" && (
                            <span
                              className="inline-flex items-center gap-1 rounded border border-amber-400/30 bg-amber-500/10 px-1.5 py-0.5 text-[10px] font-bold text-amber-300 tabular-nums"
                              title={`Nota geral: ${emu.entry.rating.toFixed(1)} de 10`}
                            >
                              <Star className="h-2.5 w-2.5 fill-amber-400 text-amber-400" />
                              {emu.entry.rating.toFixed(1)}/10
                            </span>
                          )}

                          {emu.installed && (
                            <span className="inline-flex items-center gap-1 rounded bg-emerald-500/15 px-1.5 py-0.5 text-[10px] font-medium text-emerald-300">
                              <CheckCircle2 className="h-3 w-3" />
                              {emu.installed_version || t("emulators.installedBadge")}
                            </span>
                          )}
                          {hasUpdate && check?.latest_version && (
                            <span className="rounded bg-amber-500/20 px-1.5 py-0.5 text-[10px] font-semibold text-amber-300">
                              Novo: {check.latest_version}
                            </span>
                          )}
                        </div>

                        <p className="mt-1.5 text-xs leading-relaxed text-[#f3f4f6]/85">
                          {emu.entry.description}
                        </p>

                        {/* Pros & Cons summary */}
                        {(emu.entry.pros || emu.entry.cons) && (
                          <div className="mt-2 space-y-1 text-[11px] leading-snug">
                            {emu.entry.pros && (
                              <div className="flex items-start gap-1.5 text-emerald-300/90">
                                <PlusCircle className="mt-0.5 h-3 w-3 shrink-0 text-emerald-400" />
                                <span>{emu.entry.pros}</span>
                              </div>
                            )}
                            {emu.entry.cons && (
                              <div className="flex items-start gap-1.5 text-[#8b92a8]">
                                <MinusCircle className="mt-0.5 h-3 w-3 shrink-0 text-amber-400/80" />
                                <span>{emu.entry.cons}</span>
                              </div>
                            )}
                          </div>
                        )}

                        <p className="mt-2 text-[11px] text-[#8b92a8]/80">
                          ROMs:{" "}
                          {emu.entry.rom_extensions.map((e) => `.${e}`).join(", ")}
                        </p>
                      </div>
                    </div>

                    {/* Install / Update 1-Click Button */}
                    <Button
                      size="sm"
                      variant={
                        !emu.installed || hasUpdate ? "default" : "secondary"
                      }
                      disabled={!!isWorking}
                      onClick={() => onInstallOrUpdate(emu.entry.id)}
                      className="shrink-0"
                    >
                      {isWorking ? (
                        <Loader2 className="h-3.5 w-3.5 animate-spin" />
                      ) : (
                        <Download className="h-3.5 w-3.5" />
                      )}
                      {isWorking
                        ? t("emulators.installing")
                        : !emu.installed
                          ? t("emulators.install")
                          : hasUpdate
                            ? t("emulators.update")
                            : t("emulators.reinstall")}
                    </Button>
                  </div>

                  {/* Live Download / Extraction Progress */}
                  {prog && prog.phase !== "completed" && (
                    <div className="mt-3 rounded-lg border border-[#242838] bg-[#0b0c10] p-2.5">
                      <div className="mb-1.5 flex items-center justify-between text-[11px]">
                        <span
                          className={cn(
                            "truncate pr-2",
                            prog.phase === "error"
                              ? "text-red-400"
                              : "text-[#f3f4f6]"
                          )}
                        >
                          {prog.message}
                        </span>
                        {prog.phase !== "error" && (
                          <span className="shrink-0 font-mono text-indigo-300 tabular-nums">
                            {Math.round(prog.percent)}%
                          </span>
                        )}
                      </div>
                      {prog.phase !== "error" && (
                        <div className="h-1.5 w-full overflow-hidden rounded-full bg-[#1a1d28]">
                          <div
                            className="h-full rounded-full bg-gradient-to-r from-[#6d5dfc] to-indigo-400 transition-all duration-150"
                            style={{
                              width: `${Math.min(100, Math.max(2, prog.percent))}%`,
                            }}
                          />
                        </div>
                      )}
                    </div>
                  )}

                  {/* Release check error if any */}
                  {check?.error && (
                    <div className="mt-2.5 flex items-center gap-1.5 text-[11px] text-amber-400">
                      <AlertCircle className="h-3.5 w-3.5 shrink-0" />
                      <span className="truncate" title={check.error}>
                        {check.error}
                      </span>
                    </div>
                  )}

                  {/* BIOS / Keys / Firmware Status & Note */}
                  {emu.entry.requires_bios && (
                    <div className="mt-2.5 space-y-1.5 rounded-lg border border-[#242838] bg-[#0b0c10]/70 px-2.5 py-2 text-[11px] text-[#8b92a8]">
                      <div className="flex flex-wrap items-center gap-1.5">
                        {isSwitchLike ? (
                          <>
                            <span
                              className={cn(
                                "inline-flex items-center gap-1 rounded px-1.5 py-0.5 text-[10px] font-semibold",
                                emu.bios_ready
                                  ? "bg-emerald-500/15 text-emerald-300"
                                  : "bg-amber-500/15 text-amber-300"
                              )}
                            >
                              {emu.bios_ready ? (
                                <CheckCircle2 className="h-3 w-3" />
                              ) : (
                                <AlertCircle className="h-3 w-3" />
                              )}
                              {emu.bios_ready
                                ? "prod.keys OK"
                                : "Falta prod.keys"}
                            </span>

                            <span
                              className={cn(
                                "inline-flex items-center gap-1 rounded px-1.5 py-0.5 text-[10px] font-semibold",
                                emu.firmware_ready
                                  ? "bg-emerald-500/15 text-emerald-300"
                                  : emu.firmware_files_count > 0
                                    ? "bg-sky-500/15 text-sky-300"
                                    : "bg-amber-500/15 text-amber-300"
                              )}
                            >
                              {emu.firmware_ready ? (
                                <CheckCircle2 className="h-3 w-3" />
                              ) : (
                                <AlertCircle className="h-3 w-3" />
                              )}
                              {emu.firmware_ready
                                ? "Firmware instalado"
                                : emu.firmware_files_count > 0
                                  ? `Firmware na pasta (instale pelo ${emu.entry.name})`
                                  : "Falta Firmware"}
                            </span>
                          </>
                        ) : isFirmwareOnly ? (
                          <span
                            className={cn(
                              "inline-flex items-center gap-1 rounded px-1.5 py-0.5 text-[10px] font-semibold",
                              emu.firmware_ready
                                ? "bg-emerald-500/15 text-emerald-300"
                                : emu.firmware_files_count > 0
                                  ? "bg-sky-500/15 text-sky-300"
                                  : "bg-amber-500/15 text-amber-300"
                            )}
                          >
                            {emu.firmware_ready ? (
                              <CheckCircle2 className="h-3 w-3" />
                            ) : (
                              <AlertCircle className="h-3 w-3" />
                            )}
                            {emu.firmware_ready
                              ? "Firmware OK"
                              : emu.firmware_files_count > 0
                                ? `Firmware na pasta (instale pelo ${emu.entry.name})`
                                : "Falta Firmware"}
                          </span>
                        ) : (
                          <span
                            className={cn(
                              "inline-flex items-center gap-1 rounded px-1.5 py-0.5 text-[10px] font-semibold",
                              emu.bios_ready
                                ? "bg-emerald-500/15 text-emerald-300"
                                : "bg-amber-500/15 text-amber-300"
                            )}
                          >
                            {emu.bios_ready ? (
                              <CheckCircle2 className="h-3 w-3" />
                            ) : (
                              <AlertCircle className="h-3 w-3" />
                            )}
                            {emu.bios_ready
                              ? `BIOS OK (${emu.bios_files_count})`
                              : emu.entry.id === "nds"
                                ? "BIOS Opcional"
                                : "Falta BIOS"}
                          </span>
                        )}
                      </div>

                      {emu.entry.bios_note && (
                        <div className="flex items-start gap-1.5 text-[11px] text-[#8b92a8]">
                          <ShieldAlert className="mt-0.5 h-3.5 w-3.5 shrink-0 text-[#8b92a8]/70" />
                          <span>{emu.entry.bios_note}</span>
                        </div>
                      )}
                    </div>
                  )}

                  {/* Installed Quick Folder Actions */}
                  {(emu.installed || emu.games_dir_exists) && (
                    <div className="mt-3 flex flex-wrap items-center gap-1.5 border-t border-[#242838] pt-3">
                      <Button
                        variant="ghost"
                        size="sm"
                        className="h-7 px-2 text-[11px] text-[#f3f4f6]"
                        onClick={() => onOpenFolder(emu.games_dir)}
                      >
                        <FolderOpen className="h-3 w-3 text-[#6d5dfc]" />
                        Pasta games/ ({emu.games_count})
                      </Button>
                      <Button
                        variant="ghost"
                        size="sm"
                        className="h-7 px-2 text-[11px] text-[#f3f4f6]"
                        onClick={() => onOpenFolder(emu.saves_dir)}
                      >
                        <HardDrive className="h-3 w-3 text-emerald-400" />
                        Pasta saves/
                      </Button>
                      {emu.mods_dir && (
                        <Button
                          variant="ghost"
                          size="sm"
                          className="h-7 px-2 text-[11px] text-[#f3f4f6]"
                          onClick={() => onOpenFolder(emu.mods_dir!)}
                          title={emu.mods_dir}
                        >
                          <Puzzle className="h-3 w-3 text-[#6d5dfc]" />
                          Pasta mods/
                          {emu.mods_count > 0 ? ` (${emu.mods_count})` : ""}
                        </Button>
                      )}
                      {emu.bios_dir && (
                        <Button
                          variant="ghost"
                          size="sm"
                          className="h-7 px-2 text-[11px] text-[#f3f4f6]"
                          onClick={() => onOpenFolder(emu.bios_dir!)}
                          title={emu.bios_dir}
                        >
                          <KeyRound
                            className={cn(
                              "h-3 w-3",
                              emu.bios_ready
                                ? "text-emerald-400"
                                : "text-amber-400"
                            )}
                          />
                          {emu.bios_label || "Pasta bios/"}
                        </Button>
                      )}
                      {emu.firmware_dir && (
                        <Button
                          variant="ghost"
                          size="sm"
                          className="h-7 px-2 text-[11px] text-[#f3f4f6]"
                          onClick={() => onOpenFolder(emu.firmware_dir!)}
                          title={emu.firmware_dir}
                        >
                          <Cpu
                            className={cn(
                              "h-3 w-3",
                              emu.firmware_ready
                                ? "text-emerald-400"
                                : "text-sky-400"
                            )}
                          />
                          Pasta firmware/
                        </Button>
                      )}
                      {emu.installed && (
                        <div className="ml-auto flex items-center gap-1">
                          <Button
                            variant="ghost"
                            size="sm"
                            className="h-7 px-2 text-[11px] text-[#f3f4f6]"
                            disabled={openingGuiId === emu.entry.id}
                            onClick={() => handleOpenGui(emu.entry.id)}
                            title={`Abrir interface do ${emu.entry.name}`}
                          >
                            {openingGuiId === emu.entry.id ? (
                              <Loader2 className="h-3 w-3 animate-spin" />
                            ) : (
                              <ExternalLink className="h-3 w-3 text-[#6d5dfc]" />
                            )}
                            {t("emulators.openEmulator")}
                          </Button>
                          <Button
                            variant="ghost"
                            size="sm"
                            className="h-7 px-2 text-[11px] text-[#8b92a8]"
                            disabled={reconfiguringId === emu.entry.id || uninstallingId === emu.entry.id}
                            onClick={() => handleReconfig(emu.entry.id)}
                            title="Reaplica modo portátil, keys/BIOS e redirecionamento de saves"
                          >
                            {reconfiguringId === emu.entry.id ? (
                              <Loader2 className="h-3 w-3 animate-spin" />
                            ) : (
                              <Wrench className="h-3 w-3" />
                            )}
                            {t("emulators.repairSaves")}
                          </Button>
                          <Button
                            variant="ghost"
                            size="sm"
                            className="h-7 px-2 text-[11px] text-rose-400 hover:bg-rose-500/10 hover:text-rose-300"
                            disabled={isWorking || uninstallingId === emu.entry.id}
                            onClick={() =>
                              setConfirmUninstallId((prev) =>
                                prev === emu.entry.id ? null : emu.entry.id
                              )
                            }
                            title={`Desinstalar ${emu.entry.name} (mantém ROMs, saves, mods e BIOS)`}
                          >
                            {uninstallingId === emu.entry.id ? (
                              <Loader2 className="h-3 w-3 animate-spin" />
                            ) : (
                              <Trash2 className="h-3 w-3" />
                            )}
                            {t("emulators.uninstall")}
                          </Button>
                        </div>
                      )}
                    </div>
                  )}

                  {emu.installed && confirmUninstallId === emu.entry.id && (
                    <div className="mt-3 flex flex-wrap items-center justify-between gap-2 rounded-lg border border-rose-500/35 bg-rose-950/30 px-3 py-2.5 text-xs">
                      <span className="text-rose-200">
                        {emu.entry.source_type === "retroarch_core" ? (
                          <>
                            Desinstalar <strong>{emu.entry.name}</strong>? Apenas
                            o core{" "}
                            <code className="rounded bg-rose-950/70 px-1 text-[11px] text-rose-100">
                              {emu.entry.executable_name}
                            </code>{" "}
                            será removido (e a base RetroArch se nenhum outro
                            core restar). Seus jogos, saves e BIOS serão mantidos.
                          </>
                        ) : (
                          <>
                            Desinstalar <strong>{emu.entry.name}</strong>? Apenas
                            os binários em{" "}
                            <code className="rounded bg-rose-950/70 px-1 text-[11px] text-rose-100">
                              .emulators/{emu.entry.id}/
                            </code>{" "}
                            serão removidos. Seus jogos, saves, mods e BIOS serão
                            mantidos.
                          </>
                        )}
                      </span>
                      <div className="flex items-center gap-1.5">
                        <Button
                          variant="ghost"
                          size="sm"
                          className="h-7 px-2.5 text-[11px] text-[#f3f4f6]"
                          disabled={uninstallingId === emu.entry.id}
                          onClick={() => setConfirmUninstallId(null)}
                        >
                          {t("emulators.cancel")}
                        </Button>
                        <Button
                          size="sm"
                          className="h-7 bg-rose-600 px-2.5 text-[11px] text-white hover:bg-rose-500"
                          disabled={uninstallingId === emu.entry.id}
                          onClick={() => handleConfirmUninstall(emu.entry.id)}
                        >
                          {uninstallingId === emu.entry.id ? (
                            <Loader2 className="h-3 w-3 animate-spin" />
                          ) : (
                            <Trash2 className="h-3 w-3" />
                          )}
                          {t("emulators.confirmUninstall")}
                        </Button>
                      </div>
                    </div>
                  )}
                </div>
              );
            })
          )}
        </div>

        {/* Footer legal note */}
        <div className="flex items-center justify-between border-t border-[#242838] bg-[#13151d] px-6 py-3 text-[11px] text-[#8b92a8]">
          <span>
            Binários isolados em{" "}
            <code className="rounded bg-[#1a1d28] px-1.5 py-0.5 text-[#f3f4f6]">
              .emulators/
            </code>{" "}
            e{" "}
            <code className="rounded bg-[#1a1d28] px-1.5 py-0.5 text-[#f3f4f6]">
              .tools/retroarch/
            </code>{" "}
            • ROMs e BIOS devem ser fornecidos pelo usuário.
          </span>
          <span className="shrink-0 font-medium tabular-nums text-[#f3f4f6]">
            {tierCounts.installed}/{tierCounts.all}{" "}
            {t("emulators.installedCountSuffix")}
          </span>
        </div>
      </aside>
    </div>
  );
};
