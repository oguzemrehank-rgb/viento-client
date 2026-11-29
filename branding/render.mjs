// Renders branding/logo.svg to a 1024px PNG used by `tauri icon`.
// Usage: node branding/render.mjs
import { readFileSync, writeFileSync } from "node:fs";
import { Resvg } from "@resvg/resvg-js";

const svg = readFileSync(new URL("./logo.svg", import.meta.url));
const png = new Resvg(svg, { fitTo: { mode: "width", value: 1024 } }).render().asPng();
writeFileSync(new URL("./logo-1024.png", import.meta.url), png);
console.log("wrote branding/logo-1024.png", png.length, "bytes");
