import { invoke } from "@tauri-apps/api/core";
import { AlertTriangle, Check, Loader2, Package, X } from "lucide-react";
import { useEffect, useMemo, useState } from "react";
import { tr } from "../i18n/tr";
import { loaderLabel, useProfiles } from "../lib/profiles";

interface PlanItem {
  project_id: string;
  title: string;
  installed: boolean;
}
interface PlanConflict {
  project_id: string;
  title: string;
  file_name: string | null;
  reason: "new_says" | "installed_says";
}
interface InstallPlan {
  compatible: boolean;
  already_installed: boolean;
  version_id: string | null;
  version_number: string | null;
  required: PlanItem[];
  optional: PlanItem[];
  conflicts: PlanConflict[];
}
interface ProfilePlan {
  profile_id: string;
  plan: InstallPlan | null;
  error: string | null;
}

function errText(e: unknown): string {
  return typeof e === "object" && e && "detail" in e ? String((e as { detail: string }).detail) : String(e);
}

const f = (s: string, v: Record<string, string | number>) => s.replace(/\{(\w+)\}/g, (_, k) => String(v[k] ?? ""));

/** "1.16.5, 1.18.2 ... 1.21.4 (24)": release versions only, newest last. */
export function versionSummary(gameVersions: string[]): string {
  const rel = gameVersions.filter((v) => /^\d+\.\d+(\.\d+)?$/.test(v));
  if (rel.length <= 8) return rel.join(", ");
  return `${rel.slice(0, 2).join(", ")} … ${rel.slice(-5).join(", ")} (${rel.length})`;
}

/**
 * Mod page dialog: pick several profiles, see per profile the version that will be installed,
 * required mods that come with it and conflicts with mods already there, then install.
 */
export function AddToProfiles({
  projectId,
  title,
  kind,
  gameVersions,
  loaders,
  onClose,
}: {
  projectId: string;
  title: string;
  kind: string;
  gameVersions: string[];
  loaders: string[];
  onClose: () => void;
}) {
  const { profiles, selected, reload } = useProfiles();
  const [plans, setPlans] = useState<Record<string, ProfilePlan>>({});
  const [loading, setLoading] = useState(true);
  const [picked, setPicked] = useState<Set<string>>(new Set());
  const [disableConflicts, setDisableConflicts] = useState<Set<string>>(new Set());
  const [progress, setProgress] = useState<string | null>(null);
  const [result, setResult] = useState<{ ok: number; errors: string[] } | null>(null);

  const candidates = useMemo(() => profiles.filter((p) => kind !== "mod" || p.loader !== "vanilla"), [profiles, kind]);

  useEffect(() => {
    setLoading(true);
    invoke<ProfilePlan[]>("mr_plan", { profileIds: candidates.map((p) => p.id), projectId, kind })
      .then((list) => {
        const map: Record<string, ProfilePlan> = {};
        for (const pp of list) map[pp.profile_id] = pp;
        setPlans(map);
        if (selected && map[selected.id]?.plan?.compatible && !map[selected.id]?.plan?.already_installed) {
          setPicked(new Set([selected.id]));
        }
      })
      .catch((e) => setResult({ ok: 0, errors: [errText(e)] }))
      .finally(() => setLoading(false));
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [projectId, kind, candidates.length]);

  const toggle = (set: Set<string>, id: string) => {
    const n = new Set(set);
    if (n.has(id)) n.delete(id);
    else n.add(id);
    return n;
  };

  const install = async () => {
    let ok = 0;
    const errors: string[] = [];
    for (const p of candidates.filter((c) => picked.has(c.id))) {
      const plan = plans[p.id]?.plan;
      if (!plan?.compatible) continue;
      setProgress(f(tr.multi.installing, { name: p.name }));
      try {
        if (disableConflicts.has(p.id)) {
          for (const c of plan.conflicts) {
            if (c.file_name) {
              await invoke("set_content_enabled", { profileId: p.id, kind: "mod", fileName: c.file_name, enabled: false, world: null });
            }
          }
        }
        await invoke("mr_install", { profileId: p.id, projectId, versionId: plan.version_id, kind, world: null, bridge: false });
        ok++;
      } catch (e) {
        errors.push(f(tr.multi.failed, { name: p.name, e: errText(e) }));
      }
    }
    setProgress(null);
    setResult({ ok, errors });
    setPicked(new Set());
    await reload();
    // refresh plans so "already installed" shows
    invoke<ProfilePlan[]>("mr_plan", { profileIds: candidates.map((p) => p.id), projectId, kind })
      .then((list) => setPlans(Object.fromEntries(list.map((pp) => [pp.profile_id, pp]))))
      .catch(() => {});
  };

  return (
    <div className="fixed inset-0 z-[60] bg-black/60 grid place-items-center p-6" onMouseDown={onClose}>
      <div
        className="w-full max-w-2xl max-h-[85vh] flex flex-col rounded-2xl bg-panel border border-line overflow-hidden"
        onMouseDown={(e) => e.stopPropagation()}
      >
        <div className="p-5 border-b border-line">
          <div className="flex items-center justify-between">
            <h2 className="text-lg font-bold truncate">{f(tr.multi.title, { name: title })}</h2>
            <button onClick={onClose} className="text-muted hover:text-text">
              <X size={18} />
            </button>
          </div>
          {gameVersions.length > 0 && <p className="text-xs text-muted mt-1">{f(tr.multi.versions, { v: versionSummary(gameVersions) })}</p>}
          {loaders.length > 0 && <p className="text-xs text-muted">{f(tr.multi.loaders, { v: loaders.join(", ") })}</p>}
        </div>

        <div className="overflow-y-auto p-5 space-y-2 flex-1">
          {loading && (
            <p className="text-sm text-muted flex items-center gap-2">
              <Loader2 size={15} className="animate-spin" /> {tr.multi.checking}
            </p>
          )}
          {!loading &&
            profiles.map((p) => {
              const pp = plans[p.id];
              const plan = pp?.plan;
              const vanilla = kind === "mod" && p.loader === "vanilla";
              const can = !!plan?.compatible && !plan.already_installed;
              const toAdd = plan?.required.filter((r) => !r.installed) ?? [];
              const have = plan?.required.filter((r) => r.installed) ?? [];
              return (
                <div
                  key={p.id}
                  onClick={() => can && setPicked((s) => toggle(s, p.id))}
                  className={`block rounded-xl border p-3 ${can ? "border-line hover:border-accent cursor-pointer" : "border-line/50 opacity-70"} ${
                    picked.has(p.id) ? "bg-accent/10 border-accent" : "bg-panel-2"
                  }`}
                >
                  <div className="flex items-center gap-3">
                    <input
                      type="checkbox"
                      disabled={!can}
                      checked={picked.has(p.id)}
                      readOnly
                      className="accent-[#3ec5e8] pointer-events-none"
                    />
                    <span className="w-2.5 h-2.5 rounded-full shrink-0" style={{ background: p.color }} />
                    <span className="font-semibold text-sm truncate">{p.name}</span>
                    <span className="text-xs text-muted">
                      {p.mc_version} · {loaderLabel[p.loader]}
                    </span>
                    <span className="flex-1" />
                    <span className="text-xs">
                      {vanilla ? (
                        <span className="text-muted">{tr.multi.vanilla}</span>
                      ) : pp?.error ? (
                        <span className="text-red-300">{pp.error}</span>
                      ) : !plan?.compatible ? (
                        <span className="text-muted">{tr.multi.noVersion}</span>
                      ) : plan.already_installed ? (
                        <span className="text-good flex items-center gap-1">
                          <Check size={13} /> {tr.multi.already}
                        </span>
                      ) : (
                        <span className="text-accent">{f(tr.multi.version, { v: plan.version_number ?? "" })}</span>
                      )}
                    </span>
                  </div>
                  {plan?.compatible && !plan.already_installed && (
                    <div className="mt-1.5 ml-7 space-y-0.5 text-[11px]">
                      {toAdd.length > 0 && (
                        <div className="text-text/80 flex items-center gap-1">
                          <Package size={12} className="text-accent" /> {f(tr.multi.willAdd, { v: toAdd.map((r) => r.title).join(", ") })}
                        </div>
                      )}
                      {have.length > 0 && <div className="text-muted">{f(tr.multi.haveDeps, { v: have.map((r) => r.title).join(", ") })}</div>}
                      {plan.optional.filter((o) => !o.installed).length > 0 && (
                        <div className="text-muted">
                          {f(tr.multi.optional, {
                            v: plan.optional
                              .filter((o) => !o.installed)
                              .map((o) => o.title)
                              .join(", "),
                          })}
                        </div>
                      )}
                      {plan.conflicts.map((c) => (
                        <div key={c.project_id} className="text-red-300 flex items-center gap-1">
                          <AlertTriangle size={12} /> {f(c.reason === "new_says" ? tr.multi.conflictNew : tr.multi.conflictOld, { v: c.title })}
                        </div>
                      ))}
                      {plan.conflicts.some((c) => c.file_name) && (
                        <div
                          className="flex items-center gap-1.5 text-red-200 cursor-pointer"
                          onClick={(e) => {
                            e.stopPropagation();
                            setDisableConflicts((s) => toggle(s, p.id));
                          }}
                        >
                          <input type="checkbox" checked={disableConflicts.has(p.id)} readOnly className="accent-[#ff6b8b] pointer-events-none" />
                          {tr.multi.disableConflict}
                        </div>
                      )}
                    </div>
                  )}
                </div>
              );
            })}
        </div>

        <div className="p-4 border-t border-line flex items-center gap-3">
          <div className="flex-1 min-w-0 text-xs">
            {progress && (
              <span className="text-muted flex items-center gap-1.5">
                <Loader2 size={13} className="animate-spin" /> {progress}
              </span>
            )}
            {!progress && result && (
              <div>
                {result.ok > 0 && <div className="text-good">{f(tr.multi.done, { n: result.ok })}</div>}
                {result.errors.map((e, i) => (
                  <div key={i} className="text-red-300 truncate" title={e}>
                    {e}
                  </div>
                ))}
              </div>
            )}
          </div>
          <button
            disabled={picked.size === 0 || !!progress}
            onClick={install}
            className="h-9 px-4 rounded-lg bg-accent text-[#04202a] text-sm font-semibold disabled:opacity-50"
          >
            {f(tr.multi.install, { n: picked.size })}
          </button>
        </div>
      </div>
    </div>
  );
}
