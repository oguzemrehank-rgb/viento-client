import { invoke } from "@tauri-apps/api/core";
import { createContext, useCallback, useContext, useEffect, useState, type ReactNode } from "react";
import { isTauri } from "./accounts";

export type Loader = "vanilla" | "fabric" | "quilt" | "neoforge" | "forge";

export interface Profile {
  id: string;
  name: string;
  mc_version: string;
  loader: Loader;
  loader_version: string | null;
  ram_mb: number | null;
  color: string;
  created_at: number;
  last_played: number | null;
  mod_count: number;
  dir: string;
}

export interface ProfileInput {
  name: string;
  mc_version: string;
  loader: Loader;
  loader_version: string | null;
  ram_mb: number | null;
  color: string;
}

export const loaderLabel: Record<Loader, string> = {
  vanilla: "Vanilla",
  fabric: "Fabric",
  quilt: "Quilt",
  neoforge: "NeoForge",
  forge: "Forge",
};

export const profileColors = ["#3ec5e8", "#7c8cff", "#3ddc97", "#f5b546", "#ff6b8b", "#b57cff", "#ff8a3d", "#9aa7b8"];

interface ProfilesCtx {
  profiles: Profile[];
  selected: Profile | null;
  loading: boolean;
  select: (id: string) => void;
  reload: () => Promise<void>;
  create: (i: ProfileInput) => Promise<void>;
  update: (id: string, i: ProfileInput) => Promise<void>;
  remove: (id: string, deleteFiles: boolean) => Promise<void>;
  duplicate: (id: string, name: string) => Promise<void>;
  openFolder: (id: string) => Promise<void>;
}

const Ctx = createContext<ProfilesCtx | null>(null);
const KEY = "viento.selectedProfile";

function readSelected(): string | null {
  try {
    return localStorage.getItem(KEY);
  } catch {
    return null;
  }
}
function writeSelected(id: string) {
  try {
    localStorage.setItem(KEY, id);
  } catch {
    /* ignore */
  }
}

export function ProfilesProvider({ children }: { children: ReactNode }) {
  const [profiles, setProfiles] = useState<Profile[]>([]);
  const [selectedId, setSelectedId] = useState<string | null>(readSelected());
  const [loading, setLoading] = useState(true);

  const reload = useCallback(async () => {
    if (!isTauri()) {
      setLoading(false);
      return;
    }
    try {
      setProfiles(await invoke<Profile[]>("list_profiles"));
    } finally {
      setLoading(false);
    }
  }, []);

  useEffect(() => {
    reload();
  }, [reload]);

  const select = (id: string) => {
    setSelectedId(id);
    writeSelected(id);
  };

  const selected = profiles.find((p) => p.id === selectedId) ?? profiles[0] ?? null;

  const value: ProfilesCtx = {
    profiles,
    selected,
    loading,
    select,
    reload,
    create: async (input) => {
      const p = await invoke<Profile>("create_profile", { input });
      await reload();
      select(p.id);
    },
    update: async (id, input) => {
      await invoke("update_profile", { id, input });
      await reload();
    },
    remove: async (id, deleteFiles) => {
      await invoke("delete_profile", { id, deleteFiles });
      await reload();
    },
    duplicate: async (id, name) => {
      const p = await invoke<Profile>("duplicate_profile", { id, name });
      await reload();
      select(p.id);
    },
    openFolder: async (id) => {
      await invoke("open_profile_folder", { id });
    },
  };

  return <Ctx.Provider value={value}>{children}</Ctx.Provider>;
}

export function useProfiles() {
  const c = useContext(Ctx);
  if (!c) throw new Error("useProfiles outside provider");
  return c;
}

export function formatDate(secs: number | null): string | null {
  if (!secs) return null;
  return new Date(secs * 1000).toLocaleDateString("tr-TR");
}
