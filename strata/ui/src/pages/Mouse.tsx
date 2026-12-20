import { BindingEditor } from "../components/BindingEditor";
import { MouseSvg } from "../components/MouseSvg";
import { DeviceList } from "../components/DeviceList";
import { FeatureRows, LayerPicker, PageHead, Section } from "../components/ui";
import { layerColor } from "../bindings";
import { useStore } from "../store";

export default function MousePage() {
  const profile = useStore((s) => s.profile)!;
  const editLayerId = useStore((s) => s.editLayerId);
  const selected = useStore((s) => s.selectedInput);
  const selectInput = useStore((s) => s.selectInput);
  const edit = useStore((s) => s.edit);
  const layer = profile.layers.find((l) => l.id === editLayerId)!;
  const isMouse = (i: string) => i.startsWith("Mouse");
  const here = new Set(layer.bindings.map((b) => b.input).filter(isMouse));
  const elsewhere = new Set(
    profile.layers.filter((l) => l.id !== layer.id).flatMap((l) => l.bindings.map((b) => b.input)).filter((i) => isMouse(i) && !here.has(i)),
  );
  const sel = selected && isMouse(selected) ? selected : null;
  const p = layer.pointer;
  const patch = (fn: (l: typeof layer) => void) => edit((pr) => fn(pr.layers.find((l) => l.id === editLayerId)!));

  return (
    <>
      <PageHead a="Мышь" b="и указатель" />
      <Section n={1} title="Слой">
        <LayerPicker />
      </Section>
      <Section n={2} title="Кнопки">
        <div className="split">
          <MouseSvg selected={sel} onSelect={selectInput} here={here} elsewhere={elsewhere} color={layerColor(profile, layer.id)} />
          <div>
            {sel ? <BindingEditor input={sel} /> : <p className="muted">Выберите кнопку на схеме.</p>}
          </div>
        </div>
      </Section>
      <Section n={3} title="Указатель Windows (Pointer Guard)">
        <label className="check">
          <input
            type="checkbox"
            checked={!!p}
            onChange={(e) => patch((l) => { l.pointer = e.target.checked ? { speed: 10, enhance_precision: false } : null; })}
          />
          Менять настройки указателя в этом слое
        </label>
        {p && (
          <div className="pointer">
            <div className="row">
              <span className="blabel">Скорость</span>
              <input type="range" min={1} max={20} value={p.speed} onChange={(e) => patch((l) => { l.pointer!.speed = Number(e.target.value); })} />
              <span className="mono">{p.speed}</span>
            </div>
            <label className="check">
              <input type="checkbox" checked={p.enhance_precision} onChange={(e) => patch((l) => { l.pointer!.enhance_precision = e.target.checked; })} />
              Повышенная точность установки указателя (ускорение)
            </label>
          </div>
        )}
        <p className="muted small">Настройки сохраняются в профиле. Они применяются к Windows, когда включён движок ввода (панель), и возвращаются при выключении или выходе. Изменения действуют до конца сеанса Windows и не записываются в систему. Скорость 10 соответствует значению по умолчанию.</p>
      </Section>
      <Section n={4} title="Подключённое устройство">
        <DeviceList kind="mouse" />
      </Section>
      <Section n={5} title="Функции мыши">
        <FeatureRows ids={["pointer_guard", "sens_bridge", "signal_lab", "hardware_adapters"]} />
      </Section>
    </>
  );
}
