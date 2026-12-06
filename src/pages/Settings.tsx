import type { ReactNode } from "react";
import { invoke } from "@tauri-apps/api/core";
import { useEffect, useState } from "react";
import { tr } from "../i18n/tr";
import { PageHeader } from "../components/PageHeader";
import { Logo } from "../components/TitleBar";
import { isTauri } from "../lib/accounts";
import { PerfModeCards, type PerfMode } from "../components/PerfModePicker";
import { SmartOptimization } from "../components/SmartOptimization";
import { Loader2 } from "lucide-react";
import { InviteSettings, VientoAccountSettings } from "../lib/invite";

interface AppInfo {
  name: string;
  version: string;
  developer: string;
  contact: string;
}

function currentLang(): string {
  try {
    return localStorage.getItem("viento.lang") ?? "tr";
  } catch {
    return "tr";
  }
}

interface SettingsData {
  data_dir: string | null;
  ram_mb: number;
  extra_jvm_args: string;
  download_limit_kbps: number;
  performance_mode?: string | null;
  viento_hud?: boolean;
  discord_rpc?: boolean;
  emotes?: boolean;
  cosmetics?: boolean;
}
interface SettingsView {
  settings: SettingsData;
  data_dir: string;
  data_dir_ascii: boolean;
}

export function SettingsPage() {
  const [info, setInfo] = useState<AppInfo | null>(null);
  const [view, setView] = useState<SettingsView | null>(null);
  const [dataDir, setDataDir] = useState("");
  const [ram, setRam] = useState(4096);
  const [jvmArgs, setJvmArgs] = useState("");
  const [limit, setLimit] = useState(0);
  const [perfMode, setPerfMode] = useState<PerfMode | null>(null);
  const [hud, setHud] = useState(true);
  const [rpc, setRpc] = useState(true);
  const [emotes, setEmotes] = useState(true);
  const [cosmetics, setCosmetics] = useState(false);
  const [perfBusy, setPerfBusy] = useState(false);
  const [perfDone, setPerfDone] = useState(false);

  const switchMode = async (m: PerfMode) => {
    if (m === perfMode) return;
    setPerfBusy(true);
    setPerfDone(false);
    try {
      apply(await invoke<SettingsView>("set_performance_mode", { mode: m }));
      setPerfDone(true);
    } finally {
      setPerfBusy(false);
    }
  };
  const [saved, setSaved] = useState(false);

  const apply = (v: SettingsView) => {
    setView(v);
    setDataDir(v.settings.data_dir ?? "");
    setRam(v.settings.ram_mb);
    setJvmArgs(v.settings.extra_jvm_args);
    setLimit(v.settings.download_limit_kbps ?? 0);
    setPerfMode((v.settings.performance_mode as PerfMode | null) ?? null);
    setHud(v.settings.viento_hud ?? true);
    setRpc(v.settings.discord_rpc ?? true);
    setEmotes(v.settings.emotes ?? true);
    setCosmetics(v.settings.cosmetics ?? false);
  };

  useEffect(() => {
    if (!isTauri()) return;
    invoke<AppInfo>("app_info").then(setInfo).catch(() => setInfo(null));
    invoke<SettingsView>("get_settings").then(apply).catch(() => {});
  }, []);

  const save = async () => {
    const settings: SettingsData = {
      data_dir: dataDir.trim() || null,
      ram_mb: ram,
      extra_jvm_args: jvmArgs,
      download_limit_kbps: limit,
      performance_mode: perfMode,
      viento_hud: hud,
      discord_rpc: rpc,
      emotes,
      cosmetics,
    };
    apply(await invoke<SettingsView>("save_settings", { settings }));
    setSaved(true);
    setTimeout(() => setSaved(false), 2000);
  };

  return (
    <div className="p-8 max-w-3xl space-y-6 overflow-y-auto h-full">
      <PageHeader title={tr.settings.title} />

      <Section title={tr.invite.section}>
        <InviteSettings />
      </Section>

      <Section title={tr.vaccount.vTitle}>
        <p className="text-xs text-muted mb-3">{tr.vaccount.vDesc}</p>
        <VientoAccountSettings />
      </Section>

      <Section title={tr.settings.general}>
        <Row label={tr.settings.language}>
          <select
            defaultValue={currentLang()}
            onChange={(e) => {
              try {
                localStorage.setItem("viento.lang", e.target.value);
              } catch {
                /* ignore */
              }
              window.location.reload();
            }}
            className="h-9 px-3 rounded-lg bg-panel-2 border border-line text-sm outline-none"
          >
            <option value="tr">Türkçe</option>
            <option value="en">English</option>
          </select>
        </Row>
        <div className="py-3 space-y-2">
          <div className="flex items-center justify-between">
            <span className="text-sm text-muted">{tr.settings.dataDir}</span>
            {view && !view.data_dir_ascii && <span className="text-[11px] text-warn">{tr.settings.nonAscii}</span>}
          </div>
          <input
            value={dataDir}
            onChange={(e) => setDataDir(e.target.value)}
            placeholder={view?.data_dir ?? ""}
            className="w-full h-9 px-3 rounded-lg bg-panel-2 border border-line text-sm outline-none focus:border-accent/60 font-mono"
          />
          <p className="text-[11px] text-muted">
            {tr.settings.dataDirNow}: <code>{view?.data_dir ?? "-"}</code>
          </p>
        </div>
        <div className="py-3 space-y-2">
          <div className="flex items-center justify-between text-sm">
            <span className="text-muted">{tr.settings.downloadLimit}</span>
            <span>{limit === 0 ? tr.settings.unlimited : `${limit} KB/s`}</span>
          </div>
          <div className="flex gap-2 flex-wrap">
            {[0, 256, 512, 1024, 2048, 5120].map((v) => (
              <button
                key={v}
                onClick={() => setLimit(v)}
                className={`h-8 px-3 rounded-lg text-xs border ${
                  limit === v ? "border-accent bg-accent/15 text-text" : "border-line bg-panel-2 text-muted hover:text-text"
                }`}
              >
                {v === 0 ? tr.settings.unlimited : v >= 1024 ? `${v / 1024} MB/s` : `${v} KB/s`}
              </button>
            ))}
          </div>
          <p className="text-[11px] text-muted">{tr.settings.downloadLimitHint}</p>
        </div>
      </Section>

      <Section title={tr.opt.title}>
        <div className="pb-4">
          <SmartOptimization onScanned={async () => apply(await invoke<SettingsView>("get_settings"))} />
        </div>
      </Section>

      <Section title={tr.perf.title}>
        <div className="py-3 space-y-3">
          <PerfModeCards value={perfMode} onPick={switchMode} busy={perfBusy} />
          <p className="text-[11px] text-muted leading-relaxed">{tr.perf.switchHint}</p>
          {perfBusy && (
            <p className="text-xs text-muted flex items-center gap-2">
              <Loader2 size={14} className="animate-spin" /> {tr.perf.applying}
            </p>
          )}
          {perfDone && <p className="text-xs text-good">{tr.perf.applied}</p>}
        </div>
      </Section>

      <Section title={tr.hud.title}>
        <Row label={tr.hud.toggle}>
          <input type="checkbox" checked={hud} onChange={(e) => setHud(e.target.checked)} className="accent-[#3ec5e8] w-4 h-4" />
        </Row>
        <p className="text-[11px] text-muted pb-3 leading-relaxed">{tr.hud.hint}</p>
      </Section>

      <Section title={tr.settings.extrasTitle}>
        <Row label={tr.settings.emotes}>
          <input type="checkbox" checked={emotes} onChange={(e) => setEmotes(e.target.checked)} className="accent-[#3ec5e8] w-4 h-4" />
        </Row>
        <p className="text-[11px] text-muted pb-3 leading-relaxed">{tr.settings.emotesHint}</p>
        <Row label={tr.settings.cosmetics}>
          <input type="checkbox" checked={cosmetics} onChange={(e) => setCosmetics(e.target.checked)} className="accent-[#3ec5e8] w-4 h-4" />
        </Row>
        <p className="text-[11px] text-muted pb-3 leading-relaxed">{tr.settings.cosmeticsHint}</p>
      </Section>

      <Section title="Discord">
        <Row label={tr.settings.discordRpc}>
          <input type="checkbox" checked={rpc} onChange={(e) => setRpc(e.target.checked)} className="accent-[#3ec5e8] w-4 h-4" />
        </Row>
        <p className="text-[11px] text-muted pb-3 leading-relaxed">{tr.settings.discordRpcHint}</p>
      </Section>

      <Section title={tr.settings.java}>
        <Row label={tr.settings.javaAuto}>
          <span className="text-xs text-good">{tr.settings.javaAutoOn}</span>
        </Row>
        <div className="py-3">
          <div className="flex items-center justify-between text-sm">
            <span className="text-muted">{tr.settings.memory}</span>
            <span>{(ram / 1024).toFixed(1)} GB</span>
          </div>
          <input
            type="range"
            min={1024}
            max={16384}
            step={512}
            value={ram}
            onChange={(e) => setRam(Number(e.target.value))}
            className="w-full mt-2 accent-[#3ec5e8]"
          />
        </div>
        <div className="py-3 space-y-2">
          <span className="text-sm text-muted">{tr.settings.jvmArgs}</span>
          <input
            value={jvmArgs}
            onChange={(e) => setJvmArgs(e.target.value)}
            className="w-full h-9 px-3 rounded-lg bg-panel-2 border border-line text-sm outline-none focus:border-accent/60 font-mono"
          />
        </div>
        <div className="pt-3 flex items-center gap-3">
          <button onClick={save} className="h-9 px-4 rounded-lg bg-accent text-[#04202a] text-sm font-semibold hover:brightness-110">
            {tr.settings.save}
          </button>
          {saved && <span className="text-xs text-good">{tr.settings.saved}</span>}
        </div>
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
