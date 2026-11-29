import { getCurrentWindow } from "@tauri-apps/api/window";
import { Minus, Square, X } from "lucide-react";

const win = () => getCurrentWindow();

export function TitleBar() {
  return (
    <div
      data-tauri-drag-region
      className="h-9 shrink-0 flex items-center justify-between bg-bg border-b border-line pl-4"
    >
      <div data-tauri-drag-region className="flex items-center gap-2 text-sm font-semibold tracking-wide">
        <Logo />
        <span data-tauri-drag-region>Viento</span>
        <span data-tauri-drag-region className="text-muted font-normal">Client</span>
      </div>
      <div className="flex h-full">
        <button onClick={() => win().minimize()} className="w-11 h-full grid place-items-center text-muted hover:bg-panel-2 hover:text-text">
          <Minus size={15} />
        </button>
        <button onClick={() => win().toggleMaximize()} className="w-11 h-full grid place-items-center text-muted hover:bg-panel-2 hover:text-text">
          <Square size={12} />
        </button>
        <button onClick={() => win().close()} className="w-11 h-full grid place-items-center text-muted hover:bg-red-600 hover:text-white">
          <X size={16} />
        </button>
      </div>
    </div>
  );
}

export function Logo({ size = 18 }: { size?: number }) {
  // Own mark: three wind strokes. No Minecraft assets.
  return (
    <svg width={size} height={size} viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth={2.4} strokeLinecap="round" className="text-accent">
      <path d="M3 8h11a3 3 0 1 0-3-3" />
      <path d="M3 13h15a3 3 0 1 1-3 3" />
      <path d="M3 18h7" />
    </svg>
  );
}
