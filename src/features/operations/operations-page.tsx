import { Search } from "lucide-react";
import { useMemo, useState } from "react";
import { Amount } from "@/components/money/amount";
import { NEXT_STATUS } from "@/components/money/status";
import { StatusDot } from "@/components/money/status-dot";
import { DEMO_ACCOUNTS, DEMO_TRANSACTIONS, type DemoTransaction } from "@/features/demo/demo-data";
import { DemoNotice } from "@/features/demo/demo-notice";
import { byDateDesc } from "@/features/demo/demo-selectors";
import { formatLongDay } from "@/lib/format";
import { cn } from "@/lib/utils";

type Filter = "all" | "expense" | "income" | "unchecked";

const FILTERS: { value: Filter; label: string }[] = [
  { value: "all", label: "Toutes" },
  { value: "expense", label: "Dépenses" },
  { value: "income", label: "Revenus" },
  { value: "unchecked", label: "À pointer" },
];

const ACCOUNT = DEMO_ACCOUNTS[0];

function matches(t: DemoTransaction, filter: Filter, query: string) {
  if (filter === "expense" && t.amount >= 0) return false;
  if (filter === "income" && t.amount <= 0) return false;
  if (filter === "unchecked" && t.status !== "none") return false;
  if (!query) return true;
  const haystack = `${t.payee} ${t.category} ${t.memo ?? ""}`.toLowerCase();
  return query
    .toLowerCase()
    .split(/\s+/)
    .every((term) => haystack.includes(term));
}

export function OperationsPage() {
  const [filter, setFilter] = useState<Filter>("all");
  const [query, setQuery] = useState("");
  const [rows, setRows] = useState(() =>
    DEMO_TRANSACTIONS.filter((t) => t.accountId === ACCOUNT.id).sort(byDateDesc),
  );

  // Solde courant après chaque opération (de la plus récente à la plus ancienne).
  const runningBalance = useMemo(() => {
    const map = new Map<string, number>();
    let balance = ACCOUNT.balance;
    for (const t of rows) {
      map.set(t.id, balance);
      balance -= t.amount;
    }
    return map;
  }, [rows]);

  const visible = rows.filter((t) => matches(t, filter, query.trim()));
  const days = [...new Set(visible.map((t) => t.date))];
  const toCheck = rows.filter((t) => t.status === "none").length;

  const advance = (id: string) =>
    setRows((current) =>
      current.map((t) => (t.id === id ? { ...t, status: NEXT_STATUS[t.status] } : t)),
    );

  return (
    <div className="mx-auto flex max-w-[1080px] flex-col gap-6 px-10 pt-6 pb-12">
      <header className="flex flex-wrap items-end justify-between gap-6">
        <div className="flex flex-col gap-1">
          <h1 className="text-[28px] leading-tight font-semibold">{ACCOUNT.name}</h1>
          <p className="text-[15px] text-muted-foreground">
            Solde <Amount cents={ACCOUNT.balance} className="font-medium text-foreground" />
            {toCheck > 0 && `, ${toCheck} opérations à pointer`}
          </p>
        </div>

        <div className="flex flex-wrap items-center gap-3">
          <div
            role="radiogroup"
            aria-label="Filtrer les opérations"
            className="flex rounded-lg bg-foreground/[0.05] p-0.5"
          >
            {FILTERS.map((f) => (
              <button
                key={f.value}
                type="button"
                role="radio"
                aria-checked={filter === f.value}
                onClick={() => setFilter(f.value)}
                className={cn(
                  "h-7 rounded-md px-3 text-[13px] font-medium text-muted-foreground transition-colors",
                  "hover:text-foreground focus-visible:ring-2 focus-visible:ring-ring focus-visible:outline-none",
                  filter === f.value && "bg-card text-foreground shadow-sm",
                )}
              >
                {f.label}
              </button>
            ))}
          </div>
          <label className="flex h-8 w-56 items-center gap-2 rounded-lg border border-input bg-card px-2.5 focus-within:ring-2 focus-within:ring-ring">
            <Search className="size-3.5 text-muted-foreground" aria-hidden="true" />
            <span className="sr-only">Rechercher dans les opérations</span>
            <input
              value={query}
              onChange={(e) => setQuery(e.target.value)}
              placeholder="Tiers, catégorie, mémo…"
              className="min-w-0 flex-1 bg-transparent text-[13px] outline-none placeholder:text-muted-foreground"
            />
          </label>
        </div>
      </header>

      {visible.length === 0 ? (
        <div className="flex flex-col items-start gap-2 py-16">
          <p className="font-medium">Aucune opération ne correspond.</p>
          <p className="text-sm text-muted-foreground">
            Change le filtre ou efface la recherche pour tout revoir.
          </p>
        </div>
      ) : (
        <div className="rounded-xl border border-border bg-card">
          <div className="grid grid-cols-[2.5rem_minmax(0,1fr)_minmax(0,0.8fr)_8rem_8rem] border-b border-border px-3 py-2 text-xs text-muted-foreground">
            <span className="sr-only">Pointage</span>
            <span aria-hidden="true" />
            <span>Tiers</span>
            <span>Catégorie</span>
            <span className="text-right">Montant</span>
            <span className="text-right">Solde</span>
          </div>
          {days.map((date) => {
            const dayRows = visible.filter((t) => t.date === date);
            return (
              <section key={date} aria-label={formatLongDay(date)}>
                <h2 className="sticky top-0 z-10 border-b border-border/70 bg-card/95 px-6 pt-3 pb-1.5 font-sans text-[13px] font-semibold backdrop-blur">
                  {formatLongDay(date)}
                </h2>
                <ul>
                  {dayRows.map((t) => {
                    const [category, sub] = t.category.split(":");
                    return (
                      <li
                        key={t.id}
                        className="grid grid-cols-[2.5rem_minmax(0,1fr)_minmax(0,0.8fr)_8rem_8rem] items-center border-b border-border/50 px-3 py-1.5 text-sm transition-colors last:border-0 hover:bg-foreground/[0.025]"
                      >
                        <StatusDot status={t.status} onAdvance={() => advance(t.id)} />
                        <span className="min-w-0 truncate">
                          <span className="font-medium">{t.payee}</span>
                          {t.memo && <span className="text-muted-foreground">{`  ${t.memo}`}</span>}
                        </span>
                        <span className="min-w-0 truncate text-muted-foreground">
                          {sub ? (
                            <>
                              {category} <span className="text-muted-foreground/60">/</span> {sub}
                            </>
                          ) : (
                            category
                          )}
                        </span>
                        <Amount cents={t.amount} signed tone className="text-right font-medium" />
                        <Amount
                          cents={runningBalance.get(t.id) ?? 0}
                          className="text-right text-muted-foreground"
                        />
                      </li>
                    );
                  })}
                </ul>
              </section>
            );
          })}
        </div>
      )}
      <DemoNotice />
    </div>
  );
}
