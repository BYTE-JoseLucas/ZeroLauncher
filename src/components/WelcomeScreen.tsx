import React, { useState } from "react";
import {
  AlertTriangle,
  FolderOpen,
  FolderPlus,
  HardDrive,
  Loader2,
  ShieldCheck,
  Sparkles,
} from "lucide-react";
import appLogo from "@/assets/logo.webp";
import { pickFolderDialog } from "@/services/api";

interface WelcomeScreenProps {
  previousError?: string | null;
  previousPath?: string | null;
  onCreateLibrary: (path: string) => Promise<void>;
  onLoadLibrary: (path: string) => Promise<void>;
}

export const WelcomeScreen: React.FC<WelcomeScreenProps> = ({
  previousError,
  previousPath,
  onCreateLibrary,
  onLoadLibrary,
}) => {
  const [busyMode, setBusyMode] = useState<"create" | "load" | null>(null);
  const [localError, setLocalError] = useState<string | null>(null);

  const handleCreate = async () => {
    setLocalError(null);
    try {
      const folder = await pickFolderDialog(
        "Escolha a pasta raiz para criar sua nova Biblioteca ZeroLauncher"
      );
      if (!folder) return;
      setBusyMode("create");
      await onCreateLibrary(folder);
    } catch (err) {
      setLocalError(String(err));
    } finally {
      setBusyMode(null);
    }
  };

  const handleLoad = async () => {
    setLocalError(null);
    try {
      const folder = await pickFolderDialog(
        "Selecione uma Biblioteca ZeroLauncher existente (backup / pendrive)"
      );
      if (!folder) return;
      setBusyMode("load");
      await onLoadLibrary(folder);
    } catch (err) {
      setLocalError(String(err));
    } finally {
      setBusyMode(null);
    }
  };

  const errorText = localError || previousError;

  return (
    <div className="relative flex h-screen w-screen flex-col items-center justify-center overflow-hidden bg-zinc-950 px-6">
      {/* Subtle ambient background glow */}
      <div className="pointer-events-none absolute -top-48 left-1/2 h-96 w-[44rem] -translate-x-1/2 rounded-full bg-violet-600/15 blur-3xl" />
      <div className="pointer-events-none absolute -bottom-48 right-1/4 h-80 w-96 rounded-full bg-indigo-500/10 blur-3xl" />

      <div className="relative z-10 w-full max-w-2xl">
        {/* Header / Brand */}
        <div className="mb-8 flex flex-col items-center text-center">
          <img
            src={appLogo}
            alt="ZeroLauncher"
            className="mb-5 h-20 w-20 rounded-2xl shadow-xl shadow-[#6d5dfc]/30 ring-1 ring-white/10"
          />
          <h1 className="text-3xl font-bold tracking-tight text-white">
            ZeroLauncher
          </h1>
          <p className="mt-1 text-xs font-medium tracking-wide text-[#8b92a8]">
            All your emulators. One clean hub.
          </p>
          <p className="mt-2.5 max-w-lg text-sm leading-relaxed text-zinc-400">
            Sua biblioteca de emuladores 100% portátil. Jogos, saves, capas e
            emuladores organizados em uma única pasta — pronta para backup ou
            sincronização.
          </p>
        </div>

        {/* Warning banner if previous library moved */}
        {errorText && (
          <div className="mb-6 flex items-start gap-3 rounded-xl border border-amber-500/30 bg-amber-500/10 px-4 py-3 text-sm text-amber-200">
            <AlertTriangle className="mt-0.5 h-4 w-4 shrink-0 text-amber-400" />
            <div>
              <p className="font-medium">{errorText}</p>
              {previousPath && (
                <p className="mt-0.5 break-all text-xs text-amber-300/75">
                  Caminho anterior: {previousPath}
                </p>
              )}
            </div>
          </div>
        )}

        {/* Two primary workspace actions */}
        <div className="grid grid-cols-1 gap-4 sm:grid-cols-2">
          <button
            type="button"
            disabled={busyMode !== null}
            onClick={handleCreate}
            className="group flex flex-col items-start rounded-2xl border border-zinc-800 bg-zinc-900/70 p-6 text-left transition-all duration-200 hover:border-violet-500/60 hover:bg-zinc-900 hover:shadow-xl hover:shadow-violet-950/30 disabled:opacity-60 cursor-pointer"
          >
            <div className="mb-4 flex h-11 w-11 items-center justify-center rounded-xl border border-violet-500/30 bg-violet-500/15 text-violet-300 transition-transform duration-200 group-hover:scale-105">
              {busyMode === "create" ? (
                <Loader2 className="h-5 w-5 animate-spin" />
              ) : (
                <FolderPlus className="h-5 w-5" />
              )}
            </div>
            <h2 className="text-base font-semibold text-white">
              Criar Nova Biblioteca
            </h2>
            <p className="mt-1.5 text-xs leading-relaxed text-zinc-400">
              Escolha uma pasta raiz limpa. Criaremos apenas a estrutura base
              (.emulators e .metadata); as pastas de cada console surgem sob
              demanda.
            </p>
          </button>

          <button
            type="button"
            disabled={busyMode !== null}
            onClick={handleLoad}
            className="group flex flex-col items-start rounded-2xl border border-zinc-800 bg-zinc-900/70 p-6 text-left transition-all duration-200 hover:border-sky-500/60 hover:bg-zinc-900 hover:shadow-xl hover:shadow-sky-950/30 disabled:opacity-60 cursor-pointer"
          >
            <div className="mb-4 flex h-11 w-11 items-center justify-center rounded-xl border border-sky-500/30 bg-sky-500/15 text-sky-300 transition-transform duration-200 group-hover:scale-105">
              {busyMode === "load" ? (
                <Loader2 className="h-5 w-5 animate-spin" />
              ) : (
                <FolderOpen className="h-5 w-5" />
              )}
            </div>
            <h2 className="text-base font-semibold text-white">
              Carregar Biblioteca Existente
            </h2>
            <p className="mt-1.5 text-xs leading-relaxed text-zinc-400">
              Aponte para uma biblioteca anterior (backup, HD externo ou
              pendrive). Emuladores, jogos, capas e saves são reconhecidos
              automaticamente.
            </p>
          </button>
        </div>

        {/* Minimal feature highlights */}
        <div className="mt-7 grid grid-cols-3 gap-3 rounded-xl border border-zinc-800/70 bg-zinc-900/40 p-4 text-xs text-zinc-400">
          <div className="flex items-center gap-2.5">
            <HardDrive className="h-4 w-4 shrink-0 text-violet-400" />
            <span>Saves redirecionados automaticamente</span>
          </div>
          <div className="flex items-center gap-2.5">
            <Sparkles className="h-4 w-4 shrink-0 text-violet-400" />
            <span>Emuladores oficiais em 1 clique</span>
          </div>
          <div className="flex items-center gap-2.5">
            <ShieldCheck className="h-4 w-4 shrink-0 text-violet-400" />
            <span>Capas e cache 100% offline</span>
          </div>
        </div>
      </div>
    </div>
  );
};
