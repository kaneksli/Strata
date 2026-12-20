import { useEffect, useState } from "react";
import * as api from "../api";
import type { ContextDto, GameMode, Gesture, Matcher, Resolved } from "../api";
import { describeAction, GESTURES, layerColor, removeLayer } from "../bindings";
import { PageHead, Section } from "../components/ui";
import { useStore } from "../store";

function describeMatcher(m: Matcher, modeTitle: (m: GameMode) => string) {
  const parts: string[] = [];
  if (m.process) parts.push(`процесс ${m.process}`);
  if (m.window_title_contains) parts.push(`заголовок содержит «${m.window_title_contains}»`);
  if (m.mode) parts.push(`режим ${modeTitle(m.mode)}`);
  return parts.join(" и ");
}

export default function ProfilesPage() {
  const profile = useStore((s) => s.profile)!;
  const modes = useStore((s) => s.modes);
  const editLayerId = useStore((s) => s.editLayerId);
  const setEditLayer = useStore((s) => s.setEditLayer);
  const edit = useStore((s) => s.edit);
  const layer = profile.layers.find((l) => l.id === editLayerId) ?? profile.layers[0];
  const sorted = [...profile.layers].sort((a, b) => b.priority - a.priority);
  const modeTitle = (m: GameMode) => modes.find((x) => x.mode === m)?.title ?? m;
  const nonBase = profile.layers.filter((l) => l.id !== "base");

  // Новый слой
  const [newName, setNewName] = useState("");
  const addLayer = () => {
    const name = newName.trim();
    if (!name) return;
    const id = "layer-" + Date.now().toString(36);
    edit((p) => { p.layers.push({ id, name, priority: 30, bindings: [], pointer: null }); });
    setEditLayer(id);
    setNewName("");
  };

  // Новое правило
  const [rk, setRk] = useState<"process" | "title" | "mode">("process");
  const [rv, setRv] = useState("");
  const [rl, setRl] = useState("");
  const ruleLayer = nonBase.some((l) => l.id === rl) ? rl : nonBase[0]?.id ?? "";
  const ruleValue = rk === "mode" ? rv || "fps" : rv.trim();
  const addRule = () => {
    if (!ruleLayer || !ruleValue) return;
    edit((p) => {
      p.rules.push({
        layer: ruleLayer,
        when: {
          process: rk === "process" ? ruleValue : null,
          window_title_contains: rk === "title" ? ruleValue : null,
          mode: rk === "mode" ? (ruleValue as GameMode) : null,
        },
      });
    });
    setRv("");
  };

  // Симулятор контекста: расчёт делает ядро на Rust
  const [proc, setProc] = useState("");
  const [title, setTitle] = useState("");
  const [mode, setMode] = useState<GameMode | "">("");
  const [manual, setManual] = useState<string[]>([]);
  const [active, setActive] = useState<string[]>([]);
  const [key, setKey] = useState("");
  const [gesture, setGesture] = useState<Gesture>("tap");
  const [resolved, setResolved] = useState<Resolved | null>(null);
  const [simError, setSimError] = useState<string | null>(null);
  const ctx: ContextDto = { process: proc || null, window_title: title || null, mode: mode === "" ? null : mode, manual_layers: manual.filter((id) => profile.layers.some((l) => l.id === id)) };
  const ctxKey = JSON.stringify(ctx);

  useEffect(() => {
    let off = false;
    api.previewLayers(profile, ctx).then((r) => { if (!off) { setActive(r); setSimError(null); } }).catch((e) => { if (!off) setSimError(String(e)); });
    return () => { off = true; };
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [profile, ctxKey]);

  useEffect(() => {
    let off = false;
    if (!key) { setResolved(null); return; }
    api.resolveInput(profile, ctx, key, gesture).then((r) => { if (!off) setResolved(r); }).catch((e) => { if (!off) setSimError(String(e)); });
    return () => { off = true; };
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [profile, ctxKey, key, gesture]);

  return (
    <>
      <PageHead a="Профили" b="и слои" />
      <Section n={1} title="Слои">
        <div className="stack">
          {sorted.map((l) => (
            <div key={l.id} className={"layer" + (l.id === layer.id ? " sel" : "")} onClick={() => setEditLayer(l.id)}>
              <i style={{ background: layerColor(profile, l.id) }} />
              <div><b>{l.name}</b> <span className="mono muted">{l.id}</span></div>
              <span className="mono muted">приоритет {l.priority} · привязок {l.bindings.length}</span>
            </div>
          ))}
        </div>
        <div className="row top">
          <input className="field" placeholder="Название нового слоя" value={newName} onChange={(e) => setNewName(e.target.value)} onKeyDown={(e) => e.key === "Enter" && addLayer()} />
          <button className="pill" disabled={!newName.trim()} onClick={addLayer}>Добавить слой</button>
        </div>
      </Section>

      <Section n={2} title={`Параметры слоя «${layer.name}»`}>
        <div className="row">
          <span className="blabel">Название</span>
          <input className="field" value={layer.name} onChange={(e) => edit((p) => { p.layers.find((l) => l.id === layer.id)!.name = e.target.value; })} />
        </div>
        <div className="row">
          <span className="blabel">Приоритет</span>
          <input className="field narrow" type="number" min={1} max={99} disabled={layer.id === "base"} value={layer.priority}
            onChange={(e) => edit((p) => { p.layers.find((l) => l.id === layer.id)!.priority = Math.max(1, Math.min(99, Number(e.target.value) || 1)); })} />
          <span className="muted small">{layer.id === "base" ? "У базового слоя всегда 0." : "Чем больше число, тем выше слой в стеке."}</span>
        </div>
        {layer.id !== "base" && (
          <button className="ghost" onClick={() => edit((p) => removeLayer(p, layer.id))}>Удалить слой</button>
        )}
      </Section>

      <Section n={3} title="Правила включения">
        {profile.rules.length === 0 && <p className="muted">Правил пока нет. Слои без правил включаются только вручную.</p>}
        {profile.rules.map((r, i) => (
          <div className="rule" key={i}>
            <b>{profile.layers.find((l) => l.id === r.layer)?.name ?? r.layer}</b>
            <span className="muted">{describeMatcher(r.when, modeTitle)}</span>
            <button className="ghost" onClick={() => edit((p) => { p.rules.splice(i, 1); })}>Убрать</button>
          </div>
        ))}
        {nonBase.length > 0 && (
          <div className="row top">
            <select className="field" value={ruleLayer} onChange={(e) => setRl(e.target.value)}>
              {nonBase.map((l) => <option key={l.id} value={l.id}>{l.name}</option>)}
            </select>
            <select className="field" value={rk} onChange={(e) => { setRk(e.target.value as typeof rk); setRv(""); }}>
              <option value="process">Процесс</option>
              <option value="title">Заголовок окна содержит</option>
              <option value="mode">Режим</option>
            </select>
            {rk === "mode" ? (
              <select className="field" value={ruleValue} onChange={(e) => setRv(e.target.value)}>
                {modes.map((m) => <option key={m.mode} value={m.mode}>{m.title}</option>)}
              </select>
            ) : (
              <input className="field mono" placeholder={rk === "process" ? "game.exe" : "часть заголовка"} value={rv} onChange={(e) => setRv(e.target.value)} />
            )}
            <button className="pill" disabled={!ruleValue} onClick={addRule}>Добавить правило</button>
          </div>
        )}
      </Section>

      <Section n={4} title="Симулятор контекста">
        <p className="muted small">Проверка без игры: задайте контекст, и ядро покажет, какие слои включатся и какое действие получит клавиша.</p>
        <div className="row">
          <input className="field mono" placeholder="процесс: cs2.exe" value={proc} onChange={(e) => setProc(e.target.value)} />
          <input className="field" placeholder="часть заголовка окна" value={title} onChange={(e) => setTitle(e.target.value)} />
          <select className="field" value={mode} onChange={(e) => setMode(e.target.value as GameMode | "")}>
            <option value="">режим не задан</option>
            {modes.map((m) => <option key={m.mode} value={m.mode}>{m.title}</option>)}
          </select>
        </div>
        {nonBase.length > 0 && (
          <div className="row">
            <span className="muted">Включены вручную:</span>
            {nonBase.map((l) => (
              <label className="check" key={l.id}>
                <input type="checkbox" checked={manual.includes(l.id)} onChange={(e) => setManual(e.target.checked ? [...manual, l.id] : manual.filter((x) => x !== l.id))} />
                {l.name}
              </label>
            ))}
          </div>
        )}
        <div className="result">
          <span className="muted">Активные слои, сверху вниз:</span>
          {active.map((id) => (
            <span className="chip" key={id}><i style={{ background: layerColor(profile, id) }} />{profile.layers.find((l) => l.id === id)?.name ?? id}</span>
          ))}
        </div>
        <div className="row">
          <input className="field mono" readOnly placeholder="нажмите клавишу для проверки…" value={key}
            onKeyDown={(e) => { if (e.key === "Tab") return; e.preventDefault(); setKey(e.code); }} />
          <select className="field" value={gesture} onChange={(e) => setGesture(e.target.value as Gesture)}>
            {GESTURES.map((g) => <option key={g.id} value={g.id}>{g.label}</option>)}
          </select>
          {key && <button className="ghost" onClick={() => setKey("")}>Сбросить</button>}
        </div>
        {key && (
          <div className="result">
            {resolved
              ? <span>{key}: <b>{describeAction(resolved.action, profile)}</b> <span className="muted">· решил слой «{profile.layers.find((l) => l.id === resolved.layer_id)?.name}»</span></span>
              : <span className="muted">{key}: клавиша работает как обычно</span>}
          </div>
        )}
        {simError && <p className="err">{simError}</p>}
      </Section>
    </>
  );
}
