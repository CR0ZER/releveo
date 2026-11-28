import { Check, FileUp } from "lucide-react";
import { useMemo, useState } from "react";
import { Amount } from "@/components/money/amount";
import { NEXT_STATUS } from "@/components/money/status";
import { Button } from "@/components/ui/button";
import {
  DEMO_ACCOUNTS,
  DEMO_CURRENT_MONTH,
  DEMO_TRANSACTIONS,
  type MonthState,
} from "@/features/demo/demo-data";
import { DemoNotice } from "@/features/demo/demo-notice";
import {
  monthName,
  months,
  monthSummary,
  monthTitle,
  spendingByCategory,
} from "@/features/demo/demo-selectors";
import { CategoryBreakdown } from "@/features/releves/category-breakdown";
import { type LedgerFilter, MonthLedger } from "@/features/releves/month-ledger";
import { MonthRail } from "@/features/releves/month-rail";
import { type Step, StatementSteps } from "@/features/releves/statement-steps";
import { cn } from "@/lib/utils";

const ACCOUNT = DEMO_ACCOUNTS[0];

function matches(category: string, payee: string, memo: string | undefined, query: string) {
  const haystack = `${payee} ${category} ${memo ?? ""}`.toLowerCase();
  return query
    .toLowerCase()
    .split(/\s+/)
    .filter(Boolean)
    .every((term) => haystack.includes(term));
}

function AccountsStrip({ selected }: { selected: string }) {
  return (
    <ul aria-label="Comptes" className="flex flex-wrap gap-2">
      {DEMO_ACCOUNTS.map((a) => (
        <li key={a.id}>
          <span
            className={cn(
              "flex h-8 items-center gap-2.5 rounded-full border px-3 text-[13px]",
              a.id === selected
                ? "border-primary/40 bg-primary/[0.06] text-foreground dark:border-dot-soft/40 dark:bg-dot-soft/10"
                : "border-border text-muted-foreground",
            )}
          >
            <span className={cn(a.id === selected && "font-medium")}>{a.name}</span>
            <Amount cents={a.balance} className="text-foreground/80" />
          </span>
        </li>
      ))}
    </ul>
  );
}

export function RelevesPage() {
  const [month, setMonth] = useState(DEMO_CURRENT_MONTH);
  const [rows, setRows] = useState(DEMO_TRANSACTIONS);
  const [closed, setClosed] = useState(false);
  const [filter, setFilter] = useState<LedgerFilter>("all");
  const [query, setQuery] = useState("");

  const isCurrent = month === DEMO_CURRENT_MONTH;
  const monthRows = useMemo(
    () =>
      rows
        .filter((t) => t.date.startsWith(month))
        .sort((a, b) => b.date.localeCompare(a.date) || b.id.localeCompare(a.id)),
    [rows, month],
  );

  // Solde après chaque opération (de la plus récente à la plus ancienne).
  const balances = useMemo(() => {
    const map = new Map<string, number>();
    let balance = ACCOUNT.balance;
    for (const t of monthRows) {
      map.set(t.id, balance);
      balance -= t.amount;
    }
    return map;
  }, [monthRows]);

  const summary = monthSummary(month);
  const toCategorize = monthRows.filter((t) => !t.category).length;
  const toCheck = monthRows.filter((t) => t.status === "none").length;
  const state: MonthState = isCurrent && closed ? "reconciled" : summary.state;
  const railMonths = months().map((m) => (m.month === month && isCurrent ? { ...m, state } : m));

  const steps: Step[] =
    state === "reconciled"
      ? [
          { label: "Importé", done: true },
          { label: "Catégorisé", done: true },
          { label: "Pointé", done: true },
          { label: "Rapproché", done: true },
        ]
      : [
          { label: "Importé", detail: `${monthRows.length} opérations`, done: true },
          {
            label: "Catégoriser",
            detail: toCategorize ? String(toCategorize) : undefined,
            done: toCategorize === 0,
          },
          { label: "Pointer", detail: toCheck ? String(toCheck) : undefined, done: toCheck === 0 },
          { label: "Rapprocher avec le relevé", done: false },
        ];

  const showLedger = (f: LedgerFilter) => {
    setFilter(f);
    setQuery("");
    document
      .getElementById("operations-du-mois")
      ?.scrollIntoView({ behavior: "smooth", block: "start" });
  };

  const next =
    state === "reconciled"
      ? null
      : toCategorize > 0
        ? {
            label: `Catégoriser ${toCategorize} opération${toCategorize > 1 ? "s" : ""}`,
            run: () => showLedger("uncategorized"),
          }
        : toCheck > 0
          ? {
              label: `Pointer ${toCheck} opération${toCheck > 1 ? "s" : ""}`,
              run: () => showLedger("unchecked"),
            }
          : {
              label: "Rapprocher avec le relevé",
              run: () => {
                setRows((all) =>
                  all.map((t) => (t.date.startsWith(month) ? { ...t, status: "reconciled" } : t)),
                );
                setClosed(true);
              },
            };

  const visible = monthRows.filter((t) => {
    if (filter === "uncategorized" && t.category) return false;
    if (filter === "unchecked" && t.status !== "none") return false;
    return matches(t.category, t.payee, t.memo, query.trim());
  });

  // Quand un filtre d'étape est vidé, on félicite et on propose l'étape suivante.
  const stepDone =
    !query.trim() &&
    ((filter === "uncategorized" && toCategorize === 0) ||
      (filter === "unchecked" && toCheck === 0)) ? (
      <div className="flex flex-col items-start gap-3 px-5 py-10">
        <p className="flex items-center gap-2 font-medium">
          <Check className="size-4 text-income" strokeWidth={2.5} aria-hidden="true" />
          {filter === "uncategorized" ? "Tout est catégorisé." : "Tout est pointé."}
        </p>
        {next && (
          <Button variant="outline" onClick={next.run}>
            {next.label}
          </Button>
        )}
      </div>
    ) : undefined;

  return (
    <div className="flex flex-col">
      <div className="border-b border-border/70 bg-sidebar/60 px-8 pt-4 pb-3">
        <MonthRail months={railMonths} selected={month} onSelect={setMonth} />
      </div>

      <div className="mx-auto flex w-full max-w-[1240px] flex-col gap-8 px-8 pt-8 pb-12">
        <header className="flex flex-wrap items-start justify-between gap-6">
          <div className="flex flex-col gap-3">
            <h1 className="font-display text-[44px] leading-none font-semibold tracking-[-0.035em]">
              {monthTitle(month)}
            </h1>
            <p className="flex flex-wrap items-baseline gap-x-6 gap-y-1 text-[15px] text-muted-foreground">
              <span>
                <Amount
                  cents={summary.net}
                  signed
                  tone
                  className="font-display text-[22px] font-semibold"
                />{" "}
                sur le mois
              </span>
              <span>
                Entrées <Amount cents={summary.income} className="font-medium text-foreground" />
              </span>
              <span>
                Sorties <Amount cents={summary.expense} className="font-medium text-foreground" />
              </span>
            </p>
          </div>
          {next ? (
            <Button size="lg" onClick={next.run} className="h-10 rounded-lg px-5">
              {next.label}
            </Button>
          ) : (
            <Button size="lg" variant="outline" disabled className="h-10 rounded-lg px-5">
              <FileUp />
              Importer le relevé suivant
            </Button>
          )}
        </header>

        <StatementSteps steps={steps} />
        <AccountsStrip selected={ACCOUNT.id} />

        {summary.detailed ? (
          <div className="grid grid-cols-1 gap-10 xl:grid-cols-[minmax(0,1fr)_300px]">
            <MonthLedger
              title={`Opérations de ${monthName(month)}`}
              rows={visible}
              emptyState={stepDone}
              balances={balances}
              filter={filter}
              onFilter={setFilter}
              query={query}
              onQuery={setQuery}
              counts={{ all: monthRows.length, uncategorized: toCategorize, unchecked: toCheck }}
              onAdvance={(id) =>
                setRows((all) =>
                  all.map((t) => (t.id === id ? { ...t, status: NEXT_STATUS[t.status] } : t)),
                )
              }
              onCategorize={(id, category) =>
                setRows((all) => all.map((t) => (t.id === id ? { ...t, category } : t)))
              }
            />
            <CategoryBreakdown items={spendingByCategory(monthRows)} />
          </div>
        ) : (
          <div className="flex flex-col items-start gap-1 rounded-xl border border-dashed border-border px-6 py-10">
            <p className="font-medium">Ce mois est rapproché.</p>
            <p className="text-sm text-muted-foreground">
              Dans les données d'exemple, seul novembre est détaillé. Avec tes vrais relevés, chaque
              mois affichera ses opérations et ses catégories.
            </p>
          </div>
        )}
        <DemoNotice />
      </div>
    </div>
  );
}
