import { Check, Plus } from "lucide-react";
import { useEffect, useMemo, useState } from "react";
import { Amount } from "@/components/money/amount";
import { NEXT_STATUS, type Status } from "@/components/money/status";
import { Button } from "@/components/ui/button";
import {
  Dialog,
  DialogClose,
  DialogContent,
  DialogDescription,
  DialogFooter,
  DialogHeader,
  DialogTitle,
} from "@/components/ui/dialog";
import { HomebankImport } from "@/features/import/homebank-import";
import { ImportReportView } from "@/features/import/import-report";
import { CategoryBreakdown } from "@/features/releves/category-breakdown";
import { type LedgerFilter, MonthLedger } from "@/features/releves/month-ledger";
import { needsCategory, needsCheck } from "@/features/releves/transaction-state";
import { MonthRail, type RailMonth } from "@/features/releves/month-rail";
import { ReconcileDialog } from "@/features/releves/reconcile-dialog";
import {
  TransactionDialog,
  type TransactionDialogMode,
} from "@/features/releves/transaction-dialog";
import { type Step, StatementSteps } from "@/features/releves/statement-steps";
import {
  type AccountSummary,
  type ImportReport,
  type MonthSummary,
  type TransactionRow,
  useAccounts,
  useMonthDetail,
  useMonths,
  useSetCategory,
  useSetStatus,
  useWalletStats,
} from "@/features/wallet/queries";
import { currentMonth, monthName, monthTitle, nextMonth } from "@/lib/months";
import { cn } from "@/lib/utils";

function matches(text: string, query: string) {
  const haystack = text.toLowerCase();
  return query
    .toLowerCase()
    .split(/\s+/)
    .filter(Boolean)
    .every((term) => haystack.includes(term));
}

/** Les mois de la frise, plus le mois suivant « en attente » s'il est passé. */
function railMonths(months: MonthSummary[]): RailMonth[] {
  const rail: RailMonth[] = months.map((m) => ({
    month: m.month,
    income: m.income,
    expense: m.expense,
    state: m.state,
  }));
  const last = months.at(-1)?.month;
  if (last && nextMonth(last) <= currentMonth()) {
    rail.push({ month: nextMonth(last), income: 0, expense: 0, state: "awaiting" });
  }
  return rail;
}

function AccountsStrip({
  accounts,
  selected,
  onSelect,
}: {
  accounts: AccountSummary[];
  selected: number | null;
  onSelect: (id: number | null) => void;
}) {
  const chip = (active: boolean) =>
    cn(
      "flex h-8 items-center gap-2.5 rounded-full border px-3 text-[13px] transition-colors",
      "focus-visible:ring-2 focus-visible:ring-ring focus-visible:outline-none",
      active
        ? "border-primary/40 bg-primary/[0.06] text-foreground dark:border-dot-soft/40 dark:bg-dot-soft/10"
        : "border-border text-muted-foreground hover:border-foreground/20 hover:text-foreground",
    );
  return (
    <div role="radiogroup" aria-label="Compte affiché" className="flex flex-wrap gap-2">
      {accounts.map((a) => (
        <button
          key={a.id}
          type="button"
          role="radio"
          aria-checked={a.id === selected}
          onClick={() => onSelect(a.id)}
          className={chip(a.id === selected)}
        >
          <span className={cn(a.id === selected && "font-medium")}>{a.name}</span>
          <Amount
            cents={a.balanceToday}
            currency={a.currency}
            className={cn("text-foreground/80", a.balanceToday < 0 && "text-expense")}
          />
        </button>
      ))}
      {accounts.length > 1 && (
        <button
          type="button"
          role="radio"
          aria-checked={selected === null}
          onClick={() => onSelect(null)}
          className={chip(selected === null)}
        >
          <span className={cn(selected === null && "font-medium")}>Tous les comptes</span>
        </button>
      )}
    </div>
  );
}

function MonthsView() {
  const accounts = useAccounts();
  const open = useMemo(() => (accounts.data ?? []).filter((a) => !a.closed), [accounts.data]);
  const [chosenAccount, setChosenAccount] = useState<number | null | undefined>(undefined);
  // Par défaut : le premier compte ouvert (dans l'ordre de HomeBank).
  const accountId = chosenAccount === undefined ? (open[0]?.id ?? null) : chosenAccount;

  const months = useMonths(accountId);
  const rail = useMemo(() => railMonths(months.data ?? []), [months.data]);
  const [chosenMonth, setChosenMonth] = useState<string | null>(null);
  const month =
    chosenMonth && rail.some((m) => m.month === chosenMonth && m.state !== "awaiting")
      ? chosenMonth
      : ((months.data ?? []).at(-1)?.month ?? null);

  const detail = useMonthDetail(month, accountId);
  const currency = open.find((a) => a.id === accountId)?.currency ?? "EUR";
  const [filter, setFilter] = useState<LedgerFilter>("all");
  const [query, setQuery] = useState("");
  const [reconcileOpen, setReconcileOpen] = useState(false);
  const [unreconcile, setUnreconcile] = useState<TransactionRow | null>(null);
  const [notice, setNotice] = useState<string | null>(null);
  const [entry, setEntry] = useState<TransactionDialogMode | null>(null);

  const startEntry = () => {
    const target = accountId ?? open[0]?.id;
    if (target === undefined || !month) return;
    const now = new Date();
    const today = `${now.getFullYear()}-${String(now.getMonth() + 1).padStart(2, "0")}-${String(now.getDate()).padStart(2, "0")}`;
    // Mois en cours : aujourd'hui ; mois passé : son dernier jour.
    const [y, m] = month.split("-").map(Number);
    const lastDay = `${month}-${String(new Date(y, m, 0).getDate()).padStart(2, "0")}`;
    setEntry({
      kind: "create",
      accountId: target,
      date: month === currentMonth() ? today : lastDay,
    });
  };

  // Raccourci : N pour ajouter une opération (hors champ de saisie).
  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      const target = e.target as HTMLElement | null;
      const typing =
        target?.closest("input, textarea, select, [contenteditable='true'], [role='dialog']") !==
        null;
      if (e.key.toLowerCase() === "n" && !e.ctrlKey && !e.metaKey && !e.altKey && !typing) {
        e.preventDefault();
        startEntry();
      }
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  });
  const setStatus = useSetStatus();
  const setCategory = useSetCategory();

  const advance = (t: TransactionRow) => {
    if (t.status === "reconciled") {
      setUnreconcile(t);
      return;
    }
    const current: Status = t.status === "cleared" ? "cleared" : "none";
    setStatus.mutate({ ids: [t.id], status: NEXT_STATUS[current] });
  };

  const selectMonth = (m: string) => {
    setChosenMonth(m);
    setFilter("all");
    setQuery("");
    setNotice(null);
  };

  if (accounts.isPending || months.isPending) return null;

  const d = detail.data;
  const rows = d?.transactions ?? [];
  const toCategorize = rows.filter(needsCategory).length;
  const toCheck = rows.filter(needsCheck).length;
  const reconciled = d?.summary.state === "reconciled" || Boolean(d?.reconciliation?.reconciledAt);
  const accountName = open.find((a) => a.id === accountId)?.name ?? "";
  const canReconcile = Boolean(d?.reconciliation) && !reconciled;

  const visible = rows.filter((t) => {
    if (filter === "uncategorized" && !needsCategory(t)) return false;
    if (filter === "unchecked" && !needsCheck(t)) return false;
    return matches(
      `${t.payee ?? ""} ${t.category ?? ""} ${t.memo ?? ""} ${t.number ?? ""}`,
      query.trim(),
    );
  });

  const steps: Step[] = [
    { label: "Importé", detail: `${rows.length} opérations`, done: true },
    {
      label: "Catégoriser",
      detail: toCategorize ? String(toCategorize) : undefined,
      done: toCategorize === 0,
    },
    { label: "Pointer", detail: toCheck ? String(toCheck) : undefined, done: toCheck === 0 },
    { label: "Rapprocher avec le relevé", done: reconciled },
  ];

  const showLedger = (f: LedgerFilter) => {
    setFilter(f);
    setQuery("");
    document
      .getElementById("operations-du-mois")
      ?.scrollIntoView({ behavior: "smooth", block: "start" });
  };

  const stepDone =
    !query.trim() &&
    ((filter === "uncategorized" && toCategorize === 0) ||
      (filter === "unchecked" && toCheck === 0)) ? (
      <div className="flex flex-col items-start gap-3 px-5 py-10">
        <p className="flex items-center gap-2 font-medium">
          <Check className="size-4 text-income" strokeWidth={2.5} aria-hidden="true" />
          {filter === "uncategorized" ? "Tout est catégorisé." : "Tout est pointé."}
        </p>
        <Button variant="outline" onClick={() => setFilter("all")}>
          Revoir tout le mois
        </Button>
      </div>
    ) : undefined;

  return (
    <div className="flex flex-col">
      <div className="border-b border-border/70 bg-sidebar/60 px-8 pt-4 pb-3">
        <MonthRail months={rail} selected={month} onSelect={selectMonth} />
      </div>

      <div className="mx-auto flex w-full max-w-[1240px] flex-col gap-8 px-8 pt-8 pb-12">
        {month === null || !d ? (
          <div className="flex flex-col items-start gap-1 py-10">
            <p className="font-medium">Aucune opération sur ce compte.</p>
            <p className="text-sm text-muted-foreground">Choisis un autre compte ci-dessous.</p>
          </div>
        ) : (
          <header className="flex flex-wrap items-start justify-between gap-6">
            <div className="flex flex-col gap-3">
              <h1 className="font-display text-[44px] leading-none font-semibold tracking-[-0.035em]">
                {monthTitle(month)}
              </h1>
              <p className="flex flex-wrap items-baseline gap-x-6 gap-y-1 text-[15px] text-muted-foreground">
                <span>
                  <Amount
                    cents={d.summary.net}
                    currency={currency}
                    signed
                    tone
                    className="font-display text-[22px] font-semibold"
                  />{" "}
                  sur le mois
                </span>
                <span>
                  Entrées{" "}
                  <Amount
                    cents={d.summary.income}
                    currency={currency}
                    className="font-medium text-foreground"
                  />
                </span>
                <span>
                  Sorties{" "}
                  <Amount
                    cents={d.summary.expense}
                    currency={currency}
                    className="font-medium text-foreground"
                  />
                </span>
              </p>
            </div>
            <div className="flex flex-wrap items-center gap-2">
              {(toCheck > 0 || toCategorize > 0) && canReconcile && (
                <Button
                  variant="outline"
                  size="lg"
                  onClick={() => setReconcileOpen(true)}
                  className="h-10 rounded-lg px-4"
                >
                  Rapprocher
                </Button>
              )}
              {toCategorize > 0 ? (
                <Button
                  size="lg"
                  onClick={() => showLedger("uncategorized")}
                  className="h-10 rounded-lg px-5"
                >
                  Catégoriser {toCategorize} opération{toCategorize > 1 ? "s" : ""}
                </Button>
              ) : toCheck > 0 ? (
                <Button
                  size="lg"
                  onClick={() => showLedger("unchecked")}
                  className="h-10 rounded-lg px-5"
                >
                  Pointer {toCheck} opération{toCheck > 1 ? "s" : ""}
                </Button>
              ) : canReconcile ? (
                <Button
                  size="lg"
                  onClick={() => setReconcileOpen(true)}
                  className="h-10 rounded-lg px-5"
                >
                  Rapprocher avec le relevé
                </Button>
              ) : reconciled ? (
                <p className="flex h-10 items-center gap-2 text-[15px] font-medium text-income">
                  <Check className="size-4" strokeWidth={2.5} aria-hidden="true" />
                  Mois rapproché
                </p>
              ) : accountId === null ? (
                <p className="flex h-10 items-center text-sm text-muted-foreground">
                  Choisis un compte pour le rapprocher
                </p>
              ) : null}
            </div>
          </header>
        )}

        {notice && (
          <p
            role="status"
            className="-mt-4 flex items-center gap-2 text-[15px] font-medium text-income"
          >
            <Check className="size-4" strokeWidth={2.5} aria-hidden="true" />
            {notice}
          </p>
        )}
        {d && <StatementSteps steps={steps} />}
        <AccountsStrip
          accounts={open}
          selected={accountId}
          onSelect={(id) => {
            setChosenAccount(id);
            setFilter("all");
          }}
        />

        {d && month && (
          <div className="grid grid-cols-1 gap-10 xl:grid-cols-[minmax(0,1fr)_300px]">
            <MonthLedger
              title={`Opérations de ${monthName(month)}`}
              rows={visible}
              showBalance={accountId !== null}
              showAccount={accountId === null}
              emptyState={stepDone}
              onAdvance={advance}
              onEdit={(t) => setEntry({ kind: "edit", row: t })}
              actions={
                <Button
                  size="sm"
                  variant="outline"
                  onClick={startEntry}
                  title="Ajouter une opération (N)"
                  className="h-7 gap-1.5 rounded-md px-2.5 text-[12.5px]"
                >
                  <Plus className="size-3.5" />
                  Ajouter
                </Button>
              }
              onCategorize={(t, categoryId) => setCategory.mutate({ id: t.id, categoryId })}
              currency={currency}
              filter={filter}
              onFilter={setFilter}
              query={query}
              onQuery={setQuery}
              counts={{ all: rows.length, uncategorized: toCategorize, unchecked: toCheck }}
            />
            <CategoryBreakdown
              items={d.categories.map((c) => ({
                name: c.name ?? "Sans catégorie",
                spent: c.spent,
                average: c.average,
              }))}
            />
          </div>
        )}
      </div>

      {d?.reconciliation && month && reconcileOpen && (
        <ReconcileDialog
          open={reconcileOpen}
          onOpenChange={setReconcileOpen}
          month={month}
          accountName={accountName}
          currency={currency}
          reconciliation={d.reconciliation}
          onReconciled={(count) =>
            setNotice(
              `${monthTitle(month)} rapproché : ${count} opération${count > 1 ? "s" : ""} rapprochée${count > 1 ? "s" : ""}.`,
            )
          }
        />
      )}

      {entry && (
        <TransactionDialog
          key={entry.kind === "edit" ? `edit-${entry.row.id}` : "create"}
          mode={entry}
          accounts={open}
          onClose={() => setEntry(null)}
          onSaved={setNotice}
        />
      )}

      <Dialog open={unreconcile !== null} onOpenChange={(o) => !o && setUnreconcile(null)}>
        <DialogContent className="sm:max-w-md">
          <DialogHeader>
            <DialogTitle>Annuler le rapprochement de cette opération ?</DialogTitle>
            <DialogDescription>
              Elle a été vérifiée sur un relevé. Elle redeviendra « pointée » et le solde rapproché
              du compte changera. À faire seulement pour corriger une erreur.
            </DialogDescription>
          </DialogHeader>
          <DialogFooter>
            <DialogClose asChild>
              <Button variant="outline">Garder rapprochée</Button>
            </DialogClose>
            <Button
              variant="destructive"
              onClick={() => {
                if (unreconcile) setStatus.mutate({ ids: [unreconcile.id], status: "cleared" });
                setUnreconcile(null);
              }}
            >
              Repasser en pointée
            </Button>
          </DialogFooter>
        </DialogContent>
      </Dialog>
    </div>
  );
}

export function RelevesPage() {
  const stats = useWalletStats();
  const [report, setReport] = useState<ImportReport | null>(null);

  if (report) return <ImportReportView report={report} onContinue={() => setReport(null)} />;
  if (stats.isPending) return null;
  if (stats.error || !stats.data || stats.data.accounts === 0) {
    return <HomebankImport onImported={setReport} />;
  }
  return <MonthsView />;
}
