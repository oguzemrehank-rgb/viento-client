import { useState } from "react";
import { AccountsProvider } from "./lib/accounts";
import { InviteGate } from "./lib/invite";
import { GameProvider } from "./lib/game";
import { ProfilesProvider } from "./lib/profiles";
import { Sidebar, type Page } from "./components/Sidebar";
import { TitleBar } from "./components/TitleBar";
import { AccountsPage } from "./pages/Accounts";
import { HomePage } from "./pages/Home";
import { ModsPage } from "./pages/Mods";
import { ProfilesPage } from "./pages/Profiles";
import { SettingsPage } from "./pages/Settings";
import { FirstRunPerf } from "./components/PerfModePicker";
import { UpdateBanner } from "./components/UpdateBanner";
import { ServersPage } from "./pages/Servers";
import { WorldsPage } from "./pages/Worlds";
import { SkinsPage } from "./pages/Skins";
import { GalleryPage } from "./pages/Gallery";

export default function App() {
  const [page, setPage] = useState<Page>("home");

  return (
    <AccountsProvider>
      <div className="h-full flex flex-col">
      <TitleBar />
      <div className="flex-1 min-h-0">
      <InviteGate>
      <ProfilesProvider>
        <GameProvider>
          <div className="h-full flex flex-col">
            <UpdateBanner />
            <div className="flex-1 flex min-h-0">
              <Sidebar page={page} onChange={setPage} />
              <main className="flex-1 min-w-0 overflow-y-auto">
                {page === "home" && <HomePage onAccounts={() => setPage("accounts")} />}
                {page === "profiles" && <ProfilesPage onPlay={() => setPage("home")} onBrowseMods={() => setPage("mods")} />}
                {page === "mods" && <ModsPage />}
                {page === "servers" && <ServersPage onPlay={() => setPage("home")} />}
                {page === "worlds" && <WorldsPage />}
                {page === "skins" && <SkinsPage />}
                {page === "gallery" && <GalleryPage />}
                {page === "accounts" && <AccountsPage />}
                {page === "settings" && <SettingsPage />}
              </main>
            </div>
            <FirstRunPerf />
          </div>
        </GameProvider>
      </ProfilesProvider>
      </InviteGate>
      </div>
      </div>
    </AccountsProvider>
  );
}
