import type { ReactNode } from "react";
import { invoke } from "@tauri-apps/api/core";
import { useEffect, useState } from "react";
import { tr } from "../i18n/tr";
import { PageHeader } from "../components/PageHeader";
import { Logo } from "../components/TitleBar";

interface AppInfo {
  name: string;
  version: string;
  developer: string;
  contact: string;
}

export function SettingsPage() {
  const [info, setInfo] = useState<AppInfo | null>(null);

  useEffect(() => {
    invoke<AppInfo>("app_info").then(setInfo).catch(() => setInfo(null));
  }, []);

  return (
    <div className="p-8 max-w-3xl space-y-6 overflow-y-auto h-full">
      <PageHeader title={tr.settings.title} />

      <Section title={tr.settings.general}>
        <Row label={tr.settings.language}>
          <select className="h-9 px-3 rounded-lg bg-panel-2 border border-line text-sm outline-none">
            <option>Türkçe</option>
            <option>English</option>
          </select>
        </Row>
        <Row label={tr.settings.dataDir}>
          <code className="text-xs text-muted">E:\Viento\data ({tr.common.soon})</code>
        </Row>
      </Section>

      <Section title={tr.settings.java}>
        <Row label={tr.settings.javaAuto}>
          <input type="checkbox" defaultChecked className="accent-[#3ec5e8] w-4 h-4" />
        </Row>
        <Row label={tr.settings.memory}>
          <span className="text-sm">4 GB</span>
        </Row>
      </Section>

      <Section title={tr.settings.about}>
        <div className="flex items-center gap-3 mb-4">
          <Logo size={34} />
          <div>
            <div className="font-bold">Viento Client</div>
            <div className="text-xs text-muted">
              {tr.settings.version} {info?.version ?? "0.1.0"} · {tr.settings.license}: MIT
            </div>
          </div>
        </div>
        <Row label={tr.settings.developer}>
          <span className="text-sm">{info?.developer ?? "Yokedicibler"}</span>
        </Row>
        <Row label={tr.settings.contact}>
          <span className="text-sm">{info?.contact ?? "vientoclient@gmail.com"}</span>
        </Row>
        <p className="text-xs text-muted mt-4">{tr.settings.telemetry}</p>
        <div className="mt-4 rounded-xl bg-panel-2 border border-line p-4 text-[11px] leading-relaxed text-muted space-y-2">
          <p>{tr.settings.disclaimerEn}</p>
          <p>{tr.settings.disclaimerTr}</p>
        </div>
      </Section>
    </div>
  );
}

function Section({ title, children }: { title: string; children: ReactNode }) {
  return (
    <section className="rounded-2xl bg-panel border border-line p-5">
      <h2 className="text-sm font-semibold mb-3">{title}</h2>
      <div className="divide-y divide-line">{children}</div>
    </section>
  );
}

function Row({ label, children }: { label: string; children: ReactNode }) {
  return (
    <div className="flex items-center justify-between py-3">
      <span className="text-sm text-muted">{label}</span>
      {children}
    </div>
  );
}
