// Builds the HUD menu icon atlas (white line icons) from Lucide (ISC license).
// Usage (repo root): node client-mod-26/icons/make-atlas.mjs
// Output: assets/viento-hud/textures/gui/icons.png in both mod projects. Slot order = ICONS below
// (keep it in sync with screen/Icons.java).
import { writeFileSync } from "node:fs";
import { createRequire } from "node:module";
import { pathToFileURL } from "node:url";
import { resolve } from "node:path";

const require = createRequire(import.meta.url);
const { Resvg } = require("@resvg/resvg-js");

export const ICONS = [
  ["fps", "gauge"], ["cps", "mouse-pointer-click"], ["coords", "map-pin"], ["direction", "compass"],
  ["armor", "shield"], ["effects", "flask-conical"], ["ping", "wifi"], ["memory", "memory-stick"],
  ["server", "server"], ["zoom", "zoom-in"], ["togglesprint", "chevrons-right"], ["fullbright", "sun"],
  ["hidebossbar", "skull"], ["hidescoreboard", "list"], ["keystrokes", "keyboard"], ["combo", "swords"],
  ["reach", "ruler"], ["speed", "wind"], ["clock", "clock"], ["day", "sunrise"],
  ["items", "package"], ["light", "lightbulb"], ["saturation", "drumstick"], ["session", "timer"],
  ["packs", "image"], ["crosshair", "crosshair"], ["chattime", "message-square"], ["health", "heart"],
  ["biome", "trees"], ["cooldowns", "hourglass"], ["togglesneak", "arrow-down-to-line"], ["nohurtcam", "camera-off"],
  ["stopwatch", "timer-reset"], ["tnt", "bomb"], ["yawpitch", "rotate-3d"], ["entities", "users"],
  ["_gear", "settings"], ["_search", "search"],
];

const CELL = 64; // px per icon (drawn at 24/24 units * 64/24)
const COLS = 8;
const rows = Math.ceil(ICONS.length / COLS);
const iconDir = resolve("node_modules/lucide-react/dist/esm/icons");

const attr = (o) =>
  Object.entries(o)
    .filter(([k]) => k !== "key")
    .map(([k, v]) => `${k.replace(/[A-Z]/g, (c) => "-" + c.toLowerCase())}="${v}"`)
    .join(" ");

let body = "";
for (let i = 0; i < ICONS.length; i++) {
  const [, name] = ICONS[i];
  const { __iconData } = await import(pathToFileURL(`${iconDir}/${name}.mjs`).href);
  const x = (i % COLS) * CELL;
  const y = Math.floor(i / COLS) * CELL;
  const inner = __iconData.node.map(([tag, a]) => `<${tag} ${attr(a)}/>`).join("");
  // 2px padding inside each cell
  body += `<g transform="translate(${x + 4} ${y + 4}) scale(${(CELL - 8) / 24})">${inner}</g>`;
}

const svg = `<svg xmlns="http://www.w3.org/2000/svg" width="${COLS * CELL}" height="${rows * CELL}" viewBox="0 0 ${COLS * CELL} ${rows * CELL}">
<g fill="none" stroke="#ffffff" stroke-width="2" stroke-linecap="round" stroke-linejoin="round">${body}</g></svg>`;

const png = new Resvg(svg, { fitTo: { mode: "original" } }).render().asPng();
for (const proj of ["client-mod-26", "client-mod"]) {
  writeFileSync(resolve(proj, "src/main/resources/assets/viento-hud/textures/gui/icons.png"), png);
}
console.log(`icons.png ${COLS * CELL}x${rows * CELL}, ${ICONS.length} icons`);
