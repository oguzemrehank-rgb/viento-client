import type { ReactNode } from "react";
import { Globe, Home, Image, Layers, Package, Server, Settings, Shirt, UserCircle2 } from "lucide-react";
import type { ComponentType } from "react";
import { tr } from "../i18n/tr";
import { useAccounts } from "../lib/accounts";
import { SkinHead } from "./SkinHead";

export type Page = "home" | "profiles" | "mods" | "servers" | "worlds" | "skins" | "gallery" | "accounts" | "settings";

const items: { id: Page; icon: ComponentType<{ size?: number }>; label: string }[] = [
  { id: "home", icon: Home, label: tr.nav.home },
  { id: "profiles", icon: Layers, label: tr.nav.profiles },
  { id: "mods", icon: Package, label: tr.nav.mods },
  { id: "servers", icon: Server, label: tr.nav.servers },
  { id: "worlds", icon: Globe, label: tr.nav.worlds },
  { id: "skins", icon: Shirt, label: tr.nav.skins },
  { id: "gallery", icon: Image, label: tr.nav.gallery },
];

export function Sidebar({ page, onChange }: { page: Page; onChange: (p: Page) => void }) {
  const { active } = useAccounts();
  return (
    <nav className="w-[76px] shrink-0 bg-bg border-r border-line flex flex-col items-center py-3 gap-1">
      {items.map((it) => (
        <NavButton key={it.id} active={page === it.id} label={it.label} onClick={() => onChange(it.id)}>
          <it.icon size={21} />
        </NavButton>
      ))}
      <div className="flex-1" />
      <NavButton active={page === "settings"} label={tr.nav.settings} onClick={() => onChange("settings")}>
        <Settings size={21} />
      </NavButton>
      <NavButton active={page === "accounts"} label={active?.name ?? tr.nav.accounts} onClick={() => onChange("accounts")}>
        {active ? <SkinHead url={active.skin_url} name={active.name} size={24} /> : <UserCircle2 size={23} />}
      </NavButton>
    </nav>
  );
}

function NavButton({
  active,
  label,
  onClick,
  children,
}: {
  active: boolean;
  label: string;
  onClick: () => void;
  children: ReactNode;
}) {
  return (
    <button
      onClick={onClick}
      title={label}
      className={`relative w-[60px] py-2 rounded-xl flex flex-col items-center gap-1 text-[10.5px] transition-colors ${
        active ? "bg-panel-2 text-text" : "text-muted hover:text-text hover:bg-panel"
      }`}
    >
      {active && <span className="absolute left-[-8px] top-2 bottom-2 w-[3px] rounded-full bg-accent" />}
      {children}
      <span>{label}</span>
    </button>
  );
}
