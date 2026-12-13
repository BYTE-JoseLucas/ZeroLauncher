import React, { useEffect, useState } from "react";
import {
  FolderOpen,
  FolderPlus,
  KeyRound,
  Loader2,
  Save,
  Sparkles,
  SwitchCamera,
} from "lucide-react";
import { Button } from "@/components/ui/button";
import {
  Dialog,
  DialogContent,
  DialogDescription,
  DialogTitle,
} from "@/components/ui/dialog";
import { Input } from "@/components/ui/input";
import { useI18n, type Locale } from "@/i18n";
import { pickFolderDialog } from "@/services/api";
import type { MetadataProgressEvent, MetadataSettings } from "@/types";

interface SettingsModalProps {
  open: boolean;
  onClose: () => void;
  workspacePath: string;
  settings: MetadataSettings;
  scrapeProgress: MetadataProgressEvent | null;
  isScrapingAll: boolean;
  onSaveSettings: (settings: MetadataSettings) => Promise<void>;
  onSwitchWorkspace: (mode: "create" | "load", newPath: string) => Promise<void>;
  onOpenFolder: (path: string) => void;
  onScrapeAllMissing: (
    onlyMissing: boolean,
    overrideSettings?: MetadataSettings
  ) => Promise<void>;
}

export const SettingsModal: React.FC<SettingsModalProps> = ({
  open,
  onClose,
  workspacePath,
  settings,
  scrapeProgress,
  isScrapingAll,
  onSaveSettings,
  onSwitchWorkspace,
  onOpenFolder,
  onScrapeAllMissing,
}) => {
  const [form, setForm] = useState<MetadataSettings>(settings);
  const [saving, setSaving] = useState(false);
  const { locale, setLocale, t } = useI18n();

  useEffect(() => {
    if (open) {
      setForm(settings);
    }
  }, [open, settings]);

  const handleSave = async (e: React.FormEvent) => {
    e.preventDefault();
    setSaving(true);
    try {
      await onSaveSettings(form);
      onClose();
    } finally {
      setSaving(false);
    }
  };

  const handlePickWorkspace = async (mode: "create" | "load") => {
    const picked = await pickFolderDialog(
      mode === "create"
        ? "Escolher pasta para nova biblioteca"
        : "Selecionar biblioteca existente"
    );
    if (!picked) return;
    await onSwitchWorkspace(mode, picked);
    onClose();
  };

  return (
    <Dialog open={open} onOpenChange={(isOpen) => !isOpen && onClose()}>
      <DialogContent className="max-h-[88vh] max-w-2xl overflow-y-auto">
        <DialogTitle>{t("settings.title")}</DialogTitle>
        <DialogDescription>
          Gerencie sua biblioteca portátil, provedores de metadados/capas e feed
          do catálogo de emuladores.
        </DialogDescription>

        <form onSubmit={handleSave} className="mt-5 space-y-6">
          {/* Workspace Section */}
          <section className="rounded-xl border border-zinc-800/90 bg-zinc-900/50 p-4">
            <h3 className="text-sm font-semibold text-white">
              Biblioteca Portátil (Workspace)
            </h3>
            <div className="mt-2 flex items-center gap-2 rounded-lg border border-zinc-800 bg-zinc-950 px-3 py-2 text-xs text-zinc-300">
              <span className="flex-1 truncate" title={workspacePath}>
                {workspacePath}
              </span>
              <Button
                type="button"
                variant="ghost"
                size="sm"
                className="h-7 px-2 text-xs"
                onClick={() => onOpenFolder(workspacePath)}
              >
                <FolderOpen className="h-3.5 w-3.5" />
                Abrir
              </Button>
            </div>
            <div className="mt-3 flex flex-wrap gap-2">
              <Button
                type="button"
                variant="secondary"
                size="sm"
                onClick={() => handlePickWorkspace("load")}
              >
                <SwitchCamera className="h-3.5 w-3.5" />
                Trocar / Carregar Biblioteca
              </Button>
              <Button
                type="button"
                variant="outline"
                size="sm"
                onClick={() => handlePickWorkspace("create")}
              >
                <FolderPlus className="h-3.5 w-3.5" />
                Criar Nova Biblioteca
              </Button>
            </div>
          </section>

          {/* Language / i18n Section */}
          <section className="rounded-xl border border-zinc-800/90 bg-zinc-900/50 p-4">
            <div className="flex flex-wrap items-center justify-between gap-3">
              <div>
                <h3 className="text-sm font-semibold text-white">
                  {t("settings.languageTitle")}
                </h3>
                <p className="mt-1 text-xs text-zinc-400">
                  {t("settings.languageDescription")}
                </p>
              </div>
              <div
                className="inline-flex rounded-lg border border-zinc-700 bg-zinc-950 p-0.5"
                role="group"
                aria-label={t("settings.languageTitle")}
              >
                {(
                  [
                    { id: "pt-BR", label: "Português (BR)" },
                    { id: "en-US", label: "English (US)" },
                  ] as Array<{ id: Locale; label: string }>
                ).map((opt) => (
                  <button
                    key={opt.id}
                    type="button"
                    onClick={() => setLocale(opt.id)}
                    className={`rounded-md px-3 py-1.5 text-xs font-medium transition-colors cursor-pointer ${
                      locale === opt.id
                        ? "bg-violet-600 text-white"
                        : "text-zinc-400 hover:text-zinc-200"
                    }`}
                  >
                    {opt.label}
                  </button>
                ))}
              </div>
            </div>
          </section>

          {/* Game Execution Mode Section */}
          <section className="rounded-xl border border-zinc-800/90 bg-zinc-900/50 p-4">
            <div className="flex items-start justify-between gap-4">
              <div>
                <h3 className="text-sm font-semibold text-white">
                  Abrir jogos dentro do ZeroLauncher (Modo Embutido)
                </h3>
                <p className="mt-1 text-xs leading-relaxed text-zinc-400">
                  Encaixa a janela do emulador diretamente dentro do ZeroLauncher
                  com barra superior de controle, Tela Cheia (<code className="rounded bg-zinc-800 px-1 text-zinc-200">F11</code>) e
                  botão para desacoplar em janela externa a qualquer momento.
                </p>
              </div>
              <label className="relative inline-flex shrink-0 cursor-pointer items-center pt-0.5">
                <input
                  type="checkbox"
                  checked={form.embed_games}
                  onChange={(e) =>
                    setForm({ ...form, embed_games: e.target.checked })
                  }
                  className="peer sr-only"
                />
                <div className="h-6 w-11 rounded-full border border-zinc-700 bg-zinc-800 transition-colors peer-checked:border-violet-500 peer-checked:bg-violet-600 after:absolute after:left-[3px] after:top-[5px] after:h-4 after:w-4 after:rounded-full after:bg-white after:transition-transform peer-checked:after:translate-x-5" />
              </label>
            </div>
          </section>

          {/* Metadata & Covers Section */}
          <section className="rounded-xl border border-zinc-800/90 bg-zinc-900/50 p-4 space-y-4">
            <div className="flex items-center justify-between gap-2">
              <div>
                <h3 className="text-sm font-semibold text-white">
                  Metadados e Capas Automáticas
                </h3>
                <p className="text-xs text-zinc-400">
                  Capas e descrições ficam em cache offline em{" "}
                  <code className="rounded bg-zinc-800 px-1 text-zinc-200">
                    .metadata/
                  </code>
                  .
                </p>
              </div>
              <Button
                type="button"
                variant="secondary"
                size="sm"
                disabled={isScrapingAll}
                onClick={() => onScrapeAllMissing(true, form)}
              >
                {isScrapingAll ? (
                  <Loader2 className="h-3.5 w-3.5 animate-spin" />
                ) : (
                  <Sparkles className="h-3.5 w-3.5 text-violet-400" />
                )}
                Buscar Faltantes
              </Button>
            </div>

            {isScrapingAll && scrapeProgress && (
              <div className="rounded-lg border border-zinc-800 bg-zinc-950 p-2.5 text-xs">
                <div className="mb-1 flex justify-between text-zinc-300">
                  <span className="truncate pr-2">
                    Buscando: {scrapeProgress.game_title}
                  </span>
                  <span className="font-mono text-violet-300">
                    {scrapeProgress.current}/{scrapeProgress.total}
                  </span>
                </div>
                <div className="h-1.5 w-full overflow-hidden rounded-full bg-zinc-800">
                  <div
                    className="h-full rounded-full bg-violet-500 transition-all"
                    style={{
                      width: `${
                        scrapeProgress.total > 0
                          ? (scrapeProgress.current / scrapeProgress.total) * 100
                          : 0
                      }%`,
                    }}
                  />
                </div>
              </div>
            )}

            <div>
              <label className="mb-1 block text-xs font-medium text-zinc-400">
                Provedor Preferencial
              </label>
              <select
                value={form.provider}
                onChange={(e) =>
                  setForm({
                    ...form,
                    provider: e.target.value as MetadataSettings["provider"],
                  })
                }
                className="flex h-9 w-full rounded-lg border border-zinc-800 bg-zinc-950 px-3 text-sm text-zinc-100 focus:border-violet-500 focus:outline-none"
              >
                <option value="auto">
                  Automático (ScreenScraper → RAWG → Libretro Boxart grátis)
                </option>
                <option value="screenscraper">
                  ScreenScraper.fr (Capas + Sinopses em PT-BR)
                </option>
                <option value="rawg">RAWG.io (API Key gratuita)</option>
                <option value="libretro">
                  Libretro Boxart CDN (Apenas capas, sem API Key)
                </option>
              </select>
              {form.provider === "screenscraper" &&
                (!form.screenscraper_dev_id.trim() ||
                  !form.screenscraper_dev_pass.trim()) && (
                  <p className="mt-1.5 text-[11px] text-amber-400">
                    ScreenScraper requer Dev ID e Dev Password. Enquanto estiverem
                    vazios, o ZeroLauncher usará o Libretro Boxart automaticamente
                    para baixar as capas.
                  </p>
                )}
              {form.provider === "rawg" && !form.rawg_api_key.trim() && (
                <p className="mt-1.5 text-[11px] text-amber-400">
                  RAWG requer uma API Key gratuita. Enquanto estiver vazia, o
                  ZeroLauncher usará o Libretro Boxart automaticamente para baixar
                  as capas.
                </p>
              )}
            </div>

            {/* ScreenScraper Credentials */}
            <div className="space-y-2 rounded-lg border border-zinc-800/70 bg-zinc-950/60 p-3">
              <div className="flex items-center gap-1.5 text-xs font-medium text-zinc-300">
                <KeyRound className="h-3.5 w-3.5 text-violet-400" />
                ScreenScraper.fr (opcional — descrições em PT-BR)
              </div>
              <div className="grid grid-cols-2 gap-2">
                <Input
                  placeholder="Dev ID (devid)"
                  value={form.screenscraper_dev_id}
                  onChange={(e) =>
                    setForm({ ...form, screenscraper_dev_id: e.target.value })
                  }
                />
                <Input
                  type="password"
                  placeholder="Dev Password"
                  value={form.screenscraper_dev_pass}
                  onChange={(e) =>
                    setForm({ ...form, screenscraper_dev_pass: e.target.value })
                  }
                />
                <Input
                  placeholder="Usuário (ssid)"
                  value={form.screenscraper_user}
                  onChange={(e) =>
                    setForm({ ...form, screenscraper_user: e.target.value })
                  }
                />
                <Input
                  type="password"
                  placeholder="Senha (sspassword)"
                  value={form.screenscraper_pass}
                  onChange={(e) =>
                    setForm({ ...form, screenscraper_pass: e.target.value })
                  }
                />
              </div>
            </div>

            {/* RAWG API Key */}
            <div>
              <label className="mb-1 block text-xs font-medium text-zinc-400">
                RAWG.io API Key (opcional)
              </label>
              <Input
                type="password"
                placeholder="Sua chave gratuita de api.rawg.io"
                value={form.rawg_api_key}
                onChange={(e) =>
                  setForm({ ...form, rawg_api_key: e.target.value })
                }
              />
            </div>
          </section>

          {/* Catalog & GitHub Rate Limit Prevention */}
          <section className="rounded-xl border border-zinc-800/90 bg-zinc-900/50 p-4 space-y-3">
            <h3 className="text-sm font-semibold text-white">
              Catálogo de Emuladores (Avançado)
            </h3>
            <div>
              <label className="mb-1 block text-xs font-medium text-zinc-400">
                URL remota do catalog.json (opcional — ex: GitHub Action feed)
              </label>
              <Input
                placeholder="https://raw.githubusercontent.com/.../catalog.json"
                value={form.catalog_url}
                onChange={(e) =>
                  setForm({ ...form, catalog_url: e.target.value })
                }
              />
            </div>
            <div>
              <label className="mb-1 block text-xs font-medium text-zinc-400">
                GitHub Personal Access Token (opcional — evita rate limit da API)
              </label>
              <Input
                type="password"
                placeholder="ghp_..."
                value={form.github_token}
                onChange={(e) =>
                  setForm({ ...form, github_token: e.target.value })
                }
              />
            </div>
          </section>

          <div className="flex items-center justify-end gap-2 pt-2">
            <Button type="button" variant="ghost" onClick={onClose}>
              Cancelar
            </Button>
            <Button type="submit" disabled={saving}>
              {saving ? (
                <Loader2 className="h-4 w-4 animate-spin" />
              ) : (
                <Save className="h-4 w-4" />
              )}
              Salvar Configurações
            </Button>
          </div>
        </form>
      </DialogContent>
    </Dialog>
  );
};
