import { relaunch } from "@tauri-apps/plugin-process";
import { check, type Update } from "@tauri-apps/plugin-updater";
import { Download, Loader2, X } from "lucide-react";
import { useEffect, useState } from "react";
import { tr } from "../i18n/tr";
import { isTauri } from "../lib/accounts";

/** Checks GitHub Releases once at start; shows a bar when a signed update is available. */
export function UpdateBanner() {
  const [update, setUpdate] = useState<Update | null>(null);
  const [busy, setBusy] = useState(false);
  const [progress, setProgress] = useState<string | null>(null);
  const [hidden, setHidden] = useState(false);

  useEffect(() => {
    if (!isTauri() || import.meta.env.DEV) return;
    check()
      .then((u) => setUpdate(u))
      .catch(() => {}); // offline or no release yet: stay quiet
  }, []);

  if (!update || hidden) return null;

  const install = async () => {
    setBusy(true);
    let total = 0;
    let done = 0;
    try {
      await update.downloadAndInstall((e) => {
        if (e.event === "Started") total = e.data.contentLength ?? 0;
        if (e.event === "Progress") {
          done += e.data.chunkLength;
          if (total) setProgress(`${Math.round((done / total) * 100)}%`);
        }
      });
      await relaunch();
    } catch {
      setBusy(false);
      setProgress(tr.update.failed);
    }
  };

  return (
    <div className="shrink-0 flex items-center gap-3 px-4 py-2 bg-accent/15 border-b border-accent/30 text-sm">
      <Download size={15} className="text-accent" />
      <span className="flex-1">{tr.update.available.replace("{v}", update.version)}</span>
      {progress && <span className="text-xs text-muted">{progress}</span>}
      <button
        disabled={busy}
        onClick={install}
        className="h-7 px-3 rounded-lg bg-accent text-[#04202a] text-xs font-semibold flex items-center gap-1 disabled:opacity-60"
      >
        {busy && <Loader2 size={12} className="animate-spin" />} {tr.update.install}
      </button>
      <button onClick={() => setHidden(true)} className="text-muted hover:text-text">
        <X size={14} />
      </button>
    </div>
  );
}
