import { useEffect } from "react";
import { useStore, type PageId } from "./store";
import Dashboard from "./pages/Dashboard";
import KeyboardPage from "./pages/Keyboard";
import MousePage from "./pages/Mouse";
import GamesPage from "./pages/Games";
import ProfilesPage from "./pages/Profiles";
import { AnalyticsPage, MacrosPage, SettingsPage } from "./pages/Info";

const NAV: { id: PageId; label: string }[] = [
  { id: "dashboard", label: "Панель" },
  { id: "keyboard", label: "Клавиатура" },
  { id: "mouse", label: "Мышь" },
  { id: "games", label: "Игровой центр" },
  { id: "profiles", label: "Профили и слои" },
  { id: "macros", label: "Макросы" },
  { id: "analytics", label: "Аналитика" },
  { id: "settings", label: "Настройки" },
];

const PAGES: Record<PageId, () => JSX.Element> = {
  dashboard: Dashboard,
  keyboard: KeyboardPage,
  mouse: MousePage,
  games: GamesPage,
  profiles: ProfilesPage,
  macros: MacrosPage,
  analytics: AnalyticsPage,
  settings: SettingsPage,
};

export default function App() {
  const { page, setPage, profile, dirty, saving, error, info, engine, init, save } = useStore();

  useEffect(() => {
    void init();
  }, [init]);

  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      if ((e.ctrlKey || e.metaKey) && e.code === "KeyS") {
        e.preventDefault();
        void useStore.getState().save();
      }
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, []);

  const Page = PAGES[page];

  return (
    <div className="app">
      <aside className="side">
        <div className="brand"><i />STRATA</div>
        <nav className="nav">
          {NAV.map((n, i) => (
            <button key={n.id} className={page === n.id ? "on" : ""} onClick={() => setPage(n.id)}>
              <span className="n">{String(i + 1).padStart(2, "0")}</span>
              {n.label}
            </button>
          ))}
        </nav>
        <div className="foot">
          <div className="mono small muted engine-line">
            <i className={"dot " + (engine?.panic ? "bad" : engine?.enabled ? "ok" : "off")} />
            {engine?.panic ? "движок отключён аварийно" : engine?.enabled ? "движок включён" : "движок выключен"}
          </div>
          <div className="mono small muted">этап {info?.stage ?? "?"} из 9 · v{info?.version ?? ""}</div>
        </div>
      </aside>
      <main>
        <div className="dots" />
        <div className="topbar">
          {error && <span className="err">{error}</span>}
          {dirty && <span className="warn mono small">● не сохранено</span>}
          <button className="pill" disabled={!dirty || saving} onClick={() => void save()}>Сохранить</button>
        </div>
        {profile ? (
          <div className="page" key={page}>
            <Page />
          </div>
        ) : (
          <p className="muted">{error ? "Не удалось загрузить профиль. Запускайте приложение через Tauri: в обычном браузере команды ядра недоступны." : "Загрузка…"}</p>
        )}
      </main>
    </div>
  );
}
