import React, { useEffect, useState } from "react";
import {
  Award,
  CheckCircle2,
  Download,
  ExternalLink,
  HardDrive,
  KeyRound,
  Loader2,
  LogIn,
  LogOut,
  RefreshCw,
  ShieldCheck,
  Sparkles,
  Trophy,
  Wrench,
} from "lucide-react";
import { Button } from "@/components/ui/button";
import {
  Dialog,
  DialogContent,
  DialogDescription,
  DialogTitle,
} from "@/components/ui/dialog";
import { Input } from "@/components/ui/input";
import { api, getCoverImageUrl } from "@/services/api";
import { cn } from "@/lib/utils";
import type {
  DownloadProgressEvent,
  GameAchievementsSummary,
  RetroAchievementsStatus,
} from "@/types";

interface RetroAchievementsModalProps {
  open: boolean;
  onClose: () => void;
  workspacePath: string;
  status: RetroAchievementsStatus | null;
  downloads: Record<string, DownloadProgressEvent>;
  onInstallEmulator: (emulatorId: string) => Promise<void>;
  onOpenEmulators: () => void;
  onStatusUpdated: (
    next: RetroAchievementsStatus,
    summaries?: Record<string, GameAchievementsSummary>
  ) => void;
  onNotify: (kind: "success" | "error" | "info", text: string) => void;
}

export const RetroAchievementsModal: React.FC<RetroAchievementsModalProps> = ({
  open,
  onClose,
  workspacePath,
  status,
  downloads,
  onInstallEmulator,
  onOpenEmulators,
  onStatusUpdated,
  onNotify,
}) => {
  const [username, setUsername] = useState("");
  const [password, setPassword] = useState("");
  const [webApiKey, setWebApiKey] = useState("");

  const [enabled, setEnabled] = useState(true);
  const [hardcoreMode, setHardcoreMode] = useState(true);
  const [richPresence, setRichPresence] = useState(true);
  const [notificationsEnabled, setNotificationsEnabled] = useState(true);
  const [encoreMode, setEncoreMode] = useState(false);
  const [editApiKey, setEditApiKey] = useState("");

  const [busyAction, setBusyAction] = useState<
    "login" | "logout" | "save" | "apply" | "sync" | null
  >(null);
  const [installingCoreId, setInstallingCoreId] = useState<string | null>(null);

  useEffect(() => {
    if (!open || !status) return;
    setEnabled(status.settings.enabled);
    setHardcoreMode(status.settings.hardcore_mode);
    setRichPresence(status.settings.rich_presence);
    setNotificationsEnabled(status.settings.notifications_enabled);
    setEncoreMode(status.settings.encore_mode);
    setEditApiKey("");
  }, [open, status]);

  const handleLogin = async (e: React.FormEvent) => {
    e.preventDefault();
    if (!username.trim() || !password) {
      onNotify("error", "Preencha usuário e senha do RetroAchievements.");
      return;
    }
    setBusyAction("login");
    try {
      const next = await api.raLogin(
        workspacePath,
        username.trim(),
        password,
        webApiKey.trim() || undefined
      );
      setPassword("");
      setWebApiKey("");
      if (next.settings.has_web_api_key) {
        const [syncedStatus, summaries] = await api.syncAllAchievements(
          workspacePath
        );
        onStatusUpdated(syncedStatus, summaries);
      } else {
        onStatusUpdated(next);
      }
      onNotify(
        "success",
        `Conta '${next.settings.username}' conectada e aplicada nos emuladores!`
      );
    } catch (err) {
      onNotify("error", String(err));
    } finally {
      setBusyAction(null);
    }
  };

  const handleLogout = async () => {
    setBusyAction("logout");
    try {
      const next = await api.raLogout(workspacePath, true);
      const cached = await api
        .getCachedAchievementsSummaries(workspacePath)
        .catch(() => ({}));
      onStatusUpdated(next, cached);
      onNotify(
        "info",
        "Conta RetroAchievements desconectada e credenciais limpas dos emuladores."
      );
    } catch (err) {
      onNotify("error", String(err));
    } finally {
      setBusyAction(null);
    }
  };

  const handleSaveSettings = async () => {
    setBusyAction("save");
    try {
      const next = await api.saveRaSettings(workspacePath, {
        enabled,
        hardcore_mode: hardcoreMode,
        rich_presence: richPresence,
        notifications_enabled: notificationsEnabled,
        encore_mode: encoreMode,
        use_retroarch_for_retro: true,
        web_api_key: editApiKey.trim() || null,
      });
      setEditApiKey("");
      onStatusUpdated(next);
      onNotify(
        "success",
        "Preferências do RetroAchievements salvas e sincronizadas."
      );
    } catch (err) {
      onNotify("error", String(err));
    } finally {
      setBusyAction(null);
    }
  };

  const handleApplyEmulators = async () => {
    setBusyAction("apply");
    try {
      const updated = await api.applyRaToEmulators(workspacePath);
      const refreshed = await api.getRaStatus(workspacePath);
      onStatusUpdated(refreshed);
      onNotify(
        "success",
        updated.length > 0
          ? `RetroAchievements aplicado em: ${updated.join(", ")}.`
          : "Nenhum emulador nativo instalado encontrado ainda."
      );
    } catch (err) {
      onNotify("error", String(err));
    } finally {
      setBusyAction(null);
    }
  };

  const handleSyncAll = async () => {
    setBusyAction("sync");
    try {
      const [nextStatus, summaries] = await api.syncAllAchievements(
        workspacePath
      );
      onStatusUpdated(nextStatus, summaries);
      const totalMatched = Object.keys(summaries).length;
      onNotify(
        "success",
        `Conquistas e troféus sincronizados (${totalMatched} jogos com dados encontrados).`
      );
    } catch (err) {
      onNotify("error", String(err));
    } finally {
      setBusyAction(null);
    }
  };

  const handleInstallSingleCore = async (consoleId: string) => {
    setInstallingCoreId(consoleId);
    try {
      await onInstallEmulator(consoleId);
      const refreshed = await api.getRaStatus(workspacePath);
      onStatusUpdated(refreshed);
    } finally {
      setInstallingCoreId(null);
    }
  };

  const connected = Boolean(status?.connected);
  const profile = status?.profile ?? null;
  const avatarSrc = getCoverImageUrl(profile?.avatar_full_path ?? null);
  const retroArch = status?.retroarch;
  const nativeEmus = (status?.emulators ?? []).filter(
    (e) => e.mode === "native"
  );
  const retroEmus = (status?.emulators ?? []).filter(
    (e) => e.mode === "retroarch"
  );
  const localTrophyEmus = (status?.emulators ?? []).filter(
    (e) => e.mode === "local_trophy"
  );

  return (
    <Dialog open={open} onOpenChange={(isOpen) => !isOpen && onClose()}>
      <DialogContent className="max-h-[90vh] max-w-3xl overflow-y-auto border-[#242838] bg-[#13151d] text-[#f3f4f6]">
        <div className="flex items-start justify-between gap-4 pr-6">
          <div className="flex items-center gap-3">
            <div className="flex h-10 w-10 items-center justify-center rounded-xl border border-amber-500/30 bg-amber-500/15 text-amber-400">
              <Trophy className="h-5 w-5" />
            </div>
            <div>
              <DialogTitle className="flex items-center gap-2 text-base font-bold text-[#f3f4f6]">
                <span>Conquistas & Troféus (RetroAchievements)</span>
                {connected && (
                  <span className="rounded-full border border-emerald-500/30 bg-emerald-500/15 px-2 py-0.5 text-[10px] font-semibold uppercase tracking-wide text-emerald-300">
                    Conectado
                  </span>
                )}
              </DialogTitle>
              <DialogDescription className="text-xs text-[#8b92a8]">
                Login 100% opcional e à parte. Troféus locais de PS3, PS4 e PS
                Vita funcionam offline mesmo sem conta.
              </DialogDescription>
            </div>
          </div>
        </div>

        <div className="mt-5 space-y-5">
          {/* 1. Account Section */}
          {!connected ? (
            <form
              onSubmit={handleLogin}
              className="rounded-xl border border-[#242838] bg-[#0b0c10]/70 p-4"
            >
              <div className="flex flex-wrap items-center justify-between gap-2">
                <h3 className="text-sm font-semibold text-[#f3f4f6]">
                  Conectar conta RetroAchievements (Opcional)
                </h3>
                <button
                  type="button"
                  onClick={() =>
                    api.openExternalUrl("https://retroachievements.org/settings")
                  }
                  className="inline-flex items-center gap-1 text-[11px] font-medium text-amber-400 hover:text-amber-300 cursor-pointer"
                >
                  <ExternalLink className="h-3 w-3" />
                  Abrir retroachievements.org/settings
                </button>
              </div>
              <p className="mt-1 text-xs leading-relaxed text-[#8b92a8]">
                Sua senha é usada apenas uma vez para obter o{" "}
                <strong className="text-[#f3f4f6]">Connect Token</strong>{" "}
                oficial e <strong className="text-[#f3f4f6]">nunca é salva</strong>{" "}
                em disco. A Web API Key é opcional e habilita perfil, barra de
                progresso e lista de conquistas dentro do ZeroLauncher. Para
                manter portabilidade entre PCs, o token e a API Key ficam em{" "}
                <code className="rounded bg-[#1a1d28] px-1 text-[#f3f4f6]">
                  .metadata/
                </code>{" "}
                — evite compartilhar essa pasta publicamente na nuvem.
              </p>

              <div className="mt-3 grid grid-cols-1 gap-3 sm:grid-cols-2">
                <div>
                  <label className="mb-1 block text-[11px] font-medium text-[#8b92a8]">
                    Usuário RetroAchievements
                  </label>
                  <Input
                    value={username}
                    onChange={(e) => setUsername(e.target.value)}
                    placeholder="Seu usuário no site"
                    autoComplete="username"
                  />
                </div>
                <div>
                  <label className="mb-1 block text-[11px] font-medium text-[#8b92a8]">
                    Senha (apenas para gerar Token)
                  </label>
                  <Input
                    type="password"
                    value={password}
                    onChange={(e) => setPassword(e.target.value)}
                    placeholder="••••••••"
                    autoComplete="current-password"
                  />
                </div>
              </div>

              <div className="mt-3">
                <label className="mb-1 flex items-center gap-1.5 text-[11px] font-medium text-[#8b92a8]">
                  <KeyRound className="h-3 w-3 text-amber-400" />
                  Web API Key (opcional — para exibir conquistas e perfil na UI)
                </label>
                <Input
                  type="password"
                  value={webApiKey}
                  onChange={(e) => setWebApiKey(e.target.value)}
                  placeholder="Cole sua Web API Key de retroachievements.org/settings"
                />
              </div>

              <div className="mt-4 flex flex-wrap items-center justify-between gap-2">
                <span className="inline-flex items-center gap-1.5 text-[11px] text-[#8b92a8]">
                  <ShieldCheck className="h-3.5 w-3.5 text-emerald-400" />
                  Você pode usar o ZeroLauncher normalmente sem conectar conta.
                </span>
                <div className="flex items-center gap-2">
                  <Button
                    type="button"
                    variant="outline"
                    size="sm"
                    disabled={busyAction !== null}
                    onClick={handleSyncAll}
                  >
                    {busyAction === "sync" ? (
                      <Loader2 className="h-3.5 w-3.5 animate-spin" />
                    ) : (
                      <HardDrive className="h-3.5 w-3.5" />
                    )}
                    Ler Troféus Locais (PS3/PS4/Vita)
                  </Button>
                  <Button
                    type="submit"
                    size="sm"
                    disabled={busyAction !== null}
                    className="bg-amber-500 text-zinc-950 hover:bg-amber-400"
                  >
                    {busyAction === "login" ? (
                      <Loader2 className="h-3.5 w-3.5 animate-spin" />
                    ) : (
                      <LogIn className="h-3.5 w-3.5" />
                    )}
                    Conectar Conta
                  </Button>
                </div>
              </div>
            </form>
          ) : (
            <div className="space-y-4">
              {/* Connected Profile Banner */}
              <div className="flex flex-wrap items-center justify-between gap-4 rounded-xl border border-amber-500/25 bg-gradient-to-r from-amber-500/10 via-[#0b0c10]/80 to-[#0b0c10]/80 p-4">
                <div className="flex items-center gap-3.5">
                  {avatarSrc ? (
                    <img
                      src={avatarSrc}
                      alt={status?.settings.username}
                      className="h-14 w-14 rounded-xl border border-amber-500/40 object-cover"
                    />
                  ) : (
                    <div className="flex h-14 w-14 items-center justify-center rounded-xl border border-amber-500/30 bg-amber-500/15 text-lg font-bold text-amber-300">
                      {(status?.settings.username || "RA")
                        .slice(0, 2)
                        .toUpperCase()}
                    </div>
                  )}
                  <div>
                    <div className="flex items-center gap-2">
                      <span className="text-base font-bold text-[#f3f4f6]">
                        {profile?.username ?? status?.settings.username}
                      </span>
                      {profile?.rank && (
                        <span className="rounded-md border border-amber-500/30 bg-amber-500/15 px-1.5 py-0.5 text-[10px] font-semibold text-amber-300 tabular-nums">
                          Rank #{profile.rank.toLocaleString("pt-BR")}
                        </span>
                      )}
                    </div>
                    {profile?.motto && (
                      <p className="mt-0.5 text-xs italic text-[#8b92a8]">
                        “{profile.motto}”
                      </p>
                    )}
                    <div className="mt-1.5 flex flex-wrap items-center gap-3 text-xs tabular-nums">
                      {profile ? (
                        <>
                          <span className="font-semibold text-amber-300">
                            {profile.total_points.toLocaleString("pt-BR")} pts
                            Hardcore
                          </span>
                          <span className="text-[#8b92a8]">
                            {profile.total_softcore_points.toLocaleString(
                              "pt-BR"
                            )}{" "}
                            pts Softcore
                          </span>
                        </>
                      ) : (
                        <span className="text-[#8b92a8]">
                          Connect Token ativo para emuladores{" "}
                          {status?.settings.has_web_api_key
                            ? "• Clique em Sincronizar para atualizar perfil"
                            : "• Adicione sua Web API Key abaixo para exibir conquistas na UI"}
                        </span>
                      )}
                    </div>
                  </div>
                </div>

                <div className="flex flex-wrap items-center gap-2">
                  <Button
                    type="button"
                    size="sm"
                    variant="secondary"
                    disabled={busyAction !== null}
                    onClick={handleSyncAll}
                  >
                    {busyAction === "sync" ? (
                      <Loader2 className="h-3.5 w-3.5 animate-spin" />
                    ) : (
                      <RefreshCw className="h-3.5 w-3.5" />
                    )}
                    Sincronizar
                  </Button>
                  <Button
                    type="button"
                    size="sm"
                    variant="outline"
                    disabled={busyAction !== null}
                    onClick={handleApplyEmulators}
                  >
                    {busyAction === "apply" ? (
                      <Loader2 className="h-3.5 w-3.5 animate-spin" />
                    ) : (
                      <Wrench className="h-3.5 w-3.5" />
                    )}
                    Aplicar nos Emuladores
                  </Button>
                  <Button
                    type="button"
                    size="sm"
                    variant="ghost"
                    disabled={busyAction !== null}
                    onClick={handleLogout}
                    className="text-rose-400 hover:bg-rose-500/10 hover:text-rose-300"
                  >
                    <LogOut className="h-3.5 w-3.5" />
                    Desconectar
                  </Button>
                </div>
              </div>

              {/* Preferences */}
              <div className="rounded-xl border border-[#242838] bg-[#0b0c10]/70 p-4">
                <h3 className="text-sm font-semibold text-[#f3f4f6]">
                  Preferências de Conquistas
                </h3>
                <div className="mt-3 grid grid-cols-1 gap-2.5 sm:grid-cols-2">
                  {[
                    {
                      label: "Ativar RetroAchievements nos emuladores",
                      checked: enabled,
                      onChange: setEnabled,
                    },
                    {
                      label: "Modo Hardcore (sem save states / pontos oficiais)",
                      checked: hardcoreMode,
                      onChange: setHardcoreMode,
                    },
                    {
                      label: "Rich Presence (status do jogo no perfil)",
                      checked: richPresence,
                      onChange: setRichPresence,
                    },
                    {
                      label: "Notificações visuais e som ao desbloquear",
                      checked: notificationsEnabled,
                      onChange: setNotificationsEnabled,
                    },
                    {
                      label: "Modo Encore (re-exibir conquistas já obtidas)",
                      checked: encoreMode,
                      onChange: setEncoreMode,
                    },
                  ].map((opt) => (
                    <label
                      key={opt.label}
                      className="flex cursor-pointer items-center gap-2.5 rounded-lg border border-[#242838]/70 bg-[#13151d]/70 px-3 py-2 text-xs text-[#f3f4f6]"
                    >
                      <input
                        type="checkbox"
                        checked={opt.checked}
                        onChange={(e) => opt.onChange(e.target.checked)}
                        className="h-4 w-4 rounded accent-amber-500"
                      />
                      <span>{opt.label}</span>
                    </label>
                  ))}
                </div>

                <div className="mt-3 flex flex-wrap items-end gap-2">
                  <div className="min-w-[240px] flex-1">
                    <label className="mb-1 flex items-center justify-between text-[11px] text-[#8b92a8]">
                      <span>
                        Web API Key{" "}
                        {status?.settings.has_web_api_key
                          ? "(já configurada — preencha apenas para substituir)"
                          : "(opcional — necessária para perfil e lista de conquistas)"}
                      </span>
                      <button
                        type="button"
                        onClick={() =>
                          api.openExternalUrl(
                            "https://retroachievements.org/settings"
                          )
                        }
                        className="text-amber-400 hover:underline cursor-pointer"
                      >
                        Obter chave
                      </button>
                    </label>
                    <Input
                      type="password"
                      value={editApiKey}
                      onChange={(e) => setEditApiKey(e.target.value)}
                      placeholder={
                        status?.settings.has_web_api_key
                          ? "••••••••••••••••••••"
                          : "Cole sua Web API Key aqui"
                      }
                    />
                  </div>
                  <Button
                    type="button"
                    size="sm"
                    disabled={busyAction !== null}
                    onClick={() => handleSaveSettings()}
                    className="bg-[#6d5dfc] text-white hover:bg-[#5b4be3]"
                  >
                    {busyAction === "save" ? (
                      <Loader2 className="h-3.5 w-3.5 animate-spin" />
                    ) : (
                      <CheckCircle2 className="h-3.5 w-3.5" />
                    )}
                    Salvar Preferências
                  </Button>
                </div>
              </div>
            </div>
          )}

          {/* 2. Individual RetroArch Cores (On-demand, no forced bundle) */}
          <div className="rounded-xl border border-[#242838] bg-[#0b0c10]/70 p-4">
            <div className="flex flex-wrap items-start justify-between gap-3">
              <div>
                <h3 className="flex items-center gap-2 text-sm font-semibold text-[#f3f4f6]">
                  <Sparkles className="h-4 w-4 text-[#6d5dfc]" />
                  <span>
                    Cores RetroArch Individuais (SNES, GBA, NES, NDS, N64, Mega
                    Drive)
                  </span>
                </h3>
                <p className="mt-1 text-xs leading-relaxed text-[#8b92a8]">
                  Instale apenas os consoles que você quiser — aqui ou direto no{" "}
                  <strong className="text-[#f3f4f6]">
                    Gerenciador de Emuladores
                  </strong>
                  . A base compartilhada em{" "}
                  <code className="rounded bg-[#1a1d28] px-1 text-[#f3f4f6]">
                    .tools/retroarch/
                  </code>{" "}
                  é baixada automaticamente uma única vez na primeira instalação,
                  compartilhando <strong className="text-[#f3f4f6]">saves/</strong>{" "}
                  e <strong className="text-[#f3f4f6]">bios/</strong>.
                </p>
              </div>
              <Button
                type="button"
                size="sm"
                variant="outline"
                onClick={onOpenEmulators}
                className="shrink-0 border-[#242838] bg-[#13151d] text-xs text-[#f3f4f6] hover:bg-[#1a1d28]"
              >
                <Wrench className="h-3.5 w-3.5" />
                Gerenciador de Emuladores
              </Button>
            </div>

            <div className="mt-3 grid grid-cols-1 gap-2 sm:grid-cols-2">
              {(retroArch?.cores ?? []).map((core) => {
                const prog = downloads[core.console_id];
                const isWorking =
                  installingCoreId === core.console_id ||
                  (prog &&
                    prog.phase !== "completed" &&
                    prog.phase !== "error");
                return (
                  <div
                    key={core.console_id}
                    className={cn(
                      "rounded-lg border px-3 py-2 transition-colors",
                      core.installed
                        ? "border-emerald-500/30 bg-emerald-500/5"
                        : "border-[#242838] bg-[#13151d]"
                    )}
                  >
                    <div className="flex items-center justify-between gap-2">
                      <div className="min-w-0">
                        <div className="flex items-center gap-1.5 text-xs font-medium text-[#f3f4f6]">
                          <span
                            className={cn(
                              "h-1.5 w-1.5 shrink-0 rounded-full",
                              core.installed ? "bg-emerald-400" : "bg-zinc-600"
                            )}
                          />
                          <span className="truncate">{core.console_name}</span>
                        </div>
                        <div className="truncate pl-3 text-[11px] text-[#8b92a8]">
                          {core.core_name}
                        </div>
                      </div>

                      {core.installed ? (
                        <span className="inline-flex shrink-0 items-center gap-1 rounded-md bg-emerald-500/15 px-2 py-0.5 text-[10px] font-semibold text-emerald-300">
                          <CheckCircle2 className="h-3 w-3" />
                          Instalado
                        </span>
                      ) : (
                        <Button
                          type="button"
                          size="sm"
                          variant="outline"
                          disabled={!!isWorking || busyAction !== null}
                          onClick={() =>
                            void handleInstallSingleCore(core.console_id)
                          }
                          className="h-7 shrink-0 border-[#242838] bg-[#0b0c10] px-2.5 text-[11px] text-[#f3f4f6] hover:border-[#6d5dfc]/60 hover:bg-[#6d5dfc]/15"
                        >
                          {isWorking ? (
                            <Loader2 className="h-3 w-3 animate-spin" />
                          ) : (
                            <Download className="h-3 w-3" />
                          )}
                          {isWorking ? "Instalando..." : "Instalar"}
                        </Button>
                      )}
                    </div>

                    {prog && prog.phase !== "completed" && (
                      <div className="mt-2">
                        <div className="flex items-center justify-between text-[10px] text-indigo-200">
                          <span className="truncate pr-2">{prog.message}</span>
                          {prog.phase !== "error" && (
                            <span className="shrink-0 font-mono tabular-nums">
                              {Math.round(prog.percent)}%
                            </span>
                          )}
                        </div>
                        {prog.phase !== "error" && (
                          <div className="mt-1 h-1 overflow-hidden rounded-full bg-[#0b0c10]">
                            <div
                              className="h-full rounded-full bg-[#6d5dfc] transition-all"
                              style={{
                                width: `${Math.min(100, Math.max(2, prog.percent))}%`,
                              }}
                            />
                          </div>
                        )}
                      </div>
                    )}
                  </div>
                );
              })}
            </div>
          </div>

          {/* 3. Coverage Matrix (14 Supported Emulators) */}
          <div className="rounded-xl border border-[#242838] bg-[#0b0c10]/70 p-4">
            <h3 className="flex items-center gap-2 text-sm font-semibold text-[#f3f4f6]">
              <Award className="h-4 w-4 text-amber-400" />
              <span>Cobertura de Conquistas & Troféus (14 de 20 emuladores)</span>
            </h3>

            <div className="mt-3 grid grid-cols-1 gap-3 md:grid-cols-3">
              {/* Native RA */}
              <div className="rounded-lg border border-[#242838] bg-[#13151d] p-3">
                <div className="mb-2 text-[11px] font-semibold uppercase tracking-wider text-amber-400">
                  5 Nativos (RetroAchievements)
                </div>
                <ul className="space-y-1.5 text-xs">
                  {nativeEmus.map((e) => (
                    <li
                      key={e.console_id}
                      className="flex items-center justify-between gap-2"
                    >
                      <span className="text-[#f3f4f6]">
                        {e.console_name}{" "}
                        <span className="text-[#8b92a8]">({e.emulator_name})</span>
                      </span>
                      <span
                        className={cn(
                          "rounded px-1.5 py-0.5 text-[10px] font-semibold",
                          e.configured
                            ? "bg-emerald-500/15 text-emerald-300"
                            : e.installed
                              ? "bg-amber-500/15 text-amber-300"
                              : "bg-zinc-800 text-zinc-400"
                        )}
                      >
                        {e.configured
                          ? "Pronto"
                          : e.installed
                            ? "Sem login"
                            : "Não inst."}
                      </span>
                    </li>
                  ))}
                </ul>
              </div>

              {/* RetroArch RA */}
              <div className="rounded-lg border border-[#242838] bg-[#13151d] p-3">
                <div className="mb-2 text-[11px] font-semibold uppercase tracking-wider text-indigo-300">
                  6 Retrô (Via RetroArch)
                </div>
                <ul className="space-y-1.5 text-xs">
                  {retroEmus.map((e) => (
                    <li
                      key={e.console_id}
                      className="flex items-center justify-between gap-2"
                    >
                      <span className="truncate text-[#f3f4f6]">
                        {e.console_name}
                      </span>
                      <span
                        className={cn(
                          "shrink-0 rounded px-1.5 py-0.5 text-[10px] font-semibold",
                          e.configured
                            ? "bg-emerald-500/15 text-emerald-300"
                            : e.core_installed
                              ? "bg-indigo-500/15 text-indigo-300"
                              : "bg-zinc-800 text-zinc-400"
                        )}
                      >
                        {e.configured
                          ? "Ativo"
                          : e.core_installed
                            ? "Instalado"
                            : "Não inst."}
                      </span>
                    </li>
                  ))}
                </ul>
              </div>

              {/* Local PlayStation Trophies */}
              <div className="rounded-lg border border-[#242838] bg-[#13151d] p-3">
                <div className="mb-2 text-[11px] font-semibold uppercase tracking-wider text-sky-400">
                  3 Troféus Locais (Offline)
                </div>
                <ul className="space-y-1.5 text-xs">
                  {localTrophyEmus.map((e) => (
                    <li
                      key={e.console_id}
                      className="flex items-center justify-between gap-2"
                    >
                      <span className="text-[#f3f4f6]">
                        {e.console_name}{" "}
                        <span className="text-[#8b92a8]">({e.emulator_name})</span>
                      </span>
                      <span
                        className={cn(
                          "rounded px-1.5 py-0.5 text-[10px] font-semibold",
                          e.installed
                            ? "bg-sky-500/15 text-sky-300"
                            : "bg-zinc-800 text-zinc-400"
                        )}
                      >
                        {e.installed ? "Leitor ativo" : "Não inst."}
                      </span>
                    </li>
                  ))}
                </ul>
                <p className="mt-2.5 text-[11px] leading-relaxed text-[#8b92a8]">
                  Lidos direto dos arquivos de troféus do emulador — não exige
                  conta nem internet.
                </p>
              </div>
            </div>
          </div>
        </div>
      </DialogContent>
    </Dialog>
  );
};
