import { FeatureRows, PageHead, Section } from "../components/ui";
import { useStore } from "../store";

export function MacrosPage() {
  return (
    <>
      <PageHead a="Макросы" b="и сценарии" />
      <Section n={1} title="Что будет в редакторе">
        <FeatureRows ids={["macro_studio", "safe_sharing"]} />
      </Section>
      <p className="muted small">Редактор макросов появится на этапе 5. Привязки клавиш к макросам уже учтены в модели профиля.</p>
    </>
  );
}

export function AnalyticsPage() {
  return (
    <>
      <PageHead a="Аналитика" b="ввода" />
      <Section n={1} title="Что будет собираться">
        <FeatureRows ids={["input_analytics", "signal_lab", "ergo_radar"]} />
      </Section>
      <p className="muted small">Сбор статистики требует чтения ввода из Windows и появится на этапе 5. Пока никаких данных о вашем вводе не собирается.</p>
    </>
  );
}

export function SettingsPage() {
  const profile = useStore((s) => s.profile)!;
  const info = useStore((s) => s.info);
  const edit = useStore((s) => s.edit);
  return (
    <>
      <PageHead a="Настройки" b="приложения" />
      <Section n={1} title="Профиль">
        <div className="row">
          <span className="blabel">Название</span>
          <input className="field" value={profile.name} onChange={(e) => edit((p) => { p.name = e.target.value; })} />
        </div>
        <div className="row">
          <span className="blabel">Файл</span>
          <span className="mono small">{info?.profile_path}</span>
        </div>
        <p className="muted small">Профиль хранится в читаемом TOML. Запись атомарная: сбой при сохранении не портит прежний файл.</p>
      </Section>
      <Section n={2} title="О программе">
        <div className="row"><span className="blabel">Версия</span><span className="mono">{info?.version}</span></div>
        <div className="row"><span className="blabel">Этап</span><span className="mono">{info?.stage} из 9</span></div>
      </Section>
    </>
  );
}
