const U = 46;

interface K {
  code: string;
  label: string;
  x: number;
  y: number;
  w: number;
}

const LABELS: Record<string, string> = {
  Escape: "Esc", Backquote: "`", Minus: "-", Equal: "=", Backspace: "⌫", Tab: "Tab",
  BracketLeft: "[", BracketRight: "]", Backslash: "\\", CapsLock: "Caps", Semicolon: ";",
  Quote: "'", Enter: "Enter", ShiftLeft: "Shift", ShiftRight: "Shift", Comma: ",", Period: ".",
  Slash: "/", ControlLeft: "Ctrl", ControlRight: "Ctrl", MetaLeft: "Win", MetaRight: "Win",
  AltLeft: "Alt", AltRight: "Alt", ContextMenu: "Menu", Space: "", ArrowUp: "↑", ArrowDown: "↓",
  ArrowLeft: "←", ArrowRight: "→",
};

function label(code: string) {
  if (code in LABELS) return LABELS[code];
  if (code.startsWith("Key")) return code.slice(3);
  if (code.startsWith("Digit")) return code.slice(5);
  return code;
}

type Item = string | number | [string, number];

/** Ряд клавиш: строка = клавиша шириной 1, число = отступ, [код, ширина]. */
function row(y: number, items: Item[]): K[] {
  let x = 0;
  const out: K[] = [];
  for (const it of items) {
    if (typeof it === "number") {
      x += it;
      continue;
    }
    const [code, w] = typeof it === "string" ? [it, 1] : it;
    out.push({ code, label: label(code), x, y, w });
    x += w;
  }
  return out;
}

const letters = (s: string) => s.split("").map((c) => "Key" + c);
const digits = ["1", "2", "3", "4", "5", "6", "7", "8", "9", "0"].map((d) => "Digit" + d);
const fkeys = (a: number, b: number) => Array.from({ length: b - a + 1 }, (_, i) => "F" + (a + i));

const KEYS: K[] = [
  ...row(0, ["Escape", 1, ...fkeys(1, 4), 0.5, ...fkeys(5, 8), 0.5, ...fkeys(9, 12)]),
  ...row(1.25, ["Backquote", ...digits, "Minus", "Equal", ["Backspace", 2]]),
  ...row(2.25, [["Tab", 1.5], ...letters("QWERTYUIOP"), "BracketLeft", "BracketRight", ["Backslash", 1.5]]),
  ...row(3.25, [["CapsLock", 1.75], ...letters("ASDFGHJKL"), "Semicolon", "Quote", ["Enter", 2.25]]),
  ...row(4.25, [["ShiftLeft", 2.25], ...letters("ZXCVBNM"), "Comma", "Period", "Slash", ["ShiftRight", 2.75]]),
  ...row(5.25, [
    ["ControlLeft", 1.25], ["MetaLeft", 1.25], ["AltLeft", 1.25], ["Space", 6.25],
    ["AltRight", 1.25], ["MetaRight", 1.25], ["ContextMenu", 1.25], ["ControlRight", 1.25],
  ]),
  { code: "ArrowUp", label: "↑", x: 16.5, y: 4.25, w: 1 },
  { code: "ArrowLeft", label: "←", x: 15.5, y: 5.25, w: 1 },
  { code: "ArrowDown", label: "↓", x: 16.5, y: 5.25, w: 1 },
  { code: "ArrowRight", label: "→", x: 17.5, y: 5.25, w: 1 },
];

interface Props {
  selected: string | null;
  onSelect: (code: string) => void;
  /** Клавиши с привязкой в редактируемом слое. */
  here: Set<string>;
  /** Клавиши с привязкой в других слоях. */
  elsewhere: Set<string>;
  color: string;
}

export function KeyboardSvg({ selected, onSelect, here, elsewhere, color }: Props) {
  return (
    <svg viewBox={`0 0 ${18.5 * U} ${6.25 * U}`} className="kbd" role="group" aria-label="Схема клавиатуры">
      {KEYS.map((k) => {
        const x = k.x * U + 2;
        const y = k.y * U + 2;
        const w = k.w * U - 4;
        const h = U - 4;
        return (
          <g
            key={k.code}
            className={"key" + (selected === k.code ? " sel" : "")}
            onClick={() => onSelect(k.code)}
          >
            <title>{k.code}</title>
            <rect x={x} y={y} width={w} height={h} rx={5} />
            <text x={x + w / 2} y={y + h / 2}>{k.label}</text>
            {here.has(k.code) && <circle cx={x + w - 8} cy={y + 8} r={3.5} fill={color} />}
            {!here.has(k.code) && elsewhere.has(k.code) && (
              <circle cx={x + w - 8} cy={y + 8} r={3} fill="none" stroke="var(--muted)" />
            )}
          </g>
        );
      })}
    </svg>
  );
}
