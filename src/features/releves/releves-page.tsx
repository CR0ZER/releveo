import { CalendarRange, Check, FileDown, Plus, Scale } from "lucide-react";
import { useEffect, useMemo, useState } from "react";
import { Amount } from "@/components/money/amount";
import { Button } from "@/components/ui/button";
import {
  ContextMenuItem,
  ContextMenuSeparator,
  ContextMenuShortcut,
} from "@/components/ui/context-menu";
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
import { BankCheckLine } from "@/features/import-bancaire/bank-check";
import { BankImportDialog } from "@/features/import-bancaire/bank-import-dialog";
import { chooseBankFile, useBankImportRequests } from "@/features/import-bancaire/request";
import { ImportReportView } from "@/features/import/import-report";
import { ScheduleDialog } from "@/features/echeances/schedule-dialog";
import { RuleDialog } from "@/features/regles/rule-dialog";
import { BulkEditDialog } from "@/features/releves/bulk-edit-dialog";
import { YearView } from "@/features/releves/year-view";
import { SearchDialog } from "@/features/releves/search-dialog";
import { useSearchRequests } from "@/features/releves/search-request";
import { useOpenRequests } from "@/features/releves/open-request";
import { CategoryBreakdown } from "@/features/releves/category-breakdown";
import {
  type LedgerFilter,
  type LedgerShortcut,
  MonthLedger,
} from "@/features/releves/month-ledger";
import { MonthRail, type RailMonth } from "@/features/releves/month-rail";
import { type SelectionActions, SelectionBar } from "@/features/releves/selection-bar";
import { StatementDialog } from "@/features/releves/statement-dialog";
import { type Step, StatementSteps } from "@/features/releves/statement-steps";
import {
  TransactionDialog,
  type TransactionDialogMode,
} from "@/features/releves/transaction-dialog";
import { isActive, needsCategory, needsCheck } from "@/features/releves/transaction-state";
import { useSelection } from "@/features/releves/use-selection";
import {
  type AccountSummary,
  type ImportReport,
  type MonthSummary,
  type TransactionRow,
  useAccounts,
  useDeleteTransactions,
  useMonthDetail,
  useMonths,
  useReconcileTransactions,
  useSetCategory,
  useInsertDueSchedules,
  useSetStatus,
  useWalletMutation,
  useWalletStats,
} from "@/features/wallet/queries";
import { commands, type RuleDraft_Serialize as RuleDraft } from "@/lib/bindings";
import { errorMessage } from "@/lib/errors";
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

type Confirm =
  | { kind: "reconcile"; rows: TransactionRow[] }
  | { kind: "unreconcile"; rows: TransactionRow[] }
  | { kind: "delete"; rows: TransactionRow[] };

/** Modifiable dans le formulaire : ni rapprochée, ni ventilée, ni virement. */
function editable(t: TransactionRow) {
  return t.status !== "reconciled";
}

const plural = (n: number, one: string, many: string) => `${n} ${n > 1 ? many : one}`;

function todayIso() {
  const now = new Date();
  return `${now.getFullYear()}-${String(now.getMonth() + 1).padStart(2, "0")}-${String(now.getDate()).padStart(2, "0")}`;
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
  const [notice, setNotice] = useState<string | null>(null);
  const [entry, setEntry] = useState<TransactionDialogMode | null>(null);
  const [importPath, setImportPath] = useState<string | null>(null);
  const [confirm, setConfirm] = useState<Confirm | null>(null);
  const [ruleDraft, setRuleDraft] = useState<RuleDraft | null>(null);
  const [scheduleFrom, setScheduleFrom] = useState<TransactionRow | null>(null);
  const [bulk, setBulk] = useState<TransactionRow[] | null>(null);
  const [statementOpen, setStatementOpen] = useState(false);
  const [yearShown, setYearShown] = useState<number | null>(null);
  const [searching, setSearching] = useState<string | null>(null);
  const [pendingSelect, setPendingSelect] = useState<number | null>(null);
  useSearchRequests(() => setSearching(""));
  // Demande venue du tableau de bord : un compte, un mois, un filtre.
  useOpenRequests((r) => {
    if (r.accountId !== undefined) setChosenAccount(r.accountId);
    if (r.month) setChosenMonth(r.month);
    setYearShown(null);
    setFilter(r.filter ?? "all");
    setQuery("");
    setNotice(null);
    if (r.transactionId !== undefined) setPendingSelect(r.transactionId);
  });
  useInsertDueSchedules((inserted) =>
    setNotice(
      `${plural(inserted.count, "échéance ajoutée", "échéances ajoutées")} au registre, à pointer : ${inserted.labels.join(", ")}.`,
    ),
  );
  const applyRules = useWalletMutation((ids: number[]) => commands.applyRules(ids));

  const setStatus = useSetStatus();
  const setCategory = useSetCategory();
  const reconcile = useReconcileTransactions();
  const remove = useDeleteTransactions();

  const d = detail.data;
  const rows = useMemo(() => d?.transactions ?? [], [d]);
  const visible = useMemo(
    () =>
      rows.filter((t) => {
        if (filter === "uncategorized" && !needsCategory(t)) return false;
        if (filter === "unchecked" && !needsCheck(t)) return false;
        return matches(
          `${t.payee ?? ""} ${t.category ?? ""} ${t.memo ?? ""} ${t.number ?? ""}`,
          query.trim(),
        );
      }),
    [rows, filter, query],
  );
  const order = useMemo(() => visible.map((t) => t.id), [visible]);
  const selection = useSelection(order);
  // Résultat de recherche choisi : sélectionné une fois son mois affiché.
  if (pendingSelect !== null && order.includes(pendingSelect)) {
    setPendingSelect(null);
    selection.replace([pendingSelect]);
  }
  const selectedRows = visible.filter((t) => selection.selected.has(t.id));

  const reset = () => {
    setFilter("all");
    setQuery("");
    setNotice(null);
    selection.clear();
  };

  const startImport = async () => {
    const path = await chooseBankFile();
    if (path) setImportPath(path);
  };
  useBankImportRequests(() => void startImport());

  const startEntry = () => {
    const target = accountId ?? open[0]?.id;
    if (target === undefined) return;
    // Compte sans opération : on commence par le mois en cours.
    const shown = month ?? currentMonth();
    // Mois en cours : aujourd'hui ; mois passé : son dernier jour.
    const [y, m] = shown.split("-").map(Number);
    const lastDay = `${shown}-${String(new Date(y, m, 0).getDate()).padStart(2, "0")}`;
    setEntry({
      kind: "create",
      accountId: target,
      date: shown === currentMonth() ? todayIso() : lastDay,
    });
  };

  // Raccourci : N pour ajouter une opération (hors champ de saisie et fenêtre).
  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      const target = e.target as HTMLElement | null;
      const typing =
        target?.closest("input, textarea, select, [contenteditable='true'], [role='dialog']") !==
        null;
      if (e.ctrlKey || e.metaKey || e.altKey || typing) return;
      if (e.key.toLowerCase() === "n") {
        e.preventDefault();
        startEntry();
      } else if (e.key.toLowerCase() === "i") {
        e.preventDefault();
        void startImport();
      }
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  });

  if (accounts.isPending || months.isPending) return null;

  const accountsStrip = (
    <AccountsStrip
      accounts={open}
      selected={accountId}
      onSelect={(id) => {
        setChosenAccount(id);
        reset();
      }}
    />
  );

  if (yearShown !== null) {
    return (
      <YearView
        year={yearShown}
        accountId={accountId}
        currency={currency}
        accountsStrip={accountsStrip}
        onYear={setYearShown}
        onOpenMonth={(m) => {
          setYearShown(null);
          setChosenMonth(m);
          reset();
        }}
        onBack={() => setYearShown(null)}
      />
    );
  }

  // --- Actions sur la sélection -------------------------------------------
  const active = selectedRows.filter(isActive);
  const toPoint = active.filter((t) => t.status === "none");
  const toUnpoint = active.filter((t) => t.status === "cleared");
  const toReconcile = active.filter((t) => t.status !== "reconciled");
  const reconciledSel = selectedRows.filter((t) => t.status === "reconciled");
  const selAccounts = new Set(selectedRows.map((t) => t.accountId));

  const point = (list: TransactionRow[]) =>
    setStatus.mutate({ ids: list.map((t) => t.id), status: "cleared" });
  const unpoint = (list: TransactionRow[]) =>
    setStatus.mutate({ ids: list.map((t) => t.id), status: "none" });

  const actions: SelectionActions = {
    point: toPoint.length ? () => point(toPoint) : undefined,
    unpoint: toUnpoint.length ? () => unpoint(toUnpoint) : undefined,
    reconcile:
      toReconcile.length && selAccounts.size === 1
        ? () => setConfirm({ kind: "reconcile", rows: toReconcile })
        : undefined,
    reconcileBlocked:
      toReconcile.length && selAccounts.size > 1
        ? "Choisis un seul compte pour rapprocher"
        : undefined,
    unreconcile: reconciledSel.length
      ? () => setConfirm({ kind: "unreconcile", rows: reconciledSel })
      : undefined,
    edit:
      selectedRows.length === 1
        ? editable(selectedRows[0])
          ? () => setEntry({ kind: "edit", row: selectedRows[0] })
          : undefined
        : selectedRows.length > 1
          ? () => setBulk(selectedRows)
          : undefined,
    remove:
      selectedRows.length && reconciledSel.length === 0
        ? () => setConfirm({ kind: "delete", rows: selectedRows })
        : undefined,
    removeBlocked: reconciledSel.length
      ? "Une opération rapprochée ne se supprime pas : dé-rapproche-la d'abord"
      : undefined,
    applyRules: active.length
      ? () =>
          applyRules.mutate(
            active.map((t) => t.id),
            {
              onSuccess: (n) =>
                setNotice(
                  n === 0
                    ? "Aucune règle ne change ces opérations."
                    : `${plural(n, "opération modifiée", "opérations modifiées")} par les règles.`,
                ),
              onError: (e) => setNotice(errorMessage(e)),
            },
          )
      : undefined,
    createSchedule:
      selectedRows.length === 1 && editable(selectedRows[0])
        ? () => setScheduleFrom(selectedRows[0])
        : undefined,
    createRule:
      selectedRows.length === 1
        ? () =>
            void commands
              .ruleDraft(selectedRows[0].id)
              .then(setRuleDraft)
              .catch((e: unknown) => setNotice(errorMessage(e)))
        : undefined,
  };

  const onShortcut = (shortcut: LedgerShortcut) => {
    if (shortcut === "open") actions.edit?.();
    else if (shortcut === "delete") actions.remove?.();
    // P bascule : tout pointer, ou tout dé-pointer si tout l'est déjà.
    else if (toPoint.length) point(toPoint);
    else if (toUnpoint.length) unpoint(toUnpoint);
  };

  const renderMenu = () => (
    <>
      {actions.edit && (
        <ContextMenuItem onSelect={actions.edit}>
          {selectedRows.length > 1
            ? `Modifier les ${selectedRows.length} opérations…`
            : "Modifier…"}
        </ContextMenuItem>
      )}
      {actions.point && (
        <ContextMenuItem onSelect={actions.point}>
          Pointer
          <ContextMenuShortcut>P</ContextMenuShortcut>
        </ContextMenuItem>
      )}
      {actions.unpoint && (
        <ContextMenuItem onSelect={actions.unpoint}>
          Dé-pointer
          <ContextMenuShortcut>P</ContextMenuShortcut>
        </ContextMenuItem>
      )}
      {actions.reconcile && (
        <ContextMenuItem onSelect={actions.reconcile}>Rapprocher…</ContextMenuItem>
      )}
      {actions.unreconcile && (
        <ContextMenuItem onSelect={actions.unreconcile}>Dé-rapprocher…</ContextMenuItem>
      )}
      {(actions.createRule || actions.applyRules || actions.createSchedule) && (
        <ContextMenuSeparator />
      )}
      {actions.createSchedule && (
        <ContextMenuItem onSelect={actions.createSchedule}>Créer une échéance…</ContextMenuItem>
      )}
      {actions.createRule && (
        <ContextMenuItem onSelect={actions.createRule}>Créer une règle…</ContextMenuItem>
      )}
      {actions.applyRules && (
        <ContextMenuItem onSelect={actions.applyRules}>Appliquer les règles</ContextMenuItem>
      )}
      <ContextMenuSeparator />
      <ContextMenuItem
        variant="destructive"
        disabled={!actions.remove}
        onSelect={() => actions.remove?.()}
      >
        {selectedRows.length > 1
          ? `Supprimer les ${selectedRows.length} opérations…`
          : "Supprimer l'opération…"}
        <ContextMenuShortcut>Suppr</ContextMenuShortcut>
      </ContextMenuItem>
    </>
  );

  // --- Parcours du relevé ---------------------------------------------------
  const toCategorize = rows.filter(needsCategory).length;
  const toCheck = rows.filter(needsCheck).length;
  const pointed = rows.filter((t) => isActive(t) && t.status === "cleared");
  const reconciled = d?.summary.state === "reconciled";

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
    selection.clear();
    document
      .getElementById("operations-du-mois")
      ?.scrollIntoView({ behavior: "smooth", block: "start" });
  };

  const reconcilePointed = () => {
    setFilter("all");
    setQuery("");
    selection.replace(pointed.map((t) => t.id));
    setConfirm({ kind: "reconcile", rows: pointed });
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

  // --- Confirmations ----------------------------------------------------------
  const confirmTotal = confirm ? confirm.rows.reduce((sum, t) => sum + t.amount, 0) : 0;
  const confirmAccount = confirm ? open.find((a) => a.id === confirm.rows[0]?.accountId) : null;
  const confirmCurrency = confirmAccount?.currency ?? currency;
  const reconciledAfter =
    confirm?.kind === "reconcile" && confirmAccount
      ? confirmAccount.balanceReconciled + confirmTotal
      : null;

  const runConfirm = () => {
    if (!confirm) return;
    const ids = confirm.rows.map((t) => t.id);
    const n = ids.length;
    const done = (message: string) => () => {
      setConfirm(null);
      selection.clear();
      setNotice(message);
    };
    if (confirm.kind === "reconcile") {
      reconcile.mutate(ids, {
        onSuccess: (count) =>
          done(`${plural(count, "opération rapprochée", "opérations rapprochées")}.`)(),
      });
    } else if (confirm.kind === "unreconcile") {
      setStatus.mutate(
        { ids, status: "cleared" },
        {
          onSuccess: done(`${plural(n, "opération repassée", "opérations repassées")} en pointée.`),
        },
      );
    } else {
      remove.mutate(ids, {
        onSuccess: (count) =>
          done(`${plural(count, "opération supprimée", "opérations supprimées")}.`)(),
      });
    }
  };
  const confirmError = reconcile.error ?? remove.error ?? setStatus.error;

  return (
    <div className="flex flex-col">
      <div className="border-b border-border/70 bg-sidebar/60 px-8 pt-4 pb-3">
        <MonthRail
          months={rail}
          selected={month}
          onSelect={(m) => {
            setChosenMonth(m);
            reset();
          }}
        />
      </div>

      <div className="mx-auto flex w-full max-w-[1240px] flex-col gap-8 px-8 pt-8 pb-12">
        {month === null || !d ? (
          <div className="flex flex-col items-start gap-3 py-10">
            <div className="flex flex-col gap-1">
              <p className="font-medium">Aucune opération sur ce compte pour l'instant.</p>
              <p className="text-sm text-muted-foreground">
                Saisis ta première opération, ou choisis un autre compte.
              </p>
            </div>
            <div className="flex flex-wrap gap-2">
              <Button size="sm" onClick={() => void startImport()} title="Importer un relevé (I)">
                <FileDown />
                Importer un relevé
              </Button>
              <Button
                size="sm"
                variant="outline"
                onClick={startEntry}
                title="Ajouter une opération (N)"
              >
                <Plus />
                Ajouter une opération
              </Button>
            </div>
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
              <Button
                size="lg"
                variant="ghost"
                onClick={() => setYearShown(Number(month.slice(0, 4)))}
                title="Les 12 mois de l'année côte à côte"
                className="h-10 rounded-lg px-4"
              >
                <CalendarRange />
                Année {month.slice(0, 4)}
              </Button>
              <Button
                size="lg"
                variant="outline"
                onClick={() => void startImport()}
                title="Importer un relevé bancaire (I)"
                className="h-10 rounded-lg px-4"
              >
                <FileDown />
                Importer un relevé
              </Button>
              {accountId !== null && (
                <Button
                  size="lg"
                  variant="outline"
                  onClick={() => setStatementOpen(true)}
                  title="Comparer les soldes d'un relevé et rapprocher toute sa période"
                  className="h-10 rounded-lg px-4"
                >
                  <Scale />
                  Rapprocher un relevé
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
              ) : pointed.length > 0 && accountId !== null ? (
                <Button size="lg" onClick={reconcilePointed} className="h-10 rounded-lg px-5">
                  Rapprocher {plural(pointed.length, "opération pointée", "opérations pointées")}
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
        {d?.bankCheck && accountId !== null && (
          <BankCheckLine check={d.bankCheck} currency={currency} />
        )}
        {accountsStrip}

        {d && month && (
          <div className="grid grid-cols-1 gap-10 xl:grid-cols-[minmax(0,1fr)_300px]">
            <div className="flex min-w-0 flex-col gap-4">
              <MonthLedger
                title={`Opérations de ${monthName(month)}`}
                rows={visible}
                showBalance={accountId !== null}
                showAccount={accountId === null}
                emptyState={stepDone}
                currency={currency}
                selection={selection}
                onShortcut={onShortcut}
                renderMenu={renderMenu}
                onCategorize={(t, categoryId) => setCategory.mutate({ id: t.id, categoryId })}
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
                filter={filter}
                onFilter={(f) => {
                  setFilter(f);
                  selection.clear();
                }}
                query={query}
                onQuery={setQuery}
                counts={{ all: rows.length, uncategorized: toCategorize, unchecked: toCheck }}
              />
              {query.trim() && (
                <button
                  type="button"
                  onClick={() => setSearching(query.trim())}
                  className="self-start text-sm text-muted-foreground underline-offset-2 hover:text-foreground hover:underline"
                >
                  Chercher « {query.trim()} » dans tous les mois et tous les comptes →
                </button>
              )}
              {selectedRows.length > 0 && (
                <SelectionBar
                  rows={selectedRows}
                  currency={currency}
                  actions={actions}
                  onClear={selection.clear}
                />
              )}
            </div>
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

      {importPath && (
        <BankImportDialog
          path={importPath}
          onClose={() => setImportPath(null)}
          onImported={(outcomes) => {
            setImportPath(null);
            const last = outcomes.at(-1);
            if (last) {
              setChosenAccount(last.accountId);
              setChosenMonth(last.months.at(-1) ?? null);
            }
            reset();
            const created = outcomes.reduce((n, o) => n + o.created, 0);
            const linked = outcomes.reduce((n, o) => n + o.linked, 0);
            setNotice(
              [
                `${created} opération${created > 1 ? "s" : ""} importée${created > 1 ? "s" : ""}`,
                linked > 0 && `${linked} reliée${linked > 1 ? "s" : ""} à tes saisies`,
              ]
                .filter(Boolean)
                .join(", ") + (created > 0 ? ". Les nouvelles sont à pointer." : "."),
            );
          }}
        />
      )}
      {statementOpen && accountId !== null && month && (
        <StatementDialog
          accountId={accountId}
          accountName={open.find((a) => a.id === accountId)?.name ?? ""}
          currency={currency}
          month={month}
          onClose={() => setStatementOpen(false)}
          onSaved={(message) => {
            reset();
            setNotice(message);
          }}
        />
      )}
      {bulk && (
        <BulkEditDialog
          rows={bulk}
          onClose={() => setBulk(null)}
          onSaved={(message) => {
            setNotice(message);
            selection.clear();
          }}
        />
      )}
      {searching !== null && (
        <SearchDialog
          initialQuery={searching}
          onClose={() => setSearching(null)}
          onPick={(t) => {
            setSearching(null);
            setChosenAccount(accountId === null ? null : t.accountId);
            setChosenMonth(t.date.slice(0, 7));
            setFilter("all");
            setQuery("");
            setNotice(null);
            selection.clear();
            setPendingSelect(t.id);
          }}
        />
      )}
      {scheduleFrom && (
        <ScheduleDialog
          from={scheduleFrom}
          onClose={() => setScheduleFrom(null)}
          onSaved={setNotice}
        />
      )}
      {ruleDraft && (
        <RuleDialog draft={ruleDraft} onClose={() => setRuleDraft(null)} onSaved={setNotice} />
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

      <Dialog open={confirm !== null} onOpenChange={(o) => !o && setConfirm(null)}>
        <DialogContent
          className="sm:max-w-md"
          // Entrée confirme : le focus va sur le bouton d'action, pas sur la croix.
          onOpenAutoFocus={(e) => {
            e.preventDefault();
            document.getElementById("confirmer-action")?.focus();
          }}
        >
          {confirm && (
            <>
              <DialogHeader>
                <DialogTitle>
                  {confirm.kind === "reconcile"
                    ? `Rapprocher ${plural(confirm.rows.length, "opération", "opérations")} ?`
                    : confirm.kind === "unreconcile"
                      ? `Dé-rapprocher ${plural(confirm.rows.length, "opération", "opérations")} ?`
                      : `Supprimer ${plural(confirm.rows.length, "opération", "opérations")} ?`}
                </DialogTitle>
                <DialogDescription>
                  {confirm.kind === "reconcile"
                    ? "Vérifie que ce total correspond à ton relevé. Une fois rapprochées, les opérations sont verrouillées."
                    : confirm.kind === "unreconcile"
                      ? "Elles redeviendront « pointées » et pourront être modifiées. À faire seulement pour corriger une erreur."
                      : "Cette suppression est définitive."}
                </DialogDescription>
              </DialogHeader>

              <dl className="grid grid-cols-[1fr_auto] gap-y-2 rounded-lg bg-foreground/[0.04] px-4 py-3 text-sm">
                <dt className="text-muted-foreground">Total</dt>
                <dd className="text-right">
                  <Amount
                    cents={confirmTotal}
                    currency={confirmCurrency}
                    signed
                    tone
                    className="font-display text-[17px] font-semibold"
                  />
                </dd>
                {reconciledAfter !== null && (
                  <>
                    <dt className="text-muted-foreground">Solde rapproché après validation</dt>
                    <dd className="text-right font-medium">
                      <Amount cents={reconciledAfter} currency={confirmCurrency} />
                    </dd>
                  </>
                )}
              </dl>

              {confirmError && (
                <p role="alert" className="text-sm text-expense">
                  {errorMessage(confirmError)}
                </p>
              )}

              <DialogFooter>
                <DialogClose asChild>
                  <Button variant="outline">Annuler</Button>
                </DialogClose>
                <Button
                  id="confirmer-action"
                  variant={confirm.kind === "reconcile" ? "default" : "destructive"}
                  disabled={reconcile.isPending || remove.isPending || setStatus.isPending}
                  onClick={runConfirm}
                >
                  {confirm.kind === "reconcile"
                    ? "Rapprocher"
                    : confirm.kind === "unreconcile"
                      ? "Dé-rapprocher"
                      : "Supprimer"}
                </Button>
              </DialogFooter>
            </>
          )}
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
