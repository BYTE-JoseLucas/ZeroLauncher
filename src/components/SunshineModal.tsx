import React, { useCallback, useEffect, useState } from "react";
import { listen } from "@tauri-apps/api/event";
import {
  AlertTriangle,
  Cast,
  Check,
  CheckCircle2,
  Copy,
  Download,
  ExternalLink,
  FolderOpen,
  Gamepad2,
  Globe,
  KeyRound,
  Loader2,
  Power,
  RefreshCw,
  Save,
  Smartphone,
  Trash2,
  Wifi,
  X,
} from "lucide-react";
import { Button } from "@/components/ui/button";
import { Input } from "@/components/ui/input";
import { api } from "@/services/api";
import { cn, formatBytes } from "@/lib/utils";
import type {
  SunshinePairedClient,
  SunshineProgressEvent,
  SunshineSettings,
  SunshineStatus,
} from "@/types";

interface SunshineModalProps {
  open: boolean;
  onClose: () => void;
  workspacePath: string;
  githubToken?: string;
  status: SunshineStatus | null;
  onStatusChange: (status: SunshineStatus) => void;
  onOpenFolder: (path: string) => void;
  onNotify: (kind: "success" | "error" | "info", text: string) => void;
}

const ENCODER_OPTIONS = [
  { value: "auto", label: "Automático (Recomendado)" },
  { value: "nvenc", label: "NVIDIA NVENC (Placas RTX / GTX)" },
  { value: "amf", label: "AMD AMF / VCE (Placas Radeon)" },
  { value: "quicksync", label: "Intel QuickSync (GPU Intel)" },
  { value: "software", label: "Software (CPU — fallback)" },
];

export const SunshineModal: React.FC<SunshineModalProps> = ({
  open,
  onClose,
  workspacePath,
  githubToken,
  status,
  onStatusChange,
  onOpenFolder,
  onNotify,
}) => {
  const [draft, setDraft] = useState<SunshineSettings | null>(null);
  const [clients, setClients] = useState<SunshinePairedClient[]>([]);
  const [loadingClients, setLoadingClients] = useState(false);

  const [pin, setPin] = useState("");
  const [deviceName, setDeviceName] = useState("");
  const [pairing, setPairing] = useState(false);

  const [installing, setInstalling] = useState(false);
  const [installProgress, setInstallProgress] =
    useState<SunshineProgressEvent | null>(null);
  const [togglingPower, setTogglingPower] = useState(false);
  const [savingSettings, setSavingSettings] = useState(false);
  const [syncingApps, setSyncingApps] = useState(false);
  const [installingVigem, setInstallingVigem] = useState(false);
  const [copiedKey, setCopiedKey] = useState<string | null>(null);
  const [showCreds, setShowCreds] = useState(false);

  const refreshAll = useCallback(async () => {
    try {
      const next = await api.getSunshineStatus(workspacePath);
      onStatusChange(next);
      setDraft(next.settings);
      if (next.running) {
        setLoadingClients(true);
        const list = await api
          .listSunshineClients(workspacePath)
          .catch(() => [] as SunshinePairedClient[]);
        setClients(list);
        setLoadingClients(false);
      } else {
        setClients([]);
      }
    } catch (err) {
      onNotify("error", String(err));
    }
  }, [workspacePath, onStatusChange, onNotify]);

  useEffect(() => {
    if (!open) return;
    void refreshAll();
  }, [open, refreshAll]);

  useEffect(() => {
    const unlisten = listen<SunshineProgressEvent>(
      "sunshine-install-progress",
      (event) => {
        setInstallProgress(event.payload);
      }
    );
    return () => {
      unlisten.then((fn) => fn());
    };
  }, []);

  useEffect(() => {
    if (!open) return;
    const onEsc = (e: KeyboardEvent) => {
      if (e.key === "Escape") onClose();
    };
    window.addEventListener("keydown", onEsc);
    return () => window.removeEventListener("keydown", onEsc);
  }, [open, onClose]);

  if (!open) return null;

  const activeSettings = draft ?? status?.settings;

  const handleCopy = async (key: string, value: string) => {
    try {
      await navigator.clipboard.writeText(value);
      setCopiedKey(key);
      window.setTimeout(() => setCopiedKey(null), 1800);
    } catch {
      onNotify("info", `Endereço: ${value}`);
    }
  };

  const handleInstallOrUpdate = async () => {
    setInstalling(true);
    setInstallProgress({
      phase: "resolving",
      downloaded_bytes: 0,
      total_bytes: null,
      percent: 5,
      message: "Consultando release oficial do Sunshine...",
    });
    try {
      const next = await api.installSunshine(workspacePath, githubToken);
      onStatusChange(next);
      setDraft(next.settings);
      onNotify(
        "success",
        `Sunshine ${next.version ?? ""} instalado em modo portátil e pronto para streaming!`
      );
    } catch (err) {
      onNotify("error", String(err));
    } finally {
      setInstalling(false);
    }
  };

  const handleToggleServer = async () => {
    if (!status) return;
    setTogglingPower(true);
    try {
      if (status.running && status.managed_by_launcher) {
        const next = await api.stopSunshine(workspacePath);
        onStatusChange(next);
        setClients([]);
        onNotify("info", "Servidor Sunshine encerrado.");
      } else {
        const next = await api.startSunshine(workspacePath);
        onStatusChange(next);
        onNotify(
          "success",
          "Servidor Sunshine online! Abra o Moonlight no celular ou TV para conectar."
        );
        const list = await api
          .listSunshineClients(workspacePath)
          .catch(() => [] as SunshinePairedClient[]);
        setClients(list);
      }
    } catch (err) {
      onNotify("error", String(err));
    } finally {
      setTogglingPower(false);
    }
  };

  const handlePairPin = async (e: React.FormEvent) => {
    e.preventDefault();
    if (pin.replace(/\D/g, "").length !== 4) {
      onNotify("error", "Digite os 4 dígitos do PIN exibido no Moonlight.");
      return;
    }
    setPairing(true);
    try {
      const msg = await api.pairSunshinePin(
        workspacePath,
        pin,
        deviceName.trim() || undefined
      );
      onNotify("success", msg);
      setPin("");
      setDeviceName("");
      const list = await api
        .listSunshineClients(workspacePath)
        .catch(() => [] as SunshinePairedClient[]);
      setClients(list);
    } catch (err) {
      onNotify("error", String(err));
    } finally {
      setPairing(false);
    }
  };

  const handleUnpair = async (client: SunshinePairedClient) => {
    try {
      await api.unpairSunshineClient(workspacePath, client.uuid);
      setClients((prev) => prev.filter((c) => c.uuid !== client.uuid));
      onNotify("info", `Dispositivo '${client.name}' removido.`);
    } catch (err) {
      onNotify("error", String(err));
    }
  };

  const handleSyncApps = async () => {
    setSyncingApps(true);
    try {
      const next = await api.syncSunshineApps(workspacePath);
      onStatusChange(next);
      onNotify(
        "success",
        `${next.synced_apps_count} itens sincronizados no apps.json do Moonlight (ZeroLauncher + Desktop + favoritos).`
      );
    } catch (err) {
      onNotify("error", String(err));
    } finally {
      setSyncingApps(false);
    }
  };

  const handleSaveSettings = async () => {
    if (!activeSettings) return;
    setSavingSettings(true);
    try {
      const next = await api.saveSunshineSettings(
        workspacePath,
        activeSettings
      );
      onStatusChange(next);
      setDraft(next.settings);
      onNotify(
        "success",
        next.running
          ? "Configurações salvas! Reinicie o servidor Sunshine para aplicar porta/encoder."
          : "Configurações do Sunshine salvas com sucesso."
      );
    } catch (err) {
      onNotify("error", String(err));
    } finally {
      setSavingSettings(false);
    }
  };

  const handleInstallVigembus = async () => {
    setInstallingVigem(true);
    try {
      const msg = await api.installVigembus(githubToken);
      onNotify("info", msg);
    } catch (err) {
      onNotify("error", String(err));
    } finally {
      setInstallingVigem(false);
    }
  };

  const handleOpenWebUi = async () => {
    if (!status) return;
    try {
      await api.openExternalUrl(status.web_ui_url);
    } catch (err) {
      onNotify("error", String(err));
    }
  };

  const isRunning = Boolean(status?.running);
  const isInstalled = Boolean(status?.installed);

  return (
    <div className="fixed inset-0 z-50 flex justify-end bg-black/70 backdrop-blur-sm">
      <div className="fixed inset-0" onClick={onClose} aria-hidden="true" />
      <aside
        role="dialog"
        aria-modal="true"
        aria-label="Streaming Remoto (Sunshine + Moonlight)"
        className="relative z-10 flex h-full w-full max-w-2xl flex-col border-l border-[#242838] bg-[#0b0c10] text-[#f3f4f6] shadow-2xl"
      >
        {/* Header */}
        <div className="flex items-center justify-between border-b border-[#242838] bg-[#13151d]/80 px-5 py-4">
          <div className="flex items-center gap-3">
            <div
              className={cn(
                "flex h-10 w-10 items-center justify-center rounded-xl border",
                isRunning
                  ? "border-emerald-500/40 bg-emerald-500/15 text-emerald-400"
                  : "border-[#6d5dfc]/40 bg-[#6d5dfc]/15 text-[#6d5dfc]"
              )}
            >
              <Cast className="h-5 w-5" />
            </div>
            <div>
              <div className="flex items-center gap-2">
                <h2 className="text-sm font-bold tracking-tight text-white">
                  Streaming Remoto (Sunshine + Moonlight)
                </h2>
                <span
                  className={cn(
                    "inline-flex items-center gap-1 rounded-full px-2 py-0.5 text-[10px] font-semibold uppercase tracking-wider",
                    isRunning
                      ? "bg-emerald-500/15 text-emerald-300 ring-1 ring-emerald-500/30"
                      : "bg-zinc-800 text-zinc-400 ring-1 ring-zinc-700"
                  )}
                >
                  <span
                    className={cn(
                      "h-1.5 w-1.5 rounded-full",
                      isRunning ? "animate-pulse bg-emerald-400" : "bg-zinc-500"
                    )}
                  />
                  {isRunning ? "Online" : "Offline"}
                </span>
              </div>
              <p className="text-[11px] text-[#8b92a8]">
                Jogue seus emuladores no celular, Smart TV, tablet ou outro PC via Moonlight.
              </p>
            </div>
          </div>

          <div className="flex items-center gap-1.5">
            <button
              type="button"
              onClick={() => void refreshAll()}
              title="Atualizar status"
              className="rounded-lg p-1.5 text-[#8b92a8] transition-colors hover:bg-[#1a1d28] hover:text-white cursor-pointer"
            >
              <RefreshCw className="h-4 w-4" />
            </button>
            <button
              type="button"
              onClick={onClose}
              title="Fechar (Esc)"
              className="rounded-lg p-1.5 text-[#8b92a8] transition-colors hover:bg-[#1a1d28] hover:text-white cursor-pointer"
            >
              <X className="h-4 w-4" />
            </button>
          </div>
        </div>

        {/* Body */}
        <div className="flex-1 space-y-4 overflow-y-auto px-5 py-5">
          {/* 1. Server Power & Install Card */}
          <section className="rounded-2xl border border-[#242838] bg-[#13151d] p-4">
            <div className="flex flex-wrap items-center justify-between gap-3">
              <div>
                <div className="text-xs font-semibold text-white">
                  Servidor Sunshine{" "}
                  {status?.version && (
                    <span className="ml-1 rounded bg-[#1a1d28] px-1.5 py-0.5 font-mono text-[10px] text-indigo-300">
                      {status.version}
                    </span>
                  )}
                </div>
                <p className="mt-0.5 text-[11px] text-[#8b92a8]">
                  {!isInstalled
                    ? "Ainda não instalado. Instale o Sunshine portátil com 1 clique dentro da sua biblioteca."
                    : status?.install_mode === "portable"
                      ? "Instalado em modo portátil (.tools/sunshine) dentro da biblioteca."
                      : "Detectado Sunshine instalado no Windows (você pode usar ou instalar o portátil)."}
                </p>
              </div>

              <div className="flex flex-wrap items-center gap-2">
                {isInstalled && (
                  <Button
                    size="sm"
                    variant={isRunning ? "destructive" : "default"}
                    disabled={
                      togglingPower ||
                      installing ||
                      (isRunning && !status?.managed_by_launcher)
                    }
                    onClick={handleToggleServer}
                    className={cn(
                      !isRunning &&
                        "bg-emerald-600 text-white hover:bg-emerald-500"
                    )}
                  >
                    {togglingPower ? (
                      <Loader2 className="h-3.5 w-3.5 animate-spin" />
                    ) : (
                      <Power className="h-3.5 w-3.5" />
                    )}
                    {isRunning
                      ? status?.managed_by_launcher
                        ? "Desligar Servidor"
                        : "Rodando (Serviço Externo)"
                      : "Ligar Servidor"}
                  </Button>
                )}

                <Button
                  size="sm"
                  variant={isInstalled ? "secondary" : "default"}
                  disabled={installing || togglingPower}
                  onClick={handleInstallOrUpdate}
                >
                  {installing ? (
                    <Loader2 className="h-3.5 w-3.5 animate-spin" />
                  ) : (
                    <Download className="h-3.5 w-3.5" />
                  )}
                  {installing
                    ? "Instalando..."
                    : isInstalled
                      ? status?.install_mode === "portable"
                        ? "Atualizar Portátil"
                        : "Instalar Portátil"
                      : "Instalar Sunshine (1 clique)"}
                </Button>
              </div>
            </div>

            {/* Live Install Progress Bar */}
            {installing && installProgress && (
              <div className="mt-3 rounded-xl border border-[#6d5dfc]/30 bg-[#0b0c10] p-3">
                <div className="flex items-center justify-between text-[11px]">
                  <span className="font-medium text-indigo-200">
                    {installProgress.message}
                  </span>
                  <span className="font-mono text-[#8b92a8] tabular-nums">
                    {installProgress.total_bytes
                      ? `${formatBytes(installProgress.downloaded_bytes)} / ${formatBytes(installProgress.total_bytes)}`
                      : `${Math.round(installProgress.percent)}%`}
                  </span>
                </div>
                <div className="mt-2 h-1.5 w-full overflow-hidden rounded-full bg-[#1a1d28]">
                  <div
                    className="h-full rounded-full bg-[#6d5dfc] transition-all duration-200"
                    style={{
                      width: `${Math.min(100, Math.max(4, installProgress.percent))}%`,
                    }}
                  />
                </div>
              </div>
            )}

            {/* Connection Addresses */}
            <div className="mt-4 grid grid-cols-1 gap-2.5 sm:grid-cols-2">
              <div className="flex items-center justify-between rounded-xl border border-[#242838] bg-[#0b0c10]/80 px-3 py-2.5">
                <div className="min-w-0">
                  <div className="flex items-center gap-1.5 text-[10px] font-semibold uppercase tracking-wider text-[#8b92a8]">
                    <Wifi className="h-3 w-3 text-[#6d5dfc]" />
                    IP Rede Local (Wi-Fi)
                  </div>
                  <div className="mt-0.5 truncate font-mono text-xs font-semibold text-white">
                    {status?.lan_ip || "Não detectado"}
                  </div>
                </div>
                {status?.lan_ip && (
                  <button
                    type="button"
                    onClick={() => handleCopy("lan", status.lan_ip!)}
                    className="rounded-lg border border-[#242838] bg-[#13151d] p-1.5 text-[#8b92a8] hover:text-white cursor-pointer"
                    title="Copiar IP Local"
                  >
                    {copiedKey === "lan" ? (
                      <Check className="h-3.5 w-3.5 text-emerald-400" />
                    ) : (
                      <Copy className="h-3.5 w-3.5" />
                    )}
                  </button>
                )}
              </div>

              <div className="flex items-center justify-between rounded-xl border border-[#242838] bg-[#0b0c10]/80 px-3 py-2.5">
                <div className="min-w-0">
                  <div className="flex items-center gap-1.5 text-[10px] font-semibold uppercase tracking-wider text-[#8b92a8]">
                    <Globe className="h-3 w-3 text-cyan-400" />
                    Tailscale (Fora de Casa)
                  </div>
                  <div className="mt-0.5 truncate font-mono text-xs font-semibold text-white">
                    {status?.tailscale_ip || "Opcional (não detectado)"}
                  </div>
                </div>
                {status?.tailscale_ip && (
                  <button
                    type="button"
                    onClick={() => handleCopy("ts", status.tailscale_ip!)}
                    className="rounded-lg border border-[#242838] bg-[#13151d] p-1.5 text-[#8b92a8] hover:text-white cursor-pointer"
                    title="Copiar IP Tailscale"
                  >
                    {copiedKey === "ts" ? (
                      <Check className="h-3.5 w-3.5 text-emerald-400" />
                    ) : (
                      <Copy className="h-3.5 w-3.5" />
                    )}
                  </button>
                )}
              </div>
            </div>
          </section>

          {/* 2. ViGEmBus Driver Status */}
          <section
            className={cn(
              "flex flex-wrap items-center justify-between gap-3 rounded-2xl border p-3.5",
              status?.vigembus_installed
                ? "border-emerald-500/25 bg-emerald-500/5"
                : "border-amber-500/30 bg-amber-500/10"
            )}
          >
            <div className="flex items-start gap-2.5">
              {status?.vigembus_installed ? (
                <CheckCircle2 className="mt-0.5 h-4 w-4 shrink-0 text-emerald-400" />
              ) : (
                <AlertTriangle className="mt-0.5 h-4 w-4 shrink-0 text-amber-400" />
              )}
              <div className="text-xs">
                <div className="font-semibold text-white">
                  {status?.vigembus_installed
                    ? "Driver ViGEmBus instalado — Controles remotos prontos!"
                    : "Driver ViGEmBus não detectado (necessário para controles via Moonlight)"}
                </div>
                <p className="mt-0.5 text-[11px] text-[#8b92a8]">
                  {status?.vigembus_installed
                    ? "Controles conectados no celular, TV ou Steam Deck serão emulados automaticamente como Xbox/PS4 no Windows."
                    : "Sem o ViGEmBus, o vídeo funciona mas os botões do controle no celular/TV não chegam aos emuladores. Instala 1 única vez."}
                </p>
              </div>
            </div>

            {!status?.vigembus_installed && (
              <Button
                size="sm"
                variant="secondary"
                disabled={installingVigem}
                onClick={handleInstallVigembus}
              >
                {installingVigem ? (
                  <Loader2 className="h-3.5 w-3.5 animate-spin" />
                ) : (
                  <Gamepad2 className="h-3.5 w-3.5" />
                )}
                Instalar ViGEmBus
              </Button>
            )}
          </section>

          {/* 3. Moonlight PIN Pairing Card */}
          <section className="rounded-2xl border border-[#242838] bg-[#13151d] p-4">
            <div className="flex items-center justify-between gap-2">
              <div className="flex items-center gap-2">
                <Smartphone className="h-4 w-4 text-[#6d5dfc]" />
                <h3 className="text-xs font-bold uppercase tracking-wider text-white">
                  Parear Dispositivo Moonlight (PIN)
                </h3>
              </div>
              <span className="text-[11px] text-[#8b92a8]">
                {clients.length}{" "}
                {clients.length === 1 ? "pareado" : "pareados"}
              </span>
            </div>

            <ol className="mt-2.5 grid grid-cols-1 gap-1.5 text-[11px] text-[#8b92a8] sm:grid-cols-3">
              <li className="rounded-lg bg-[#0b0c10]/70 px-2.5 py-1.5">
                <strong className="text-indigo-300">1.</strong> Abra o{" "}
                <strong className="text-white">Moonlight</strong> no celular, TV
                ou PC.
              </li>
              <li className="rounded-lg bg-[#0b0c10]/70 px-2.5 py-1.5">
                <strong className="text-indigo-300">2.</strong> Conecte no IP{" "}
                <span className="font-mono text-white">
                  {status?.lan_ip ?? "local"}
                </span>{" "}
                e toque no PC.
              </li>
              <li className="rounded-lg bg-[#0b0c10]/70 px-2.5 py-1.5">
                <strong className="text-indigo-300">3.</strong> Digite abaixo o{" "}
                <strong className="text-white">PIN de 4 dígitos</strong>.
              </li>
            </ol>

            <form
              onSubmit={handlePairPin}
              className="mt-3 flex flex-wrap items-center gap-2"
            >
              <Input
                value={pin}
                onChange={(e) =>
                  setPin(e.target.value.replace(/\D/g, "").slice(0, 4))
                }
                placeholder="PIN (ex: 4821)"
                maxLength={4}
                disabled={!isRunning || pairing}
                className={cn(
                  "w-36 text-xs placeholder:font-sans placeholder:tracking-normal placeholder:text-xs",
                  pin.length > 0 && "font-mono text-center text-sm tracking-[0.25em]"
                )}
              />
              <Input
                value={deviceName}
                onChange={(e) => setDeviceName(e.target.value)}
                placeholder="Nome do dispositivo (ex: TV Sala, iPhone)"
                disabled={!isRunning || pairing}
                className="min-w-[180px] flex-1 text-xs"
              />
              <Button
                type="submit"
                size="sm"
                disabled={!isRunning || pairing || pin.length !== 4}
              >
                {pairing ? (
                  <Loader2 className="h-3.5 w-3.5 animate-spin" />
                ) : (
                  <KeyRound className="h-3.5 w-3.5" />
                )}
                Parear Agora
              </Button>
            </form>

            {!isRunning && (
              <p className="mt-2 text-[11px] text-amber-300/80">
                Ligue o servidor Sunshine acima para habilitar o pareamento por PIN.
              </p>
            )}

            {/* Paired Clients List */}
            {isRunning && (
              <div className="mt-3.5 border-t border-[#242838] pt-3">
                <div className="mb-2 flex items-center justify-between text-[11px] font-semibold text-[#8b92a8]">
                  <span>Dispositivos pareados</span>
                  {loadingClients && (
                    <Loader2 className="h-3 w-3 animate-spin text-[#6d5dfc]" />
                  )}
                </div>
                {clients.length === 0 ? (
                  <p className="text-[11px] italic text-[#8b92a8]/70">
                    Nenhum dispositivo pareado ainda.
                  </p>
                ) : (
                  <div className="space-y-1.5">
                    {clients.map((c) => (
                      <div
                        key={c.uuid}
                        className="flex items-center justify-between rounded-xl border border-[#242838] bg-[#0b0c10]/70 px-3 py-2 text-xs"
                      >
                        <div className="flex items-center gap-2">
                          <Smartphone className="h-3.5 w-3.5 text-emerald-400" />
                          <span className="font-medium text-white">
                            {c.name}
                          </span>
                        </div>
                        <button
                          type="button"
                          onClick={() => handleUnpair(c)}
                          title="Remover pareamento"
                          className="inline-flex items-center gap-1 rounded-lg px-2 py-1 text-[11px] text-red-400 hover:bg-red-500/10 cursor-pointer"
                        >
                          <Trash2 className="h-3 w-3" />
                          Remover
                        </button>
                      </div>
                    ))}
                  </div>
                )}
              </div>
            )}
          </section>

          {/* 4. Moonlight Apps Sync & Quick Streaming Settings */}
          {activeSettings && (
            <section className="rounded-2xl border border-[#242838] bg-[#13151d] p-4">
              <div className="flex flex-wrap items-center justify-between gap-2">
                <div>
                  <h3 className="text-xs font-bold uppercase tracking-wider text-white">
                    Catálogo Moonlight & Configurações
                  </h3>
                  <p className="mt-0.5 text-[11px] text-[#8b92a8]">
                    {status?.synced_apps_count ?? 0} itens no{" "}
                    <code className="rounded bg-[#0b0c10] px-1 text-indigo-300">
                      apps.json
                    </code>{" "}
                    (ZeroLauncher com logo + Desktop + jogos favoritos).
                  </p>
                </div>

                <Button
                  size="sm"
                  variant="secondary"
                  disabled={syncingApps}
                  onClick={handleSyncApps}
                >
                  {syncingApps ? (
                    <Loader2 className="h-3.5 w-3.5 animate-spin" />
                  ) : (
                    <RefreshCw className="h-3.5 w-3.5" />
                  )}
                  Sincronizar Apps
                </Button>
              </div>

              <div className="mt-4 grid grid-cols-1 gap-3 sm:grid-cols-2">
                <label className="space-y-1 text-xs">
                  <span className="text-[11px] font-medium text-[#8b92a8]">
                    Nome exibido no Moonlight
                  </span>
                  <Input
                    value={activeSettings.host_name}
                    onChange={(e) =>
                      setDraft({ ...activeSettings, host_name: e.target.value })
                    }
                    placeholder="ZeroLauncher"
                    className="h-9 text-xs"
                  />
                </label>

                <label className="space-y-1 text-xs">
                  <span className="text-[11px] font-medium text-[#8b92a8]">
                    Encoder de Vídeo (GPU)
                  </span>
                  <select
                    value={activeSettings.encoder}
                    onChange={(e) =>
                      setDraft({ ...activeSettings, encoder: e.target.value })
                    }
                    className="h-9 w-full rounded-xl border border-[#242838] bg-[#0b0c10] px-3 text-xs text-white focus:border-[#6d5dfc] focus:outline-none"
                  >
                    {ENCODER_OPTIONS.map((opt) => (
                      <option key={opt.value} value={opt.value}>
                        {opt.label}
                      </option>
                    ))}
                  </select>
                </label>

                <label className="space-y-1 text-xs">
                  <span className="text-[11px] font-medium text-[#8b92a8]">
                    Porta Base (Web UI = Porta + 1)
                  </span>
                  <Input
                    type="number"
                    min={1024}
                    max={65500}
                    value={activeSettings.port}
                    onChange={(e) =>
                      setDraft({
                        ...activeSettings,
                        port: Number(e.target.value) || 47989,
                      })
                    }
                    className="h-9 font-mono text-xs"
                  />
                </label>

                <div className="flex flex-col justify-end gap-1.5 text-xs">
                  <label className="flex cursor-pointer items-center gap-2 rounded-xl border border-[#242838] bg-[#0b0c10]/70 px-3 py-2">
                    <input
                      type="checkbox"
                      checked={activeSettings.sync_favorites_to_moonlight}
                      onChange={(e) =>
                        setDraft({
                          ...activeSettings,
                          sync_favorites_to_moonlight: e.target.checked,
                        })
                      }
                      className="h-4 w-4 accent-[#6d5dfc]"
                    />
                    <span className="text-[11px] text-white">
                      Exportar jogos favoritos (★) para o Moonlight
                    </span>
                  </label>
                </div>
              </div>

              <div className="mt-3 grid grid-cols-1 gap-2 sm:grid-cols-3">
                <label className="flex cursor-pointer items-center gap-2 rounded-xl border border-[#242838] bg-[#0b0c10]/70 px-3 py-2">
                  <input
                    type="checkbox"
                    checked={activeSettings.upnp}
                    onChange={(e) =>
                      setDraft({ ...activeSettings, upnp: e.target.checked })
                    }
                    className="h-4 w-4 accent-[#6d5dfc]"
                  />
                  <span className="text-[11px] text-white">
                    Ativar UPnP (internet)
                  </span>
                </label>

                <label className="flex cursor-pointer items-center gap-2 rounded-xl border border-[#242838] bg-[#0b0c10]/70 px-3 py-2">
                  <input
                    type="checkbox"
                    checked={activeSettings.auto_start}
                    onChange={(e) =>
                      setDraft({
                        ...activeSettings,
                        auto_start: e.target.checked,
                      })
                    }
                    className="h-4 w-4 accent-[#6d5dfc]"
                  />
                  <span className="text-[11px] text-white">
                    Auto-ligar ao abrir app
                  </span>
                </label>

                <label className="flex cursor-pointer items-center gap-2 rounded-xl border border-[#242838] bg-[#0b0c10]/70 px-3 py-2">
                  <input
                    type="checkbox"
                    checked={activeSettings.stop_on_exit}
                    onChange={(e) =>
                      setDraft({
                        ...activeSettings,
                        stop_on_exit: e.target.checked,
                      })
                    }
                    className="h-4 w-4 accent-[#6d5dfc]"
                  />
                  <span className="text-[11px] text-white">
                    Desligar ao fechar app
                  </span>
                </label>
              </div>

              {/* Footer Actions */}
              <div className="mt-4 flex flex-wrap items-center justify-between gap-2 border-t border-[#242838] pt-3.5">
                <div className="flex flex-wrap items-center gap-2">
                  {status?.config_dir && (
                    <Button
                      size="sm"
                      variant="secondary"
                      onClick={() => onOpenFolder(status.config_dir)}
                    >
                      <FolderOpen className="h-3.5 w-3.5" />
                      Pasta Config
                    </Button>
                  )}
                  <Button
                    size="sm"
                    variant="secondary"
                    disabled={!isRunning}
                    onClick={handleOpenWebUi}
                  >
                    <ExternalLink className="h-3.5 w-3.5" />
                    Web UI Avançada
                  </Button>
                  <button
                    type="button"
                    onClick={() => setShowCreds((v) => !v)}
                    className="text-[11px] text-[#8b92a8] underline-offset-2 hover:text-white hover:underline cursor-pointer"
                  >
                    {showCreds ? "Ocultar login Web UI" : "Ver login Web UI"}
                  </button>
                </div>

                <Button
                  size="sm"
                  disabled={savingSettings}
                  onClick={handleSaveSettings}
                >
                  {savingSettings ? (
                    <Loader2 className="h-3.5 w-3.5 animate-spin" />
                  ) : (
                    <Save className="h-3.5 w-3.5" />
                  )}
                  Salvar Configurações
                </Button>
              </div>

              {showCreds && (
                <div className="mt-3 space-y-1.5 rounded-xl border border-[#242838] bg-[#0b0c10] px-3 py-2 text-[11px] text-[#8b92a8]">
                  <div className="flex flex-wrap items-center justify-between gap-2 font-mono">
                    <span>
                      Usuário:{" "}
                      <strong className="text-white">
                        {activeSettings.api_user}
                      </strong>{" "}
                      • Senha:{" "}
                      <strong className="text-white">
                        {activeSettings.api_pass}
                      </strong>
                    </span>
                    <button
                      type="button"
                      onClick={() => handleCopy("pass", activeSettings.api_pass)}
                      className="inline-flex items-center gap-1 rounded bg-[#13151d] px-2 py-0.5 text-indigo-300 hover:text-white cursor-pointer"
                    >
                      {copiedKey === "pass" ? (
                        <Check className="h-3 w-3 text-emerald-400" />
                      ) : (
                        <Copy className="h-3 w-3" />
                      )}
                      Copiar senha
                    </button>
                  </div>
                  <p className="text-[10px] leading-snug text-[#8b92a8]/90">
                    Credenciais locais salvas em{" "}
                    <code className="rounded bg-[#1a1d28] px-1 text-[#f3f4f6]">
                      .tools/sunshine/config/
                    </code>{" "}
                    para portabilidade — evite compartilhar essa pasta publicamente
                    na nuvem.
                  </p>
                </div>
              )}
            </section>
          )}
        </div>
      </aside>
    </div>
  );
};
