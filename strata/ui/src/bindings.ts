import type { Action, Gesture, Layer, Profile } from "./api";

export const TRANSPARENT: Action = { kind: "Transparent" };

export const GESTURES: { id: Gesture; label: string }[] = [
  { id: "tap", label: "Нажатие" },
  { id: "hold", label: "Удержание" },
  { id: "double_tap", label: "Двойное нажатие" },
];

export function findBinding(layer: Layer | undefined, input: string) {
  return layer?.bindings.find((b) => b.input === input);
}

/** Записывает действие в слой. Пустая привязка (всё «прозрачно») удаляется. */
export function setAction(layer: Layer, input: string, gesture: Gesture, action: Action) {
  let b = layer.bindings.find((x) => x.input === input);
  if (!b) {
    b = { input, tap: TRANSPARENT, hold: TRANSPARENT, double_tap: TRANSPARENT };
    layer.bindings.push(b);
  }
  b[gesture] = action;
  if ([b.tap, b.hold, b.double_tap].every((a) => a.kind === "Transparent")) {
    layer.bindings = layer.bindings.filter((x) => x !== b);
  }
}

export function describeAction(a: Action, p?: Profile): string {
  const layerName = (id: string) => p?.layers.find((l) => l.id === id)?.name ?? id;
  switch (a.kind) {
    case "Transparent":
      return "из слоя ниже";
    case "Block":
      return "заблокировано";
    case "Key":
      return a.value;
    case "Chord":
      return a.value.join(" + ");
    case "RunMacro":
      return `макрос ${a.value}`;
    case "ToggleLayer":
      return `переключить «${layerName(a.value)}»`;
    case "HoldLayer":
      return `слой «${layerName(a.value)}» пока удерживается`;
  }
}

/** Цвет слоя несёт смысл: база, программа, режим, временный/ручной. */
export function layerColor(p: Profile, id: string): string {
  if (id === "base") return "var(--c-base)";
  const rules = p.rules.filter((r) => r.layer === id);
  if (rules.some((r) => r.when.process || r.when.window_title_contains)) return "var(--c-app)";
  if (rules.some((r) => r.when.mode)) return "var(--c-mode)";
  return "var(--c-temp)";
}

const MODIFIERS = new Set([
  "ControlLeft", "ControlRight", "ShiftLeft", "ShiftRight",
  "AltLeft", "AltRight", "MetaLeft", "MetaRight",
]);

/** Сочетание из события клавиатуры. `null`, если нажат только модификатор. */
export function chordFromEvent(e: { code: string; ctrlKey: boolean; shiftKey: boolean; altKey: boolean; metaKey: boolean }): string[] | null {
  if (MODIFIERS.has(e.code)) return null;
  const out: string[] = [];
  if (e.ctrlKey) out.push("ControlLeft");
  if (e.shiftKey) out.push("ShiftLeft");
  if (e.altKey) out.push("AltLeft");
  if (e.metaKey) out.push("MetaLeft");
  out.push(e.code);
  return out;
}

/** Удаляет слой вместе с правилами и ссылками на него из действий. */
export function removeLayer(p: Profile, id: string) {
  p.layers = p.layers.filter((l) => l.id !== id);
  p.rules = p.rules.filter((r) => r.layer !== id);
  for (const l of p.layers) {
    for (const b of l.bindings) {
      for (const g of ["tap", "hold", "double_tap"] as const) {
        const a = b[g];
        if ((a.kind === "ToggleLayer" || a.kind === "HoldLayer") && a.value === id) b[g] = TRANSPARENT;
      }
    }
    l.bindings = l.bindings.filter((b) => [b.tap, b.hold, b.double_tap].some((a) => a.kind !== "Transparent"));
  }
}
