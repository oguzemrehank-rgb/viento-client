import { LogIn, ShieldCheck } from "lucide-react";
import { tr } from "../i18n/tr";
import { PageHeader } from "../components/PageHeader";

export function AccountsPage() {
  return (
    <div className="p-8 max-w-2xl">
      <PageHeader title={tr.accounts.title} subtitle={tr.accounts.subtitle} />
      <div className="mt-6 rounded-2xl bg-panel border border-line p-6 flex flex-col items-start gap-4">
        <div className="flex items-center gap-3 text-sm text-muted">
          <ShieldCheck size={20} className="text-accent" />
          Microsoft OAuth → Xbox Live → XSTS → Minecraft Services
        </div>
        <button
          disabled
          className="h-11 px-5 rounded-xl bg-accent/40 text-[#04202a] font-semibold text-sm flex items-center gap-2 cursor-not-allowed"
        >
          <LogIn size={17} /> {tr.accounts.add}
        </button>
        <p className="text-xs text-warn">{tr.accounts.pending}</p>
      </div>
    </div>
  );
}
