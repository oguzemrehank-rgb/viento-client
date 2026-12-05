import { invoke } from "@tauri-apps/api/core";
import { openUrl } from "@tauri-apps/plugin-opener";
import { AlertTriangle, Check, CheckCircle2, Copy, ExternalLink, FileText, Info, Loader2, Stethoscope, Wrench, X } from "lucide-react";
import { useEffect, useState } from "react";
import { tr } from "../i18n/tr";

interface FileRef {
  kind: "crash" | "log" | "hs_err";
  name: string;
  path: string;
  modified: number;
  size: number;
}
interface Action {
  kind: "install" | "disable" | "ram" | "reset_config" | "url" | "open" | "settings";
  arg: string;
  label: string;
}
interface Problem {
  id: string;
  severity: "error" | "warn" | "info";
  params: Record<string, string>;
  actions: Action[];
}
export interface Analysis {
  crashed: boolean;
  exit_code: number | null;
  files: FileRef[];
  summary: string;
  problems: Problem[];
}

function errText(e: unknown): string {
  return typeof e === "object" && e && "detail" in e ? String((e as { detail: string }).detail) : String(e);
}

function fill(s: string, params: Record<string, string>): string {
  return s.replace(/\{(\w+)\}/g, (_, k) => params[k] ?? `{${k}}`);
}

type Rules = typeof tr.crash.rules;

function ruleText(p: Problem): { title: string; fix: string } {
  const r = (tr.crash.rules as Rules)[p.id as keyof Rules];
  if (!r) return { title: p.id, fix: Object.values(p.params).join(", ") };
  return { title: fill(r.title, p.params), fix: fill(r.fix, p.params) };
}

/** Plain-text version of the analysis, for Discord / bug reports. */
function reportText(a: Analysis): string {
  const lines = [`Viento Client - ${tr.crash.title}`, a.exit_code !== null ? fill(tr.crash.exit, { code: String(a.exit_code) }) : ""];
  for (const p of a.problems) {
    const t = ruleText(p);
    lines.push(`- ${t.title}: ${t.fix}`);
  }
  if (a.summary) lines.push("", a.summary);
  return lines.filter((l, i) => l !== "" || i > 1).join("\n");
}

function ProblemCard({ p, profileId, onApplied }: { p: Problem; profileId: string; onApplied: () => void }) {
  const [busy, setBusy] = useState<string | null>(null);
  const [done, setDone] = useState<string[]>([]);
  const [error, setError] = useState<string | null>(null);
  const t = ruleText(p);

  const run = async (a: Action) => {
    const key = a.kind + a.arg;
    setBusy(key);
    setError(null);
    try {
      if (a.kind === "install") {
        await invoke("mr_install", { profileId, projectId: a.arg, versionId: null, kind: "mod", world: null, bridge: false });
      } else if (a.kind === "url") {
        await openUrl(a.arg);
      } else if (a.kind === "open") {
        await invoke("open_path", { path: a.arg });
      } else {
        await invoke("crash_fix", { profileId, kind: a.kind, arg: a.arg });
      }
      setDone((d) => [...d, key]);
      if (a.kind !== "url" && a.kind !== "open") onApplied();
    } catch (e) {
      setError(errText(e));
    } finally {
      setBusy(null);
    }
  };

  const color =
    p.severity === "error" ? "border-red-500/40 bg-red-500/10" : p.severity === "warn" ? "border-warn/40 bg-warn/10" : "border-line bg-panel-2";
  return (
    <div className={`rounded-xl border p-3 ${color}`}>
      <div className="flex items-start gap-2">
        {p.severity === "error" ? (
          <AlertTriangle size={16} className="text-red-300 mt-0.5 shrink-0" />
        ) : (
          <Info size={16} className="text-warn mt-0.5 shrink-0" />
        )}
        <div className="min-w-0 flex-1">
          <div className="text-sm font-semibold">{t.title}</div>
          <div className="text-xs text-muted mt-0.5">{t.fix}</div>
          {p.actions.filter((a) => a.kind !== "settings").length > 0 && (
            <div className="flex flex-wrap gap-2 mt-2">
              {p.actions
                .filter((a) => a.kind !== "settings")
                .map((a) => {
                  const key = a.kind + a.arg;
                  const ok = done.includes(key);
                  return (
                    <button
                      key={key}
                      disabled={busy !== null || ok}
                      onClick={() => run(a)}
                      className="h-7 px-3 rounded-lg bg-accent/90 hover:bg-accent text-[#04202a] text-xs font-semibold flex items-center gap-1.5 disabled:opacity-60"
                    >
                      {busy === key ? <Loader2 size={13} className="animate-spin" /> : ok ? <Check size={13} /> : a.kind === "url" ? <ExternalLink size={13} /> : <Wrench size={13} />}
                      {fill((tr.crash.actions as Record<string, string>)[a.kind] ?? a.kind, { label: a.label })}
                    </button>
                  );
                })}
            </div>
          )}
          {error && <div className="text-[11px] text-red-300 mt-1">{error}</div>}
        </div>
      </div>
    </div>
  );
}

/**
 * Crash assistant dialog: known problems with one-click fixes, the error summary and the raw files.
 * since = launch time (unix secs) to only look at new files; file = a chosen older crash report.
 */
export function CrashAssistant({
  profileId,
  since,
  exitCode,
  onClose,
}: {
  profileId: string;
  since: number;
  exitCode: number | null;
  onClose: () => void;
}) {
  const [a, setA] = useState<Analysis | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [file, setFile] = useState<string | null>(null);
  const [past, setPast] = useState<FileRef[]>([]);
  const [copied, setCopied] = useState(false);
  const [applied, setApplied] = useState(false);

  useEffect(() => {
    setA(null);
    invoke<Analysis>("analyze_crash", { profileId, since: file ? 0 : since, exitCode: file ? null : exitCode, file })
      .then(setA)
      .catch((e) => setError(errText(e)));
  }, [profileId, since, exitCode, file]);

  useEffect(() => {
    invoke<FileRef[]>("list_crash_reports", { profileId }).then(setPast).catch(() => setPast([]));
  }, [profileId]);

  const copy = async () => {
    if (!a) return;
    await navigator.clipboard.writeText(reportText(a));
    setCopied(true);
    setTimeout(() => setCopied(false), 1500);
  };

  return (
    <div className="fixed inset-0 z-50 bg-black/60 grid place-items-center p-6" onMouseDown={onClose}>
      <div
        className="w-full max-w-2xl max-h-[85vh] overflow-y-auto rounded-2xl bg-panel border border-line p-6 space-y-4"
        onMouseDown={(e) => e.stopPropagation()}
      >
        <div className="flex items-center justify-between">
          <h2 className="text-lg font-bold flex items-center gap-2">
            <Stethoscope size={20} className="text-accent" /> {tr.crash.title}
          </h2>
          <button onClick={onClose} className="text-muted hover:text-text">
            <X size={18} />
          </button>
        </div>
        {!a && !error && <Loader2 className="animate-spin text-muted" size={18} />}
        {error && <p className="text-xs text-red-300">{error}</p>}
        {a && (
          <>
            {a.exit_code !== null && a.exit_code !== 0 && (
              <div className="text-xs text-muted">{fill(tr.crash.exit, { code: String(a.exit_code) })}</div>
            )}
            {a.problems.length > 0 ? (
              <>
                <p className="text-sm text-muted">{tr.crash.subtitle}</p>
                <div className="space-y-2">
                  {a.problems.map((p, i) => (
                    <ProblemCard key={p.id + i} p={p} profileId={profileId} onApplied={() => setApplied(true)} />
                  ))}
                </div>
              </>
            ) : (
              <p className="text-sm text-muted">{a.files.length === 0 && !a.summary ? tr.crash.noCrash : tr.crash.none}</p>
            )}
            {applied && (
              <p className="text-xs text-green-300 flex items-center gap-1">
                <CheckCircle2 size={14} /> {tr.crash.applied}
              </p>
            )}
            {a.summary && (
              <div>
                <div className="text-xs font-semibold mb-1">{tr.crash.summary}</div>
                <pre className="whitespace-pre-wrap font-mono text-[11px] text-muted max-h-40 overflow-y-auto rounded-lg bg-panel-2 border border-line p-2 select-text">
                  {a.summary}
                </pre>
              </div>
            )}
            {a.files.length > 0 && (
              <div>
                <div className="text-xs font-semibold mb-1">{tr.crash.files}</div>
                <div className="space-y-1">
                  {a.files.map((f) => (
                    <div key={f.path} className="flex items-center gap-2 text-xs">
                      <FileText size={13} className="text-muted" />
                      <span className="flex-1 truncate">
                        {tr.crash.kinds[f.kind]} <span className="text-muted">({f.name})</span>
                      </span>
                      <button onClick={() => invoke("open_path", { path: f.path })} className="underline text-accent">
                        {tr.crash.open}
                      </button>
                    </div>
                  ))}
                </div>
              </div>
            )}
            <div className="flex items-center gap-2">
              <button onClick={copy} className="h-8 px-3 rounded-lg bg-panel-2 border border-line text-xs flex items-center gap-1.5 hover:border-accent">
                {copied ? <Check size={13} /> : <Copy size={13} />} {copied ? tr.crash.copied : tr.crash.copy}
              </button>
              <span className="flex-1" />
              {past.length > 0 && (
                <select
                  value={file ?? ""}
                  onChange={(e) => setFile(e.target.value || null)}
                  className="h-8 px-2 rounded-lg bg-panel-2 border border-line text-xs outline-none max-w-[60%]"
                >
                  <option value="">{tr.crash.past}...</option>
                  {past.map((f) => (
                    <option key={f.name} value={f.name}>
                      {f.name}
                    </option>
                  ))}
                </select>
              )}
            </div>
          </>
        )}
      </div>
    </div>
  );
}
