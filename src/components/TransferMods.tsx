import { invoke } from "@tauri-apps/api/core";
import { ArrowRight, Loader2, Package, X } from "lucide-react";
import { useEffect, useState } from "react";
import { tr } from "../i18n/tr";
import { loaderLabel, useProfiles, type Profile } from "../lib/profiles";

interface TransferItem {
  file_name: string;
  kind: string;
  title: string;
  icon_url: string | null;
  project_id: string | null;
  version_id: string | null;
  version_number: string | null;
  status: "ok" | "copy" | "already" | "none" | "unknown";
}

function errText(e: unknown): string {
  return typeof e === "object" && e && "detail" in e ? String((e as { detail: string }).detail) : String(e);
}
const f = (s: string, v: Record<string, string | number>) => s.replace(/\{(\w+)\}/g, (_, k) => String(v[k] ?? ""));

/** Moves (copies) mods and packs from one profile to another: only items with a compatible version. */
export function TransferMods({ from, onClose, onDone }: { from: Profile; onClose: () => void; onDone: () => void }) {
  const { profiles, reload } = useProfiles();
  const targets = profiles.filter((p) => p.id !== from.id);
  const [to, setTo] = useState<string>("");
  const [items, setItems] = useState<TransferItem[] | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [picked, setPicked] = useState<Set<string>>(new Set());
  const [progress, setProgress] = useState<string | null>(null);
  const [result, setResult] = useState<string | null>(null);

  useEffect(() => {
    if (!to) return;
    setItems(null);
    setError(null);
    setResult(null);
    invoke<TransferItem[]>("transfer_preview", { fromId: from.id, toId: to })
      .then((list) => {
        setItems(list);
        setPicked(new Set());
      })
      .catch((e) => setError(errText(e)));
  }, [from.id, to]);

  const movable = (i: TransferItem) => i.status === "ok" || i.status === "copy";

  const run = async () => {
    if (!items) return;
    let ok = 0;
    const failed: string[] = [];
    for (const i of items.filter((x) => picked.has(x.file_name) && movable(x))) {
      setProgress(f(tr.transfer.running, { name: i.title }));
      try {
        if (i.status === "copy") {
          await invoke("copy_content", { fromId: from.id, toId: to, kind: i.kind, fileName: i.file_name });
        } else {
          await invoke("mr_install", { profileId: to, projectId: i.project_id, versionId: i.version_id, kind: i.kind, world: null, bridge: false });
        }
        ok++;
      } catch (e) {
        failed.push(`${i.title}: ${errText(e)}`);
      }
    }
    setProgress(null);
    setResult(f(tr.transfer.done, { n: ok, f: failed.length }) + (failed.length ? "\n" + failed.join("\n") : ""));
    await reload();
    onDone();
    invoke<TransferItem[]>("transfer_preview", { fromId: from.id, toId: to }).then(setItems).catch(() => {});
    setPicked(new Set());
  };

  const target = targets.find((t) => t.id === to);
  const statusText = (i: TransferItem) => f(tr.transfer.status[i.status], { v: i.version_number ?? "" });

  return (
    <div className="fixed inset-0 z-[60] bg-black/60 grid place-items-center p-6" onMouseDown={onClose}>
      <div
        className="w-full max-w-2xl max-h-[85vh] flex flex-col rounded-2xl bg-panel border border-line overflow-hidden"
        onMouseDown={(e) => e.stopPropagation()}
      >
        <div className="p-5 border-b border-line space-y-3">
          <div className="flex items-center justify-between">
            <h2 className="text-lg font-bold truncate">{f(tr.transfer.title, { name: from.name })}</h2>
            <button onClick={onClose} className="text-muted hover:text-text">
              <X size={18} />
            </button>
          </div>
          <div className="flex items-center gap-3 text-sm">
            <div className="flex-1 rounded-lg bg-panel-2 border border-line px-3 h-9 flex items-center gap-2 truncate">
              <span className="w-2.5 h-2.5 rounded-full" style={{ background: from.color }} />
              {from.name} <span className="text-xs text-muted">{from.mc_version} · {loaderLabel[from.loader]}</span>
            </div>
            <ArrowRight size={16} className="text-muted shrink-0" />
            <select
              value={to}
              onChange={(e) => setTo(e.target.value)}
              className="flex-1 h-9 px-2 rounded-lg bg-panel-2 border border-line outline-none text-sm"
            >
              <option value="">{tr.transfer.pick}</option>
              {targets.map((t) => (
                <option key={t.id} value={t.id}>
                  {t.name} ({t.mc_version} · {loaderLabel[t.loader]})
                </option>
              ))}
            </select>
          </div>
          <p className="text-[11px] text-muted">{tr.transfer.explain}</p>
        </div>

        <div className="overflow-y-auto p-4 space-y-1 flex-1 min-h-[160px]">
          {error && <p className="text-xs text-red-300">{error}</p>}
          {to && !items && !error && <Loader2 size={18} className="animate-spin text-muted" />}
          {items && items.length === 0 && <p className="text-sm text-muted">{tr.transfer.empty}</p>}
          {items && items.length > 0 && (
            <button
              onClick={() => setPicked(new Set(items.filter(movable).map((i) => i.file_name)))}
              className="text-xs text-accent underline mb-1"
            >
              {tr.transfer.selectAll}
            </button>
          )}
          {items?.map((i) => {
            const can = movable(i);
            const on = picked.has(i.file_name);
            return (
              <div
                key={i.file_name}
                onClick={() =>
                  can &&
                  setPicked((s) => {
                    const n = new Set(s);
                    if (n.has(i.file_name)) n.delete(i.file_name);
                    else n.add(i.file_name);
                    return n;
                  })
                }
                className={`flex items-center gap-3 rounded-lg px-3 py-2 border ${
                  can ? "cursor-pointer hover:border-accent" : "opacity-55"
                } ${on ? "border-accent bg-accent/10" : "border-transparent bg-panel-2"}`}
              >
                <input type="checkbox" checked={on} disabled={!can} readOnly className="accent-[#3ec5e8] pointer-events-none" />
                {i.icon_url ? (
                  <img src={i.icon_url} alt="" className="w-7 h-7 rounded-md object-cover" />
                ) : (
                  <div className="w-7 h-7 rounded-md bg-panel grid place-items-center">
                    <Package size={14} className="text-muted" />
                  </div>
                )}
                <span className="text-sm truncate flex-1">{i.title}</span>
                <span
                  className={`text-[11px] shrink-0 ${
                    i.status === "ok" || i.status === "copy" ? "text-accent" : i.status === "already" ? "text-good" : "text-muted"
                  }`}
                >
                  {statusText(i)}
                </span>
              </div>
            );
          })}
        </div>

        <div className="p-4 border-t border-line flex items-center gap-3">
          <div className="flex-1 min-w-0 text-xs whitespace-pre-line">
            {progress ? (
              <span className="text-muted flex items-center gap-1.5">
                <Loader2 size={13} className="animate-spin" /> {progress}
              </span>
            ) : (
              result && <span className="text-good">{result}</span>
            )}
          </div>
          <button
            disabled={!target || picked.size === 0 || !!progress}
            onClick={run}
            className="h-9 px-4 rounded-lg bg-accent text-[#04202a] text-sm font-semibold disabled:opacity-50"
          >
            {f(tr.transfer.run, { n: picked.size })}
          </button>
        </div>
      </div>
    </div>
  );
}
