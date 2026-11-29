import { Check, Download, Search } from "lucide-react";
import { useMemo, useState } from "react";
import { formatCount, mods } from "../data/mock";
import { useProfiles } from "../lib/profiles";
import { tr } from "../i18n/tr";
import { PageHeader } from "../components/PageHeader";

type Source = "modrinth" | "curseforge";

export function ModsPage() {
  const { profiles } = useProfiles();
  const [query, setQuery] = useState("");
  const [source, setSource] = useState<Source>("modrinth");

  const list = useMemo(
    () =>
      mods.filter(
        (m) => m.source === source && (m.name + m.summary).toLowerCase().includes(query.toLowerCase()),
      ),
    [query, source],
  );

  return (
    <div className="p-8 flex flex-col h-full">
      <PageHeader title={tr.mods.title} />

      <div className="flex items-center gap-3 mt-5">
        <div className="flex-1 h-11 rounded-xl bg-panel border border-line flex items-center gap-2 px-3 focus-within:border-accent/60">
          <Search size={17} className="text-muted" />
          <input
            value={query}
            onChange={(e) => setQuery(e.target.value)}
            placeholder={tr.mods.search}
            className="flex-1 bg-transparent outline-none text-sm"
          />
        </div>
        <div className="h-11 p-1 rounded-xl bg-panel border border-line flex">
          {(["modrinth", "curseforge"] as Source[]).map((s) => (
            <button
              key={s}
              onClick={() => setSource(s)}
              className={`px-4 rounded-lg text-sm ${source === s ? "bg-panel-2 text-text" : "text-muted hover:text-text"}`}
            >
              {s === "modrinth" ? "Modrinth" : "CurseForge"}
            </button>
          ))}
        </div>
        <select className="h-11 px-3 rounded-xl bg-panel border border-line text-sm outline-none">
          {profiles.map((p) => (
            <option key={p.id}>
              {tr.mods.forProfile}: {p.name}
            </option>
          ))}
        </select>
      </div>

      {source === "curseforge" && (
        <p className="text-xs text-warn mt-3">{tr.mods.curseforgePending}</p>
      )}

      <div className="mt-5 flex-1 overflow-y-auto pr-1 space-y-2">
        {list.map((m) => (
          <div key={m.id} className="flex items-center gap-4 p-3 rounded-xl bg-panel border border-line hover:border-muted/40">
            <div className="w-12 h-12 rounded-lg bg-panel-2 border border-line grid place-items-center font-bold text-accent">
              {m.name[0]}
            </div>
            <div className="flex-1 min-w-0">
              <div className="flex items-baseline gap-2">
                <span className="font-semibold text-sm">{m.name}</span>
                <span className="text-xs text-muted">by {m.author}</span>
              </div>
              <p className="text-xs text-muted truncate mt-0.5">{m.summary}</p>
              <p className="text-[11px] text-muted/70 mt-1">
                {formatCount(m.downloads)} {tr.mods.downloads}
              </p>
            </div>
            {m.installed ? (
              <span className="h-9 px-4 rounded-lg bg-good/15 text-good text-sm flex items-center gap-1.5">
                <Check size={15} /> {tr.mods.installed}
              </span>
            ) : (
              <button className="h-9 px-4 rounded-lg bg-accent/15 text-accent text-sm flex items-center gap-1.5 hover:bg-accent/25">
                <Download size={15} /> {tr.mods.install}
              </button>
            )}
          </div>
        ))}
      </div>
    </div>
  );
}

