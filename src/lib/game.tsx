import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { createContext, useContext, useEffect, useState, type ReactNode } from "react";
import { isTauri, type AppErrorPayload } from "./accounts";
import { useProfiles } from "./profiles";

export interface InstallProgress {
  stage: string;
  done: number;
  total: number;
}

type Phase = "idle" | "installing" | "launching" | "running";

interface GameCtx {
  phase: Phase;
  progress: InstallProgress | null;
  error: AppErrorPayload | null;
  log: string[];
  lastExit: number | null;
  installedOk: boolean;
  install: (profileId: string) => Promise<void>;
  play: (profileId: string, server?: string) => Promise<void>;
  clearError: () => void;
}

const Ctx = createContext<GameCtx | null>(null);

function toError(e: unknown): AppErrorPayload {
  if (e && typeof e === "object" && "code" in e) return e as AppErrorPayload;
  return { code: "other", detail: String(e) };
}

export function GameProvider({ children }: { children: ReactNode }) {
  const { reload } = useProfiles();
  const [phase, setPhase] = useState<Phase>("idle");
  const [progress, setProgress] = useState<InstallProgress | null>(null);
  const [error, setError] = useState<AppErrorPayload | null>(null);
  const [log, setLog] = useState<string[]>([]);
  const [lastExit, setLastExit] = useState<number | null>(null);
  const [installedOk, setInstalledOk] = useState(false);

  useEffect(() => {
    if (!isTauri()) return;
    const subs = [
      listen<InstallProgress>("install-progress", (e) => setProgress(e.payload)),
      listen<string>("game-log", (e) => setLog((l) => [...l.slice(-999), e.payload])),
      listen<number>("game-exit", (e) => {
        setLastExit(e.payload);
        setPhase("idle");
      }),
    ];
    return () => {
      subs.forEach((p) => p.then((f) => f()).catch(() => {}));
    };
  }, []);

  const install = async (id: string) => {
    setError(null);
    setInstalledOk(false);
    setPhase("installing");
    try {
      await invoke("install_profile", { id });
      setInstalledOk(true);
    } catch (e) {
      setError(toError(e));
    } finally {
      setPhase("idle");
      setProgress(null);
    }
  };

  const play = async (id: string, server?: string) => {
    setError(null);
    setInstalledOk(false);
    setLog([]);
    setLastExit(null);
    setPhase("launching");
    try {
      await invoke<number>("launch_game", { id, server: server ?? null });
      setPhase("running");
      reload();
    } catch (e) {
      setError(toError(e));
      setPhase("idle");
    } finally {
      setProgress(null);
    }
  };

  return (
    <Ctx.Provider value={{ phase, progress, error, log, lastExit, installedOk, install, play, clearError: () => setError(null) }}>
      {children}
    </Ctx.Provider>
  );
}

export function useGame() {
  const c = useContext(Ctx);
  if (!c) throw new Error("useGame outside provider");
  return c;
}
