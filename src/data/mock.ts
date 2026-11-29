// Placeholder mod list until the Modrinth browser (Phase 6) replaces it.

export interface ModItem {
  id: string;
  name: string;
  author: string;
  summary: string;
  downloads: number;
  source: "modrinth" | "curseforge";
  installed: boolean;
}

export const mods: ModItem[] = [
  { id: "m1", name: "Sodium", author: "jellysquid3", summary: "Rendering engine replacement for much better FPS.", downloads: 98000000, source: "modrinth", installed: true },
  { id: "m2", name: "Lithium", author: "jellysquid3", summary: "General-purpose game logic optimization.", downloads: 55000000, source: "modrinth", installed: true },
  { id: "m5", name: "Xaero's Minimap", author: "xaero96", summary: "Minimap with waypoints.", downloads: 80000000, source: "curseforge", installed: false },
];

export function formatCount(n: number): string {
  if (n >= 1_000_000) return `${(n / 1_000_000).toFixed(0)}M`;
  if (n >= 1_000) return `${(n / 1_000).toFixed(0)}K`;
  return String(n);
}
