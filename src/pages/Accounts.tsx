import { Loader2, LogIn, RefreshCw, ShieldCheck, Trash2, X } from "lucide-react";
import { tr } from "../i18n/tr";
import { PageHeader } from "../components/PageHeader";
import { SkinHead } from "../components/SkinHead";
import { useAccounts } from "../lib/accounts";

export function AccountsPage() {
  const { accounts, busy, step, error, login, remove, setActive, refresh, clearError } = useAccounts();

  return (
    <div className="p-8 max-w-2xl">
      <PageHeader title={tr.accounts.title} subtitle={tr.accounts.subtitle} />

      {error && (
        <div
          className={`mt-6 rounded-xl border p-4 text-sm flex gap-3 ${
            error.code === "app_not_approved" ? "border-warn/40 bg-warn/10 text-warn" : "border-red-500/40 bg-red-500/10 text-red-300"
          }`}
        >
          <div className="flex-1">
            <p>{tr.accounts.errors[error.code] ?? tr.accounts.errors.other}</p>
            <p className="text-[11px] opacity-60 mt-1 break-all">{error.detail}</p>
          </div>
          <button onClick={clearError} className="opacity-70 hover:opacity-100 self-start">
            <X size={16} />
          </button>
        </div>
      )}

      <div className="mt-6 space-y-2">
        {accounts.length === 0 && !busy && <p className="text-sm text-muted">{tr.accounts.none}</p>}
        {accounts.map((a) => (
          <div
            key={a.uuid}
            className={`flex items-center gap-4 p-3 rounded-xl bg-panel border ${a.active ? "border-accent/50" : "border-line"}`}
          >
            <SkinHead url={a.skin_url} name={a.name} size={44} />
            <div className="flex-1 min-w-0">
              <div className="font-semibold flex items-center gap-2">
                {a.name}
                {a.active && (
                  <span className="text-[10px] px-1.5 py-0.5 rounded bg-accent/15 text-accent">{tr.accounts.active}</span>
                )}
              </div>
              <div className="text-[11px] text-muted truncate">{a.uuid}</div>
            </div>
            {!a.active && (
              <button disabled={busy} onClick={() => setActive(a.uuid)} className="h-8 px-3 rounded-lg text-xs bg-panel-2 border border-line hover:border-accent/50">
                {tr.accounts.makeActive}
              </button>
            )}
            <button disabled={busy} title={tr.accounts.refresh} onClick={() => refresh(a.uuid)} className="h-8 w-8 grid place-items-center rounded-lg text-muted hover:text-text hover:bg-panel-2">
              <RefreshCw size={15} />
            </button>
            <button disabled={busy} title={tr.accounts.remove} onClick={() => remove(a.uuid)} className="h-8 w-8 grid place-items-center rounded-lg text-muted hover:text-red-400 hover:bg-panel-2">
              <Trash2 size={15} />
            </button>
          </div>
        ))}
      </div>

      <div className="mt-6 rounded-2xl bg-panel border border-line p-6 flex flex-col items-start gap-4">
        <div className="flex items-center gap-3 text-sm text-muted">
          <ShieldCheck size={20} className="text-accent" />
          Microsoft → Xbox Live → XSTS → Minecraft
        </div>
        <button
          disabled={busy}
          onClick={login}
          className="h-11 px-5 rounded-xl bg-accent text-[#04202a] font-semibold text-sm flex items-center gap-2 hover:brightness-110 disabled:opacity-60 disabled:cursor-wait"
        >
          {busy ? <Loader2 size={17} className="animate-spin" /> : <LogIn size={17} />}
          {busy ? tr.accounts.signingIn : accounts.length ? tr.accounts.addAnother : tr.accounts.add}
        </button>
        {busy && (
          <div className="text-sm">
            <p className="text-text">{step ? tr.accounts.steps[step] ?? step : tr.accounts.signingIn}</p>
            {step === "browser" && <p className="text-xs text-muted mt-1">{tr.accounts.browserHint}</p>}
          </div>
        )}
      </div>
    </div>
  );
}
