import { invoke } from "@tauri-apps/api/core";
import { Archive, FolderOpen, Globe, Loader2 } from "lucide-react";
import { useCallback, useEffect, useState } from "react";
import { PageHeader } from "../components/PageHeader";
import { tr } from "../i18n/tr";
import { isTauri } from "../lib/accounts";
import { loaderLabel, useProfiles } from "../lib/profiles";

interface Item {
  name: string;
  size_bytes: number;
  modified: number;
  path: string;
}

function size(b: number) {
  if (b > 1024 ** 3) return `${(b / 1024 ** 3).toFixed(1)} GB`;
  if (b > 1024 ** 2) return `${(b / 1024 ** 2).toFixed(1)} MB`;
  return `${Math.max(1, Math.round(b / 1024))} KB`;
}

export function WorldsPage() {
  const { profiles, selected, select } = useProfiles();
  const [worlds, setWorlds] = useState<Item[]>([]);
  const [backups, setBackups] = useState<Item[]>([]);
  const [busy, setBusy] = useState<string | null>(null);
  const [error, setError] = useState<string | null>(null);

  const load = useCallback(async () => {
    if (!selected || !isTauri()) return;
    setWorlds(await invoke<Item[]>("list_world_details", { profileId: selected.id }));
    setBackups(await invoke<Item[]>("list_backups", { profileId: selected.id }));
  }, [selected]);

  useEffect(() => {
    load();
  }, [load]);

  const backup = async (w: Item) => {
    if (!selected) return;
    setBusy(w.name);
    setError(null);
    try {
      await invoke("backup_world", { profileId: selected.id, world: w.name });
      await load();
    } catch (e) {
      setError(typeof e === "object" && e && "detail" in e ? String((e as { detail: string }).detail) : String(e));
    } finally {
      setBusy(null);
    }
  };

  const open = (path: string) => invoke("open_path", { path });

  return (
    <div className="p-8 max-w-3xl">
      <PageHeader
        title={tr.worlds.title}
        subtitle={tr.worlds.subtitle}
        action={
          <select
            value={selected?.id ?? ""}
            onChange={(e) => select(e.target.value)}
            className="h-10 px-3 rounded-xl bg-panel border border-line text-sm outline-none max-w-[260px]"
          >
            {profiles.map((p) => (
              <option key={p.id} value={p.id}>
                {p.name} · {p.mc_version} · {loaderLabel[p.loader]}
              </option>
            ))}
          </select>
        }
      />
      {error && <p className="mt-3 text-xs text-red-300">{error}</p>}

      <div className="mt-6 space-y-2">
        {worlds.length === 0 && <p className="text-sm text-muted">{tr.worlds.empty}</p>}
        {worlds.map((w) => (
          <div key={w.name} className="flex items-center gap-4 p-3 rounded-xl bg-panel border border-line">
            <div className="w-11 h-11 rounded-lg bg-panel-2 border border-line grid place-items-center text-good">
              <Globe size={18} />
            </div>
            <div className="flex-1 min-w-0">
              <div className="font-semibold text-sm truncate">{w.name}</div>
              <div className="text-xs text-muted">
                {size(w.size_bytes)} · {new Date(w.modified * 1000).toLocaleString("tr-TR")}
              </div>
            </div>
            <button
              disabled={busy !== null}
              onClick={() => backup(w)}
              className="h-9 px-3 rounded-lg bg-accent/15 text-accent text-sm flex items-center gap-1.5 hover:bg-accent/25 disabled:opacity-50"
            >
              {busy === w.name ? <Loader2 size={14} className="animate-spin" /> : <Archive size={14} />} {tr.worlds.backup}
            </button>
            <button onClick={() => open(w.path)} className="h-9 w-9 grid place-items-center rounded-lg text-muted hover:text-text hover:bg-panel-2">
              <FolderOpen size={15} />
            </button>
          </div>
        ))}
      </div>

      <h2 className="mt-8 text-sm font-semibold text-muted">{tr.worlds.backups}</h2>
      <div className="mt-3 space-y-2">
        {backups.length === 0 && <p className="text-xs text-muted">{tr.worlds.noBackups}</p>}
        {backups.map((b) => (
          <div key={b.name} className="flex items-center gap-3 px-3 py-2 rounded-lg bg-panel border border-line text-sm">
            <Archive size={14} className="text-muted" />
            <span className="flex-1 truncate">{b.name}</span>
            <span className="text-xs text-muted">{size(b.size_bytes)}</span>
            <button onClick={() => open(b.path)} className="text-muted hover:text-text">
              <FolderOpen size={14} />
            </button>
          </div>
        ))}
      </div>
      <p className="mt-4 text-[11px] text-muted">{tr.worlds.restoreHint}</p>
    </div>
  );
}
