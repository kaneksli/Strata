import { useState } from "react";
import * as api from "../api";
import type { LightingEffect, Passport, Rgb } from "../api";

const EFFECTS: { id: LightingEffect; label: string }[] = [
  { id: "static", label: "Статика" },
  { id: "breathe", label: "Дыхание" },
  { id: "wave", label: "Волна" },
  { id: "neon", label: "Неон" },
  { id: "snake", label: "Змейка" },
  { id: "reactive", label: "Реакция на нажатия" },
  { id: "aurora", label: "Аврора" },
  { id: "ripple", label: "Рябь" },
];

const DIRECTIONS = ["Вправо", "Влево", "Вверх", "Вниз", "Наружу", "Внутрь", "По часовой", "Против часовой"];

const toRgb = (hex: string): Rgb => ({
  r: parseInt(hex.slice(1, 3), 16),
  g: parseInt(hex.slice(3, 5), 16),
  b: parseInt(hex.slice(5, 7), 16),
});

/** Подсветка клавиатуры. Экспериментально: протокол взят у клавиатур на том же чипе. */
export function LightingPanel({ d }: { d: Passport }) {
  const [agreed, setAgreed] = useState(false);
  const [effect, setEffect] = useState<LightingEffect>("static");
  const [brightness, setBrightness] = useState(3);
  const [speed, setSpeed] = useState(2);
  const [direction, setDirection] = useState(0);
  const [fullColor, setFullColor] = useState(false);
  const [color, setColor] = useState("#ff0000");
  const [background, setBackground] = useState("#000000");
  const [busy, setBusy] = useState(false);
  const [msg, setMsg] = useState<{ ok: boolean; text: string } | null>(null);

  const apply = async () => {
    setBusy(true);
    setMsg(null);
    try {
      await api.setLighting(d.vendor_id, d.product_id, {
        effect,
        brightness,
        speed,
        direction,
        full_color: fullColor,
        color: toRgb(color),
        background: toRgb(background),
      });
      setMsg({ ok: true, text: "Команда отправлена. Если подсветка не изменилась, на вашей модели протокол отличается." });
    } catch (e) {
      setMsg({ ok: false, text: String(e) });
    } finally {
      setBusy(false);
    }
  };

  return (
    <div className="lighting">
      <h4>Подсветка (экспериментально)</h4>
      <p className="muted small">
        Команды взяты из публичного разбора протокола для клавиатур с тем же USB ID ({d.id}). На ZET Gaming они не проверялись.
        Программа сверяет структуру канала и отправляет одну команду «задать эффект»; в память клавиатуры ничего сознательно не записывается.
        Сохранится ли эффект после выключения компьютера, неизвестно.
      </p>
      <label className="check">
        <input type="checkbox" checked={agreed} onChange={(e) => setAgreed(e.target.checked)} />
        Понимаю, что это эксперимент
      </label>

      {agreed && (
        <>
          <div className="row">
            <span className="blabel">Эффект</span>
            <select className="field" value={effect} onChange={(e) => setEffect(e.target.value as LightingEffect)}>
              {EFFECTS.map((x) => (
                <option key={x.id} value={x.id}>{x.label}</option>
              ))}
            </select>
          </div>
          <div className="row">
            <span className="blabel">Яркость</span>
            <input type="range" min={0} max={4} value={brightness} onChange={(e) => setBrightness(Number(e.target.value))} />
            <span className="mono">{brightness}</span>
          </div>
          <div className="row">
            <span className="blabel">Скорость</span>
            <input type="range" min={0} max={4} value={speed} onChange={(e) => setSpeed(Number(e.target.value))} />
            <span className="mono">{speed}</span>
          </div>
          <div className="row">
            <span className="blabel">Направление</span>
            <select className="field" value={direction} onChange={(e) => setDirection(Number(e.target.value))}>
              {DIRECTIONS.map((x, i) => (
                <option key={x} value={i}>{x}</option>
              ))}
            </select>
          </div>
          <div className="row">
            <span className="blabel">Цвета</span>
            <input type="color" value={color} onChange={(e) => setColor(e.target.value)} aria-label="Основной цвет" />
            <input type="color" value={background} onChange={(e) => setBackground(e.target.value)} aria-label="Фоновый цвет" />
            <label className="check">
              <input type="checkbox" checked={fullColor} onChange={(e) => setFullColor(e.target.checked)} />
              Все цвета радуги
            </label>
          </div>
          <div className="row">
            <button className="pill" disabled={busy} onClick={() => void apply()}>
              {busy ? "Отправляю…" : "Применить"}
            </button>
          </div>
          {msg && <p className={msg.ok ? "small muted" : "err"}>{msg.text}</p>}
        </>
      )}
    </div>
  );
}
