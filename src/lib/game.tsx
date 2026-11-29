import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { createContext, useContext, useEffect, useState, type ReactNode } from "react";
import { isTauri, type AppErrorPayload } from "./accounts";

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
  install: (version: string) => Promise<void>;
  play: (version: string, instance: string) => Promise<void>;
  clearError: () => void;
}

const Ctx = createContext<GameCtx | null>(null);

function toError(e: unknown): AppErrorPayload {
  if (e && typeof e === "object" && "code" in e) return e as AppErrorPayload;
  return { code: "other", detail: String(e) };
}

export function GameProvider({ children }: { children: ReactNode }) {
  const [phase, setPhase] = useState<Phase>("idle");
  const [progress, setProgress] = useState<InstallProgress | null>(null);
  const [error, setError] = useState<AppErrorPayload | null>(null);
  const [log, setLog] = useState<string[]>([]);
  const [lastExit, setLastExit] = useState<number | null>(null);

  useEffect(() => {
    if (!isTauri()) return;
    const subs = [
      listen<InstallProgress>("install-progress", (e) => setProgress(e.payload)),
      listen<string>("game-log", (e) => setLog((l) => [...l.slice(-499), e.payload])),
      listen<number>("game-exit", (e) => {
        setLastExit(e.payload);
        setPhase("idle");
      }),
    ];
    return () => {
      subs.forEach((p) => p.then((f) => f()).catch(() => {}));
    };
  }, []);

  const install = async (version: string) => {
    setError(null);
    setPhase("installing");
    try {
      await invoke("install_version", { version });
    } catch (e) {
      setError(toError(e));
    } finally {
      setPhase("idle");
      setProgress(null);
    }
  };

  const play = async (version: string, instance: string) => {
    setError(null);
    setLog([]);
    setLastExit(null);
    setPhase("launching");
    try {
      await invoke<number>("launch_game", { version, instance });
      setPhase("running");
    } catch (e) {
      setError(toError(e));
      setPhase("idle");
    } finally {
      setProgress(null);
    }
  };

  return (
    <Ctx.Provider value={{ phase, progress, error, log, lastExit, install, play, clearError: () => setError(null) }}>
      {children}
    </Ctx.Provider>
  );
}

export function useGame() {
  const c = useContext(Ctx);
  if (!c) throw new Error("useGame outside provider");
  return c;
}
