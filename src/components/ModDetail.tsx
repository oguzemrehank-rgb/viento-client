import { openUrl } from "@tauri-apps/plugin-opener";
import DOMPurify from "dompurify";
import { marked } from "marked";
import { Download, ExternalLink, Layers, Loader2, X } from "lucide-react";
import { AddToProfiles, versionSummary } from "./AddToProfiles";
import { useEffect, useMemo, useState } from "react";
import { tr } from "../i18n/tr";
import { formatCount } from "../lib/format";

interface Project {
  id: string;
  slug: string;
  title: string;
  description: string;
  body: string;
  icon_url: string | null;
  downloads: number;
  followers: number;
  categories: string[];
  loaders: string[];
  license?: { id: string; name: string } | null;
  source_url?: string | null;
  issues_url?: string | null;
  wiki_url?: string | null;
  discord_url?: string | null;
  gallery: { url: string; title?: string | null; featured: boolean }[];
  client_side: string;
  server_side: string;
  project_type: string;
  game_versions: string[];
}

/** In-app Modrinth project page: description, gallery, links and an install button. */
export function ModDetail({
  projectId,
  installed,
  busy,
  onInstall,
  onClose,
}: {
  projectId: string;
  installed: boolean;
  busy: boolean;
  onInstall: () => void;
  onClose: () => void;
}) {
  const [p, setP] = useState<Project | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [multi, setMulti] = useState(false);

  useEffect(() => {
    setP(null);
    setError(null);
    fetch(`https://api.modrinth.com/v2/project/${encodeURIComponent(projectId)}`)
      .then((r) => (r.ok ? r.json() : Promise.reject(new Error(`HTTP ${r.status}`))))
      .then(setP)
      .catch((e) => setError(String(e)));
  }, [projectId]);

  useEffect(() => {
    const onKey = (e: KeyboardEvent) => e.key === "Escape" && onClose();
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [onClose]);

  // Modrinth bodies are Markdown with some HTML: render, then strip anything unsafe.
  const html = useMemo(() => {
    if (!p) return "";
    const raw = marked.parse(p.body ?? "", { async: false }) as string;
    return DOMPurify.sanitize(raw, { FORBID_TAGS: ["style", "form", "input"], FORBID_ATTR: ["style"] });
  }, [p]);

  // Links inside the description open in the system browser, not inside the launcher.
  const onBodyClick = (e: React.MouseEvent) => {
    const a = (e.target as HTMLElement).closest("a");
    if (a?.href) {
      e.preventDefault();
      if (/^https?:\/\//.test(a.href)) openUrl(a.href);
    }
  };

  const links: [string, string | null | undefined][] = p
    ? [
        ["Modrinth", `https://modrinth.com/project/${p.slug}`],
        [tr.modDetail.source, p.source_url],
        [tr.modDetail.issues, p.issues_url],
        ["Wiki", p.wiki_url],
        ["Discord", p.discord_url],
      ]
    : [];

  return (
    <div className="fixed inset-0 z-50 bg-black/70 flex items-center justify-center p-6" onClick={onClose}>
      <div
        className="w-full max-w-3xl max-h-full overflow-hidden rounded-2xl bg-panel border border-line flex flex-col"
        onClick={(e) => e.stopPropagation()}
      >
        <div className="flex items-start gap-4 p-5 border-b border-line">
          {p?.icon_url ? (
            <img src={p.icon_url} alt="" className="w-16 h-16 rounded-xl bg-panel-2 object-cover" />
          ) : (
            <div className="w-16 h-16 rounded-xl bg-panel-2" />
          )}
          <div className="flex-1 min-w-0">
            <h2 className="text-lg font-bold truncate">{p?.title ?? "..."}</h2>
            <p className="text-xs text-muted mt-0.5">{p?.description}</p>
            {p && (
              <p className="text-[11px] text-muted/80 mt-1">
                {formatCount(p.downloads)} {tr.mods.downloads} · {p.loaders.join(", ")}
                {p.license ? ` · ${p.license.id}` : ""}
              </p>
            )}
            {p && p.game_versions?.length > 0 && (
              <p className="text-[11px] text-muted/80">{versionSummary(p.game_versions)}</p>
            )}
          </div>
          <div className="flex items-center gap-2 shrink-0">
            {installed ? (
              <span className="h-9 px-3 rounded-lg bg-good/15 text-good text-sm flex items-center">{tr.mods.installed}</span>
            ) : (
              <button
                disabled={busy || !p}
                onClick={onInstall}
                className="h-9 px-4 rounded-lg bg-accent text-[#04202a] text-sm font-semibold flex items-center gap-2 disabled:opacity-50"
              >
                {busy ? <Loader2 size={15} className="animate-spin" /> : <Download size={15} />} {tr.mods.install}
              </button>
            )}
            {p && p.project_type !== "modpack" && p.project_type !== "datapack" && (
              <button
                onClick={() => setMulti(true)}
                className="h-9 px-3 rounded-lg bg-panel-2 border border-line text-sm flex items-center gap-2 hover:border-accent"
              >
                <Layers size={15} /> {tr.multi.button}
              </button>
            )}
            <button onClick={onClose} className="h-9 w-9 rounded-lg text-muted hover:text-text hover:bg-panel-2 grid place-items-center">
              <X size={18} />
            </button>
          </div>
        </div>

        <div className="overflow-y-auto p-5 space-y-4">
          {error && <p className="text-xs text-red-300">{error}</p>}
          {!p && !error && <Loader2 size={20} className="animate-spin text-muted" />}
          {p && (
            <>
              <div className="flex flex-wrap gap-2">
                {links
                  .filter(([, u]) => !!u)
                  .map(([label, u]) => (
                    <button
                      key={label}
                      onClick={() => openUrl(u!)}
                      className="h-7 px-3 rounded-full bg-panel-2 border border-line text-xs text-muted hover:text-text flex items-center gap-1.5"
                    >
                      <ExternalLink size={12} /> {label}
                    </button>
                  ))}
              </div>
              {p.gallery.length > 0 && (
                <div className="flex gap-2 overflow-x-auto pb-1">
                  {[...p.gallery]
                    .sort((a, b) => Number(b.featured) - Number(a.featured))
                    .slice(0, 8)
                    .map((g) => (
                      <img key={g.url} src={g.url} alt={g.title ?? ""} loading="lazy" className="h-32 rounded-lg border border-line object-cover" />
                    ))}
                </div>
              )}
              <div className="mod-body text-sm leading-relaxed" onClick={onBodyClick} dangerouslySetInnerHTML={{ __html: html }} />
            </>
          )}
        </div>
      </div>
      {multi && p && (
        <div onClick={(e) => e.stopPropagation()}>
        <AddToProfiles
          projectId={p.id}
          title={p.title}
          kind={p.project_type === "shader" ? "shader" : p.project_type}
          gameVersions={p.game_versions ?? []}
          loaders={p.loaders}
          onClose={() => setMulti(false)}
        />
        </div>
      )}
    </div>
  );
}
