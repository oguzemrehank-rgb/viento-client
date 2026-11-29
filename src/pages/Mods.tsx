import { invoke } from "@tauri-apps/api/core";
import { openUrl } from "@tauri-apps/plugin-opener";
import { ArrowUpCircle, Check, Download, ExternalLink, Loader2, Package, RefreshCw, Search, Trash2 } from "lucide-react";
import { useCallback, useEffect, useMemo, useState } from "react";
import { PageHeader } from "../components/PageHeader";
import { tr } from "../i18n/tr";
import { isTauri } from "../lib/accounts";
import { loaderLabel, useProfiles } from "../lib/profiles";
import { formatCount } from "../lib/format";

type Kind = "mod" | "resourcepack" | "shader" | "datapack" | "modpack";
type Tab = "discover" | "installed";
type Source = "modrinth" | "curseforge";

interface Hit {
  project_id: string;
  slug: string;
  title: string;
  description: string;
  author: string;
  downloads: number;
  icon_url: string | null;
  display_categories: string[];
  website_url?: string | null;
}

interface CfInstallResult {
  installed: string[];
  manual: { name: string; url: string; file_name: string }[];
}

interface Installed {
  file_name: string;
  enabled: boolean;
  kind: Kind;
  project_id: string | null;
  title: string | null;
  version_number: string | null;
  icon_url: string | null;
  slug: string | null;
  update: { version_id: string; version_number: string } | null;
}

const sorts = ["relevance", "downloads", "follows", "newest", "updated"] as const;

function errText(e: unknown): string {
  return typeof e === "object" && e && "detail" in e ? String((e as { detail: string }).detail) : String(e);
}

export function ModsPage() {
  const { profiles, selected, select, reload } = useProfiles();
  const [tab, setTab] = useState<Tab>("discover");
  const [kind, setKind] = useState<Kind>("mod");
  const [query, setQuery] = useState("");
  const [sort, setSort] = useState<(typeof sorts)[number]>("relevance");
  const [hits, setHits] = useState<Hit[]>([]);
  const [total, setTotal] = useState(0);
  const [loading, setLoading] = useState(false);
  const [installed, setInstalled] = useState<Installed[]>([]);
  const [installedLoading, setInstalledLoading] = useState(false);
  const [busy, setBusy] = useState<Record<string, boolean>>({});
  const [error, setError] = useState<string | null>(null);
  const [source, setSource] = useState<Source>("modrinth");
  const [cfReady, setCfReady] = useState(false);
  const [manual, setManual] = useState<CfInstallResult["manual"]>([]);

  useEffect(() => {
    if (isTauri()) invoke<boolean>("cf_available").then(setCfReady).catch(() => setCfReady(false));
  }, []);

  const [worlds, setWorlds] = useState<string[]>([]);
  const [world, setWorld] = useState<string>("");
  const [notice, setNotice] = useState<string | null>(null);
  const [connectorOk, setConnectorOk] = useState(false);
  const [withFabric, setWithFabric] = useState(false);

  // NeoForge profiles can run many Fabric mods through Sinytra Connector (when it supports the version).
  useEffect(() => {
    setWithFabric(false);
    setConnectorOk(false);
    if (!selected || selected.loader !== "neoforge" || !isTauri()) return;
    invoke<boolean>("connector_available", { profileId: selected.id })
      .then(setConnectorOk)
      .catch(() => setConnectorOk(false));
  }, [selected]);

  const profileId = selected?.id;
  const vanillaMods = selected?.loader === "vanilla" && kind === "mod";
  const needsWorld = kind === "datapack";
  const worldArg = needsWorld ? world || null : null;

  // Worlds of the selected profile (datapacks are installed per world).
  useEffect(() => {
    if (!profileId || !isTauri() || !needsWorld) return;
    invoke<string[]>("list_worlds", { profileId })
      .then((w) => {
        setWorlds(w);
        setWorld((cur) => (w.includes(cur) ? cur : w[0] ?? ""));
      })
      .catch(() => setWorlds([]));
  }, [profileId, needsWorld]);

  // Modpacks only make sense in Discover.
  useEffect(() => {
    if (tab === "installed" && kind === "modpack") setKind("mod");
  }, [tab, kind]);

  const installedProjects = useMemo(() => new Set(installed.map((i) => i.project_id).filter(Boolean)), [installed]);

  const loadInstalled = useCallback(
    async (withUpdates: boolean) => {
      if (!profileId || !isTauri()) return;
      if (needsWorld && !world) {
        setInstalled([]);
        return;
      }
      setInstalledLoading(true);
      try {
        setInstalled(await invoke<Installed[]>("list_content", { profileId, withUpdates, world: worldArg }));
      } catch (e) {
        setError(errText(e));
      } finally {
        setInstalledLoading(false);
      }
    },
    [profileId, needsWorld, world, worldArg],
  );

  const runSearch = useCallback(
    async (offset: number) => {
      if (!profileId || !isTauri() || vanillaMods) return;
      setLoading(true);
      setError(null);
      try {
        if (source === "curseforge" && (!cfReady || kind === "datapack" || kind === "modpack")) {
          setHits([]);
          setTotal(0);
          return;
        }
        const r =
          kind === "modpack"
            ? await invoke<{ hits: Hit[]; total_hits: number }>("mr_search_modpacks", { query, index: sort, offset })
            : await invoke<{ hits: Hit[]; total_hits: number }>(source === "modrinth" ? "mr_search" : "cf_search", {
                profileId,
                query,
                kind,
                index: sort,
                offset,
                withFabric: withFabric && kind === "mod",
              });
        setHits((h) => (offset === 0 ? r.hits : [...h, ...r.hits]));
        setTotal(r.total_hits);
      } catch (e) {
        setError(errText(e));
      } finally {
        setLoading(false);
      }
    },
    [profileId, query, kind, sort, vanillaMods, source, cfReady, withFabric],
  );

  // Debounced search when inputs change.
  useEffect(() => {
    if (tab !== "discover") return;
    const t = setTimeout(() => runSearch(0), 350);
    return () => clearTimeout(t);
  }, [runSearch, tab]);

  useEffect(() => {
    loadInstalled(tab === "installed");
  }, [loadInstalled, tab]);

  const withBusy = async (key: string, fn: () => Promise<void>) => {
    setBusy((b) => ({ ...b, [key]: true }));
    setError(null);
    try {
      await fn();
    } catch (e) {
      setError(errText(e));
    } finally {
      setBusy((b) => ({ ...b, [key]: false }));
    }
  };

  const install = (h: Hit) =>
    withBusy(h.project_id, async () => {
      setNotice(null);
      if (kind === "modpack") {
        const id = await invoke<string>("mr_install_modpack", { projectId: h.project_id });
        await reload();
        select(id);
        setNotice(tr.mods.modpackDone.replace("{name}", h.title));
        return;
      }
      if (kind === "datapack" && !world) throw tr.mods.chooseWorld;
      if (h.project_id.startsWith("cf:")) {
        const r = await invoke<CfInstallResult>("cf_install", { profileId, modId: Number(h.project_id.slice(3)), kind });
        setManual(r.manual);
      } else {
        await invoke("mr_install", {
          profileId,
          projectId: h.project_id,
          versionId: null,
          kind,
          world: worldArg,
          withFabric: withFabric && kind === "mod" && needsConnector(h),
        });
        if (kind === "datapack") setNotice(tr.mods.datapackDone.replace("{world}", world));
      }
      await loadInstalled(false);
      reload();
    });

  const toggle = (i: Installed) =>
    withBusy(i.file_name, async () => {
      await invoke("set_content_enabled", { profileId, kind: i.kind, fileName: i.file_name, enabled: !i.enabled, world: worldArg });
      await loadInstalled(false);
    });

  const removeFile = (i: Installed) =>
    withBusy(i.file_name, async () => {
      await invoke("remove_content", { profileId, kind: i.kind, fileName: i.file_name, world: worldArg });
      await loadInstalled(false);
      reload();
    });

  const updateFile = (i: Installed) =>
    withBusy(i.file_name, async () => {
      if (!i.update) return;
      await invoke("update_content", {
        profileId,
        kind: i.kind,
        fileName: i.file_name,
        versionId: i.update.version_id,
        world: worldArg,
      });
      await loadInstalled(true);
    });

  const updateAll = async () => {
    for (const i of installed.filter((x) => x.update)) await updateFile(i);
  };

  /** Fabric-only mod shown on a NeoForge profile: needs Sinytra Connector. */
  const needsConnector = (h: Hit) =>
    selected?.loader === "neoforge" && h.display_categories.includes("fabric") && !h.display_categories.includes("neoforge");

  const shownInstalled = installed.filter((i) => i.kind === kind);
  const updates = installed.filter((i) => i.update).length;

  return (
    <div className="p-8 flex flex-col h-full min-h-0">
      <PageHeader
        title={tr.mods.title}
        action={
          <select
            value={profileId ?? ""}
            onChange={(e) => select(e.target.value)}
            className="h-10 px-3 rounded-xl bg-panel border border-line text-sm outline-none max-w-[260px]"
          >
            {profiles.map((p) => (
              <option key={p.id} value={p.id}>
                {p.name} · {p.mc_version} · {loaderLabel[p.loader]}
              </option>
            ))}
          </select>
        }
      />

      <div className="flex items-center gap-2 mt-5">
        <Segmented
          value={tab}
          onChange={setTab}
          items={[
            ["discover", tr.mods.discover],
            ["installed", `${tr.mods.installedTab}${installed.length ? ` (${installed.length})` : ""}`],
          ]}
        />
        <Segmented
          value={kind}
          onChange={setKind}
          items={[
            ["mod", tr.mods.kindMod],
            ["resourcepack", tr.mods.kindResource],
            ["shader", tr.mods.kindShader],
            ["datapack", tr.mods.kindDatapack],
            ...(tab === "discover" ? ([["modpack", tr.mods.kindModpack]] as [Kind, string][]) : []),
          ]}
        />
        {needsWorld && (
          <select
            value={world}
            onChange={(e) => setWorld(e.target.value)}
            className="h-10 px-3 rounded-xl bg-panel border border-line text-sm outline-none"
          >
            {worlds.length === 0 && <option value="">{tr.mods.noWorlds}</option>}
            {worlds.map((w) => (
              <option key={w} value={w}>
                {tr.mods.world}: {w}
              </option>
            ))}
          </select>
        )}
      </div>

      {vanillaMods && <p className="mt-4 text-xs text-warn">{tr.mods.vanillaWarn}</p>}
      {selected?.loader === "neoforge" && kind === "mod" && tab === "discover" && (
        <label className={`mt-3 flex items-start gap-2 text-xs ${connectorOk ? "text-muted" : "text-muted/50"}`}>
          <input
            type="checkbox"
            disabled={!connectorOk}
            checked={withFabric}
            onChange={(e) => setWithFabric(e.target.checked)}
            className="mt-0.5 accent-[#3ec5e8]"
          />
          <span>{connectorOk ? tr.mods.connector : tr.mods.connectorUnavailable}</span>
        </label>
      )}
      {needsWorld && <p className="mt-3 text-xs text-muted">{tr.mods.datapackSafety}</p>}
      {kind === "modpack" && <p className="mt-3 text-xs text-muted">{tr.mods.modpackHint}</p>}
      {notice && <p className="mt-3 text-xs text-good">{notice}</p>}
      {error && <p className="mt-3 text-xs text-red-300 break-all">{error}</p>}

      {tab === "discover" && !vanillaMods && (
        <>
          <div className="flex items-center gap-3 mt-4">
            <div className="flex-1 h-11 rounded-xl bg-panel border border-line flex items-center gap-2 px-3 focus-within:border-accent/60">
              <Search size={17} className="text-muted" />
              <input
                value={query}
                onChange={(e) => setQuery(e.target.value)}
                placeholder={tr.mods.search}
                className="flex-1 bg-transparent outline-none text-sm"
              />
              {loading && <Loader2 size={15} className="animate-spin text-muted" />}
            </div>
            <select
              value={sort}
              onChange={(e) => setSort(e.target.value as (typeof sorts)[number])}
              className="h-11 px-3 rounded-xl bg-panel border border-line text-sm outline-none"
            >
              {sorts.map((s) => (
                <option key={s} value={s}>
                  {tr.mods.sorts[s]}
                </option>
              ))}
            </select>
            <div className="h-11 p-1 rounded-xl bg-panel border border-line flex">
              {(["modrinth", "curseforge"] as Source[]).map((s) => (
                <button
                  key={s}
                  onClick={() => setSource(s)}
                  title={s === "curseforge" && !cfReady ? tr.mods.curseforgePending : ""}
                  className={`px-3 rounded-lg text-sm ${source === s ? "bg-panel-2 text-text" : "text-muted hover:text-text"}`}
                >
                  {s === "modrinth" ? "Modrinth" : "CurseForge"}
                </button>
              ))}
            </div>
          </div>

          {kind === "mod" && source === "modrinth" && query === "" && (
            <div className="mt-3 flex items-center gap-2 flex-wrap text-xs">
              <span className="text-muted">{tr.mods.suggested}:</span>
              {["Simple Voice Chat", "Sodium", "Iris Shaders", "Mod Menu", "Xaero's Minimap", "Lithium"].map((s) => (
                <button
                  key={s}
                  onClick={() => setQuery(s)}
                  className="h-7 px-3 rounded-full bg-panel border border-line text-muted hover:text-text hover:border-accent/50"
                >
                  {s}
                </button>
              ))}
            </div>
          )}
          {source === "curseforge" && !cfReady && <p className="mt-3 text-xs text-warn">{tr.mods.curseforgePending}</p>}
          {manual.length > 0 && (
            <div className="mt-3 rounded-xl border border-warn/40 bg-warn/10 p-3 text-xs text-warn space-y-1">
              <p>{tr.mods.manualIntro}</p>
              {manual.map((m) => (
                <button key={m.url} onClick={() => openUrl(m.url)} className="block underline text-left">
                  {m.name} ({m.file_name})
                </button>
              ))}
              <p className="opacity-70">{tr.mods.manualHint}</p>
            </div>
          )}
          <div className="mt-4 flex-1 overflow-y-auto pr-1 space-y-2 min-h-0">
            {hits.map((h) => {
              const isIn = kind !== "modpack" && kind !== "datapack" && installedProjects.has(h.project_id);
              return (
                <div key={h.project_id} className="flex items-center gap-4 p-3 rounded-xl bg-panel border border-line hover:border-muted/40">
                  <Icon url={h.icon_url} name={h.title} />
                  <div className="flex-1 min-w-0">
                    <div className="flex items-baseline gap-2">
                      <button
                        onClick={() => openUrl(h.website_url ?? `https://modrinth.com/project/${h.slug}`)}
                        className="font-semibold text-sm hover:underline truncate"
                      >
                        {h.title}
                      </button>
                      <span className="text-xs text-muted truncate">{tr.mods.by} {h.author}</span>
                      {withFabric && needsConnector(h) && (
                        <span className="text-[10px] px-1.5 py-0.5 rounded bg-warn/15 text-warn shrink-0">{tr.mods.viaConnector}</span>
                      )}
                    </div>
                    <p className="text-xs text-muted truncate mt-0.5">{h.description}</p>
                    <p className="text-[11px] text-muted/70 mt-1">
                      {formatCount(h.downloads)} {tr.mods.downloads} · {h.display_categories.slice(0, 4).join(", ")}
                    </p>
                  </div>
                  {isIn ? (
                    <span className="h-9 px-4 rounded-lg bg-good/15 text-good text-sm flex items-center gap-1.5">
                      <Check size={15} /> {tr.mods.installed}
                    </span>
                  ) : (
                    <button
                      disabled={busy[h.project_id]}
                      onClick={() => install(h)}
                      className="h-9 px-4 rounded-lg bg-accent/15 text-accent text-sm flex items-center gap-1.5 hover:bg-accent/25 disabled:opacity-60"
                    >
                      {busy[h.project_id] ? <Loader2 size={15} className="animate-spin" /> : <Download size={15} />} {tr.mods.install}
                    </button>
                  )}
                </div>
              );
            })}
            {!loading && hits.length === 0 && <p className="text-sm text-muted">{tr.mods.noResults}</p>}
            {hits.length < total && (
              <button
                disabled={loading}
                onClick={() => runSearch(hits.length)}
                className="w-full h-10 rounded-xl border border-line text-sm text-muted hover:text-text"
              >
                {tr.mods.more}
              </button>
            )}
          </div>
        </>
      )}

      {tab === "installed" && (
        <>
          <div className="flex items-center gap-3 mt-4">
            <button
              onClick={() => loadInstalled(true)}
              className="h-9 px-3 rounded-lg bg-panel border border-line text-sm text-muted hover:text-text flex items-center gap-2"
            >
              <RefreshCw size={14} className={installedLoading ? "animate-spin" : ""} /> {tr.mods.checkUpdates}
            </button>
            {updates > 0 && (
              <button onClick={updateAll} className="h-9 px-3 rounded-lg bg-accent/15 text-accent text-sm flex items-center gap-2 hover:bg-accent/25">
                <ArrowUpCircle size={14} /> {tr.mods.updateAll.replace("{n}", String(updates))}
              </button>
            )}
          </div>
          <div className="mt-4 flex-1 overflow-y-auto pr-1 space-y-2 min-h-0">
            {shownInstalled.length === 0 && !installedLoading && <p className="text-sm text-muted">{tr.mods.noneInstalled}</p>}
            {shownInstalled.map((i) => (
              <div
                key={i.file_name}
                className={`flex items-center gap-4 p-3 rounded-xl bg-panel border border-line ${i.enabled ? "" : "opacity-55"}`}
              >
                <Icon url={i.icon_url} name={i.title ?? i.file_name} />
                <div className="flex-1 min-w-0">
                  <div className="font-semibold text-sm truncate">{i.title ?? i.file_name}</div>
                  <div className="text-[11px] text-muted truncate">
                    {i.version_number ?? tr.mods.unknownSource} · {i.file_name}
                  </div>
                </div>
                {i.update && (
                  <button
                    disabled={busy[i.file_name]}
                    onClick={() => updateFile(i)}
                    title={i.update.version_number}
                    className="h-8 px-3 rounded-lg bg-accent/15 text-accent text-xs flex items-center gap-1 hover:bg-accent/25"
                  >
                    <ArrowUpCircle size={14} /> {tr.mods.update}
                  </button>
                )}
                {i.slug && (
                  <button
                    onClick={() => openUrl(`https://modrinth.com/project/${i.slug}`)}
                    className="h-8 w-8 grid place-items-center rounded-lg text-muted hover:text-text hover:bg-panel-2"
                  >
                    <ExternalLink size={14} />
                  </button>
                )}
                <Toggle on={i.enabled} disabled={busy[i.file_name]} onClick={() => toggle(i)} />
                <button
                  disabled={busy[i.file_name]}
                  onClick={() => removeFile(i)}
                  className="h-8 w-8 grid place-items-center rounded-lg text-muted hover:text-red-400 hover:bg-panel-2"
                >
                  <Trash2 size={14} />
                </button>
              </div>
            ))}
          </div>
        </>
      )}
    </div>
  );
}

function Icon({ url, name }: { url: string | null; name: string }) {
  return url ? (
    <img src={url} alt="" className="w-12 h-12 rounded-lg bg-panel-2 border border-line object-cover shrink-0" />
  ) : (
    <div className="w-12 h-12 rounded-lg bg-panel-2 border border-line grid place-items-center text-accent shrink-0">
      {name ? <span className="font-bold">{name[0]?.toUpperCase()}</span> : <Package size={18} />}
    </div>
  );
}

function Toggle({ on, onClick, disabled }: { on: boolean; onClick: () => void; disabled?: boolean }) {
  return (
    <button
      disabled={disabled}
      onClick={onClick}
      className={`w-10 h-6 rounded-full relative transition ${on ? "bg-accent" : "bg-panel-2 border border-line"}`}
    >
      <span className={`absolute top-1 w-4 h-4 rounded-full bg-white transition-all ${on ? "left-5" : "left-1"}`} />
    </button>
  );
}

function Segmented<T extends string>({ value, onChange, items }: { value: T; onChange: (v: T) => void; items: [T, string][] }) {
  return (
    <div className="h-10 p-1 rounded-xl bg-panel border border-line flex">
      {items.map(([v, label]) => (
        <button
          key={v}
          onClick={() => onChange(v)}
          className={`px-4 rounded-lg text-sm ${value === v ? "bg-panel-2 text-text" : "text-muted hover:text-text"}`}
        >
          {label}
        </button>
      ))}
    </div>
  );
}
