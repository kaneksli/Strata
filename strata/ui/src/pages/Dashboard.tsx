import { layerColor } from "../bindings";
import { DeviceList } from "../components/DeviceList";
import { EnginePanel } from "../components/EnginePanel";
import { PageHead, Section } from "../components/ui";
import { useStore } from "../store";

export default function Dashboard() {
  const profile = useStore((s) => s.profile)!;
  const features = useStore((s) => s.features);
  const info = useStore((s) => s.info);
  const setPage = useStore((s) => s.setPage);
  const stage = info?.stage ?? 0;
  const sorted = [...profile.layers].sort((a, b) => b.priority - a.priority);
  const bindings = profile.layers.reduce((n, l) => n + l.bindings.length, 0);
  const working = features.filter((f) => f.stage <= stage).length;

  return (
    <>
      <PageHead a="Панель" b="управления" />
      <Section n={1} title="Движок ввода">
        <EnginePanel />
      </Section>
      <Section n={2} title="Профиль">
        <div className="stats">
          <div><b>{profile.name}</b><span>профиль</span></div>
          <div><b>{profile.layers.length}</b><span>слоёв</span></div>
          <div><b>{profile.rules.length}</b><span>правил включения</span></div>
          <div><b>{bindings}</b><span>привязок</span></div>
        </div>
      </Section>
      <Section n={3} title="Стек слоёв">
        <div className="stack">
          {sorted.map((l) => (
            <div className="layer" key={l.id} onClick={() => { useStore.getState().setEditLayer(l.id); setPage("profiles"); }}>
              <i style={{ background: layerColor(profile, l.id) }} />
              <div><b>{l.name}</b> <span className="mono muted">{l.id}</span></div>
              <span className="mono muted">приоритет {l.priority}</span>
            </div>
          ))}
        </div>
        <p className="muted small">Верхний слой побеждает. Цвет слоя: серый база, жёлтый программа, голубой режим, фиолетовый ручной.</p>
      </Section>
      <Section n={4} title={`Готовность функций: ${working} из ${features.length}`}>
        <div className="cells">
          {features.map((f) => (
            <div key={f.id} className={"cell" + (f.stage <= stage ? " on" : "")} title={`${f.title}: ${f.stage <= stage ? "работает" : "этап " + f.stage}`} />
          ))}
        </div>
        <p className="muted small">Сейчас этап {stage} из 9. Остальные функции включатся на этапах 5–7.</p>
      </Section>
      <Section n={5} title="Устройства">
        <DeviceList />
        <p className="muted small">Возможности показывают, что технически можно делать с устройством. Часть из них включится на этапе 5. DPI, опрос и подсветка недоступны, пока не проверен протокол конкретной модели.</p>
      </Section>
    </>
  );
}
