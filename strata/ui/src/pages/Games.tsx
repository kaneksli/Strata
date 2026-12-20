import { useState } from "react";
import type { GameMode } from "../api";
import { FeatureRows, PageHead, Section } from "../components/ui";
import { useStore } from "../store";

export default function GamesPage() {
  const profile = useStore((s) => s.profile)!;
  const modes = useStore((s) => s.modes);
  const addTemplate = useStore((s) => s.addTemplate);
  const edit = useStore((s) => s.edit);
  const added = modes.filter((m) => profile.layers.some((l) => l.id === m.layer_id));
  const [proc, setProc] = useState("");
  const [mode, setMode] = useState<GameMode | "">("");
  const target = added.find((m) => m.mode === mode) ?? added[0];
  const procRules = profile.rules.filter((r) => r.when.process && !r.when.mode && !r.when.window_title_contains);

  const bind = () => {
    const name = proc.trim();
    if (!name || !target) return;
    edit((p) => {
      p.rules.push({ layer: target.layer_id, when: { process: name, window_title_contains: null, mode: null } });
    });
    setProc("");
  };

  return (
    <>
      <PageHead a="Игровой" b="центр" />
      <Section n={1} title="Режимы">
        {modes.map((m) => {
          const has = profile.layers.some((l) => l.id === m.layer_id);
          return (
            <div className="frow" key={m.mode}>
              <div className="fname">{m.title}</div>
              <div className="between">
                <p className="fdesc">{m.description}</p>
                <button className="ghost" disabled={has} onClick={() => addTemplate(m.mode)}>
                  {has ? "Добавлен" : "Добавить слой"}
                </button>
              </div>
            </div>
          );
        })}
        <p className="muted small">Шаблон создаёт слой с приоритетом 20 и правило по режиму. Дальше его можно править на страницах клавиатуры и мыши.</p>
      </Section>
      <Section n={2} title="Привязка игры к режиму">
        {added.length === 0 ? (
          <p className="muted">Сначала добавьте хотя бы один режим.</p>
        ) : (
          <div className="row">
            <input className="field mono" placeholder="cs2.exe" value={proc} onChange={(e) => setProc(e.target.value)} />
            <select className="field" value={target?.mode} onChange={(e) => setMode(e.target.value as GameMode)}>
              {added.map((m) => (
                <option key={m.mode} value={m.mode}>{m.title}</option>
              ))}
            </select>
            <button className="pill" disabled={!proc.trim()} onClick={bind}>Привязать</button>
          </div>
        )}
        {procRules.map((r) => {
          const i = profile.rules.indexOf(r);
          return (
            <div className="rule" key={i}>
              <span className="mono">{r.when.process}</span>
              <span className="muted">→ {profile.layers.find((l) => l.id === r.layer)?.name}</span>
              <button className="ghost" onClick={() => edit((p) => { p.rules.splice(i, 1); })}>Убрать</button>
            </div>
          );
        })}
        <p className="muted small">Привязки по процессу работают, когда включён движок ввода (панель): он следит за активным окном и включает нужный слой.</p>
      </Section>
      <Section n={3} title="Возможности центра">
        <FeatureRows ids={["game_modes", "fair_play_shield", "flight_recorder", "radial_overlay"]} />
      </Section>
    </>
  );
}
