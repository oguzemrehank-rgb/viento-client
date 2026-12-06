import { invoke } from "@tauri-apps/api/core";
import { KeyRound, Loader2, LogIn, UserPlus } from "lucide-react";
import { createContext, useCallback, useContext, useEffect, useState, type ReactNode } from "react";
import { Logo } from "../components/TitleBar";
import { tr } from "../i18n/tr";
import { isTauri, useAccounts } from "./accounts";

export type Role = "normal" | "tester" | "developer";

export interface InviteStatus {
  active: boolean;
  role: Role | null;
  reason: string | null;
  registry: boolean;
}

export interface VientoAccount {
  name: string;
  email: string;
  phone: string | null;
  created: number;
}

interface InviteCtx {
  status: InviteStatus | null;
  role: Role | null;
  /** tester or developer */
  isTester: boolean;
  isDev: boolean;
  activate: (code: string) => Promise<void>;
  reload: () => Promise<void>;
  vAccount: VientoAccount | null;
  setVAccount: (a: VientoAccount | null) => void;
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
  const [vAccount, setVAccount] = useState<VientoAccount | null | undefined>(undefined);
  const [skipped, setSkipped] = useState(() => {
    try {
      return localStorage.getItem("viento.onboarded") === "1";
    } catch {
      return false;
    }
  });
  const { accounts } = useAccounts();

  useEffect(() => {
    if (!isTauri()) {
      setVAccount(null);
      return;
    }
    invoke<VientoAccount | null>("viento_account_get").then(setVAccount).catch(() => setVAccount(null));
  }, []);

  useEffect(() => {
    if (!isTauri()) {
      setStatus({ active: true, role: "developer", reason: null, registry: false });
      return;
    }
    reload().catch(() => setStatus({ active: false, role: null, reason: null, registry: false }));
  }, [reload]);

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
    vAccount: vAccount ?? null,
    setVAccount,
  };
  const finishWelcome = () => {
    try {
      localStorage.setItem("viento.onboarded", "1");
    } catch {
      /* ignore */
    }
    setSkipped(true);
  };

  if (!status || vAccount === undefined) {
    return (
      <div className="h-full grid place-items-center">
        <Loader2 className="animate-spin text-muted" />
      </div>
    );
  }
  const welcome = status.active && !skipped && accounts.length === 0 && !vAccount;
  return (
    <Ctx.Provider value={value}>
      {!status.active ? <InviteScreen /> : welcome ? <WelcomeScreen onDone={finishWelcome} /> : children}
    </Ctx.Provider>
  );
}

function InviteScreen() {
  const { status, activate } = useInvite();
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
          <div className="text-xs font-semibold text-muted">{t.step2}</div>
          <textarea
            value={code}
            onChange={(e) => setCode(e.target.value)}
            onKeyDown={(e) => {
              if (e.key === "Enter" && !e.shiftKey && code.trim().startsWith("VNT-") && !working) {
                e.preventDefault();
                submit();
              }
            }}
            autoFocus
            placeholder="VNT-..."
            rows={3}
            className="w-full rounded-lg bg-panel-2 border border-line p-2 text-xs font-mono outline-none focus:border-accent resize-none"
          />
          <button
            disabled={!code.trim().startsWith("VNT-") || working}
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

function errPlain(e: unknown): string {
  const d = typeof e === "object" && e && "detail" in e ? String((e as { detail: string }).detail) : String(e);
  const m = tr.vaccount.errors as Record<string, string>;
  return m[d] ?? d;
}

/** Viento account form: name, email (required), phone (optional). */
export function VientoAccountForm({ initial, onSaved }: { initial?: VientoAccount | null; onSaved: (a: VientoAccount) => void }) {
  const t = tr.vaccount;
  const [name, setName] = useState(initial?.name ?? "");
  const [email, setEmail] = useState(initial?.email ?? "");
  const [phone, setPhone] = useState(initial?.phone ?? "");
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const save = async () => {
    setBusy(true);
    setError(null);
    try {
      onSaved(await invoke<VientoAccount>("viento_account_save", { name, email, phone }));
    } catch (e) {
      setError(errPlain(e));
    } finally {
      setBusy(false);
    }
  };
  const input = "w-full h-9 px-3 rounded-lg bg-panel-2 border border-line text-sm outline-none focus:border-accent";
  return (
    <div className="space-y-2">
      <input value={name} onChange={(e) => setName(e.target.value)} placeholder={t.name} className={input} />
      <input value={email} onChange={(e) => setEmail(e.target.value)} placeholder={t.email} type="email" className={input} />
      <input value={phone} onChange={(e) => setPhone(e.target.value)} placeholder={t.phone} type="tel" className={input} />
      <button
        disabled={busy || !email.trim() || !name.trim()}
        onClick={save}
        className="w-full h-9 rounded-lg bg-accent text-[#04202a] text-sm font-semibold flex items-center justify-center gap-2 disabled:opacity-50"
      >
        {busy ? <Loader2 size={14} className="animate-spin" /> : <UserPlus size={14} />}
        {initial ? t.update : t.create}
      </button>
      {error && <p className="text-xs text-red-300">{error}</p>}
    </div>
  );
}

/** After the code: sign in with Microsoft and/or create a Viento account, or skip. */
function WelcomeScreen({ onDone }: { onDone: () => void }) {
  const t = tr.vaccount;
  const { login, busy, step, error } = useAccounts();
  const { setVAccount } = useInvite();
  const [showForm, setShowForm] = useState(false);
  return (
    <div className="h-full grid place-items-center p-6 bg-[#0a0e13] overflow-y-auto">
      <div className="w-full max-w-2xl space-y-4">
        <div className="text-center">
          <h1 className="text-xl font-bold">{t.welcome}</h1>
          <p className="text-xs text-muted mt-1">{t.welcomeSub}</p>
        </div>
        <div className="grid md:grid-cols-2 gap-4">
          <div className="rounded-2xl bg-panel border border-line p-5 space-y-3 flex flex-col">
            <div className="font-semibold flex items-center gap-2">
              <LogIn size={16} className="text-accent" /> {t.msTitle}
            </div>
            <p className="text-xs text-muted flex-1">{t.msDesc}</p>
            <button
              disabled={busy}
              onClick={login}
              className="w-full h-9 rounded-lg bg-accent text-[#04202a] text-sm font-semibold flex items-center justify-center gap-2 disabled:opacity-60"
            >
              {busy ? <Loader2 size={14} className="animate-spin" /> : <LogIn size={14} />}
              {busy && step ? step : t.msButton}
            </button>
            {error && <p className="text-[11px] text-red-300">{error.detail}</p>}
          </div>
          <div className="rounded-2xl bg-panel border border-line p-5 space-y-3">
            <div className="font-semibold flex items-center gap-2">
              <UserPlus size={16} className="text-accent" /> {t.vTitle}
            </div>
            <p className="text-xs text-muted">{t.vDesc}</p>
            {showForm ? (
              <VientoAccountForm onSaved={(a) => setVAccount(a)} />
            ) : (
              <button
                onClick={() => setShowForm(true)}
                className="w-full h-9 rounded-lg bg-panel-2 border border-line hover:border-accent text-sm flex items-center justify-center gap-2"
              >
                <UserPlus size={14} /> {t.create}
              </button>
            )}
          </div>
        </div>
        <div className="text-center">
          <button onClick={onDone} className="text-xs text-muted hover:text-text underline">
            {t.skip}
          </button>
        </div>
      </div>
    </div>
  );
}

/** Settings: the Viento account (edit / delete). */
export function VientoAccountSettings() {
  const t = tr.vaccount;
  const { vAccount, setVAccount } = useInvite();
  const [edit, setEdit] = useState(false);
  if (!vAccount || edit) {
    return <VientoAccountForm initial={vAccount} onSaved={(a) => { setVAccount(a); setEdit(false); }} />;
  }
  return (
    <div className="flex items-center gap-3 text-sm">
      <div className="flex-1 min-w-0">
        <div className="font-semibold">{vAccount.name}</div>
        <div className="text-xs text-muted truncate">
          {vAccount.email}
          {vAccount.phone ? ` · ${vAccount.phone}` : ""}
        </div>
      </div>
      <button onClick={() => setEdit(true)} className="h-8 px-3 rounded-lg bg-panel-2 border border-line text-xs hover:border-accent">
        {t.edit}
      </button>
      <button
        onClick={async () => {
          await invoke("viento_account_delete");
          setVAccount(null);
        }}
        className="h-8 px-3 rounded-lg bg-panel-2 border border-line text-xs hover:border-red-400"
      >
        {t.remove}
      </button>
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
          {status?.role ? t.roles[status.role] : "-"}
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
