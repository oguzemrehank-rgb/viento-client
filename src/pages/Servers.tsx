import { invoke } from "@tauri-apps/api/core";
import { Loader2, Play, Plus, RefreshCw, Server as ServerIcon, Trash2, Wifi, WifiOff } from "lucide-react";
import { useCallback, useEffect, useState } from "react";
import { PageHeader } from "../components/PageHeader";
import { tr } from "../i18n/tr";
import { isTauri } from "../lib/accounts";
import { useGame } from "../lib/game";
import { useProfiles } from "../lib/profiles";

interface Server {
  id: string;
  name: string;
  address: string;
}
interface Status {
  online: boolean;
  players: number | null;
  max_players: number | null;
  version: string | null;
  motd: string | null;
  ping_ms: number | null;
}

function errText(e: unknown): string {
  return typeof e === "object" && e && "detail" in e ? String((e as { detail: string }).detail) : String(e);
}

export function ServersPage({ onPlay }: { onPlay: () => void }) {
  const { selected } = useProfiles();
  const game = useGame();
  const [servers, setServers] = useState<Server[]>([]);
  const [status, setStatus] = useState<Record<string, Status | "loading">>({});
  const [name, setName] = useState("");
  const [address, setAddress] = useState("");
  const [error, setError] = useState<string | null>(null);

  const pingAll = useCallback((list: Server[]) => {
    for (const s of list) {
      setStatus((st) => ({ ...st, [s.id]: "loading" }));
      invoke<Status>("ping_server", { address: s.address }).then((r) => setStatus((st) => ({ ...st, [s.id]: r })));
    }
  }, []);

  useEffect(() => {
    if (!isTauri()) return;
    invoke<Server[]>("list_servers").then((l) => {
      setServers(l);
      pingAll(l);
    });
  }, [pingAll]);

  const add = async () => {
    setError(null);
    try {
      const l = await invoke<Server[]>("add_server", { name: name.trim() || address.trim(), address: address.trim() });
      setServers(l);
      setName("");
      setAddress("");
      pingAll(l.slice(-1));
    } catch (e) {
      setError(errText(e));
    }
  };

  const remove = async (id: string) => setServers(await invoke<Server[]>("remove_server", { id }));

  const join = (s: Server) => {
    if (!selected) return;
    onPlay();
    game.play(selected.id, s.address);
  };

  return (
    <div className="p-8 max-w-3xl">
      <PageHeader
        title={tr.servers.title}
        subtitle={tr.servers.subtitle}
        action={
          <button
            onClick={() => pingAll(servers)}
            className="h-10 px-3 rounded-xl bg-panel border border-line text-sm text-muted hover:text-text flex items-center gap-2"
          >
            <RefreshCw size={15} /> {tr.servers.refresh}
          </button>
        }
      />

      <div className="mt-6 flex gap-2">
        <input
          value={name}
          onChange={(e) => setName(e.target.value)}
          placeholder={tr.servers.name}
          className="w-44 h-10 px-3 rounded-xl bg-panel border border-line text-sm outline-none focus:border-accent/60"
        />
        <input
          value={address}
          onChange={(e) => setAddress(e.target.value)}
          onKeyDown={(e) => e.key === "Enter" && address.trim() && add()}
          placeholder={tr.servers.address}
          className="flex-1 h-10 px-3 rounded-xl bg-panel border border-line text-sm outline-none focus:border-accent/60 font-mono"
        />
        <button
          disabled={!address.trim()}
          onClick={add}
          className="h-10 px-4 rounded-xl bg-accent text-[#04202a] font-semibold text-sm flex items-center gap-2 disabled:opacity-50"
        >
          <Plus size={16} /> {tr.servers.add}
        </button>
      </div>
      {error && <p className="mt-2 text-xs text-red-300">{error}</p>}

      <div className="mt-5 space-y-2">
        {servers.length === 0 && <p className="text-sm text-muted">{tr.servers.empty}</p>}
        {servers.map((s) => {
          const st = status[s.id];
          return (
            <div key={s.id} className="flex items-center gap-4 p-3 rounded-xl bg-panel border border-line">
              <div className="w-11 h-11 rounded-lg bg-panel-2 border border-line grid place-items-center text-accent">
                <ServerIcon size={18} />
              </div>
              <div className="flex-1 min-w-0">
                <div className="flex items-center gap-2">
                  <span className="font-semibold text-sm truncate">{s.name}</span>
                  <span className="text-xs text-muted font-mono truncate">{s.address}</span>
                </div>
                <div className="text-xs text-muted mt-0.5 truncate">
                  {st === "loading" || st === undefined ? (
                    <span className="flex items-center gap-1">
                      <Loader2 size={12} className="animate-spin" /> {tr.servers.checking}
                    </span>
                  ) : st.online ? (
                    <span className="flex items-center gap-2">
                      <Wifi size={12} className="text-good" />
                      {st.players ?? "?"}/{st.max_players ?? "?"} · {st.ping_ms} ms · {st.version} {st.motd ? `· ${st.motd}` : ""}
                    </span>
                  ) : (
                    <span className="flex items-center gap-1 text-red-300">
                      <WifiOff size={12} /> {tr.servers.offline}
                    </span>
                  )}
                </div>
              </div>
              <button
                disabled={!selected || game.phase !== "idle"}
                onClick={() => join(s)}
                title={selected ? `${tr.servers.joinWith} ${selected.name}` : ""}
                className="h-9 px-4 rounded-lg bg-accent/15 text-accent text-sm font-semibold flex items-center gap-1.5 hover:bg-accent/25 disabled:opacity-50"
              >
                <Play size={14} fill="currentColor" /> {tr.servers.join}
              </button>
              <button onClick={() => remove(s.id)} className="h-9 w-9 grid place-items-center rounded-lg text-muted hover:text-red-400 hover:bg-panel-2">
                <Trash2 size={15} />
              </button>
            </div>
          );
        })}
      </div>
      {selected && (
        <p className="mt-4 text-xs text-muted">
          {tr.servers.joinWith}: <span className="text-text">{selected.name}</span> ({selected.mc_version})
        </p>
      )}
    </div>
  );
}
