import { invoke } from "@tauri-apps/api/core";
import { AlertTriangle, ChevronDown, ChevronUp, Stethoscope, Terminal } from "lucide-react";
import { useEffect, useRef, useState } from "react";
import { tr } from "../i18n/tr";
import { isTauri } from "../lib/accounts";
import { useGame } from "../lib/game";
import { useProfiles } from "../lib/profiles";
import { CrashAssistant, type Analysis } from "./CrashAssistant";

/** Collapsible live game log, plus a crash card when the game exits with an error. */
export function GameLog() {
  const game = useGame();
  const { selected } = useProfiles();
  const [open, setOpen] = useState(false);
  const [crash, setCrash] = useState<Analysis | null>(null);
  const [assistant, setAssistant] = useState(false);
  const startedAt = useRef<number>(0);
  const box = useRef<HTMLDivElement>(null);

  useEffect(() => {
    if (game.phase === "launching") {
      startedAt.current = Math.floor(Date.now() / 1000);
      setCrash(null);
    }
  }, [game.phase]);

  useEffect(() => {
    if (game.lastExit === null || game.lastExit === 0 || !selected || !isTauri()) return;
    invoke<Analysis>("analyze_crash", { profileId: selected.id, since: startedAt.current, exitCode: game.lastExit, file: null })
      .then((a) => {
        setCrash(a);
        // Open the assistant right away when it recognised something.
        if (a.problems.length > 0) setAssistant(true);
      })
      .catch(() => setCrash(null));
    setOpen(true);
  }, [game.lastExit, selected]);

  useEffect(() => {
    if (open && box.current) box.current.scrollTop = box.current.scrollHeight;
  }, [game.log, open]);

  if (game.log.length === 0 && !crash) return null;

  return (
    <div className="max-w-3xl w-full">
      {crash && (
        <div className="mb-2 rounded-xl border border-red-500/40 bg-red-500/10 p-3 text-xs text-red-200">
          <div className="flex items-center gap-2 font-semibold">
            <AlertTriangle size={15} /> {tr.home.crashed}
          </div>
          {crash.summary && (
            <pre className="mt-2 whitespace-pre-wrap font-mono text-[11px] opacity-80 max-h-28 overflow-y-auto">{crash.summary}</pre>
          )}
          <button onClick={() => setAssistant(true)} className="mt-2 h-8 px-3 rounded-lg bg-accent text-[#04202a] font-semibold flex items-center gap-1.5">
            <Stethoscope size={14} /> {tr.crash.openAssistant}
            {crash.problems.length > 0 && <span className="ml-1 rounded-full bg-[#04202a]/20 px-1.5">{crash.problems.length}</span>}
          </button>
        </div>
      )}
      {assistant && selected && (
        <CrashAssistant profileId={selected.id} since={startedAt.current} exitCode={game.lastExit} onClose={() => setAssistant(false)} />
      )}
      {game.log.length > 0 && (
        <div className="rounded-xl border border-line bg-panel/80 backdrop-blur">
          <button onClick={() => setOpen((o) => !o)} className="w-full flex items-center gap-2 px-3 py-2 text-xs text-muted hover:text-text">
            <Terminal size={14} /> {tr.home.log} ({game.log.length})
            <span className="flex-1" />
            {open ? <ChevronDown size={14} /> : <ChevronUp size={14} />}
          </button>
          {open && (
            <div ref={box} className="max-h-48 overflow-y-auto px-3 pb-3 font-mono text-[11px] leading-relaxed text-muted select-text">
              {game.log.map((l, i) => (
                <div key={i} className={/ERROR|Exception/.test(l) ? "text-red-300" : /WARN/.test(l) ? "text-warn" : ""}>
                  {l}
                </div>
              ))}
            </div>
          )}
        </div>
      )}
    </div>
  );
}
