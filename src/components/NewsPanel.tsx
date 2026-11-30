import { invoke } from "@tauri-apps/api/core";
import { openUrl } from "@tauri-apps/plugin-opener";
import { ExternalLink, Megaphone, MessageCircle } from "lucide-react";
import { useEffect, useState } from "react";
import { DISCORD_INVITE } from "../config";
import { tr } from "../i18n/tr";
import { isTauri } from "../lib/accounts";

interface NewsItem {
  id: string;
  date: string;
  title: Record<string, string>;
  body: Record<string, string>;
  url?: string | null;
}

function lang(): "tr" | "en" {
  try {
    return localStorage.getItem("viento.lang") === "en" ? "en" : "tr";
  } catch {
    return "tr";
  }
}

/** News from the repository + Discord button. Hidden when offline and no invite is set. */
export function NewsPanel() {
  const [items, setItems] = useState<NewsItem[]>([]);
  const l = lang();

  useEffect(() => {
    if (!isTauri()) return;
    invoke<NewsItem[]>("get_news").then(setItems).catch(() => setItems([]));
  }, []);

  if (items.length === 0 && !DISCORD_INVITE) return null;

  return (
    <section className="shrink-0 px-6 pt-5 bg-bg border-t border-line">
      <div className="flex items-center justify-between mb-3">
        <h2 className="text-sm font-semibold text-muted flex items-center gap-2">
          <Megaphone size={14} /> {tr.news.title}
        </h2>
        {DISCORD_INVITE && (
          <button
            onClick={() => openUrl(DISCORD_INVITE)}
            className="h-8 px-3 rounded-lg bg-[#5865F2]/20 text-[#aab3ff] text-xs font-semibold flex items-center gap-1.5 hover:bg-[#5865F2]/30"
          >
            <MessageCircle size={14} /> {tr.news.discord}
          </button>
        )}
      </div>
      <div className="flex gap-3 overflow-x-auto pb-1">
        {items.slice(0, 4).map((n) => (
          <div key={n.id} className="min-w-[260px] max-w-[320px] rounded-xl p-4 bg-panel border border-line">
            <div className="text-[11px] text-muted">{n.date}</div>
            <div className="font-semibold text-sm mt-1">{n.title[l] ?? n.title.tr}</div>
            <p className="text-xs text-muted mt-1.5 leading-relaxed line-clamp-3">{n.body[l] ?? n.body.tr}</p>
            {n.url && (
              <button onClick={() => openUrl(n.url!)} className="mt-2 text-xs text-accent flex items-center gap-1 hover:underline">
                {tr.news.more} <ExternalLink size={12} />
              </button>
            )}
          </div>
        ))}
      </div>
    </section>
  );
}
