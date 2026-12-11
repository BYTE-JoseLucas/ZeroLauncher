import React, { useCallback, useEffect, useState } from "react";
import {
  CheckCircle2,
  Gamepad2,
  Keyboard,
  Loader2,
  RefreshCw,
  RotateCcw,
  Save,
} from "lucide-react";
import { Button } from "@/components/ui/button";
import {
  Dialog,
  DialogContent,
  DialogDescription,
  DialogTitle,
} from "@/components/ui/dialog";
import { Input } from "@/components/ui/input";
import { api } from "@/services/api";
import {
  DEFAULT_KEYBOARD_BINDINGS,
  type ConnectedController,
  type ControllerConfig,
  type KeyboardBindings,
} from "@/types";

interface ControlsModalProps {
  open: boolean;
  onClose: () => void;
  workspacePath: string;
  config: ControllerConfig;
  onSaveAndApply: (config: ControllerConfig) => Promise<void>;
}

const KEY_FIELDS: Array<{ key: keyof KeyboardBindings; label: string }> = [
  { key: "up", label: "Cima" },
  { key: "down", label: "Baixo" },
  { key: "left", label: "Esquerda" },
  { key: "right", label: "Direita" },
  { key: "b", label: "Confirmar / B (Cross)" },
  { key: "a", label: "Ação / A (Circle)" },
  { key: "y", label: "Ataque / Y (Square)" },
  { key: "x", label: "Especial / X (Triangle)" },
  { key: "l", label: "L / L1" },
  { key: "r", label: "R / R1" },
  { key: "start", label: "Start / Options" },
  { key: "select", label: "Select / Share" },
];

const CONTROLLER_BADGE: Record<string, string> = {
  ps5: "border-blue-500/40 bg-blue-500/15 text-blue-300",
  ps4: "border-indigo-500/40 bg-indigo-500/15 text-indigo-300",
  xbox: "border-emerald-500/40 bg-emerald-500/15 text-emerald-300",
  switch: "border-red-500/40 bg-red-500/15 text-red-300",
  generic: "border-zinc-700 bg-zinc-800 text-zinc-300",
};

const STANDARD_BTN_LABELS = [
  "A / Cross",
  "B / Circle",
  "X / Square",
  "Y / Triangle",
  "L1 / LB",
  "R1 / RB",
  "L2 / LT",
  "R2 / RT",
  "Select / Create",
  "Start / Options",
  "L3",
  "R3",
  "D-Pad ↑",
  "D-Pad ↓",
  "D-Pad ←",
  "D-Pad →",
  "PS / Home",
];

export const ControlsModal: React.FC<ControlsModalProps> = ({
  open,
  onClose,
  config,
  onSaveAndApply,
}) => {
  const [form, setForm] = useState<ControllerConfig>(config);
  const [controllers, setControllers] = useState<ConnectedController[]>([]);
  const [detecting, setDetecting] = useState(false);
  const [saving, setSaving] = useState(false);
  const [livePressed, setLivePressed] = useState<string[]>([]);

  const refreshControllers = useCallback(async () => {
    setDetecting(true);
    try {
      const list = await api.listConnectedControllers();
      setControllers(list);
    } catch {
      setControllers([]);
    } finally {
      setDetecting(false);
    }
  }, []);

  useEffect(() => {
    if (open) {
      setForm(config);
      void refreshControllers();
    }
  }, [open, config, refreshControllers]);

  // Live Web Gamepad API tester while modal is open
  useEffect(() => {
    if (!open) return;
    let raf = 0;
    const poll = () => {
      const pads = navigator.getGamepads ? navigator.getGamepads() : [];
      const active: string[] = [];
      for (const pad of pads) {
        if (!pad) continue;
        pad.buttons.forEach((btn, idx) => {
          if (btn.pressed) {
            active.push(STANDARD_BTN_LABELS[idx] ?? `Btn ${idx}`);
          }
        });
        if (pad.axes.length >= 2) {
          if (pad.axes[0] < -0.5) active.push("Analógico ←");
          if (pad.axes[0] > 0.5) active.push("Analógico →");
          if (pad.axes[1] < -0.5) active.push("Analógico ↑");
          if (pad.axes[1] > 0.5) active.push("Analógico ↓");
        }
      }
      setLivePressed((prev) => {
        const nextKey = active.join("|");
        return prev.join("|") === nextKey ? prev : active;
      });
      raf = window.requestAnimationFrame(poll);
    };
    raf = window.requestAnimationFrame(poll);
    return () => window.cancelAnimationFrame(raf);
  }, [open]);

  const handleSubmit = async (e: React.FormEvent) => {
    e.preventDefault();
    setSaving(true);
    try {
      await onSaveAndApply(form);
      onClose();
    } finally {
      setSaving(false);
    }
  };

  return (
    <Dialog open={open} onOpenChange={(isOpen) => !isOpen && onClose()}>
      <DialogContent className="max-h-[88vh] max-w-2xl overflow-y-auto">
        <DialogTitle className="flex items-center gap-2">
          <Gamepad2 className="h-5 w-5 text-violet-400" />
          Controles (PS5, PS4, Xbox, Switch, Teclado e Mouse)
        </DialogTitle>
        <DialogDescription>
          Detecte controles Bluetooth/USB automaticamente e aplique o mapeamento
          correto em todos os emuladores instalados.
        </DialogDescription>

        <form onSubmit={handleSubmit} className="mt-5 space-y-5">
          {/* Detected Hardware Section */}
          <section className="rounded-xl border border-zinc-800/90 bg-zinc-900/50 p-4 space-y-3">
            <div className="flex items-center justify-between gap-2">
              <div>
                <h3 className="text-sm font-semibold text-white">
                  Controles Detectados no Windows
                </h3>
                <p className="text-xs text-zinc-400">
                  Conecte seu controle PS5, PS4, Xbox ou Switch via USB ou Bluetooth.
                </p>
              </div>
              <Button
                type="button"
                variant="secondary"
                size="sm"
                onClick={refreshControllers}
                disabled={detecting}
              >
                <RefreshCw className={`h-3.5 w-3.5 ${detecting ? "animate-spin" : ""}`} />
                Detectar
              </Button>
            </div>

            {controllers.length === 0 ? (
              <div className="rounded-lg border border-dashed border-zinc-800 bg-zinc-950/60 px-3 py-3 text-xs text-zinc-400">
                Nenhum controle detectado no momento. No modo Automático, o teclado e
                mouse serão usados automaticamente.
              </div>
            ) : (
              <div className="space-y-2">
                {controllers.map((ctrl) => (
                  <div
                    key={ctrl.index}
                    className="flex flex-wrap items-center justify-between gap-2 rounded-lg border border-zinc-800 bg-zinc-950 px-3 py-2 text-xs"
                  >
                    <div className="flex items-center gap-2">
                      <CheckCircle2 className="h-4 w-4 text-emerald-400" />
                      <span className="font-medium text-zinc-100">
                        {ctrl.display_name}
                      </span>
                      <span
                        className={`rounded border px-1.5 py-0.5 text-[10px] font-semibold uppercase ${
                          CONTROLLER_BADGE[ctrl.controller_type] ?? CONTROLLER_BADGE.generic
                        }`}
                      >
                        {ctrl.controller_type}
                      </span>
                    </div>
                    <span className="font-mono text-[11px] text-zinc-500">
                      Slot J{ctrl.index} • {ctrl.num_buttons} botões • VID:{" "}
                      {ctrl.vendor_id.toString(16).toUpperCase().padStart(4, "0")}
                    </span>
                  </div>
                ))}
              </div>
            )}

            {/* Live tester indicator */}
            <div className="flex flex-wrap items-center gap-2 rounded-lg border border-zinc-800/70 bg-zinc-950/70 px-3 py-2 text-[11px] text-zinc-400">
              <span className="font-medium text-zinc-300">Teste ao vivo:</span>
              {livePressed.length > 0 ? (
                livePressed.map((label) => (
                  <span
                    key={label}
                    className="rounded bg-violet-600/30 px-2 py-0.5 font-semibold text-violet-200 border border-violet-500/40"
                  >
                    {label}
                  </span>
                ))
              ) : (
                <span>Pressione qualquer botão ou analógico do controle para testar</span>
              )}
            </div>
          </section>

          {/* Input Mode & Emulator Profile */}
          <section className="rounded-xl border border-zinc-800/90 bg-zinc-900/50 p-4 space-y-4">
            <h3 className="text-sm font-semibold text-white">
              Perfil de Entrada nos Emuladores
            </h3>

            <div className="grid grid-cols-1 gap-3 sm:grid-cols-2">
              <div>
                <label className="mb-1 block text-xs font-medium text-zinc-400">
                  Dispositivo Principal
                </label>
                <select
                  value={form.input_mode}
                  onChange={(e) =>
                    setForm({
                      ...form,
                      input_mode: e.target.value as ControllerConfig["input_mode"],
                    })
                  }
                  className="flex h-9 w-full rounded-lg border border-zinc-800 bg-zinc-950 px-3 text-xs text-zinc-100 focus:border-violet-500 focus:outline-none"
                >
                  <option value="auto">
                    Automático (Controle se conectado → Teclado)
                  </option>
                  <option value="gamepad">Forçar Controle (PS5 / PS4 / Xbox / Switch)</option>
                  <option value="keyboard">Teclado e Mouse</option>
                </select>
              </div>

              <div>
                <label className="mb-1 block text-xs font-medium text-zinc-400">
                  Layout do Controle (SNES / Snes9x)
                </label>
                <select
                  value={form.preferred_controller}
                  onChange={(e) =>
                    setForm({
                      ...form,
                      preferred_controller:
                        e.target.value as ControllerConfig["preferred_controller"],
                    })
                  }
                  className="flex h-9 w-full rounded-lg border border-zinc-800 bg-zinc-950 px-3 text-xs text-zinc-100 focus:border-violet-500 focus:outline-none"
                >
                  <option value="auto">Detectar automaticamente (Recomendado)</option>
                  <option value="ps5">PlayStation 5 (DualSense)</option>
                  <option value="ps4">PlayStation 4 (DualShock 4)</option>
                  <option value="xbox">Xbox (360 / One / Series)</option>
                  <option value="switch">Nintendo Switch (Pro / Joy-Con)</option>
                </select>
              </div>

              <div>
                <label className="mb-1 block text-xs font-medium text-zinc-400">
                  Direcional no SNES (Snes9x)
                </label>
                <select
                  value={form.snes_direction}
                  onChange={(e) =>
                    setForm({
                      ...form,
                      snes_direction: e.target.value as ControllerConfig["snes_direction"],
                    })
                  }
                  className="flex h-9 w-full rounded-lg border border-zinc-800 bg-zinc-950 px-3 text-xs text-zinc-100 focus:border-violet-500 focus:outline-none"
                >
                  <option value="dpad">D-Pad (Setas direcionais)</option>
                  <option value="analog">Analógico Esquerdo</option>
                </select>
              </div>

              <div>
                <label className="mb-1 block text-xs font-medium text-zinc-400">
                  Slot do Controle (se houver mais de 1)
                </label>
                <select
                  value={form.joystick_index === null ? "auto" : String(form.joystick_index)}
                  onChange={(e) =>
                    setForm({
                      ...form,
                      joystick_index:
                        e.target.value === "auto" ? null : Number(e.target.value),
                    })
                  }
                  className="flex h-9 w-full rounded-lg border border-zinc-800 bg-zinc-950 px-3 text-xs text-zinc-100 focus:border-violet-500 focus:outline-none"
                >
                  <option value="auto">Primeiro controle conectado (Automático)</option>
                  {[0, 1, 2, 3].map((i) => (
                    <option key={i} value={String(i)}>
                      Slot J{i}
                    </option>
                  ))}
                </select>
              </div>
            </div>

            <div className="flex items-center justify-between gap-4 rounded-lg border border-zinc-800/70 bg-zinc-950/60 px-3 py-2.5">
              <div>
                <div className="text-xs font-medium text-zinc-200">
                  Navegar pela interface do ZeroLauncher com o controle
                </div>
                <div className="text-[11px] text-zinc-500">
                  D-Pad/Analógico navega os jogos • X/A abre ou inicia • O/B volta • L1/R1 troca console
                </div>
              </div>
              <label className="relative inline-flex shrink-0 cursor-pointer items-center">
                <input
                  type="checkbox"
                  checked={form.enable_ui_gamepad}
                  onChange={(e) =>
                    setForm({ ...form, enable_ui_gamepad: e.target.checked })
                  }
                  className="peer sr-only"
                />
                <div className="h-5 w-9 rounded-full border border-zinc-700 bg-zinc-800 transition-colors peer-checked:border-violet-500 peer-checked:bg-violet-600 after:absolute after:left-[2px] after:top-[2px] after:h-4 after:w-4 after:rounded-full after:bg-white after:transition-transform peer-checked:after:translate-x-4" />
              </label>
            </div>

            <p className="text-[11px] leading-relaxed text-zinc-400">
              <strong>PS1 (DuckStation)</strong>, <strong>PS2 (PCSX2)</strong>,{" "}
              <strong>GameCube (Dolphin)</strong> e <strong>Switch (Ryujinx)</strong> usam
              SDL2 nativo com suporte direto a PS5 DualSense, PS4, Xbox e Switch Pro via
              USB ou Bluetooth. No <strong>SNES (Snes9x)</strong>, o ZeroLauncher ativa{" "}
              <code className="rounded bg-zinc-800 px-1 text-zinc-200">
                Input:Background = ON
              </code>{" "}
              e grava automaticamente o mapeamento do seu controle.
            </p>
          </section>

          {/* Keyboard Bindings Section */}
          <section className="rounded-xl border border-zinc-800/90 bg-zinc-900/50 p-4 space-y-3">
            <div className="flex items-center justify-between">
              <h3 className="flex items-center gap-1.5 text-sm font-semibold text-white">
                <Keyboard className="h-4 w-4 text-violet-400" />
                Mapeamento do Teclado (Fallback / Modo Teclado)
              </h3>
              <Button
                type="button"
                variant="ghost"
                size="sm"
                className="h-7 px-2 text-xs"
                onClick={() =>
                  setForm({ ...form, keyboard: { ...DEFAULT_KEYBOARD_BINDINGS } })
                }
              >
                <RotateCcw className="h-3 w-3" />
                Padrão
              </Button>
            </div>
            <div className="grid grid-cols-2 gap-2 sm:grid-cols-3">
              {KEY_FIELDS.map(({ key, label }) => (
                <div key={key}>
                  <label className="mb-0.5 block text-[11px] text-zinc-400">
                    {label}
                  </label>
                  <Input
                    value={form.keyboard[key]}
                    onChange={(e) =>
                      setForm({
                        ...form,
                        keyboard: { ...form.keyboard, [key]: e.target.value },
                      })
                    }
                    className="h-8 text-xs font-mono"
                  />
                </div>
              ))}
            </div>
          </section>

          <div className="flex items-center justify-end gap-2 pt-1">
            <Button type="button" variant="ghost" onClick={onClose}>
              Cancelar
            </Button>
            <Button type="submit" disabled={saving}>
              {saving ? (
                <Loader2 className="h-4 w-4 animate-spin" />
              ) : (
                <Save className="h-4 w-4" />
              )}
              Salvar e Aplicar nos Emuladores
            </Button>
          </div>
        </form>
      </DialogContent>
    </Dialog>
  );
};
