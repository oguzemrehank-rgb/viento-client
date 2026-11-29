import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { createContext, useCallback, useContext, useEffect, useState, type ReactNode } from "react";

export interface Account {
  uuid: string;
  name: string;
  skin_url: string | null;
  active: boolean;
}

export interface AppErrorPayload {
  code: string;
  detail: string;
}

interface AccountsCtx {
  accounts: Account[];
  active: Account | null;
  busy: boolean;
  step: string | null;
  error: AppErrorPayload | null;
  login: () => Promise<void>;
  remove: (uuid: string) => Promise<void>;
  setActive: (uuid: string) => Promise<void>;
  refresh: (uuid: string) => Promise<void>;
  clearError: () => void;
}

const Ctx = createContext<AccountsCtx | null>(null);

export function isTauri(): boolean {
  return typeof window !== "undefined" && "__TAURI_INTERNALS__" in window;
}

function toError(e: unknown): AppErrorPayload {
  if (e && typeof e === "object" && "code" in e) return e as AppErrorPayload;
  return { code: "other", detail: String(e) };
}

export function AccountsProvider({ children }: { children: ReactNode }) {
  const [accounts, setAccounts] = useState<Account[]>([]);
  const [busy, setBusy] = useState(false);
  const [step, setStep] = useState<string | null>(null);
  const [error, setError] = useState<AppErrorPayload | null>(null);

  useEffect(() => {
    if (!isTauri()) return; // plain browser preview: no backend
    invoke<Account[]>("list_accounts").then(setAccounts).catch(() => setAccounts([]));
    const un = listen<string>("auth-progress", (e) => setStep(e.payload));
    return () => {
      un.then((f) => f()).catch(() => {});
    };
  }, []);

  const run = useCallback(async (fn: () => Promise<void>) => {
    setBusy(true);
    setError(null);
    try {
      await fn();
    } catch (e) {
      setError(toError(e));
    } finally {
      setBusy(false);
      setStep(null);
    }
  }, []);

  const value: AccountsCtx = {
    accounts,
    active: accounts.find((a) => a.active) ?? null,
    busy,
    step,
    error,
    login: () =>
      run(async () => {
        await invoke<Account>("login_microsoft");
        setAccounts(await invoke<Account[]>("list_accounts"));
      }),
    refresh: (uuid) =>
      run(async () => {
        await invoke<Account>("refresh_account", { uuid });
        setAccounts(await invoke<Account[]>("list_accounts"));
      }),
    remove: (uuid) => run(async () => setAccounts(await invoke<Account[]>("remove_account", { uuid }))),
    setActive: (uuid) => run(async () => setAccounts(await invoke<Account[]>("set_active_account", { uuid }))),
    clearError: () => setError(null),
  };

  return <Ctx.Provider value={value}>{children}</Ctx.Provider>;
}

export function useAccounts() {
  const c = useContext(Ctx);
  if (!c) throw new Error("useAccounts outside provider");
  return c;
}
