import { invoke } from "@tauri-apps/api/core";
import { openUrl } from "@tauri-apps/plugin-opener";
import { Eraser, Loader2, Mail, RotateCcw, Upload } from "lucide-react";
import { useEffect, useRef, useState } from "react";
import { SkinViewer } from "skinview3d";
import { PageHeader } from "../components/PageHeader";
import { tr } from "../i18n/tr";
import { isTauri } from "../lib/accounts";

interface Cape {
  id: string;
  state: string;
  url: string;
  alias?: string | null;
}
interface Profile {
  name: string;
  skins: { url: string; state: string; variant?: string | null }[];
  capes: Cape[];
}

const SCALE = 6; // 64x64 editor shown at 384x384
const PALETTE = ["#000000", "#ffffff", "#3ec5e8", "#7c8cff", "#3ddc97", "#f5b546", "#ff6b8b", "#8b5a2b", "#c68642", "#f1c27d", "#6b7280", "#1f2937"];

function errText(e: unknown): string {
  if (e && typeof e === "object" && "code" in e && (e as { code: string }).code === "app_not_approved") return tr.skins.needApproval;
  return typeof e === "object" && e && "detail" in e ? String((e as { detail: string }).detail) : String(e);
}

export function SkinsPage() {
  const viewRef = useRef<HTMLCanvasElement>(null);
  const editRef = useRef<HTMLCanvasElement>(null);
  const viewer = useRef<SkinViewer | null>(null);
  const [variant, setVariant] = useState<"classic" | "slim">("classic");
  const [color, setColor] = useState("#3ec5e8");
  const [erase, setErase] = useState(false);
  const [profile, setProfile] = useState<Profile | null>(null);
  const [busy, setBusy] = useState(false);
  const [msg, setMsg] = useState<{ ok: boolean; text: string } | null>(null);

  const ctx = () => editRef.current!.getContext("2d")!;
  const refresh3d = () => viewer.current?.loadSkin(editRef.current!, { model: variant === "slim" ? "slim" : "default" });

  // Show the active cape (Mojang/Minecon/Migrator...) on the 3D model.
  const showCape = (p: Profile | null) => {
    const cape = p?.capes.find((c) => c.state === "ACTIVE");
    if (!viewer.current) return;
    if (cape)
      invoke<string>("texture_data_url", { url: cape.url })
        .then((d) => viewer.current?.loadCape(d))
        .catch(() => viewer.current?.resetCape());
    else viewer.current.resetCape();
  };

  useEffect(() => showCape(profile), [profile]);

  const loadImage = async (src: string | Blob) => {
    const img = typeof src === "string" ? await new Promise<HTMLImageElement>((res, rej) => {
      const i = new Image();
      i.crossOrigin = "anonymous";
      i.onload = () => res(i);
      i.onerror = rej;
      i.src = src;
    }) : await createImageBitmap(src);
    const c = ctx();
    c.clearRect(0, 0, 64, 64);
    c.drawImage(img, 0, 0, 64, (img.height === 32 ? 32 : 64));
    refresh3d();
  };

  useEffect(() => {
    viewer.current = new SkinViewer({ canvas: viewRef.current!, width: 260, height: 360 });
    viewer.current.autoRotate = true;
    // start with a blank Viento-colored template
    const c = ctx();
    c.fillStyle = "#c68642"; // head
    c.fillRect(0, 8, 32, 8);
    c.fillRect(8, 0, 16, 8);
    c.fillStyle = "#3ec5e8"; // body + right arm
    c.fillRect(16, 16, 40, 16);
    c.fillStyle = "#1f2937"; // right leg
    c.fillRect(0, 16, 16, 16);
    c.fillRect(16, 48, 16, 16); // left leg
    c.fillStyle = "#3ec5e8"; // left arm
    c.fillRect(32, 48, 16, 16);
    refresh3d();
    if (isTauri()) {
      invoke<Profile>("skin_profile")
        .then((p) => {
          setProfile(p);
          const active = p.skins.find((s) => s.state === "ACTIVE");
          if (active) {
            setVariant(active.variant?.toLowerCase() === "slim" ? "slim" : "classic");
            invoke<string>("texture_data_url", { url: active.url })
              .then((d) => loadImage(d))
              .catch(() => loadImage(active.url).catch(() => {}));
          }
        })
        .catch((e) => setMsg({ ok: false, text: errText(e) }));
    }
    return () => viewer.current?.dispose();
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, []);

  useEffect(() => {
    refresh3d();
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [variant]);

  const paint = (e: React.MouseEvent<HTMLCanvasElement>) => {
    if (e.buttons !== 1) return;
    const r = editRef.current!.getBoundingClientRect();
    const x = Math.floor(((e.clientX - r.left) / r.width) * 64);
    const y = Math.floor(((e.clientY - r.top) / r.height) * 64);
    if (x < 0 || y < 0 || x > 63 || y > 63) return;
    const c = ctx();
    if (erase) c.clearRect(x, y, 1, 1);
    else {
      c.fillStyle = color;
      c.fillRect(x, y, 1, 1);
    }
    refresh3d();
  };

  const run = async (fn: () => Promise<Profile>, okText: string) => {
    setBusy(true);
    setMsg(null);
    try {
      setProfile(await fn());
      setMsg({ ok: true, text: okText });
    } catch (e) {
      setMsg({ ok: false, text: errText(e) });
    } finally {
      setBusy(false);
    }
  };

  const upload = () =>
    run(async () => {
      const blob: Blob = await new Promise((res) => editRef.current!.toBlob((b) => res(b!), "image/png"));
      const bytes = Array.from(new Uint8Array(await blob.arrayBuffer()));
      const path = await invoke<string>("save_skin_png", { bytes, name: "viento-skin" });
      return invoke<Profile>("skin_upload", { path, variant });
    }, tr.skins.uploaded);

  const requestMail = () =>
    openUrl(`mailto:vientoclient@gmail.com?subject=${encodeURIComponent(tr.skins.mailSubject)}&body=${encodeURIComponent(tr.skins.mailBody)}`);

  return (
    <div className="p-8">
      <PageHeader title={tr.skins.title} subtitle={tr.skins.subtitle} />
      <div className="mt-6 flex gap-6 flex-wrap">
        <div className="rounded-2xl bg-panel border border-line p-3">
          <canvas ref={viewRef} />
          <div className="flex gap-1 mt-2 p-1 rounded-lg bg-panel-2 border border-line">
            {(["classic", "slim"] as const).map((v) => (
              <button
                key={v}
                onClick={() => setVariant(v)}
                className={`flex-1 h-8 rounded-md text-xs ${variant === v ? "bg-accent text-[#04202a] font-semibold" : "text-muted"}`}
              >
                {v === "classic" ? tr.skins.classic : tr.skins.slim}
              </button>
            ))}
          </div>
        </div>

        <div className="space-y-3">
          <canvas
            ref={editRef}
            width={64}
            height={64}
            onMouseDown={paint}
            onMouseMove={paint}
            style={{ width: 64 * SCALE, height: 64 * SCALE, imageRendering: "pixelated" }}
            className="rounded-lg border border-line bg-[repeating-conic-gradient(#18202b_0_25%,#11171f_0_50%)] bg-[length:24px_24px] cursor-crosshair"
          />
          <div className="flex items-center gap-1.5 flex-wrap">
            {PALETTE.map((p) => (
              <button
                key={p}
                onClick={() => {
                  setColor(p);
                  setErase(false);
                }}
                className={`w-6 h-6 rounded border-2 ${color === p && !erase ? "border-text" : "border-line"}`}
                style={{ background: p }}
              />
            ))}
            <input type="color" value={color} onChange={(e) => setColor(e.target.value)} className="w-8 h-6 bg-transparent" />
            <button onClick={() => setErase((v) => !v)} className={`h-6 px-2 rounded text-xs flex items-center gap-1 ${erase ? "bg-accent text-[#04202a]" : "bg-panel-2 text-muted"}`}>
              <Eraser size={12} /> {tr.skins.eraser}
            </button>
          </div>
          <p className="text-[11px] text-muted max-w-[384px]">{tr.skins.editorHint}</p>
        </div>

        <div className="space-y-3 min-w-[240px]">
          <label className="h-10 px-4 rounded-xl bg-panel border border-line text-sm text-muted hover:text-text flex items-center gap-2 cursor-pointer">
            <Upload size={16} /> {tr.skins.openFile}
            <input type="file" accept="image/png" className="hidden" onChange={(e) => e.target.files?.[0] && loadImage(e.target.files[0])} />
          </label>
          <button disabled={busy} onClick={upload} className="w-full h-10 px-4 rounded-xl bg-accent text-[#04202a] text-sm font-semibold flex items-center gap-2 disabled:opacity-50">
            {busy ? <Loader2 size={16} className="animate-spin" /> : <Upload size={16} />} {tr.skins.apply}
          </button>
          <button disabled={busy} onClick={() => run(() => invoke<Profile>("skin_reset"), tr.skins.resetDone)} className="w-full h-10 px-4 rounded-xl bg-panel border border-line text-sm text-muted hover:text-text flex items-center gap-2">
            <RotateCcw size={16} /> {tr.skins.reset}
          </button>
          {profile && profile.capes.length > 0 && (
            <select
              value={profile.capes.find((c) => c.state === "ACTIVE")?.id ?? ""}
              onChange={(e) => run(() => invoke<Profile>("cape_set", { capeId: e.target.value || null }), tr.skins.capeDone)}
              className="w-full h-10 px-3 rounded-xl bg-panel border border-line text-sm outline-none"
            >
              <option value="">{tr.skins.noCape}</option>
              {profile.capes.map((c) => (
                <option key={c.id} value={c.id}>
                  {c.alias ?? c.id}
                </option>
              ))}
            </select>
          )}
          <button onClick={requestMail} className="w-full h-10 px-4 rounded-xl bg-panel border border-line text-sm text-muted hover:text-text flex items-center gap-2">
            <Mail size={16} /> {tr.skins.request}
          </button>
          <p className="text-[11px] text-muted max-w-[260px]">{tr.skins.requestHint}</p>
          {msg && <p className={`text-xs ${msg.ok ? "text-good" : "text-warn"}`}>{msg.text}</p>}
        </div>
      </div>
    </div>
  );
}
