import { invoke } from "@tauri-apps/api/core";
import { KeyRound, Loader2, LogIn } from "lucide-react";
import { createContext, useCallback, useContext, useEffect, useState, type ReactNode } from "react";
import { Logo } from "../components/TitleBar";
import { tr } from "../i18n/tr";
import { isTauri, useAccounts } from "./accounts";

export type Role = "normal" | "tester" | "developer";

export interface InviteStatus {
  active: boolean;
  role: Role | null;
  account_name: string | null;
  reason: string | null;
  registry: boolean;
}

interface InviteCtx {
  status: InviteStatus | null;
  role: Role | null;
  /** tester or developer */
  isTester: boolean;
  isDev: boolean;
  activate: (code: string) => Promise<void>;
  reload: () => Promise<void>;
}

const Ctx = createContext<InviteCtx | null>(null);

export function useInvite(): InviteCtx {
  const c = useContext(Ctx);
  if (!c) throw new Error("useInvite outside provider");
  return c;
}

function errText(e: unknown): string {
  const d = typeof e === "object" && e && "detail" in e ? String((e as { detail: string }).detail) : String(e);
  const m = tr.invite.errors as Record<string, string>;
  return m[d] ?? d;
}

/** Shows the launcher only after a valid invite code; otherwise sign-in + code screen. */
export function InviteGate({ children }: { children: ReactNode }) {
  const [status, setStatus] = useState<InviteStatus | null>(null);
  const reload = useCallback(async () => {
    setStatus(await invoke<InviteStatus>("invite_status"));
  }, []);
  const { accounts } = useAccounts();

  useEffect(() => {
    if (!isTauri()) {
      setStatus({ active: true, role: "developer", account_name: null, reason: null, registry: false });
      return;
    }
    reload().catch(() => setStatus({ active: false, role: null, account_name: null, reason: null, registry: false }));
  }, [reload, accounts.length]);

  const activate = async (code: string) => {
    setStatus(await invoke<InviteStatus>("invite_activate", { code }));
  };

  const role = status?.active ? status.role : null;
  const value: InviteCtx = {
    status,
    role,
    isTester: role === "tester" || role === "developer",
    isDev: role === "developer",
    activate,
    reload,
  };

  if (!status) {
    return (
      <div className="h-full grid place-items-center">
        <Loader2 className="animate-spin text-muted" />
      </div>
    );
  }
  return <Ctx.Provider value={value}>{status.active ? children : <InviteScreen />}</Ctx.Provider>;
}

function InviteScreen() {
  const { status, activate } = useInvite();
  const { active, login, busy, step, error: loginError } = useAccounts();
  const [code, setCode] = useState("");
  const [working, setWorking] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const t = tr.invite;

  const submit = async () => {
    setWorking(true);
    setError(null);
    try {
      await activate(code);
    } catch (e) {
      setError(errText(e));
    } finally {
      setWorking(false);
    }
  };

  return (
    <div className="h-full grid place-items-center p-6 bg-[#0a0e13]">
      <div className="w-full max-w-md rounded-2xl bg-panel border border-line p-7 space-y-5">
        <div className="flex items-center gap-3">
          <Logo />
          <div>
            <h1 className="text-xl font-bold">{t.title}</h1>
            <p className="text-xs text-muted">{t.subtitle}</p>
          </div>
        </div>
        {status?.reason && (
          <p className="text-xs text-warn rounded-lg border border-warn/40 bg-warn/10 p-2">
            {(t.reasons as Record<string, string>)[status.reason] ?? status.reason}
          </p>
        )}

        <div className="space-y-2">
          <div className="text-xs font-semibold text-muted">1. {t.step1}</div>
          {active ? (
            <div className="text-sm rounded-lg bg-panel-2 border border-line px-3 h-10 flex items-center">{active.name}</div>
          ) : (
            <button
              disabled={busy}
              onClick={login}
              className="w-full h-10 rounded-lg bg-panel-2 border border-line hover:border-accent text-sm flex items-center justify-center gap-2 disabled:opacity-60"
            >
              {busy ? <Loader2 size={15} className="animate-spin" /> : <LogIn size={15} />}
              {busy && step ? step : t.signIn}
            </button>
          )}
          {loginError && <p className="text-[11px] text-red-300">{loginError.detail}</p>}
        </div>

        <div className="space-y-2">
          <div className="text-xs font-semibold text-muted">2. {t.step2}</div>
          <textarea
            value={code}
            onChange={(e) => setCode(e.target.value)}
            placeholder="VNT-..."
            rows={3}
            className="w-full rounded-lg bg-panel-2 border border-line p-2 text-xs font-mono outline-none focus:border-accent resize-none"
          />
          <button
            disabled={!active || !code.trim().startsWith("VNT-") || working}
            onClick={submit}
            className="w-full h-10 rounded-lg bg-accent text-[#04202a] text-sm font-semibold flex items-center justify-center gap-2 disabled:opacity-50"
          >
            {working ? <Loader2 size={15} className="animate-spin" /> : <KeyRound size={15} />}
            {t.activate}
          </button>
          {error && <p className="text-xs text-red-300">{error}</p>}
        </div>
        <p className="text-[11px] text-muted">{t.note}</p>
      </div>
    </div>
  );
}

/** Settings section: current role and "enter a new code" (role upgrade). */
export function InviteSettings() {
  const { status, activate } = useInvite();
  const [code, setCode] = useState("");
  const [msg, setMsg] = useState<{ ok: boolean; text: string } | null>(null);
  const [working, setWorking] = useState(false);
  const t = tr.invite;
  const submit = async () => {
    setWorking(true);
    setMsg(null);
    try {
      await activate(code);
      setCode("");
      setMsg({ ok: true, text: t.upgraded });
    } catch (e) {
      setMsg({ ok: false, text: errText(e) });
    } finally {
      setWorking(false);
    }
  };
  return (
    <div className="space-y-3">
      <div className="flex items-center justify-between text-sm py-1">
        <span className="text-muted">{t.role}</span>
        <span className="font-semibold text-accent">
          {status?.role ? t.roles[status.role] : "-"} {status?.account_name && <span className="text-muted font-normal">({status.account_name})</span>}
        </span>
      </div>
      <div className="flex gap-2">
        <input
          value={code}
          onChange={(e) => setCode(e.target.value)}
          placeholder={t.newCode}
          className="flex-1 h-9 px-3 rounded-lg bg-panel-2 border border-line text-xs font-mono outline-none focus:border-accent"
        />
        <button
          disabled={!code.trim().startsWith("VNT-") || working}
          onClick={submit}
          className="h-9 px-4 rounded-lg bg-accent text-[#04202a] text-sm font-semibold disabled:opacity-50"
        >
          {working ? <Loader2 size={14} className="animate-spin" /> : t.apply}
        </button>
      </div>
      {msg && <p className={`text-xs ${msg.ok ? "text-good" : "text-red-300"}`}>{msg.text}</p>}
    </div>
  );
}
