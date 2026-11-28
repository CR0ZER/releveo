import { ChevronDown, Search } from "lucide-react";
import type { ReactNode } from "react";
import { Amount } from "@/components/money/amount";
import { StatusDot } from "@/components/money/status-dot";
import {
  DropdownMenu,
  DropdownMenuContent,
  DropdownMenuItem,
  DropdownMenuTrigger,
} from "@/components/ui/dropdown-menu";
import type { DemoTransaction } from "@/features/demo/demo-data";
import { formatShortDay } from "@/lib/format";
import { cn } from "@/lib/utils";

export type LedgerFilter = "all" | "uncategorized" | "unchecked";

const CATEGORY_CHOICES = [
  "Alimentation:Courses",
  "Cadeaux",
  "Logement:Divers",
  "Loisirs:Sport",
  "Loisirs:Sorties",
  "Revenus:Divers",
  "Santé:Pharmacie",
  "Transport:Carburant",
];

const COLUMNS = "grid-cols-[2.25rem_4.5rem_minmax(0,1.3fr)_minmax(0,1fr)_7.5rem_7.5rem]";

function CategoryCell({
  category,
  onPick,
}: {
  category: string;
  onPick: (category: string) => void;
}) {
  if (category) {
    const [main, sub] = category.split(":");
    return (
      <span className="min-w-0 truncate text-muted-foreground">
        {sub ? (
          <>
            {main} <span className="text-muted-foreground/50">/</span> {sub}
          </>
        ) : (
          main
        )}
      </span>
    );
  }
  return (
    <DropdownMenu>
      <DropdownMenuTrigger className="flex h-7 w-fit items-center gap-1.5 rounded-md border border-dashed border-expense/50 px-2 text-[12.5px] font-medium text-expense transition-colors hover:bg-expense/[0.06] focus-visible:ring-2 focus-visible:ring-ring focus-visible:outline-none">
        Choisir une catégorie
        <ChevronDown className="size-3.5" />
      </DropdownMenuTrigger>
      <DropdownMenuContent align="start" className="w-60">
        {CATEGORY_CHOICES.map((c) => (
          <DropdownMenuItem key={c} onSelect={() => onPick(c)}>
            {c.replace(":", " / ")}
          </DropdownMenuItem>
        ))}
      </DropdownMenuContent>
    </DropdownMenu>
  );
}

export function MonthLedger({
  title,
  rows,
  balances,
  filter,
  onFilter,
  query,
  onQuery,
  counts,
  onAdvance,
  onCategorize,
  emptyState,
}: {
  /** Remplace le message par défaut quand le filtre ne montre plus rien. */
  emptyState?: ReactNode;
  title: string;
  rows: DemoTransaction[];
  balances: Map<string, number>;
  filter: LedgerFilter;
  onFilter: (f: LedgerFilter) => void;
  query: string;
  onQuery: (q: string) => void;
  counts: { all: number; uncategorized: number; unchecked: number };
  onAdvance: (id: string) => void;
  onCategorize: (id: string, category: string) => void;
}) {
  const filters: { value: LedgerFilter; label: string; count: number }[] = [
    { value: "all", label: "Toutes", count: counts.all },
    { value: "uncategorized", label: "À catégoriser", count: counts.uncategorized },
    { value: "unchecked", label: "À pointer", count: counts.unchecked },
  ];

  return (
    <section aria-labelledby="operations-du-mois" className="flex min-w-0 flex-col gap-3">
      <div className="flex flex-wrap items-center justify-between gap-3">
        <h2 id="operations-du-mois" className="text-[15px] font-semibold">
          {title}
        </h2>
        <div className="flex flex-wrap items-center gap-2">
          <div
            role="radiogroup"
            aria-label="Filtrer"
            className="flex rounded-lg bg-foreground/[0.05] p-0.5"
          >
            {filters.map((f) => (
              <button
                key={f.value}
                type="button"
                role="radio"
                aria-checked={filter === f.value}
                onClick={() => onFilter(f.value)}
                className={cn(
                  "flex h-7 items-center gap-1.5 rounded-md px-2.5 text-[12.5px] font-medium text-muted-foreground transition-colors",
                  "hover:text-foreground focus-visible:ring-2 focus-visible:ring-ring focus-visible:outline-none",
                  filter === f.value && "bg-card text-foreground shadow-sm",
                )}
              >
                {f.label}
                <span className="text-muted-foreground tabular">{f.count}</span>
              </button>
            ))}
          </div>
          <label className="flex h-8 w-52 items-center gap-2 rounded-lg border border-input bg-card px-2.5 focus-within:ring-2 focus-within:ring-ring">
            <Search className="size-3.5 text-muted-foreground" aria-hidden="true" />
            <span className="sr-only">Rechercher dans les opérations du mois</span>
            <input
              value={query}
              onChange={(e) => onQuery(e.target.value)}
              placeholder="Tiers, catégorie, mémo…"
              className="min-w-0 flex-1 bg-transparent text-[13px] outline-none placeholder:text-muted-foreground"
            />
          </label>
        </div>
      </div>

      <div className="overflow-hidden rounded-xl border border-border bg-card">
        <div
          className={cn(
            "grid border-b border-border px-2 py-2 text-xs text-muted-foreground",
            COLUMNS,
          )}
        >
          <span>
            <span className="sr-only">Pointage</span>
          </span>
          <span>Date</span>
          <span>Tiers</span>
          <span>Catégorie</span>
          <span className="text-right">Montant</span>
          <span className="pr-2 text-right">Solde</span>
        </div>
        {rows.length === 0 ? (
          (emptyState ?? (
            <div className="flex flex-col items-start gap-1 px-5 py-10">
              <p className="font-medium">Rien à afficher avec ce filtre.</p>
              <p className="text-sm text-muted-foreground">
                Choisis « Toutes » ou efface la recherche pour revoir tout le mois.
              </p>
            </div>
          ))
        ) : (
          <ul>
            {rows.map((t) => (
              <li
                key={t.id}
                className={cn(
                  "grid min-h-10 items-center border-b border-border/50 px-2 text-[13.5px] transition-colors last:border-0 hover:bg-foreground/[0.025]",
                  COLUMNS,
                  !t.category && "bg-expense/[0.03]",
                )}
              >
                <StatusDot status={t.status} onAdvance={() => onAdvance(t.id)} />
                <span className="text-muted-foreground tabular">
                  {formatShortDay(t.date).replace(/^\S+ /, "")}
                </span>
                <span className="min-w-0 truncate pr-3">
                  <span className="font-medium">{t.payee}</span>
                  {t.memo && <span className="text-muted-foreground">{`  ${t.memo}`}</span>}
                </span>
                <CategoryCell category={t.category} onPick={(c) => onCategorize(t.id, c)} />
                <Amount cents={t.amount} signed tone className="text-right font-medium" />
                <Amount
                  cents={balances.get(t.id) ?? 0}
                  className="pr-2 text-right text-muted-foreground"
                />
              </li>
            ))}
          </ul>
        )}
      </div>
    </section>
  );
}
