import type { Action, Gesture, Layer } from "../api";
import { chordFromEvent, describeAction, findBinding, GESTURES, setAction, TRANSPARENT } from "../bindings";
import { useStore } from "../store";

const KINDS: { kind: Action["kind"]; label: string }[] = [
  { kind: "Transparent", label: "Из слоя ниже" },
  { kind: "Block", label: "Заблокировать" },
  { kind: "Key", label: "Другая клавиша" },
  { kind: "Chord", label: "Сочетание" },
  { kind: "ToggleLayer", label: "Переключить слой" },
  { kind: "HoldLayer", label: "Слой, пока удерживается" },
];

function defaultFor(kind: Action["kind"], targets: Layer[]): Action {
  switch (kind) {
    case "Block":
      return { kind: "Block" };
    case "Key":
      return { kind: "Key", value: "" };
    case "Chord":
      return { kind: "Chord", value: [] };
    case "ToggleLayer":
    case "HoldLayer":
      return { kind, value: targets[0]?.id ?? "" };
    default:
      return TRANSPARENT;
  }
}

/** Поле, которое записывает нажатую клавишу (код как в KeyboardEvent.code). */
function Capture({ value, onKey }: { value: string; onKey: (e: React.KeyboardEvent<HTMLInputElement>) => void }) {
  return (
    <input
      className="field mono"
      readOnly
      value={value}
      placeholder="нажмите клавишу…"
      onKeyDown={(e) => {
        if (e.key === "Tab") return;
        e.preventDefault();
        onKey(e);
      }}
    />
  );
}

export function BindingEditor({ input }: { input: string }) {
  const profile = useStore((s) => s.profile)!;
  const editLayerId = useStore((s) => s.editLayerId);
  const edit = useStore((s) => s.edit);
  const layer = profile.layers.find((l) => l.id === editLayerId)!;
  const binding = findBinding(layer, input);
  const targets = profile.layers.filter((l) => l.id !== "base" && l.id !== layer.id);

  const set = (g: Gesture, a: Action) =>
    edit((p) => setAction(p.layers.find((l) => l.id === editLayerId)!, input, g, a));

  const valueControl = (g: Gesture, a: Action) => {
    switch (a.kind) {
      case "Key":
        return <Capture value={a.value} onKey={(e) => set(g, { kind: "Key", value: e.code })} />;
      case "Chord":
        return (
          <Capture
            value={a.value.join(" + ")}
            onKey={(e) => {
              const c = chordFromEvent(e.nativeEvent);
              if (c) set(g, { kind: "Chord", value: c });
            }}
          />
        );
      case "ToggleLayer":
      case "HoldLayer":
        return (
          <select className="field" value={a.value} onChange={(e) => set(g, { kind: a.kind, value: e.target.value })}>
            {targets.map((l) => (
              <option key={l.id} value={l.id}>
                {l.name}
              </option>
            ))}
          </select>
        );
      default:
        return <span className="muted">{describeAction(a, profile)}</span>;
    }
  };

  return (
    <div>
      <div className="bind-head">
        <span className="mono">{input}</span>
        <span className="muted"> · слой «{layer.name}»</span>
      </div>
      {GESTURES.map((g) => {
        const a = binding?.[g.id] ?? TRANSPARENT;
        return (
          <div className="brow" key={g.id}>
            <span className="blabel">{g.label}</span>
            <select
              className="field"
              value={a.kind}
              onChange={(e) => set(g.id, defaultFor(e.target.value as Action["kind"], targets))}
            >
              {KINDS.map((k) => (
                <option
                  key={k.kind}
                  value={k.kind}
                  disabled={(k.kind === "ToggleLayer" || k.kind === "HoldLayer") && targets.length === 0}
                >
                  {k.label}
                </option>
              ))}
            </select>
            {valueControl(g.id, a)}
          </div>
        );
      })}
    </div>
  );
}
