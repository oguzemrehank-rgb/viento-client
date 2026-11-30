import { invoke } from "@tauri-apps/api/core";
import { Check, Copy, Loader2, X } from "lucide-react";
import { useEffect, useState, type ReactNode } from "react";
import { tr } from "../i18n/tr";
import type { Profile } from "../lib/profiles";

function errText(e: unknown): string {
  return typeof e === "object" && e && "detail" in e ? String((e as { detail: string }).detail) : String(e);
}

function Modal({ title, onClose, children }: { title: string; onClose: () => void; children: ReactNode }) {
  return (
    <div className="fixed inset-0 z-50 bg-black/60 grid place-items-center p-6" onMouseDown={onClose}>
      <div className="w-full max-w-lg rounded-2xl bg-panel border border-line p-6 space-y-4" onMouseDown={(e) => e.stopPropagation()}>
        <div className="flex items-center justify-between">
          <h2 className="text-lg font-bold">{title}</h2>
          <button onClick={onClose} className="text-muted hover:text-text">
            <X size={18} />
          </button>
        </div>
        {children}
      </div>
    </div>
  );
}

/** Shows a profile's share code with a copy button. */
export function ShareCodeDialog({ profile, onClose }: { profile: Profile; onClose: () => void }) {
  const [res, setRes] = useState<{ code: string; count: number; skipped: string[] } | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [copied, setCopied] = useState(false);

  useEffect(() => {
    invoke<{ code: string; count: number; skipped: string[] }>("create_share_code", { profileId: profile.id })
      .then(setRes)
      .catch((e) => setError(errText(e)));
  }, [profile.id]);

  const copy = async () => {
    if (!res) return;
    await navigator.clipboard.writeText(res.code);
    setCopied(true);
    setTimeout(() => setCopied(false), 1500);
  };

  return (
    <Modal title={tr.share.title.replace("{name}", profile.name)} onClose={onClose}>
      <p className="text-sm text-muted">{tr.share.explain}</p>
      {!res && !error && <Loader2 className="animate-spin text-muted" size={18} />}
      {error && <p className="text-xs text-red-300">{error}</p>}
      {res && (
        <>
          <textarea
            readOnly
            value={res.code}
            onFocus={(e) => e.currentTarget.select()}
            className="w-full h-28 p-3 rounded-lg bg-panel-2 border border-line text-xs font-mono break-all outline-none select-text"
          />
          <div className="flex items-center justify-between">
            <span className="text-xs text-muted">{tr.share.count.replace("{n}", String(res.count))}</span>
            <button onClick={copy} className="h-9 px-4 rounded-lg bg-accent text-[#04202a] text-sm font-semibold flex items-center gap-2">
              {copied ? <Check size={15} /> : <Copy size={15} />} {copied ? tr.share.copied : tr.share.copy}
            </button>
          </div>
          {res.skipped.length > 0 && (
            <p className="text-[11px] text-warn">
              {tr.share.skipped} {res.skipped.join(", ")}
            </p>
          )}
        </>
      )}
    </Modal>
  );
}

/** Paste a friend's code to create the same profile. */
export function ImportCodeDialog({ onClose, onDone }: { onClose: () => void; onDone: (id: string) => void }) {
  const [code, setCode] = useState("");
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);

  const run = async () => {
    setBusy(true);
    setError(null);
    try {
      onDone(await invoke<string>("import_share_code", { code: code.trim() }));
    } catch (e) {
      setError(errText(e));
      setBusy(false);
    }
  };

  return (
    <Modal title={tr.share.importTitle} onClose={onClose}>
      <p className="text-sm text-muted">{tr.share.importExplain}</p>
      <textarea
        autoFocus
        value={code}
        onChange={(e) => setCode(e.target.value)}
        placeholder="VNT1-..."
        className="w-full h-28 p-3 rounded-lg bg-panel-2 border border-line text-xs font-mono outline-none focus:border-accent/60"
      />
      {error && <p className="text-xs text-red-300">{error}</p>}
      <div className="flex justify-end">
        <button
          disabled={busy || !code.trim().startsWith("VNT1-")}
          onClick={run}
          className="h-10 px-5 rounded-lg bg-accent text-[#04202a] text-sm font-semibold flex items-center gap-2 disabled:opacity-50"
        >
          {busy && <Loader2 size={15} className="animate-spin" />} {tr.share.importButton}
        </button>
      </div>
    </Modal>
  );
}
