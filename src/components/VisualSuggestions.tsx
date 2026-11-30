import { invoke } from "@tauri-apps/api/core";
import { Check, Download, Layers, Lightbulb, Loader2, Palette, Sparkles, Sun, User, Wind } from "lucide-react";
import { useEffect, useState } from "react";
import { tr } from "../i18n/tr";
import { isTauri } from "../lib/accounts";

/** One suggestion = one or more Modrinth projects. `alternatives`: the first one with a build is used.
 *  `all`: every available one is installed (e.g. the OptiFine resource pack features). */
interface Suggestion {
  key: keyof typeof tr.visuals.items;
  icon: typeof Wind;
  alternatives?: string[];
  all?: string[];
}

const SUGGESTIONS: Suggestion[] = [
  { key: "motionBlur", icon: Wind, alternatives: ["natural-motion-blur", "polyblur", "motion-blur-x"] },
  { key: "shaders", icon: Sun, alternatives: ["iris"] },
  { key: "connected", icon: Layers, alternatives: ["continuity"] },
  { key: "dynamicLights", icon: Lightbulb, alternatives: ["lambdynamiclights"] },
  { key: "optifinePacks", icon: Palette, all: ["entitytexturefeatures", "entity-model-features", "cit-resewn"] },
  { key: "skinLayers", icon: User, alternatives: ["3dskinlayers"] },
  { key: "rain", icon: Sparkles, alternatives: ["particle-rain"] },
];

interface Resolved {
  /** project ids that have a build for this profile */
  ids: string[];
}

/** One-click visual mods (OptiFine alternatives, motion blur...) for the selected profile. */
export function VisualSuggestions({
  profileId,
  installedIds,
  onInstalled,
}: {
  profileId: string;
  installedIds: Set<string | null>;
  onInstalled: () => void;
}) {
  const [resolved, setResolved] = useState<Record<string, Resolved>>({});
  const [busy, setBusy] = useState<string | null>(null);
  const [error, setError] = useState<string | null>(null);

  useEffect(() => {
    if (!isTauri()) return;
    let cancelled = false;
    setResolved({});
    (async () => {
      const firstBuild = async (slug: string) => {
        try {
          const v = await invoke<{ project_id: string }[]>("mr_versions", { profileId, projectId: slug, kind: "mod" });
          return v[0]?.project_id ?? null;
        } catch {
          return null;
        }
      };
      for (const s of SUGGESTIONS) {
        let ids: string[] = [];
        if (s.alternatives) {
          for (const slug of s.alternatives) {
            const id = await firstBuild(slug);
            if (id) {
              ids = [id];
              break;
            }
          }
        } else if (s.all) {
          ids = (await Promise.all(s.all.map(firstBuild))).filter((x): x is string => !!x);
        }
        if (cancelled) return;
        setResolved((r) => ({ ...r, [s.key]: { ids } }));
      }
    })();
    return () => {
      cancelled = true;
    };
  }, [profileId]);

  const install = async (s: Suggestion) => {
    const ids = resolved[s.key]?.ids ?? [];
    setBusy(s.key);
    setError(null);
    try {
      for (const projectId of ids) {
        if (installedIds.has(projectId)) continue;
        await invoke("mr_install", { profileId, projectId, versionId: null, kind: "mod", world: null, bridge: false });
      }
      onInstalled();
    } catch (e) {
      setError(String((e as { detail?: string })?.detail ?? e));
    } finally {
      setBusy(null);
    }
  };

  return (
    <div className="mt-4">
      <p className="text-xs text-muted mb-2">{tr.visuals.title}</p>
      <div className="grid gap-2 grid-cols-[repeat(auto-fill,minmax(220px,1fr))]">
        {SUGGESTIONS.map((s) => {
          const r = resolved[s.key];
          const item = tr.visuals.items[s.key];
          const done = !!r && r.ids.length > 0 && r.ids.every((id) => installedIds.has(id));
          const none = !!r && r.ids.length === 0;
          return (
            <div key={s.key} className="rounded-xl bg-panel border border-line p-3 flex gap-3">
              <s.icon size={20} className="text-accent shrink-0 mt-0.5" />
              <div className="min-w-0 flex-1">
                <div className="text-sm font-semibold">{item.name}</div>
                <p className="text-[11px] text-muted leading-snug mt-0.5">{item.text}</p>
                <div className="mt-2">
                  {!r ? (
                    <Loader2 size={14} className="animate-spin text-muted" />
                  ) : none ? (
                    <span className="text-[11px] text-muted">{tr.visuals.notForVersion}</span>
                  ) : done ? (
                    <span className="text-[11px] text-good flex items-center gap-1">
                      <Check size={12} /> {tr.visuals.installed}
                    </span>
                  ) : (
                    <button
                      disabled={busy !== null}
                      onClick={() => install(s)}
                      className="h-7 px-3 rounded-lg bg-accent text-[#04202a] text-xs font-semibold flex items-center gap-1.5 disabled:opacity-50"
                    >
                      {busy === s.key ? <Loader2 size={12} className="animate-spin" /> : <Download size={12} />}
                      {tr.visuals.install}
                    </button>
                  )}
                </div>
              </div>
            </div>
          );
        })}
      </div>
      {error && <p className="mt-2 text-xs text-red-300 break-all">{error}</p>}
    </div>
  );
}
