import { invoke } from "@tauri-apps/api/core";
import { open as openDialog, save as saveDialog } from "@tauri-apps/plugin-dialog";
import { Copy, Cpu, FolderOpen, KeyRound, Loader2, MoreHorizontal, Package, Pencil, Play, Plus, Share2, Trash2, Upload } from "lucide-react";
import { ImportCodeDialog, ShareCodeDialog } from "../components/ShareDialogs";
import { ImportLaunchersDialog } from "../components/ImportLaunchersDialog";
import { ArrowDownToLine } from "lucide-react";
import { useEffect, useRef, useState } from "react";
import { tr } from "../i18n/tr";
import { PageHeader } from "../components/PageHeader";
import { ProfileDialog } from "../components/ProfileDialog";
import { ProfileDetail } from "../components/ProfileDetail";
import { formatDate, loaderLabel, useProfiles, type Profile } from "../lib/profiles";

export function ProfilesPage({ onPlay, onBrowseMods }: { onPlay: () => void; onBrowseMods: () => void }) {
  const { profiles, create, update, remove, duplicate, openFolder, select, loading, reload } = useProfiles();
  const [dialog, setDialog] = useState<{ mode: "create" } | { mode: "edit"; profile: Profile } | null>(null);
  const [confirmDelete, setConfirmDelete] = useState<Profile | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [notice, setNotice] = useState<string | null>(null);
  const [importing, setImporting] = useState(false);
  const [sharing, setSharing] = useState<Profile | null>(null);
  const [detailId, setDetailId] = useState<string | null>(null);
  const [importingCode, setImportingCode] = useState(false);
  const [importingLaunchers, setImportingLaunchers] = useState(false);

  const importPack = async () => {
    const path = await openDialog({ multiple: false, filters: [{ name: "Modrinth modpack", extensions: ["mrpack"] }] });
    if (!path || Array.isArray(path)) return;
    setImporting(true);
    await guard(async () => {
      const id = await invoke<string>("import_mrpack", { path });
      await reload();
      select(id);
      setNotice(tr.profiles.imported);
    });
    setImporting(false);
  };

  const exportPack = async (p: Profile) => {
    const dest = await saveDialog({
      defaultPath: `${p.name.replace(/[\\/:*?"<>|]/g, "_")}.mrpack`,
      filters: [{ name: "Modrinth modpack", extensions: ["mrpack"] }],
    });
    if (!dest) return;
    await guard(async () => {
      await invoke("export_mrpack", { profileId: p.id, dest });
      setNotice(tr.profiles.exported.replace("{path}", dest));
    });
  };

  const guard = async (fn: () => Promise<void>) => {
    setError(null);
    setNotice(null);
    try {
      await fn();
    } catch (e) {
      setError(typeof e === "object" && e && "detail" in e ? String((e as { detail: string }).detail) : String(e));
    }
  };

  return (
    <div className="p-8">
      <PageHeader
        title={tr.profiles.title}
        subtitle={tr.profiles.subtitle}
        action={
          <div className="flex gap-2">
            <button
              onClick={() => setImportingLaunchers(true)}
              className="h-10 px-4 rounded-xl bg-panel border border-line text-sm flex items-center gap-2 text-muted hover:text-text"
            >
              <ArrowDownToLine size={16} /> {tr.importer.menu}
            </button>
            <button
              onClick={() => setImportingCode(true)}
              className="h-10 px-4 rounded-xl bg-panel border border-line text-sm flex items-center gap-2 text-muted hover:text-text"
            >
              <KeyRound size={16} /> {tr.share.importMenu}
            </button>
            <button
              disabled={importing}
              onClick={importPack}
              className="h-10 px-4 rounded-xl bg-panel border border-line text-sm flex items-center gap-2 text-muted hover:text-text disabled:opacity-60"
            >
              {importing ? <Loader2 size={16} className="animate-spin" /> : <Upload size={16} />} {tr.profiles.importPack}
            </button>
            <button
              onClick={() => setDialog({ mode: "create" })}
              className="h-10 px-4 rounded-xl bg-accent text-[#04202a] font-semibold text-sm flex items-center gap-2 hover:brightness-110"
            >
              <Plus size={17} /> {tr.profiles.create}
            </button>
          </div>
        }
      />
      {error && <p className="mt-4 text-xs text-red-300">{error}</p>}
      {notice && <p className="mt-4 text-xs text-good">{notice}</p>}
      {!loading && profiles.length === 0 && <p className="mt-6 text-sm text-muted">{tr.profiles.empty}</p>}

      <div className="grid grid-cols-[repeat(auto-fill,minmax(250px,1fr))] gap-4 mt-6">
        {profiles.map((p) => (
          <div
            key={p.id}
            onClick={() => setDetailId(p.id)}
            className="rounded-2xl bg-panel border border-line overflow-visible hover:border-muted/40 transition relative cursor-pointer"
          >
            <div className="h-20 rounded-t-2xl" style={{ background: `linear-gradient(135deg, ${p.color}55, transparent)` }} />
            <div className="p-4 -mt-8">
              <div className="flex items-end justify-between">
                <div
                  className="w-12 h-12 rounded-xl grid place-items-center text-lg font-bold border border-line bg-panel-2"
                  style={{ color: p.color }}
                >
                  {p.name[0]?.toUpperCase()}
                </div>
                <button
                  title={tr.home.play}
                  onClick={(e) => {
                    e.stopPropagation();
                    select(p.id);
                    onPlay();
                  }}
                  className="h-8 px-3 rounded-lg bg-accent/15 text-accent text-xs font-semibold flex items-center gap-1 hover:bg-accent/25"
                >
                  <Play size={13} fill="currentColor" /> {tr.home.play}
                </button>
              </div>
              <div className="flex items-start justify-between mt-3">
                <div className="min-w-0">
                  <div className="font-semibold truncate">{p.name}</div>
                  <div className="text-xs text-muted mt-0.5">
                    {p.mc_version} · {formatDate(p.last_played) ? `${tr.home.lastPlayed}: ${formatDate(p.last_played)}` : tr.profiles.never}
                  </div>
                </div>
                <div onClick={(e) => e.stopPropagation()}>
                <Menu
                  items={[
                    { icon: Pencil, label: tr.profiles.edit, run: () => setDialog({ mode: "edit", profile: p }) },
                    { icon: Copy, label: tr.profiles.duplicate, run: () => guard(() => duplicate(p.id, `${p.name} (2)`)) },
                    { icon: FolderOpen, label: tr.profiles.openFolder, run: () => guard(() => openFolder(p.id)) },
                    { icon: KeyRound, label: tr.share.menu, run: () => setSharing(p) },
                    { icon: Share2, label: tr.profiles.exportPack, run: () => exportPack(p) },
                    { icon: Trash2, label: tr.profiles.delete, danger: true, run: () => setConfirmDelete(p) },
                  ]}
                />
                </div>
              </div>
              <div className="flex flex-wrap gap-2 mt-3 text-[11px]">
                <span className="px-2 py-1 rounded-md bg-panel-2 border border-line">{loaderLabel[p.loader]}</span>
                <span className="px-2 py-1 rounded-md bg-panel-2 border border-line flex items-center gap-1">
                  <Package size={12} /> {p.mod_count} {tr.profiles.mods}
                </span>
                <span className="px-2 py-1 rounded-md bg-panel-2 border border-line flex items-center gap-1">
                  <Cpu size={12} /> {p.ram_mb ? `${(p.ram_mb / 1024).toFixed(1)} GB` : tr.profiles.ramGlobalShort}
                </span>
              </div>
            </div>
          </div>
        ))}
      </div>

      {detailId && profiles.find((x) => x.id === detailId) && (
        <ProfileDetail
          profile={profiles.find((x) => x.id === detailId)!}
          onClose={() => setDetailId(null)}
          onEdit={() => setDialog({ mode: "edit", profile: profiles.find((x) => x.id === detailId)! })}
          onPlay={() => {
            select(detailId);
            onPlay();
          }}
          onBrowseMods={() => {
            select(detailId);
            onBrowseMods();
          }}
          onChanged={() => reload()}
        />
      )}
      {sharing && <ShareCodeDialog profile={sharing} onClose={() => setSharing(null)} />}
      {importingLaunchers && <ImportLaunchersDialog onClose={() => setImportingLaunchers(false)} onDone={() => reload()} />}
      {importingCode && (
        <ImportCodeDialog
          onClose={() => setImportingCode(false)}
          onDone={async (id) => {
            setImportingCode(false);
            await reload();
            select(id);
            setNotice(tr.share.imported);
          }}
        />
      )}
      {dialog?.mode === "create" && <ProfileDialog onClose={() => setDialog(null)} onSubmit={create} />}
      {dialog?.mode === "edit" && (
        <ProfileDialog initial={dialog.profile} onClose={() => setDialog(null)} onSubmit={(i) => update(dialog.profile.id, i)} />
      )}
      {confirmDelete && (
        <DeleteDialog
          profile={confirmDelete}
          onClose={() => setConfirmDelete(null)}
          onConfirm={(files) => guard(() => remove(confirmDelete.id, files)).then(() => setConfirmDelete(null))}
        />
      )}
    </div>
  );
}

function Menu({ items }: { items: { icon: typeof Pencil; label: string; run: () => void; danger?: boolean }[] }) {
  const [open, setOpen] = useState(false);
  const ref = useRef<HTMLDivElement>(null);
  useEffect(() => {
    const close = (e: MouseEvent) => {
      if (ref.current && !ref.current.contains(e.target as Node)) setOpen(false);
    };
    document.addEventListener("mousedown", close);
    return () => document.removeEventListener("mousedown", close);
  }, []);
  return (
    <div className="relative" ref={ref}>
      <button onClick={() => setOpen((o) => !o)} className="text-muted hover:text-text p-1">
        <MoreHorizontal size={18} />
      </button>
      {open && (
        <div className="absolute right-0 top-7 z-20 w-48 rounded-xl bg-panel-2 border border-line p-1 shadow-xl">
          {items.map((it) => (
            <button
              key={it.label}
              onClick={() => {
                setOpen(false);
                it.run();
              }}
              className={`w-full flex items-center gap-2 px-3 py-2 rounded-lg text-sm text-left hover:bg-panel ${
                it.danger ? "text-red-300" : "text-text"
              }`}
            >
              <it.icon size={15} /> {it.label}
            </button>
          ))}
        </div>
      )}
    </div>
  );
}

function DeleteDialog({ profile, onClose, onConfirm }: { profile: Profile; onClose: () => void; onConfirm: (deleteFiles: boolean) => void }) {
  const [files, setFiles] = useState(false);
  return (
    <div className="fixed inset-0 z-50 bg-black/60 grid place-items-center p-6" onMouseDown={onClose}>
      <div className="w-full max-w-md rounded-2xl bg-panel border border-line p-6 space-y-4" onMouseDown={(e) => e.stopPropagation()}>
        <h2 className="text-lg font-bold">{tr.profiles.deleteTitle.replace("{name}", profile.name)}</h2>
        <p className="text-sm text-muted">{tr.profiles.deleteText}</p>
        <label className="flex items-start gap-2 text-sm">
          <input type="checkbox" checked={files} onChange={(e) => setFiles(e.target.checked)} className="mt-1 accent-[#ff6b8b]" />
          <span>
            {tr.profiles.deleteFiles}
            <span className="block text-xs text-red-300 mt-0.5">{tr.profiles.deleteFilesWarn}</span>
          </span>
        </label>
        <div className="flex justify-end gap-2 pt-2">
          <button onClick={onClose} className="h-10 px-4 rounded-lg text-sm text-muted hover:text-text">
            {tr.common.cancel}
          </button>
          <button onClick={() => onConfirm(files)} className="h-10 px-5 rounded-lg bg-red-500/80 text-white text-sm font-semibold hover:bg-red-500">
            {tr.profiles.delete}
          </button>
        </div>
      </div>
    </div>
  );
}
