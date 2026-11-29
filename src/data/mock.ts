// Phase 1 placeholder data. Replaced by real backend data in later phases.

export type Loader = "vanilla" | "fabric" | "quilt" | "neoforge" | "forge";

export interface Profile {
  id: string;
  name: string;
  version: string;
  loader: Loader;
  mods: number;
  ramGb: number;
  lastPlayed: string | null;
  color: string;
}

export interface ModItem {
  id: string;
  name: string;
  author: string;
  summary: string;
  downloads: number;
  source: "modrinth" | "curseforge";
  installed: boolean;
}

export const profiles: Profile[] = [
  { id: "p1", name: "Performans", version: "1.21.4", loader: "fabric", mods: 12, ramGb: 4, lastPlayed: "2026-11-28", color: "#3ec5e8" },
  { id: "p2", name: "Arkadaslar SMP", version: "1.20.1", loader: "neoforge", mods: 48, ramGb: 6, lastPlayed: "2026-11-25", color: "#7c8cff" },
  { id: "p3", name: "Vanilla", version: "1.21.4", loader: "vanilla", mods: 0, ramGb: 3, lastPlayed: null, color: "#3ddc97" },
];

export const mods: ModItem[] = [
  { id: "m1", name: "Sodium", author: "jellysquid3", summary: "Rendering engine replacement for much better FPS.", downloads: 98000000, source: "modrinth", installed: true },
  { id: "m2", name: "Lithium", author: "jellysquid3", summary: "General-purpose game logic optimization.", downloads: 55000000, source: "modrinth", installed: true },
  { id: "m3", name: "Iris Shaders", author: "coderbot", summary: "Shader pack support that works with Sodium.", downloads: 70000000, source: "modrinth", installed: false },
  { id: "m4", name: "Mod Menu", author: "Prospector", summary: "Adds a mod list with config screens.", downloads: 60000000, source: "modrinth", installed: false },
  { id: "m5", name: "Xaero's Minimap", author: "xaero96", summary: "Minimap with waypoints.", downloads: 80000000, source: "curseforge", installed: false },
  { id: "m6", name: "JourneyMap", author: "techbrew", summary: "Real-time mapping in game or in a browser.", downloads: 200000000, source: "curseforge", installed: false },
];

export const loaderLabel: Record<Loader, string> = {
  vanilla: "Vanilla",
  fabric: "Fabric",
  quilt: "Quilt",
  neoforge: "NeoForge",
  forge: "Forge",
};

export function formatCount(n: number): string {
  if (n >= 1_000_000) return `${(n / 1_000_000).toFixed(0)}M`;
  if (n >= 1_000) return `${(n / 1_000).toFixed(0)}K`;
  return String(n);
}
