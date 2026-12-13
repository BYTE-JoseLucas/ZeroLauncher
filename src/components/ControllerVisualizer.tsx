import React, { useState } from "react";
import ps5Img from "@/assets/controllers/ps5.webp";
import ps4Img from "@/assets/controllers/ps4.webp";
import xboxImg from "@/assets/controllers/xbox.webp";
import switchImg from "@/assets/controllers/switch.webp";
import type { ControllerLiveState, KeyboardBindings } from "@/types";

export type VisualControllerKind = "ps5" | "ps4" | "xbox" | "switch" | "keyboard";

interface ControllerVisualizerProps {
  kind: VisualControllerKind;
  liveState: ControllerLiveState;
  keyboardBindings: KeyboardBindings;
  pressedKeys: Set<string>;
  pressedMouseButtons: Set<number>;
  snesDirection: "dpad" | "analog";
}

interface CircleSpot {
  id: string;
  shape: "circle";
  cx: number; // 0..100 (% of width)
  cy: number; // 0..100 (% of height)
  r: number;  // % of width
  color: string;
}

interface RectSpot {
  id: string;
  shape: "rect";
  cx: number;
  cy: number;
  w: number;
  h: number;
  rx?: number;
  color: string;
}

interface PolySpot {
  id: string;
  shape: "poly";
  points: Array<[number, number]>; // [x%, y%]
  color: string;
}

type ButtonSpot = CircleSpot | RectSpot | PolySpot;

interface StickSpot {
  id: "l3" | "r3";
  cx: number;
  cy: number;
  r: number;
}

interface PhotoControllerLayout {
  image: string;
  width: number;
  height: number;
  accent: string;
  triggerLabels: [string, string];
  spots: ButtonSpot[];
  leftStick: StickSpot;
  rightStick: StickSpot;
}

const PHOTO_LAYOUTS: Record<Exclude<VisualControllerKind, "keyboard">, PhotoControllerLayout> = {
  ps5: {
    image: ps5Img,
    width: 960,
    height: 540,
    accent: "#3b82f6",
    triggerLabels: ["L2", "R2"],
    leftStick: { id: "l3", cx: 38.2, cy: 48.2, r: 4.8 },
    rightStick: { id: "r3", cx: 61.8, cy: 48.2, r: 4.8 },
    spots: [
      { id: "l1", shape: "rect", cx: 27.6, cy: 9.2, w: 9.0, h: 3.8, rx: 1.6, color: "#60a5fa" },
      { id: "r1", shape: "rect", cx: 72.4, cy: 9.2, w: 9.0, h: 3.8, rx: 1.6, color: "#60a5fa" },
      { id: "select", shape: "rect", cx: 32.8, cy: 17.5, w: 2.0, h: 5.8, rx: 1.0, color: "#60a5fa" },
      { id: "start", shape: "rect", cx: 67.1, cy: 17.5, w: 2.0, h: 5.8, rx: 1.0, color: "#60a5fa" },
      {
        id: "touchpad",
        shape: "poly",
        points: [
          [35.5, 9.2],
          [64.5, 9.2],
          [62.0, 33.4],
          [59.5, 35.0],
          [40.5, 35.0],
          [38.0, 33.4],
        ],
        color: "#3b82f6",
      },
      { id: "home", shape: "circle", cx: 50.0, cy: 47.6, r: 2.7, color: "#60a5fa" },
      { id: "dpad_up", shape: "circle", cx: 27.2, cy: 24.4, r: 2.3, color: "#60a5fa" },
      { id: "dpad_down", shape: "circle", cx: 27.2, cy: 37.3, r: 2.3, color: "#60a5fa" },
      { id: "dpad_left", shape: "circle", cx: 23.5, cy: 30.8, r: 2.3, color: "#60a5fa" },
      { id: "dpad_right", shape: "circle", cx: 30.9, cy: 30.8, r: 2.3, color: "#60a5fa" },
      { id: "north", shape: "circle", cx: 72.7, cy: 21.8, r: 2.6, color: "#34d399" },
      { id: "east", shape: "circle", cx: 78.0, cy: 31.1, r: 2.6, color: "#fb7185" },
      { id: "south", shape: "circle", cx: 72.7, cy: 40.3, r: 2.6, color: "#38bdf8" },
      { id: "west", shape: "circle", cx: 67.5, cy: 31.1, r: 2.6, color: "#e879f9" },
    ],
  },
  ps4: {
    image: ps4Img,
    width: 960,
    height: 540,
    accent: "#6366f1",
    triggerLabels: ["L2", "R2"],
    leftStick: { id: "l3", cx: 37.3, cy: 50.2, r: 5.0 },
    rightStick: { id: "r3", cx: 62.7, cy: 50.2, r: 5.0 },
    spots: [
      { id: "l1", shape: "rect", cx: 25.8, cy: 8.2, w: 9.8, h: 4.2, rx: 1.8, color: "#818cf8" },
      { id: "r1", shape: "rect", cx: 74.0, cy: 8.2, w: 9.8, h: 4.2, rx: 1.8, color: "#818cf8" },
      { id: "select", shape: "rect", cx: 33.8, cy: 18.2, w: 2.4, h: 7.4, rx: 1.2, color: "#818cf8" },
      { id: "start", shape: "rect", cx: 66.1, cy: 18.2, w: 2.4, h: 7.4, rx: 1.2, color: "#818cf8" },
      { id: "touchpad", shape: "rect", cx: 50.0, cy: 24.6, w: 25.8, h: 22.8, rx: 1.8, color: "#6366f1" },
      { id: "home", shape: "circle", cx: 50.0, cy: 51.8, r: 2.8, color: "#818cf8" },
      { id: "dpad_up", shape: "circle", cx: 25.4, cy: 24.8, r: 2.5, color: "#818cf8" },
      { id: "dpad_down", shape: "circle", cx: 25.4, cy: 38.8, r: 2.5, color: "#818cf8" },
      { id: "dpad_left", shape: "circle", cx: 21.3, cy: 31.8, r: 2.5, color: "#818cf8" },
      { id: "dpad_right", shape: "circle", cx: 29.4, cy: 31.8, r: 2.5, color: "#818cf8" },
      { id: "north", shape: "circle", cx: 74.6, cy: 21.8, r: 2.8, color: "#34d399" },
      { id: "east", shape: "circle", cx: 80.5, cy: 31.8, r: 2.8, color: "#fb7185" },
      { id: "south", shape: "circle", cx: 74.6, cy: 42.2, r: 2.8, color: "#38bdf8" },
      { id: "west", shape: "circle", cx: 68.7, cy: 31.8, r: 2.8, color: "#e879f9" },
    ],
  },
  xbox: {
    image: xboxImg,
    width: 960,
    height: 540,
    accent: "#10b981",
    triggerLabels: ["LT", "RT"],
    leftStick: { id: "l3", cx: 30.4, cy: 29.5, r: 5.3 },
    rightStick: { id: "r3", cx: 60.0, cy: 49.8, r: 5.3 },
    spots: [
      { id: "l1", shape: "rect", cx: 31.6, cy: 6.2, w: 11.5, h: 4.4, rx: 1.8, color: "#34d399" },
      { id: "r1", shape: "rect", cx: 68.4, cy: 6.2, w: 11.5, h: 4.4, rx: 1.8, color: "#34d399" },
      { id: "home", shape: "circle", cx: 50.0, cy: 15.6, r: 3.4, color: "#34d399" },
      { id: "select", shape: "circle", cx: 44.4, cy: 29.0, r: 2.1, color: "#34d399" },
      { id: "start", shape: "circle", cx: 55.6, cy: 29.0, r: 2.1, color: "#34d399" },
      { id: "touchpad", shape: "rect", cx: 50.0, cy: 36.4, w: 4.5, h: 4.4, rx: 1.6, color: "#34d399" },
      { id: "dpad_up", shape: "circle", cx: 40.0, cy: 44.5, r: 2.6, color: "#34d399" },
      { id: "dpad_down", shape: "circle", cx: 40.0, cy: 57.6, r: 2.6, color: "#34d399" },
      { id: "dpad_left", shape: "circle", cx: 36.0, cy: 51.0, r: 2.6, color: "#34d399" },
      { id: "dpad_right", shape: "circle", cx: 43.9, cy: 51.0, r: 2.6, color: "#34d399" },
      { id: "north", shape: "circle", cx: 69.5, cy: 20.6, r: 2.9, color: "#fbbf24" },
      { id: "east", shape: "circle", cx: 74.7, cy: 29.6, r: 2.9, color: "#f87171" },
      { id: "south", shape: "circle", cx: 69.5, cy: 38.6, r: 2.9, color: "#34d399" },
      { id: "west", shape: "circle", cx: 64.4, cy: 29.6, r: 2.9, color: "#60a5fa" },
    ],
  },
  switch: {
    image: switchImg,
    width: 960,
    height: 540,
    accent: "#ef4444",
    triggerLabels: ["ZL", "ZR"],
    leftStick: { id: "l3", cx: 28.6, cy: 30.8, r: 5.6 },
    rightStick: { id: "r3", cx: 59.8, cy: 49.5, r: 5.6 },
    spots: [
      { id: "l1", shape: "rect", cx: 30.4, cy: 4.8, w: 11.8, h: 4.4, rx: 1.8, color: "#f87171" },
      { id: "r1", shape: "rect", cx: 69.6, cy: 4.8, w: 11.8, h: 4.4, rx: 1.8, color: "#f87171" },
      { id: "select", shape: "circle", cx: 40.2, cy: 20.5, r: 2.1, color: "#f87171" },
      { id: "start", shape: "circle", cx: 59.6, cy: 20.5, r: 2.1, color: "#f87171" },
      { id: "touchpad", shape: "rect", cx: 44.4, cy: 31.2, w: 3.6, h: 5.6, rx: 0.9, color: "#f87171" },
      { id: "home", shape: "circle", cx: 55.5, cy: 31.2, r: 2.3, color: "#f87171" },
      { id: "dpad_up", shape: "circle", cx: 37.9, cy: 43.8, r: 2.4, color: "#f87171" },
      { id: "dpad_down", shape: "circle", cx: 37.9, cy: 56.5, r: 2.4, color: "#f87171" },
      { id: "dpad_left", shape: "circle", cx: 34.1, cy: 50.2, r: 2.4, color: "#f87171" },
      { id: "dpad_right", shape: "circle", cx: 41.7, cy: 50.2, r: 2.4, color: "#f87171" },
      { id: "north", shape: "circle", cx: 70.6, cy: 21.8, r: 3.0, color: "#f87171" },
      { id: "east", shape: "circle", cx: 76.9, cy: 31.4, r: 3.0, color: "#f87171" },
      { id: "south", shape: "circle", cx: 70.6, cy: 40.9, r: 3.0, color: "#f87171" },
      { id: "west", shape: "circle", cx: 64.5, cy: 31.4, r: 3.0, color: "#f87171" },
    ],
  },
};

const BUTTON_ACTION_MAP: Record<
  string,
  { ps: string; xbox: string; switchLbl: string; snes: string }
> = {
  south: { ps: "✕ Cross", xbox: "A", switchLbl: "B", snes: "SNES B (Confirmar / Pular)" },
  east: { ps: "○ Circle", xbox: "B", switchLbl: "A", snes: "SNES A (Ação)" },
  west: { ps: "□ Square", xbox: "X", switchLbl: "Y", snes: "SNES Y (Correr / Ataque)" },
  north: { ps: "△ Triangle", xbox: "Y", switchLbl: "X", snes: "SNES X (Especial)" },
  l1: { ps: "L1", xbox: "LB", switchLbl: "L", snes: "SNES L" },
  r1: { ps: "R1", xbox: "RB", switchLbl: "R", snes: "SNES R" },
  l2: { ps: "L2", xbox: "LT", switchLbl: "ZL", snes: "Gatilho Esquerdo" },
  r2: { ps: "R2", xbox: "RT", switchLbl: "ZR", snes: "Gatilho Direito" },
  select: { ps: "Create / Share", xbox: "View", switchLbl: "− Minus", snes: "Select" },
  start: { ps: "Options", xbox: "Menu", switchLbl: "+ Plus", snes: "Start" },
  l3: { ps: "L3", xbox: "LS Click", switchLbl: "L3", snes: "Clique Analógico Esq." },
  r3: { ps: "R3", xbox: "RS Click", switchLbl: "R3", snes: "Clique Analógico Dir." },
  home: { ps: "PS", xbox: "Xbox", switchLbl: "Home", snes: "Home" },
  touchpad: { ps: "Touchpad", xbox: "Share", switchLbl: "Capture", snes: "Touchpad / Captura" },
  dpad_up: { ps: "D-Pad ↑", xbox: "D-Pad ↑", switchLbl: "D-Pad ↑", snes: "Cima" },
  dpad_down: { ps: "D-Pad ↓", xbox: "D-Pad ↓", switchLbl: "D-Pad ↓", snes: "Baixo" },
  dpad_left: { ps: "D-Pad ←", xbox: "D-Pad ←", switchLbl: "D-Pad ←", snes: "Esquerda" },
  dpad_right: { ps: "D-Pad →", xbox: "D-Pad →", switchLbl: "D-Pad →", snes: "Direita" },
};

function labelForKind(kind: VisualControllerKind, btn: string): string {
  const entry = BUTTON_ACTION_MAP[btn];
  if (!entry) return btn;
  const physical =
    kind === "ps5" || kind === "ps4"
      ? entry.ps
      : kind === "xbox"
        ? entry.xbox
        : entry.switchLbl;
  return `${physical} → ${entry.snes}`;
}

function normalizeKeyName(key: string): string {
  const k = key.trim().toLowerCase();
  if (k === "arrowup" || k === "up") return "up";
  if (k === "arrowdown" || k === "down") return "down";
  if (k === "arrowleft" || k === "left") return "left";
  if (k === "arrowright" || k === "right") return "right";
  if (k === "enter" || k === "return") return "return";
  if (k === "shift" || k === "rshift" || k === "shiftright" || k === "shiftleft") return "shift";
  if (k === " " || k === "space") return "space";
  return k;
}

export const ControllerVisualizer: React.FC<ControllerVisualizerProps> = ({
  kind,
  liveState,
  keyboardBindings,
  pressedKeys,
  pressedMouseButtons,
  snesDirection,
}) => {
  const [hoveredSpot, setHoveredSpot] = useState<string | null>(null);
  const pressedSet = new Set(liveState.pressed);
  const isOn = (id: string) => pressedSet.has(id);

  if (kind === "keyboard") {
    const isKeyBoundActive = (binding: string) => {
      const target = normalizeKeyName(binding);
      for (const pk of pressedKeys) {
        if (normalizeKeyName(pk) === target) return true;
      }
      return false;
    };

    const keysLayout = [
      { id: "l", label: "L / L1", bind: keyboardBindings.l, x: 34, y: 42, w: 68 },
      { id: "r", label: "R / R1", bind: keyboardBindings.r, x: 112, y: 42, w: 68 },
      { id: "y", label: "Y (□)", bind: keyboardBindings.y, x: 34, y: 102, w: 68 },
      { id: "x", label: "X (△)", bind: keyboardBindings.x, x: 112, y: 102, w: 68 },
      { id: "b", label: "B (✕)", bind: keyboardBindings.b, x: 34, y: 162, w: 68 },
      { id: "a", label: "A (○)", bind: keyboardBindings.a, x: 112, y: 162, w: 68 },
      { id: "select", label: "Select", bind: keyboardBindings.select, x: 196, y: 42, w: 92 },
      { id: "start", label: "Start", bind: keyboardBindings.start, x: 196, y: 102, w: 92 },
      { id: "up", label: "↑", bind: keyboardBindings.up, x: 356, y: 92, w: 58 },
      { id: "left", label: "←", bind: keyboardBindings.left, x: 294, y: 154, w: 58 },
      { id: "down", label: "↓", bind: keyboardBindings.down, x: 356, y: 154, w: 58 },
      { id: "right", label: "→", bind: keyboardBindings.right, x: 418, y: 154, w: 58 },
    ];

    const mLeft = pressedMouseButtons.has(0);
    const mMid = pressedMouseButtons.has(1);
    const mRight = pressedMouseButtons.has(2);

    return (
      <div className="flex flex-col items-center gap-3">
        <svg viewBox="0 0 640 250" className="w-full max-w-[560px] select-none drop-shadow-[0_12px_28px_rgba(0,0,0,0.65)]">
          <rect x="14" y="18" width="482" height="214" rx="18" fill="#18181b" stroke="#3f3f46" strokeWidth="2" />
          <text x="34" y="34" fill="#71717a" fontSize="10" fontWeight="600">
            TECLADO (PRESSIONE AS TECLAS FÍSICAS PARA TESTAR)
          </text>

          {keysLayout.map((k) => {
            const active = isKeyBoundActive(k.bind);
            return (
              <g key={k.id} transform={active ? "translate(0, 2)" : undefined}>
                <rect
                  x={k.x}
                  y={k.y}
                  width={k.w}
                  height={48}
                  rx="9"
                  fill={active ? "#7c3aed" : "#27272a"}
                  stroke={active ? "#c4b5fd" : "#52525b"}
                  strokeWidth={active ? "2.5" : "1.5"}
                />
                <text
                  x={k.x + k.w / 2}
                  y={k.y + 21}
                  textAnchor="middle"
                  fill={active ? "#ffffff" : "#e4e4e7"}
                  fontSize="12"
                  fontWeight="700"
                >
                  {k.bind}
                </text>
                <text
                  x={k.x + k.w / 2}
                  y={k.y + 37}
                  textAnchor="middle"
                  fill={active ? "#ede9fe" : "#a1a1aa"}
                  fontSize="9"
                >
                  {k.label}
                </text>
              </g>
            );
          })}

          <g transform="translate(514, 34)">
            <rect x="0" y="0" width="110" height="182" rx="52" fill="#18181b" stroke="#3f3f46" strokeWidth="2" />
            <path
              d="M 53 4 L 53 78 L 4 78 L 4 52 C 4 22 24 4 53 4 Z"
              fill={mLeft ? "#7c3aed" : "#27272a"}
              stroke={mLeft ? "#c4b5fd" : "#3f3f46"}
              strokeWidth="1.5"
            />
            <path
              d="M 57 4 C 86 4 106 22 106 52 L 106 78 L 57 78 Z"
              fill={mRight ? "#7c3aed" : "#27272a"}
              stroke={mRight ? "#c4b5fd" : "#3f3f46"}
              strokeWidth="1.5"
            />
            <rect
              x="47"
              y="26"
              width="16"
              height="34"
              rx="8"
              fill={mMid ? "#a78bfa" : "#09090b"}
              stroke="#52525b"
              strokeWidth="1.5"
            />
            <text x="55" y="138" textAnchor="middle" fill="#71717a" fontSize="10" fontWeight="600">
              MOUSE
            </text>
            <text x="55" y="153" textAnchor="middle" fill="#52525b" fontSize="8.5">
              SNES / GC / Switch
            </text>
          </g>
        </svg>

        <div className="flex min-h-[28px] flex-wrap items-center justify-center gap-1.5 text-[11px] text-zinc-400">
          {pressedKeys.size > 0 || pressedMouseButtons.size > 0 ? (
            <>
              {Array.from(pressedKeys).map((k) => (
                <span
                  key={k}
                  className="rounded-md border border-violet-500/50 bg-violet-600/25 px-2 py-0.5 font-mono font-semibold text-violet-200"
                >
                  Tecla: {k}
                </span>
              ))}
              {Array.from(pressedMouseButtons).map((b) => (
                <span
                  key={b}
                  className="rounded-md border border-violet-500/50 bg-violet-600/25 px-2 py-0.5 font-semibold text-violet-200"
                >
                  Mouse: {b === 0 ? "Esquerdo" : b === 1 ? "Meio" : "Direito"}
                </span>
              ))}
            </>
          ) : (
            <span>Pressione qualquer tecla ou clique com o mouse para ver responder ao vivo</span>
          )}
        </div>
      </div>
    );
  }

  const layout = PHOTO_LAYOUTS[kind];
  const { width: W, height: H, accent } = layout;

  const l2Fill = Math.max(liveState.l2_value, isOn("l2") ? 1 : 0);
  const r2Fill = Math.max(liveState.r2_value, isOn("r2") ? 1 : 0);

  const lsRadiusPx = (layout.leftStick.r / 100) * W;
  const rsRadiusPx = (layout.rightStick.r / 100) * W;
  const lsMaxMove = lsRadiusPx * 0.62;
  const rsMaxMove = rsRadiusPx * 0.62;

  const lsX = (layout.leftStick.cx / 100) * W;
  const lsY = (layout.leftStick.cy / 100) * H;
  const rsX = (layout.rightStick.cx / 100) * W;
  const rsY = (layout.rightStick.cy / 100) * H;

  const lsDx = liveState.left_x * lsMaxMove;
  const lsDy = liveState.left_y * lsMaxMove;
  const rsDx = liveState.right_x * rsMaxMove;
  const rsDy = liveState.right_y * rsMaxMove;
  const lsMoved = Math.hypot(liveState.left_x, liveState.left_y) > 0.12;
  const rsMoved = Math.hypot(liveState.right_x, liveState.right_y) > 0.12;
  const lsActive = isOn("l3") || lsMoved;
  const rsActive = isOn("r3") || rsMoved;

  const activeLabels: string[] = liveState.pressed.map((b) => labelForKind(kind, b));
  if (lsMoved) {
    activeLabels.push(
      `Analógico Esq. (${liveState.left_x.toFixed(1)}, ${liveState.left_y.toFixed(1)})${
        snesDirection === "analog" ? " → Direcional SNES" : ""
      }`
    );
  }
  if (rsMoved) {
    activeLabels.push(
      `Analógico Dir. (${liveState.right_x.toFixed(1)}, ${liveState.right_y.toFixed(1)})`
    );
  }

  return (
    <div className="flex flex-col items-center gap-3">
      {/* Analog Triggers Bar (L2/R2, LT/RT, ZL/ZR) */}
      <div className="flex w-full max-w-[440px] items-center justify-between gap-6 px-4">
        {[
          { id: "l2", label: layout.triggerLabels[0], fill: l2Fill },
          { id: "r2", label: layout.triggerLabels[1], fill: r2Fill },
        ].map((trig) => (
          <div
            key={trig.id}
            onMouseEnter={() => setHoveredSpot(trig.id)}
            onMouseLeave={() => setHoveredSpot(null)}
            className="flex flex-1 items-center gap-2"
          >
            <span
              className="w-6 text-[11px] font-bold tracking-wide"
              style={{ color: trig.fill > 0.08 ? accent : "#a1a1aa" }}
            >
              {trig.label}
            </span>
            <div className="relative h-2.5 flex-1 overflow-hidden rounded-full border border-zinc-700/80 bg-zinc-900">
              <div
                className="h-full rounded-full transition-all duration-75"
                style={{
                  width: `${Math.round(trig.fill * 100)}%`,
                  backgroundColor: accent,
                  boxShadow: trig.fill > 0.08 ? `0 0 10px ${accent}` : undefined,
                }}
              />
            </div>
            <span className="w-8 text-right font-mono text-[10px] text-zinc-500">
              {Math.round(trig.fill * 100)}%
            </span>
          </div>
        ))}
      </div>

      {/* Real Photorealistic Controller Photo + Precision Interactive Overlay */}
      <div className="relative w-full max-w-[560px] select-none">
        <img
          src={layout.image}
          alt={kind.toUpperCase()}
          draggable={false}
          className="block h-auto w-full object-contain drop-shadow-[0_18px_32px_rgba(0,0,0,0.75)]"
        />

        <svg
          viewBox={`0 0 ${W} ${H}`}
          className="absolute inset-0 h-full w-full"
        >
          <defs>
            <filter id="liveHalo" x="-60%" y="-60%" width="220%" height="220%">
              <feGaussianBlur stdDeviation="7" result="blur" />
              <feMerge>
                <feMergeNode in="blur" />
                <feMergeNode in="SourceGraphic" />
              </feMerge>
            </filter>
          </defs>

          {/* Interactive Button Hotspots */}
          {layout.spots.map((spot) => {
            const active = isOn(spot.id);
            const hovered = hoveredSpot === spot.id;
            const fillOpacity = active ? 0.55 : hovered ? 0.2 : 0;
            const strokeOpacity = active ? 1 : hovered ? 0.65 : 0;

            if (spot.shape === "circle") {
              const cx = (spot.cx / 100) * W;
              const cy = (spot.cy / 100) * H;
              const r = (spot.r / 100) * W;
              return (
                <g
                  key={spot.id}
                  onMouseEnter={() => setHoveredSpot(spot.id)}
                  onMouseLeave={() => setHoveredSpot(null)}
                  className="cursor-pointer"
                >
                  {/* Invisible hit target for hover inspection */}
                  <circle cx={cx} cy={cy} r={r * 1.15} fill="transparent" />
                  {(active || hovered) && (
                    <>
                      <circle
                        cx={cx}
                        cy={cy}
                        r={active ? r * 1.18 : r}
                        fill={spot.color}
                        fillOpacity={fillOpacity}
                        stroke="#ffffff"
                        strokeOpacity={strokeOpacity}
                        strokeWidth={active ? 3.5 : 2}
                        filter={active ? "url(#liveHalo)" : undefined}
                      />
                      {active && (
                        <circle
                          cx={cx}
                          cy={cy}
                          r={r * 0.45}
                          fill="#ffffff"
                          fillOpacity="0.65"
                        />
                      )}
                    </>
                  )}
                </g>
              );
            }

            if (spot.shape === "rect") {
              const rw = (spot.w / 100) * W;
              const rh = (spot.h / 100) * H;
              const x = (spot.cx / 100) * W - rw / 2;
              const y = (spot.cy / 100) * H - rh / 2;
              const rx = ((spot.rx ?? 1.5) / 100) * W;
              return (
                <g
                  key={spot.id}
                  onMouseEnter={() => setHoveredSpot(spot.id)}
                  onMouseLeave={() => setHoveredSpot(null)}
                  className="cursor-pointer"
                >
                  <rect x={x - 4} y={y - 4} width={rw + 8} height={rh + 8} rx={rx} fill="transparent" />
                  {(active || hovered) && (
                    <rect
                      x={x}
                      y={y}
                      width={rw}
                      height={rh}
                      rx={rx}
                      fill={spot.color}
                      fillOpacity={fillOpacity}
                      stroke="#ffffff"
                      strokeOpacity={strokeOpacity}
                      strokeWidth={active ? 3.2 : 1.8}
                      filter={active ? "url(#liveHalo)" : undefined}
                    />
                  )}
                </g>
              );
            }

            // Polygon (e.g. PS5 trapezoid touchpad)
            const pts = spot.points
              .map(([px, py]) => `${((px / 100) * W).toFixed(1)},${((py / 100) * H).toFixed(1)}`)
              .join(" ");
            return (
              <g
                key={spot.id}
                onMouseEnter={() => setHoveredSpot(spot.id)}
                onMouseLeave={() => setHoveredSpot(null)}
                className="cursor-pointer"
              >
                <polygon points={pts} fill="transparent" />
                {(active || hovered) && (
                  <polygon
                    points={pts}
                    fill={spot.color}
                    fillOpacity={active ? 0.45 : 0.16}
                    stroke="#ffffff"
                    strokeOpacity={strokeOpacity}
                    strokeWidth={active ? 3.2 : 1.8}
                    filter={active ? "url(#liveHalo)" : undefined}
                  />
                )}
              </g>
            );
          })}

          {/* Left Analog Stick Live Vector + L3 Click Ring */}
          <g
            onMouseEnter={() => setHoveredSpot("l3")}
            onMouseLeave={() => setHoveredSpot(null)}
            className="cursor-pointer"
          >
            <circle cx={lsX} cy={lsY} r={lsRadiusPx * 1.15} fill="transparent" />
            {(lsActive || hoveredSpot === "l3") && (
              <>
                <circle
                  cx={lsX}
                  cy={lsY}
                  r={lsRadiusPx * 1.08}
                  fill={isOn("l3") ? accent : "transparent"}
                  fillOpacity={isOn("l3") ? 0.4 : 0}
                  stroke={accent}
                  strokeWidth={lsActive ? 3.5 : 2}
                  strokeOpacity={lsActive ? 0.95 : 0.55}
                  filter={lsActive ? "url(#liveHalo)" : undefined}
                />
                {lsMoved && (
                  <line
                    x1={lsX}
                    y1={lsY}
                    x2={lsX + lsDx}
                    y2={lsY + lsDy}
                    stroke="#ffffff"
                    strokeWidth="3"
                    strokeLinecap="round"
                    opacity="0.85"
                  />
                )}
                <circle
                  cx={lsX + lsDx}
                  cy={lsY + lsDy}
                  r={isOn("l3") ? lsRadiusPx * 0.48 : lsRadiusPx * 0.34}
                  fill={accent}
                  stroke="#ffffff"
                  strokeWidth="2.5"
                  filter="url(#liveHalo)"
                />
              </>
            )}
          </g>

          {/* Right Analog Stick Live Vector + R3 Click Ring */}
          <g
            onMouseEnter={() => setHoveredSpot("r3")}
            onMouseLeave={() => setHoveredSpot(null)}
            className="cursor-pointer"
          >
            <circle cx={rsX} cy={rsY} r={rsRadiusPx * 1.15} fill="transparent" />
            {(rsActive || hoveredSpot === "r3") && (
              <>
                <circle
                  cx={rsX}
                  cy={rsY}
                  r={rsRadiusPx * 1.08}
                  fill={isOn("r3") ? accent : "transparent"}
                  fillOpacity={isOn("r3") ? 0.4 : 0}
                  stroke={accent}
                  strokeWidth={rsActive ? 3.5 : 2}
                  strokeOpacity={rsActive ? 0.95 : 0.55}
                  filter={rsActive ? "url(#liveHalo)" : undefined}
                />
                {rsMoved && (
                  <line
                    x1={rsX}
                    y1={rsY}
                    x2={rsX + rsDx}
                    y2={rsY + rsDy}
                    stroke="#ffffff"
                    strokeWidth="3"
                    strokeLinecap="round"
                    opacity="0.85"
                  />
                )}
                <circle
                  cx={rsX + rsDx}
                  cy={rsY + rsDy}
                  r={isOn("r3") ? rsRadiusPx * 0.48 : rsRadiusPx * 0.34}
                  fill={accent}
                  stroke="#ffffff"
                  strokeWidth="2.5"
                  filter="url(#liveHalo)"
                />
              </>
            )}
          </g>
        </svg>
      </div>

      {/* Live Feedback & Hover Mapping Strip */}
      <div className="flex min-h-[30px] w-full flex-wrap items-center justify-center gap-1.5 rounded-lg border border-zinc-800/80 bg-zinc-950/80 px-3 py-1.5 text-[11px] text-zinc-400">
        {activeLabels.length > 0 ? (
          activeLabels.map((lbl) => (
            <span
              key={lbl}
              className="rounded-md border border-violet-500/50 bg-violet-600/25 px-2 py-0.5 font-semibold text-violet-100"
            >
              {lbl}
            </span>
          ))
        ) : hoveredSpot ? (
          <span className="font-medium text-zinc-200">
            {labelForKind(kind, hoveredSpot)}
          </span>
        ) : (
          <span>
            Pressione qualquer botão, gatilho ou analógico do controle físico (ou passe o
            mouse sobre um botão na foto)
          </span>
        )}
      </div>
    </div>
  );
};
