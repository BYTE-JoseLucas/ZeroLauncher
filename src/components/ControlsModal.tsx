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
import {
  ControllerVisualizer,
  type VisualControllerKind,
} from "@/components/ControllerVisualizer";
import { api } from "@/services/api";
import { cn } from "@/lib/utils";
import {
  DEFAULT_KEYBOARD_BINDINGS,
  type ConnectedController,
  type ControllerConfig,
  type ControllerLiveState,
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
  { key: "b", label: "Confirmar / B (✕)" },
  { key: "a", label: "Ação / A (○)" },
  { key: "y", label: "Ataque / Y (□)" },
  { key: "x", label: "Especial / X (△)" },
  { key: "l", label: "L / L1" },
  { key: "r", label: "R / R1" },
  { key: "start", label: "Start / Options" },
  { key: "select", label: "Select / Share" },
];

const CONTROLLER_TABS: Array<{ id: VisualControllerKind; label: string }> = [
  { id: "ps5", label: "PS5 DualSense" },
  { id: "ps4", label: "PS4 DualShock" },
  { id: "xbox", label: "Xbox" },
  { id: "switch", label: "Nintendo Switch" },
  { id: "keyboard", label: "Teclado & Mouse" },
];

const EMPTY_LIVE_STATE: ControllerLiveState = {
  connected: false,
  index: 0,
  controller_type: "generic",
  pressed: [],
  left_x: 0,
  left_y: 0,
  right_x: 0,
  right_y: 0,
  l2_value: 0,
  r2_value: 0,
};

const STANDARD_INDEX_TO_CANONICAL: Record<number, string> = {
  0: "south",
  1: "east",
  2: "west",
  3: "north",
  4: "l1",
  5: "r1",
  6: "l2",
  7: "r2",
  8: "select",
  9: "start",
  10: "l3",
  11: "r3",
  12: "dpad_up",
  13: "dpad_down",
  14: "dpad_left",
  15: "dpad_right",
  16: "home",
  17: "touchpad",
};

function readWebStandardGamepad(): ControllerLiveState | null {
  const pads = navigator.getGamepads ? navigator.getGamepads() : [];
  const pad = pads.find((p) => p && p.connected && p.mapping === "standard");
  if (!pad) return null;

  const pressed: string[] = [];
  pad.buttons.forEach((btn, idx) => {
    const canon = STANDARD_INDEX_TO_CANONICAL[idx];
    if (canon && (btn.pressed || btn.value > 0.35)) {
      pressed.push(canon);
    }
  });

  const dz = (v: number | undefined) => {
    const n = v ?? 0;
    return Math.abs(n) < 0.08 ? 0 : Math.max(-1, Math.min(1, n));
  };

  return {
    connected: true,
    index: pad.index,
    controller_type: "standard",
    pressed,
    left_x: dz(pad.axes[0]),
    left_y: dz(pad.axes[1]),
    right_x: dz(pad.axes[2]),
    right_y: dz(pad.axes[3]),
    l2_value: pad.buttons[6]?.value ?? 0,
    r2_value: pad.buttons[7]?.value ?? 0,
  };
}

export const ControlsModal: React.FC<ControlsModalProps> = ({
  open,
  onClose,
  config,
  onSaveAndApply,
}) => {
  const [form, setForm] = useState<ControllerConfig>(config);
  const [controllers, setControllers] = useState<ConnectedController[]>([]);
  const [activeVisual, setActiveVisual] = useState<VisualControllerKind>("ps5");
  const [liveState, setLiveState] = useState<ControllerLiveState>(EMPTY_LIVE_STATE);
  const [pressedKeys, setPressedKeys] = useState<Set<string>>(() => new Set());
  const [pressedMouseButtons, setPressedMouseButtons] = useState<Set<number>>(
    () => new Set()
  );
  const [detecting, setDetecting] = useState(false);
  const [saving, setSaving] = useState(false);

  const refreshControllers = useCallback(async (autoPickVisual = false) => {
    setDetecting(true);
    try {
      const list = await api.listConnectedControllers();
      setControllers(list);
      if (autoPickVisual) {
        if (config.input_mode === "keyboard") {
          setActiveVisual("keyboard");
        } else if (list.length > 0) {
          const ct = list[0].controller_type;
          if (ct === "ps5" || ct === "ps4" || ct === "xbox" || ct === "switch") {
            setActiveVisual(ct);
          } else {
            setActiveVisual("xbox");
          }
        } else if (config.preferred_controller !== "auto") {
          setActiveVisual(config.preferred_controller);
        } else {
          setActiveVisual("ps5");
        }
      }
    } catch {
      setControllers([]);
    } finally {
      setDetecting(false);
    }
  }, [config.input_mode, config.preferred_controller]);

  useEffect(() => {
    if (open) {
      setForm(config);
      void refreshControllers(true);
    } else {
      setLiveState(EMPTY_LIVE_STATE);
      setPressedKeys(new Set());
      setPressedMouseButtons(new Set());
    }
  }, [open, config, refreshControllers]);

  // Hybrid real-time controller polling (Web Standard Gamepad API + Rust WinMM fallback)
  useEffect(() => {
    if (!open || activeVisual === "keyboard") return;
    let cancelled = false;
    let timerId = 0;

    const poll = async () => {
      if (cancelled) return;
      // Prefer Rust WinMM polling for immediate Bluetooth DualSense/DualShock/Switch response,
      // and merge with Web Gamepad API when available for ultra-smooth analog triggers.
      const webState = readWebStandardGamepad();
      try {
        const winState = await api.pollControllerState(form.joystick_index);
        if (cancelled) return;
        if (winState.connected) {
          const mergedPressed = Array.from(
            new Set([...winState.pressed, ...(webState?.pressed ?? [])])
          );
          setLiveState({
            ...winState,
            pressed: mergedPressed,
            l2_value: Math.max(winState.l2_value, webState?.l2_value ?? 0),
            r2_value: Math.max(winState.r2_value, webState?.r2_value ?? 0),
            left_x: Math.abs(winState.left_x) > Math.abs(webState?.left_x ?? 0)
              ? winState.left_x
              : (webState?.left_x ?? 0),
            left_y: Math.abs(winState.left_y) > Math.abs(webState?.left_y ?? 0)
              ? winState.left_y
              : (webState?.left_y ?? 0),
            right_x: Math.abs(winState.right_x) > Math.abs(webState?.right_x ?? 0)
              ? winState.right_x
              : (webState?.right_x ?? 0),
            right_y: Math.abs(winState.right_y) > Math.abs(webState?.right_y ?? 0)
              ? winState.right_y
              : (webState?.right_y ?? 0),
          });
        } else if (webState) {
          setLiveState(webState);
        } else {
          setLiveState(EMPTY_LIVE_STATE);
        }
      } catch {
        if (!cancelled) {
          setLiveState(webState ?? EMPTY_LIVE_STATE);
        }
      }

      if (!cancelled) {
        timerId = window.setTimeout(poll, 32);
      }
    };

    void poll();
    return () => {
      cancelled = true;
      window.clearTimeout(timerId);
    };
  }, [open, activeVisual, form.joystick_index]);

  // Live Keyboard & Mouse listeners when viewing the Keyboard & Mouse diagram
  useEffect(() => {
    if (!open || activeVisual !== "keyboard") return;

    const onKeyDown = (e: KeyboardEvent) => {
      if (document.activeElement?.tagName === "INPUT") return;
      setPressedKeys((prev) => {
        const next = new Set(prev);
        next.add(e.key);
        return next;
      });
    };
    const onKeyUp = (e: KeyboardEvent) => {
      setPressedKeys((prev) => {
        const next = new Set(prev);
        next.delete(e.key);
        return next;
      });
    };
    const onMouseDown = (e: MouseEvent) => {
      setPressedMouseButtons((prev) => {
        const next = new Set(prev);
        next.add(e.button);
        return next;
      });
    };
    const onMouseUp = (e: MouseEvent) => {
      setPressedMouseButtons((prev) => {
        const next = new Set(prev);
        next.delete(e.button);
        return next;
      });
    };

    window.addEventListener("keydown", onKeyDown);
    window.addEventListener("keyup", onKeyUp);
    window.addEventListener("mousedown", onMouseDown);
    window.addEventListener("mouseup", onMouseUp);
    return () => {
      window.removeEventListener("keydown", onKeyDown);
      window.removeEventListener("keyup", onKeyUp);
      window.removeEventListener("mousedown", onMouseDown);
      window.removeEventListener("mouseup", onMouseUp);
    };
  }, [open, activeVisual]);

  const handleSelectVisualTab = (tabId: VisualControllerKind) => {
    setActiveVisual(tabId);
    if (tabId === "keyboard") {
      setForm((prev) => ({ ...prev, input_mode: "keyboard" }));
    } else {
      setForm((prev) => ({
        ...prev,
        input_mode: prev.input_mode === "keyboard" ? "auto" : prev.input_mode,
        preferred_controller: tabId,
      }));
    }
  };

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

  const connectedTypes = new Set(controllers.map((c) => c.controller_type));

  return (
    <Dialog open={open} onOpenChange={(isOpen) => !isOpen && onClose()}>
      <DialogContent className="max-h-[90vh] max-w-3xl overflow-y-auto">
        <DialogTitle className="flex items-center gap-2">
          <Gamepad2 className="h-5 w-5 text-violet-400" />
          Controles Interativos (PS5, PS4, Xbox, Switch, Teclado & Mouse)
        </DialogTitle>
        <DialogDescription>
          Escolha o controle abaixo e pressione botões físicos para ver o desenho responder
          em tempo real.
        </DialogDescription>

        <form onSubmit={handleSubmit} className="mt-4 space-y-5">
          {/* Interactive Controller Selector + Live Diagram */}
          <section className="rounded-xl border border-zinc-800/90 bg-zinc-900/60 p-4 space-y-4">
            <div className="flex flex-wrap items-center justify-between gap-2">
              <div className="flex flex-wrap items-center gap-1.5">
                {CONTROLLER_TABS.map((tab) => {
                  const selected = activeVisual === tab.id;
                  const isConnected =
                    tab.id === "keyboard" || connectedTypes.has(tab.id);
                  return (
                    <button
                      key={tab.id}
                      type="button"
                      onClick={() => handleSelectVisualTab(tab.id)}
                      className={cn(
                        "inline-flex items-center gap-1.5 rounded-lg border px-2.5 py-1.5 text-xs font-medium transition-all cursor-pointer",
                        selected
                          ? "border-violet-500/70 bg-violet-600/25 text-white shadow-sm"
                          : "border-zinc-800 bg-zinc-950/70 text-zinc-400 hover:border-zinc-700 hover:text-zinc-100"
                      )}
                    >
                      {isConnected && tab.id !== "keyboard" && (
                        <span
                          className="h-2 w-2 rounded-full bg-emerald-400 shadow-[0_0_6px_rgba(52,211,153,0.85)]"
                          title="Conectado agora"
                        />
                      )}
                      <span>{tab.label}</span>
                    </button>
                  );
                })}
              </div>

              <Button
                type="button"
                variant="secondary"
                size="sm"
                onClick={() => refreshControllers(false)}
                disabled={detecting}
                className="h-8 text-xs"
              >
                <RefreshCw className={`h-3.5 w-3.5 ${detecting ? "animate-spin" : ""}`} />
                Detectar
              </Button>
            </div>

            {/* Live SVG Visualizer */}
            <div className="rounded-xl border border-zinc-800/80 bg-gradient-to-b from-zinc-950 via-zinc-950/90 to-zinc-900/70 px-3 py-4">
              <ControllerVisualizer
                kind={activeVisual}
                liveState={liveState}
                keyboardBindings={form.keyboard}
                pressedKeys={pressedKeys}
                pressedMouseButtons={pressedMouseButtons}
                snesDirection={form.snes_direction}
              />
            </div>

            {/* Connected Hardware Summary */}
            {controllers.length > 0 ? (
              <div className="flex flex-wrap items-center gap-2 text-xs">
                {controllers.map((ctrl) => (
                  <div
                    key={ctrl.index}
                    className="inline-flex items-center gap-2 rounded-lg border border-emerald-500/25 bg-emerald-950/20 px-2.5 py-1 text-emerald-300"
                  >
                    <CheckCircle2 className="h-3.5 w-3.5 text-emerald-400" />
                    <span className="font-medium">{ctrl.display_name}</span>
                    <span className="font-mono text-[10px] text-emerald-400/80">
                      J{ctrl.index} • {ctrl.num_buttons} btns
                    </span>
                  </div>
                ))}
              </div>
            ) : (
              <div className="text-[11px] text-zinc-500">
                Nenhum controle físico detectado via USB/Bluetooth neste momento (teclado e
                mouse prontos para uso).
              </div>
            )}
          </section>

          {/* Input Mode & Emulator Profile */}
          <section className="rounded-xl border border-zinc-800/90 bg-zinc-900/50 p-4 space-y-4">
            <h3 className="text-sm font-semibold text-white">
              Configuração dos Emuladores
            </h3>

            <div className="grid grid-cols-1 gap-3 sm:grid-cols-2">
              <div>
                <label className="mb-1 block text-xs font-medium text-zinc-400">
                  Dispositivo Principal
                </label>
                <select
                  value={form.input_mode}
                  onChange={(e) => {
                    const nextMode = e.target.value as ControllerConfig["input_mode"];
                    setForm({ ...form, input_mode: nextMode });
                    if (nextMode === "keyboard") setActiveVisual("keyboard");
                  }}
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
                  onChange={(e) => {
                    const nextPref =
                      e.target.value as ControllerConfig["preferred_controller"];
                    setForm({ ...form, preferred_controller: nextPref });
                    if (nextPref !== "auto") setActiveVisual(nextPref);
                  }}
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
                  D-Pad/Analógico navega os jogos • ✕/A abre ou inicia • ○/B volta • L1/R1 troca console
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
