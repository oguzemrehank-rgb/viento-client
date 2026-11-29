import { Cpu, MoreHorizontal, Package, Plus } from "lucide-react";
import { loaderLabel, profiles } from "../data/mock";
import { tr } from "../i18n/tr";
import { PageHeader } from "../components/PageHeader";

export function ProfilesPage() {
  return (
    <div className="p-8">
      <PageHeader
        title={tr.profiles.title}
        subtitle={tr.profiles.subtitle}
        action={
          <button className="h-10 px-4 rounded-xl bg-accent text-[#04202a] font-semibold text-sm flex items-center gap-2 hover:brightness-110">
            <Plus size={17} /> {tr.profiles.create}
          </button>
        }
      />
      <div className="grid grid-cols-[repeat(auto-fill,minmax(250px,1fr))] gap-4 mt-6">
        {profiles.map((p) => (
          <div key={p.id} className="rounded-2xl bg-panel border border-line overflow-hidden hover:border-muted/40 transition">
            <div className="h-20" style={{ background: `linear-gradient(135deg, ${p.color}55, transparent)` }} />
            <div className="p-4 -mt-8">
              <div className="w-12 h-12 rounded-xl grid place-items-center text-lg font-bold border border-line bg-panel-2" style={{ color: p.color }}>
                {p.name[0]}
              </div>
              <div className="flex items-start justify-between mt-3">
                <div>
                  <div className="font-semibold">{p.name}</div>
                  <div className="text-xs text-muted mt-0.5">{p.version}</div>
                </div>
                <button className="text-muted hover:text-text">
                  <MoreHorizontal size={18} />
                </button>
              </div>
              <div className="flex flex-wrap gap-2 mt-3 text-[11px]">
                <span className="px-2 py-1 rounded-md bg-panel-2 border border-line">{loaderLabel[p.loader]}</span>
                <span className="px-2 py-1 rounded-md bg-panel-2 border border-line flex items-center gap-1">
                  <Package size={12} /> {p.mods} {tr.profiles.mods}
                </span>
                <span className="px-2 py-1 rounded-md bg-panel-2 border border-line flex items-center gap-1">
                  <Cpu size={12} /> {p.ramGb} GB {tr.profiles.ram}
                </span>
              </div>
            </div>
          </div>
        ))}
      </div>
    </div>
  );
}
