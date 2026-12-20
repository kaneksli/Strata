import { layerColor } from "../bindings";
import type { FairPlayMode } from "../api";
import { useStore } from "../store";

const MODES: { id: FairPlayMode; label: string; hint: string }[] = [
  {
    id: "active",
    label: "Активный",
    hint: "Перехват ввода: слои, удержание, двойное нажатие, ремап. Некоторые античиты могут счесть это подозрительным.",
  },
  {
    id: "passive",
    label: "Пассивный (Fair Play)",
    hint: "Ввод не перехватывается и не внедряется. Работают только смена слоёв по окну и настройки указателя. Для онлайн-игр с античитом.",
  },
];

export function EnginePanel() {
  const engine = useStore((s) => s.engine);
  const profile = useStore((s) => s.profile)!;
  const dirty = useStore((s) => s.dirty);
  const toggle = useStore((s) => s.toggleEngine);
  const setMode = useStore((s) => s.setEngineMode);

  if (!engine) return <p className="muted">Загрузка состояния…</p>;

  const state = engine.panic
    ? { text: "Аварийно отключён", cls: "bad" }
    : engine.enabled
      ? { text: engine.mode === "active" ? "Работает в активном режиме" : "Работает в пассивном режиме", cls: "ok" }
      : { text: "Выключен", cls: "off" };
  const mode = MODES.find((m) => m.id === engine.mode)!;

  return (
    <div>
      <div className="between engine-head">
        <div className="status">
          <i className={"dot " + state.cls} />
          <b>{state.text}</b>
        </div>
        <button className="pill" disabled={!engine.supported} onClick={() => void toggle()}>
          {engine.panic ? "Вернуть управление" : engine.enabled ? "Выключить" : "Включить"}
        </button>
      </div>

      {!engine.supported && <p className="muted small">Перехват ввода работает только в Windows. Здесь доступны редактор профилей и симулятор.</p>}
      {engine.error && <p className="err">{engine.error}</p>}
      {engine.panic && <p className="warn small">Сработала аварийная комбинация. Перехват остановлен, все нажатые клавиши отпущены.</p>}

      <div className="row">
        <span className="blabel">Режим</span>
        <select className="field" value={engine.mode} onChange={(e) => void setMode(e.target.value as FairPlayMode)}>
          {MODES.map((m) => (
            <option key={m.id} value={m.id}>{m.label}</option>
          ))}
        </select>
      </div>
      <p className="muted small">{mode.hint}</p>

      {engine.enabled && (
        <>
          <div className="row">
            <span className="blabel">Активное окно</span>
            <span className="mono small">{engine.process ?? "неизвестно"}</span>
            <span className="muted small">{engine.window_title}</span>
          </div>
          <div className="result">
            <span className="muted">Активные слои:</span>
            {engine.active_layers.map((id) => (
              <span className="chip" key={id}>
                <i style={{ background: layerColor(profile, id) }} />
                {profile.layers.find((l) => l.id === id)?.name ?? id}
              </span>
            ))}
          </div>
        </>
      )}

      {dirty && <p className="warn small">Есть несохранённые изменения. Движок использует сохранённый профиль: нажмите Ctrl+S.</p>}
      <p className="muted small">
        Аварийное отключение: <span className="mono">Ctrl + Alt + Shift + Backspace</span>. Движок стартует выключенным при каждом запуске.
      </p>
    </div>
  );
}
