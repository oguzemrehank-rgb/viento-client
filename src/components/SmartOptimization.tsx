import { invoke } from "@tauri-apps/api/core";
import { ChevronDown, Cpu, Gauge, Info, Loader2, MemoryStick, MonitorSmartphone, ScanLine, Wifi } from "lucide-react";
import { useEffect, useState } from "react";
import { tr } from "../i18n/tr";
import { isTauri } from "../lib/accounts";

export interface Categories {
  weak_gpu: boolean;
  weak_cpu: boolean;
  low_ram: boolean;
  slow_net: boolean;
  strong: boolean;
}
interface Hardware {
  cpu: string;
  cores: number;
  threads: number;
  ram_mb: number;
  gpu: string;
  vram_mb: number | null;
  gpu_integrated: boolean;
  ping_ms: number | null;
}
export interface ScanResult {
  hardware: Hardware;
  categories: Categories;
  mods: string[];
  ram_mb: number;
}

/** Friendly names for the optimization mods (Modrinth slugs). */
const MOD_NAMES: Record<string, string> = {
  sodium: "Sodium",
  lithium: "Lithium",
  "ferrite-core": "FerriteCore",
  immediatelyfast: "ImmediatelyFast",
  entityculling: "EntityCulling",
  modernfix: "ModernFix",
  "dynamic-fps": "Dynamic FPS",
  moreculling: "More Culling",
  badoptimizations: "BadOptimizations",
  "c2me-fabric": "C2ME",
  scalablelux: "ScalableLux",
  noisium: "Noisium",
  "vmp-fabric": "VMP",
  clumps: "Clumps",
  memoryleakfix: "MemoryLeakFix",
  krypton: "Krypton",
  iris: "Iris (shader)",
  "sodium-extra": "Sodium Extra",
};

const CAT_KEYS: (keyof Categories)[] = ["weak_gpu", "weak_cpu", "low_ram", "slow_net", "strong"];

const gb = (mb: number) => `${(mb / 1024).toFixed(mb >= 10240 ? 0 : 1)} GB`;

/** Hardware scan + weak-area categories + resulting mod plan. Used in Settings and on first start. */
export function SmartOptimization({ onScanned }: { onScanned?: (r: ScanResult) => void }) {
  const [plan, setPlan] = useState<ScanResult | null>(null);
  const [enabled, setEnabled] = useState(true);
  const [withPing, setWithPing] = useState(false);
  const [busy, setBusy] = useState<"scan" | "apply" | null>(null);
  const [note, setNote] = useState<string | null>(null);

  useEffect(() => {
    if (!isTauri()) return;
    invoke<ScanResult | null>("optimization_plan").then(setPlan).catch(() => {});
    invoke<{ settings: { optimization?: boolean } }>("get_settings")
      .then((v) => setEnabled(v.settings.optimization ?? true))
      .catch(() => {});
  }, []);

  const scan = async () => {
    setBusy("scan");
    setNote(null);
    try {
      const r = await invoke<ScanResult>("scan_hardware", { withPing });
      setPlan(r);
      onScanned?.(r);
      await apply(true, r.categories);
      setNote(tr.opt.scanned.replace("{ram}", gb(r.ram_mb)));
    } catch (e) {
      setNote(String((e as { detail?: string })?.detail ?? e));
    } finally {
      setBusy(null);
    }
  };

  const apply = async (on: boolean, categories: Categories | null) => {
    setBusy("apply");
    try {
      await invoke("set_optimization", { enabled: on, categories });
      setEnabled(on);
      setPlan(await invoke<ScanResult | null>("optimization_plan"));
    } finally {
      setBusy(null);
    }
  };

  const toggleCat = (k: keyof Categories) => {
    if (!plan) return;
    const c = { ...plan.categories, [k]: !plan.categories[k] };
    if (k === "strong" && c.strong) Object.assign(c, { weak_gpu: false, weak_cpu: false, low_ram: false });
    else if (k !== "strong" && k !== "slow_net" && c[k]) c.strong = false;
    apply(enabled, c);
  };

  const h = plan?.hardware;
  return (
    <div className="space-y-3">
      <p className="text-[11px] text-muted leading-relaxed">{tr.opt.intro}</p>

      <div className="flex items-center gap-3 flex-wrap">
        <button
          disabled={busy !== null}
          onClick={scan}
          className="h-10 px-4 rounded-xl bg-accent text-[#04202a] text-sm font-semibold flex items-center gap-2 disabled:opacity-50"
        >
          {busy === "scan" ? <Loader2 size={16} className="animate-spin" /> : <ScanLine size={16} />}
          {plan ? tr.opt.rescan : tr.opt.scan}
        </button>
        <label className="flex items-center gap-2 text-xs text-muted">
          <input type="checkbox" checked={withPing} onChange={(e) => setWithPing(e.target.checked)} className="accent-[#3ec5e8]" />
          {tr.opt.withPing}
        </label>
        <label className="flex items-center gap-2 text-xs text-muted ml-auto">
          <input
            type="checkbox"
            checked={enabled}
            disabled={busy !== null}
            onChange={(e) => apply(e.target.checked, null)}
            className="accent-[#3ec5e8]"
          />
          {tr.opt.enabled}
        </label>
      </div>
      <p className="text-[11px] text-muted">{tr.opt.privacy}</p>

      {h && (
        <div className="grid grid-cols-2 gap-2 text-xs">
          <Spec icon={Cpu} label={tr.opt.cpu} value={`${h.cpu || "?"} · ${h.threads} ${tr.opt.threads}`} />
          <Spec icon={MemoryStick} label={tr.opt.ram} value={h.ram_mb ? gb(h.ram_mb) : "?"} />
          <Spec
            icon={MonitorSmartphone}
            label={tr.opt.gpu}
            value={`${h.gpu || "?"}${h.vram_mb ? ` · ${gb(h.vram_mb)}` : ""}${h.gpu_integrated ? ` · ${tr.opt.integrated}` : ""}`}
          />
          <Spec icon={Wifi} label={tr.opt.ping} value={h.ping_ms != null ? `${h.ping_ms} ms` : tr.opt.notMeasured} />
        </div>
      )}

      {plan && (
        <>
          <div>
            <p className="text-xs text-muted mb-1.5">{tr.opt.categoriesHint}</p>
            <div className="flex flex-wrap gap-1.5">
              {CAT_KEYS.map((k) => (
                <button
                  key={k}
                  disabled={busy !== null}
                  onClick={() => toggleCat(k)}
                  className={`h-7 px-3 rounded-full text-xs border ${
                    plan.categories[k] ? (k === "strong" ? "bg-good/20 border-good/50 text-good" : "bg-warn/15 border-warn/50 text-warn") : "border-line text-muted"
                  }`}
                >
                  {tr.opt.cat[k]}
                </button>
              ))}
            </div>
          </div>
          <div>
            <p className="text-xs text-muted mb-1.5 flex items-center gap-1.5">
              <Gauge size={13} /> {enabled ? tr.opt.modsTitle : tr.opt.offText}
            </p>
            {enabled && (
              <div className="flex flex-wrap gap-1.5">
                {plan.mods.map((m) => (
                  <span key={m} className="text-[11px] px-2 py-1 rounded-md bg-panel-2 border border-line">
                    {MOD_NAMES[m] ?? m}
                  </span>
                ))}
              </div>
            )}
            <p className="text-[11px] text-muted mt-2">{tr.opt.ramNote.replace("{ram}", gb(plan.ram_mb))}</p>
          </div>
        </>
      )}
      <ModGuide />
      {busy === "apply" && (
        <p className="text-xs text-muted flex items-center gap-2">
          <Loader2 size={14} className="animate-spin" /> {tr.perf.applying}
        </p>
      )}
      {note && <p className="text-xs text-good">{note}</p>}
    </div>
  );
}

/** Short, skippable explanation of every optimization mod (collapsed by default). */
function ModGuide() {
  const [open, setOpen] = useState(false);
  const groups: [string, string[]][] = [
    [tr.opt.guide.core, ["sodium", "lithium", "ferrite-core", "immediatelyfast", "entityculling", "modernfix", "dynamic-fps"]],
    [tr.opt.cat.weak_gpu, ["moreculling", "badoptimizations"]],
    [tr.opt.cat.weak_cpu, ["c2me-fabric", "scalablelux", "noisium", "vmp-fabric", "clumps"]],
    [tr.opt.cat.low_ram, ["memoryleakfix"]],
    [tr.opt.cat.slow_net, ["krypton"]],
    [tr.opt.cat.strong, ["iris", "sodium-extra"]],
  ];
  return (
    <div className="rounded-xl border border-line">
      <button onClick={() => setOpen((o) => !o)} className="w-full h-10 px-3 flex items-center gap-2 text-xs text-muted hover:text-text">
        <Info size={14} /> {tr.opt.guide.title}
        <ChevronDown size={14} className={`ml-auto transition ${open ? "rotate-180" : ""}`} />
      </button>
      {open && (
        <div className="px-3 pb-3 space-y-3">
          <p className="text-[11px] text-muted">{tr.opt.guide.intro}</p>
          {groups.map(([title, slugs]) => (
            <div key={title}>
              <p className="text-[11px] font-semibold mb-1">{title}</p>
              <ul className="space-y-0.5">
                {slugs.map((s) => (
                  <li key={s} className="text-[11px] text-muted">
                    <span className="text-text">{MOD_NAMES[s] ?? s}</span>: {(tr.opt.guide.mods as Record<string, string>)[s]}
                  </li>
                ))}
              </ul>
            </div>
          ))}
        </div>
      )}
    </div>
  );
}

function Spec({ icon: Icon, label, value }: { icon: typeof Cpu; label: string; value: string }) {
  return (
    <div className="rounded-xl bg-panel-2 border border-line px-3 py-2 min-w-0">
      <div className="flex items-center gap-1.5 text-muted text-[11px]">
        <Icon size={12} /> {label}
      </div>
      <div className="truncate mt-0.5" title={value}>
        {value}
      </div>
    </div>
  );
}
