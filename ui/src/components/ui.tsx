import type { ReactNode } from "react";
import type { Feature } from "../api";
import { useStore } from "../store";

export function Section({ n, title, children }: { n: number; title: string; children: ReactNode }) {
  return (
    <section className="sec">
      <h3>
        <span className="num">{n}.</span>
        {title}
      </h3>
      {children}
    </section>
  );
}

/** Двухтонный заголовок: первое слово яркое, остальное приглушённое. */
export function PageHead({ a, b }: { a: string; b: string }) {
  return (
    <h1 className="title">
      <span>{a}</span> {b}
    </h1>
  );
}

const PRIO = { must_have: "MUST HAVE", advanced: "ADVANCED", experimental: "EXPERIMENTAL" } as const;

/** Строки функций из каталога: что делает функция и когда она заработает. */
export function FeatureRows({ ids }: { ids: string[] }) {
  const features = useStore((s) => s.features);
  const stage = useStore((s) => s.info?.stage ?? 0);
  const list = ids.map((id) => features.find((f) => f.id === id)).filter((f): f is Feature => !!f);
  return (
    <div>
      {list.map((f) => {
        const working = f.stage <= stage;
        return (
          <div className="frow" key={f.id}>
            <div>
              <div className="fname">{f.title}</div>
              <div>
                <span className="tag">{PRIO[f.priority]}</span>
                <span className={"tag" + (working ? " ok" : "")}>{working ? "РАБОТАЕТ" : `ЭТАП ${f.stage}`}</span>
                {f.needs_device_support && <span className="tag">НУЖНА МОДЕЛЬ</span>}
              </div>
            </div>
            <p className="fdesc">{f.description}</p>
          </div>
        );
      })}
    </div>
  );
}

export function LayerPicker() {
  const profile = useStore((s) => s.profile)!;
  const editLayerId = useStore((s) => s.editLayerId);
  const setEditLayer = useStore((s) => s.setEditLayer);
  const sorted = [...profile.layers].sort((a, b) => b.priority - a.priority);
  return (
    <div className="row">
      <span className="muted">Редактируется слой</span>
      <select className="field" value={editLayerId} onChange={(e) => setEditLayer(e.target.value)}>
        {sorted.map((l) => (
          <option key={l.id} value={l.id}>
            {l.name} · приоритет {l.priority}
          </option>
        ))}
      </select>
    </div>
  );
}
