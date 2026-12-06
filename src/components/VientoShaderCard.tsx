import { invoke } from "@tauri-apps/api/core";
import { openUrl } from "@tauri-apps/plugin-opener";
import { Check, Loader2, Sparkles } from "lucide-react";
import { useEffect, useState } from "react";
import { tr } from "../i18n/tr";

interface Status {
  installed: boolean;
  version: string;
  active: boolean;
}

function errText(e: unknown): string {
  return typeof e === "object" && e && "detail" in e ? String((e as { detail: string }).detail) : String(e);
}

/** Viento Shader (Photon by SixthSurge, renamed): one click installs Iris + the pack and turns it on. */
export function VientoShaderCard({ profileId, loader, onInstalled }: { profileId: string; loader: string; onInstalled?: () => void }) {
  const t = tr.vientoShader;
  const [s, setS] = useState<Status | null>(null);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const supported = ["fabric", "quilt", "neoforge", "forge"].includes(loader);

  const load = () => invoke<Status>("viento_shader_status", { profileId }).then(setS).catch(() => setS(null));
  useEffect(() => {
    load();
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [profileId]);

  const install = async () => {
    setBusy(true);
    setError(null);
    try {
      if (s?.installed && !s.active) await invoke("activate_viento_shader", { profileId });
      else await invoke("install_viento_shader", { profileId, activate: true });
      await load();
      onInstalled?.();
    } catch (e) {
      setError(errText(e));
    } finally {
      setBusy(false);
    }
  };

  return (
    <div className="mt-3 rounded-2xl border border-accent/40 bg-gradient-to-r from-accent/15 to-transparent p-4 flex items-center gap-4">
      <div className="w-12 h-12 rounded-xl bg-[#0a0e13] border border-accent/40 grid place-items-center shrink-0">
        <Sparkles size={22} className="text-accent" />
      </div>
      <div className="flex-1 min-w-0">
        <div className="font-bold flex items-center gap-2">
          Viento Shader
          {s?.installed && <span className="text-[11px] font-normal text-muted">{s.version}</span>}
        </div>
        <p className="text-xs text-muted">{supported ? t.desc : t.needLoader}</p>
        <p className="text-[11px] text-muted mt-0.5">
          {t.credit}{" "}
          <button onClick={() => openUrl("https://github.com/sixthsurge/photon")} className="underline hover:text-text">
            Photon (SixthSurge)
          </button>
        </p>
        {error && <p className="text-[11px] text-red-300 mt-1">{error}</p>}
      </div>
      {supported && (
        <button
          disabled={busy || (!!s?.installed && s.active)}
          onClick={install}
          className="h-9 px-4 rounded-lg bg-accent text-[#04202a] text-sm font-semibold flex items-center gap-1.5 disabled:opacity-60 shrink-0"
        >
          {busy ? <Loader2 size={14} className="animate-spin" /> : s?.installed && s.active ? <Check size={14} /> : null}
          {busy ? t.installing : s?.installed ? (s.active ? t.active : t.activate) : t.install}
        </button>
      )}
    </div>
  );
}
