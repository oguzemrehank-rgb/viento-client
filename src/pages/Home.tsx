import { ChevronDown, Play } from "lucide-react";
import { useState } from "react";
import { loaderLabel, profiles, type Profile } from "../data/mock";
import { tr } from "../i18n/tr";
import { useAccounts } from "../lib/accounts";
import { SkinHead } from "../components/SkinHead";

export function HomePage({ onAccounts }: { onAccounts: () => void }) {
  const { active } = useAccounts();
  const [selected, setSelected] = useState<Profile>(profiles[0]);
  const [open, setOpen] = useState(false);

  return (
    <div className="h-full flex flex-col">
      {/* Hero */}
      <section className="relative flex-1 min-h-[330px] overflow-hidden">
        <div className="absolute inset-0 bg-[radial-gradient(ellipse_at_20%_10%,#1d4f66_0%,transparent_55%),radial-gradient(ellipse_at_85%_80%,#2b2f6b_0%,transparent_50%),linear-gradient(180deg,#0e151d,#0a0e13)]" />
        <WindBackdrop />
        <div className="relative h-full flex flex-col justify-end p-10 gap-6">
          <div>
            <p className="text-muted text-sm">{tr.home.welcome}</p>
            <h1 className="text-4xl font-bold tracking-tight mt-1">{selected.name}</h1>
            <p className="text-muted mt-2 text-sm">
              {selected.version} · {loaderLabel[selected.loader]} · {selected.mods} {tr.profiles.mods}
            </p>
          </div>

          <div className="flex items-center gap-3">
            <button className="group h-14 pl-7 pr-9 rounded-2xl bg-accent text-[#04202a] font-extrabold text-lg tracking-wider flex items-center gap-3 shadow-[0_8px_30px_-6px_#3ec5e880] hover:brightness-110 active:scale-[0.98] transition">
              <Play size={22} fill="currentColor" />
              {tr.home.play}
            </button>

            <div className="relative">
              <button
                onClick={() => setOpen((o) => !o)}
                className="h-14 px-4 rounded-2xl bg-panel/80 backdrop-blur border border-line flex items-center gap-3 hover:bg-panel-2"
              >
                <span className="w-3 h-3 rounded-full" style={{ background: selected.color }} />
                <div className="text-left">
                  <div className="text-[11px] text-muted leading-none">{tr.home.selectedProfile}</div>
                  <div className="text-sm font-semibold mt-1">{selected.name}</div>
                </div>
                <ChevronDown size={16} className="text-muted ml-2" />
              </button>
              {open && (
                <div className="absolute bottom-16 left-0 w-64 rounded-xl bg-panel border border-line p-1 shadow-xl">
                  {profiles.map((p) => (
                    <button
                      key={p.id}
                      onClick={() => {
                        setSelected(p);
                        setOpen(false);
                      }}
                      className="w-full flex items-center gap-3 px-3 py-2 rounded-lg hover:bg-panel-2 text-left"
                    >
                      <span className="w-2.5 h-2.5 rounded-full" style={{ background: p.color }} />
                      <span className="flex-1 text-sm">{p.name}</span>
                      <span className="text-xs text-muted">{p.version}</span>
                    </button>
                  ))}
                </div>
              )}
            </div>
          </div>
          {active ? (
            <div className="flex items-center gap-2 text-xs text-muted">
              <SkinHead url={active.skin_url} name={active.name} size={20} />
              {active.name}
            </div>
          ) : (
            <button onClick={onAccounts} className="self-start text-xs text-warn hover:underline">
              {tr.home.noAccount}
            </button>
          )}
        </div>
      </section>

      {/* Recent profiles */}
      <section className="shrink-0 p-6 pt-5 bg-bg border-t border-line">
        <h2 className="text-sm font-semibold text-muted mb-3">{tr.home.recent}</h2>
        <div className="grid grid-cols-3 gap-3">
          {profiles.map((p) => (
            <button
              key={p.id}
              onClick={() => setSelected(p)}
              className={`text-left rounded-xl p-4 bg-panel border transition ${
                selected.id === p.id ? "border-accent/60" : "border-line hover:border-muted/40"
              }`}
            >
              <div className="flex items-center gap-2">
                <span className="w-2.5 h-2.5 rounded-full" style={{ background: p.color }} />
                <span className="font-semibold text-sm">{p.name}</span>
              </div>
              <div className="text-xs text-muted mt-2">
                {p.version} · {loaderLabel[p.loader]}
              </div>
              <div className="text-[11px] text-muted/70 mt-1">
                {tr.home.lastPlayed}: {p.lastPlayed ?? tr.profiles.never}
              </div>
            </button>
          ))}
        </div>
      </section>
    </div>
  );
}

function WindBackdrop() {
  const lines = [
    "M-50 120 C 200 60, 420 180, 900 100",
    "M-50 200 C 260 150, 520 260, 1000 180",
    "M-50 280 C 180 240, 600 330, 1100 250",
    "M-50 360 C 300 320, 560 420, 1200 330",
  ];
  return (
    <svg className="absolute inset-0 w-full h-full opacity-40" viewBox="0 0 1100 450" preserveAspectRatio="none">
      {lines.map((d, i) => (
        <path
          key={i}
          d={d}
          className="wind-line"
          stroke={i % 2 ? "#7c8cff" : "#3ec5e8"}
          strokeWidth={1.6}
          fill="none"
          style={{ animationDelay: `${i * 1.3}s` }}
        />
      ))}
    </svg>
  );
}
