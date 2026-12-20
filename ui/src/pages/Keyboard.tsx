import { BindingEditor } from "../components/BindingEditor";
import { KeyboardSvg } from "../components/KeyboardSvg";
import { DeviceList } from "../components/DeviceList";
import { FeatureRows, LayerPicker, PageHead, Section } from "../components/ui";
import { layerColor } from "../bindings";
import { useStore } from "../store";

export default function KeyboardPage() {
  const profile = useStore((s) => s.profile)!;
  const editLayerId = useStore((s) => s.editLayerId);
  const selected = useStore((s) => s.selectedInput);
  const selectInput = useStore((s) => s.selectInput);
  const layer = profile.layers.find((l) => l.id === editLayerId)!;
  const isKey = (i: string) => !i.startsWith("Mouse");
  const here = new Set(layer.bindings.map((b) => b.input).filter(isKey));
  const elsewhere = new Set(
    profile.layers.filter((l) => l.id !== layer.id).flatMap((l) => l.bindings.map((b) => b.input)).filter((i) => isKey(i) && !here.has(i)),
  );
  const sel = selected && isKey(selected) ? selected : null;

  return (
    <>
      <PageHead a="Клавиатура" b="и привязки" />
      <Section n={1} title="Слой">
        <LayerPicker />
      </Section>
      <Section n={2} title="Схема">
        <KeyboardSvg selected={sel} onSelect={selectInput} here={here} elsewhere={elsewhere} color={layerColor(profile, layer.id)} />
        <p className="muted small">Заполненная точка: клавиша переназначена в этом слое. Пустая: в другом слое. Подсветка нажатий в реальном времени появится вместе с чтением ввода (этап 4).</p>
      </Section>
      <Section n={3} title="Привязка">
        {sel ? <BindingEditor input={sel} /> : <p className="muted">Выберите клавишу на схеме.</p>}
      </Section>
      <Section n={4} title="Подключённое устройство">
        <DeviceList kind="keyboard" />
      </Section>
      <Section n={5} title="Функции клавиатуры">
        <FeatureRows ids={["key_behaviors", "per_device_remap", "ergo_radar", "layer_glow"]} />
      </Section>
    </>
  );
}
