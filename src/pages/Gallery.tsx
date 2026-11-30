import { convertFileSrc, invoke } from "@tauri-apps/api/core";
import { ChevronLeft, ChevronRight, Copy, FolderOpen, ImageOff, RefreshCw, Trash2, X } from "lucide-react";
import { useCallback, useEffect, useState } from "react";
import { PageHeader } from "../components/PageHeader";
import { tr } from "../i18n/tr";
import { isTauri } from "../lib/accounts";
import { useProfiles } from "../lib/profiles";

interface Shot {
  profile_id: string;
  profile_name: string;
  name: string;
  path: string;
  size: number;
  modified: number;
}

const fmtDate = (s: number) => new Date(s * 1000).toLocaleString();
const fmtSize = (b: number) => (b > 1048576 ? `${(b / 1048576).toFixed(1)} MB` : `${Math.round(b / 1024)} KB`);

export function GalleryPage() {
  const { profiles } = useProfiles();
  const [filter, setFilter] = useState("");
  const [shots, setShots] = useState<Shot[]>([]);
  const [open, setOpen] = useState<number | null>(null);
  const [msg, setMsg] = useState<string | null>(null);
  const [confirmDel, setConfirmDel] = useState(false);

  const load = useCallback(() => {
    if (!isTauri()) return;
    invoke<Shot[]>("list_screenshots", { profileId: filter || null })
      .then(setShots)
      .catch((e) => setMsg(String(e?.detail ?? e)));
  }, [filter]);

  useEffect(load, [load]);

  const cur = open !== null ? shots[open] : null;
  const step = (d: number) => {
    setConfirmDel(false);
    setOpen((o) => (o === null || shots.length === 0 ? null : (o + d + shots.length) % shots.length));
  };

  useEffect(() => {
    if (open === null) return;
    const onKey = (e: KeyboardEvent) => {
      if (e.key === "Escape") setOpen(null);
      if (e.key === "ArrowLeft") step(-1);
      if (e.key === "ArrowRight") step(1);
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [open, shots.length]);

  const copy = async (s: Shot) => {
    try {
      const blob = await (await fetch(convertFileSrc(s.path))).blob();
      await navigator.clipboard.write([new ClipboardItem({ "image/png": blob })]);
      setMsg(tr.gallery.copied);
    } catch (e) {
      setMsg(`${tr.gallery.copyFailed}: ${e}`);
    }
  };

  const del = async (s: Shot) => {
    if (!confirmDel) {
      setConfirmDel(true);
      return;
    }
    await invoke("delete_screenshot", { path: s.path });
    setConfirmDel(false);
    const next = shots.filter((x) => x.path !== s.path);
    setShots(next);
    setOpen((o) => (o === null || next.length === 0 ? null : Math.min(o, next.length - 1)));
  };

  return (
    <div className="p-8">
      <PageHeader
        title={tr.gallery.title}
        subtitle={tr.gallery.subtitle}
        action={
          <div className="flex items-center gap-2">
            <select
              value={filter}
              onChange={(e) => setFilter(e.target.value)}
              className="h-10 px-3 rounded-xl bg-panel border border-line text-sm outline-none max-w-[240px]"
            >
              <option value="">{tr.gallery.allProfiles}</option>
              {profiles.map((p) => (
                <option key={p.id} value={p.id}>
                  {p.name}
                </option>
              ))}
            </select>
            <button onClick={load} title={tr.gallery.refresh} className="h-10 w-10 rounded-xl bg-panel border border-line text-muted hover:text-text grid place-items-center">
              <RefreshCw size={16} />
            </button>
          </div>
        }
      />
      {msg && <p className="mt-3 text-xs text-muted">{msg}</p>}

      {shots.length === 0 ? (
        <div className="mt-16 flex flex-col items-center text-center text-muted gap-2">
          <ImageOff size={36} className="opacity-60" />
          <p className="text-sm">{tr.gallery.empty}</p>
          <p className="text-xs">{tr.gallery.emptyHint}</p>
        </div>
      ) : (
        <div className="mt-6 grid gap-3 grid-cols-[repeat(auto-fill,minmax(220px,1fr))]">
          {shots.map((s, i) => (
            <button
              key={s.path}
              onClick={() => {
                setConfirmDel(false);
                setOpen(i);
              }}
              className="group rounded-xl overflow-hidden bg-panel border border-line hover:border-accent/60 text-left"
            >
              <img src={convertFileSrc(s.path)} loading="lazy" alt={s.name} className="w-full aspect-video object-cover bg-panel-2" />
              <div className="px-3 py-2">
                <p className="text-xs truncate">{s.profile_name}</p>
                <p className="text-[11px] text-muted truncate">{fmtDate(s.modified)}</p>
              </div>
            </button>
          ))}
        </div>
      )}

      {cur && (
        <div className="fixed inset-0 z-50 bg-black/85 flex flex-col" onClick={() => setOpen(null)}>
          <div className="flex items-center gap-2 px-5 py-3" onClick={(e) => e.stopPropagation()}>
            <div className="flex-1 min-w-0">
              <p className="text-sm truncate">{cur.name}</p>
              <p className="text-[11px] text-muted">
                {cur.profile_name} · {fmtDate(cur.modified)} · {fmtSize(cur.size)}
              </p>
            </div>
            <Tool icon={Copy} label={tr.gallery.copy} onClick={() => copy(cur)} />
            <Tool icon={FolderOpen} label={tr.gallery.reveal} onClick={() => invoke("reveal_screenshot", { path: cur.path })} />
            <Tool icon={Trash2} label={confirmDel ? tr.gallery.confirmDelete : tr.gallery.delete} danger={confirmDel} onClick={() => del(cur)} />
            <Tool icon={X} label={tr.gallery.close} onClick={() => setOpen(null)} />
          </div>
          <div className="flex-1 min-h-0 flex items-center gap-3 px-4 pb-6">
            <NavArrow onClick={() => step(-1)} icon={ChevronLeft} />
            <img
              src={convertFileSrc(cur.path)}
              alt={cur.name}
              onClick={(e) => e.stopPropagation()}
              className="flex-1 min-w-0 max-h-full object-contain"
            />
            <NavArrow onClick={() => step(1)} icon={ChevronRight} />
          </div>
        </div>
      )}
    </div>
  );
}

function Tool({ icon: Icon, label, onClick, danger }: { icon: typeof Copy; label: string; onClick: () => void; danger?: boolean }) {
  return (
    <button
      onClick={onClick}
      className={`h-9 px-3 rounded-lg text-xs flex items-center gap-1.5 border ${
        danger ? "bg-red-500/20 border-red-400/50 text-red-200" : "bg-panel border-line text-muted hover:text-text"
      }`}
    >
      <Icon size={14} /> {label}
    </button>
  );
}

function NavArrow({ icon: Icon, onClick }: { icon: typeof Copy; onClick: () => void }) {
  return (
    <button
      onClick={(e) => {
        e.stopPropagation();
        onClick();
      }}
      className="h-12 w-12 shrink-0 rounded-full bg-panel/80 border border-line text-muted hover:text-text grid place-items-center"
    >
      <Icon size={22} />
    </button>
  );
}
