import { useState } from "react";
import * as api from "../api";
import type { Passport, ProbeReport } from "../api";
import { LightingPanel } from "./LightingPanel";
import { useStore } from "../store";

function Device({ d, withLighting }: { d: Passport; withLighting: boolean }) {
  const [report, setReport] = useState<ProbeReport | null>(null);
  const [busy, setBusy] = useState(false);
  const [err, setErr] = useState<string | null>(null);
  const [copied, setCopied] = useState(false);

  const probe = async () => {
    setBusy(true);
    setErr(null);
    try {
      setReport(await api.probeDevice(d.vendor_id, d.product_id));
    } catch (e) {
      setErr(String(e));
    } finally {
      setBusy(false);
    }
  };

  const copy = async () => {
    if (!report) return;
    await navigator.clipboard.writeText(report.text);
    setCopied(true);
    setTimeout(() => setCopied(false), 1500);
  };

  const reasons = [...new Set(d.capabilities.filter((c) => !c.available && c.reason).map((c) => c.reason!))];
  const lighting = d.capabilities.some((c) => c.id === "lighting" && c.available && c.experimental);

  return (
    <div className="device">
      <div className="between">
        <div>
          <b>{d.display_name}</b> <span className="mono muted">{d.id}</span>
          <div className="small muted">
            {d.kind === "keyboard" ? "клавиатура" : "мышь"} · адаптер {d.adapter}
          </div>
        </div>
        <button className="ghost" disabled={busy} onClick={() => void probe()}>
          {busy ? "Читаю…" : "Снять отчёт HID"}
        </button>
      </div>
      <div className="caps">
        {d.capabilities.map((c) => (
          <div key={c.id} className={"cap" + (c.available ? " on" : "")}>
            <i />
            {c.title}
            {c.experimental && <span className="tag">ЭКСПЕРИМЕНТ</span>}
          </div>
        ))}
      </div>
      {reasons.map((r) => (
        <p className="small muted" key={r}>Недоступно: {r}</p>
      ))}
      <div className="small muted">
        Интерфейсы:{" "}
        {d.interfaces.map((i, n) => (
          <span key={n} className="iface">
            {i.interface_number === null ? "?" : `MI_${String(i.interface_number).padStart(2, "0")}`} {i.role}
          </span>
        ))}
      </div>
      {err && <p className="err">{err}</p>}
      {withLighting && lighting && <LightingPanel d={d} />}
      {report && (
        <div className="report">
          <div className="between">
            <span className="small muted">Отчёт читает описание каналов устройства и ничего в него не отправляет. Путей и серийных номеров в тексте нет.</span>
            <button className="ghost" onClick={() => void copy()}>{copied ? "Скопировано" : "Копировать"}</button>
          </div>
          <pre>{report.text}</pre>
        </div>
      )}
    </div>
  );
}

/** Паспорта подключённых устройств. Обновляются при подключении и отключении. */
export function DeviceList({ kind, withLighting = false }: { kind?: "keyboard" | "mouse"; withLighting?: boolean }) {
  const devices = useStore((s) => s.devices);
  const error = useStore((s) => s.devicesError);
  const list = kind ? devices.filter((d) => d.kind === kind) : devices;
  if (error) return <p className="err">Не удалось получить список устройств: {error}</p>;
  if (list.length === 0) return <p className="muted">Подходящих устройств не найдено. Список обновляется сам при подключении.</p>;
  return (
    <div>
      {list.map((d) => (
        <Device key={d.id} d={d} withLighting={withLighting} />
      ))}
    </div>
  );
}
