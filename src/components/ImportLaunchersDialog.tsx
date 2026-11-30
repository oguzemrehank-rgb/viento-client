import { invoke } from "@tauri-apps/api/core";
import { Check, Loader2, X } from "lucide-react";
import { useEffect, useMemo, useState } from "react";
import { tr } from "../i18n/tr";
import { loaderLabel, type Loader } from "../lib/profiles";

interface Found {
  source: string;
  name: string;
  mc: string;
  loader: Loader;
  loader_version: string | null;
  ram_mb: number | null;
  game_dir: string;
  mods_only: boolean;
}

type Status = "idle" | "busy" | "ok" | "vanilla" | "error";

function errText(e: unknown): string {
  return typeof e === "object" && e && "detail" in e ? String((e as { detail: string }).detail) : String(e);
}

/** Lists profiles found in other launchers and copies the selected ones into Viento. */
export function ImportLaunchersDialog({ onClose, onDone }: { onClose: () => void; onDone: () => void }) {
  const [found, setFound] = useState<Found[] | null>(null);
  const [picked, setPicked] = useState<Set<number>>(new Set());
  const [status, setStatus] = useState<Record<number, { s: Status; msg?: string }>>({});
  const [running, setRunning] = useState(false);

  useEffect(() => {
    invoke<Found[]>("scan_launchers")
      .then(setFound)
      .catch(() => setFound([]));
  }, []);

  const groups = useMemo(() => {
    const m = new Map<string, number[]>();
    (found ?? []).forEach((f, i) => m.set(f.source, [...(m.get(f.source) ?? []), i]));
    return [...m.entries()];
  }, [found]);

  const toggle = (i: number) =>
    setPicked((p) => {
      const n = new Set(p);
      if (n.has(i)) n.delete(i);
      else n.add(i);
      return n;
    });

  const run = async () => {
    if (!found) return;
    setRunning(true);
    for (const i of picked) {
      setStatus((s) => ({ ...s, [i]: { s: "busy" } }));
      try {
        const r = await invoke<{ id: string; downgraded: boolean }>("import_found", { found: found[i] });
        setStatus((s) => ({ ...s, [i]: { s: r.downgraded ? "vanilla" : "ok" } }));
      } catch (e) {
        setStatus((s) => ({ ...s, [i]: { s: "error", msg: errText(e) } }));
      }
    }
    setRunning(false);
    setPicked(new Set());
    onDone();
  };

  return (
    <div className="fixed inset-0 z-50 bg-black/60 grid place-items-center p-6" onMouseDown={running ? undefined : onClose}>
      <div className="w-full max-w-2xl max-h-[85vh] flex flex-col rounded-2xl bg-panel border border-line" onMouseDown={(e) => e.stopPropagation()}>
        <div className="flex items-center justify-between px-6 pt-5">
          <h2 className="text-lg font-bold">{tr.importer.title}</h2>
          <button disabled={running} onClick={onClose} className="text-muted hover:text-text">
            <X size={18} />
          </button>
        </div>
        <p className="px-6 mt-2 text-xs text-muted">{tr.importer.explain}</p>

        <div className="flex-1 overflow-y-auto px-6 py-4 space-y-4">
          {found === null && (
            <p className="text-sm text-muted flex items-center gap-2">
              <Loader2 size={15} className="animate-spin" /> {tr.importer.scanning}
            </p>
          )}
          {found?.length === 0 && <p className="text-sm text-muted">{tr.importer.none}</p>}
          {groups.map(([source, idx]) => (
            <div key={source}>
              <div className="text-xs font-semibold text-muted mb-2">
                {source} ({idx.length})
              </div>
              <div className="space-y-1.5">
                {idx.map((i) => {
                  const f = found![i];
                  const st = status[i];
                  return (
                    <label key={i} className="flex items-center gap-3 p-2.5 rounded-lg bg-panel-2 border border-line text-sm cursor-pointer">
                      <input
                        type="checkbox"
                        disabled={running || st?.s === "ok" || st?.s === "vanilla"}
                        checked={picked.has(i)}
                        onChange={() => toggle(i)}
                        className="accent-[#3ec5e8]"
                      />
                      <div className="flex-1 min-w-0">
                        <div className="truncate">{f.name}</div>
                        <div className="text-[11px] text-muted truncate">
                          {f.mc} · {loaderLabel[f.loader]}
                          {f.loader_version ? ` ${f.loader_version}` : ""}
                          {f.mods_only ? ` · ${tr.importer.modsOnly}` : ""}
                        </div>
                        {st?.s === "error" && <div className="text-[11px] text-red-300 truncate">{st.msg}</div>}
                        {st?.s === "vanilla" && <div className="text-[11px] text-warn">{tr.importer.asVanilla}</div>}
                      </div>
                      {st?.s === "busy" && <Loader2 size={15} className="animate-spin text-muted" />}
                      {(st?.s === "ok" || st?.s === "vanilla") && <Check size={16} className="text-good" />}
                    </label>
                  );
                })}
              </div>
            </div>
          ))}
        </div>

        <div className="flex items-center justify-between gap-2 px-6 py-4 border-t border-line">
          <span className="text-[11px] text-muted">{tr.importer.safety}</span>
          <button
            disabled={running || picked.size === 0}
            onClick={run}
            className="h-10 px-5 rounded-lg bg-accent text-[#04202a] text-sm font-semibold flex items-center gap-2 disabled:opacity-50 shrink-0"
          >
            {running && <Loader2 size={15} className="animate-spin" />} {tr.importer.button.replace("{n}", String(picked.size))}
          </button>
        </div>
      </div>
    </div>
  );
}
