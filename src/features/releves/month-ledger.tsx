import { Search, Split } from "lucide-react";
import type { ReactNode } from "react";
import { Amount } from "@/components/money/amount";
import type { Status } from "@/components/money/status";
import { StatusDot } from "@/components/money/status-dot";
import { CategoryPicker } from "@/features/releves/category-picker";
import { isActive, needsCategory } from "@/features/releves/transaction-state";
import type { TransactionRow } from "@/features/wallet/queries";
import { formatShortDay } from "@/lib/format";
import { cn } from "@/lib/utils";

/** Modifiable dans le formulaire : ni rapprochée, ni ventilée, ni virement. */
function editable(t: TransactionRow) {
  return t.status !== "reconciled" && t.splitCount === 0 && !t.isTransfer;
}

export type LedgerFilter = "all" | "uncategorized" | "unchecked";

/** Statut affiché par le point : les rappels et annulées ont leur propre mention. */
function dotStatus(status: string): Status {
  return status === "cleared" || status === "reconciled" ? status : "none";
}

function categoryLabel(category: string) {
  const [main, sub] = category.split(":");
  return sub ? (
    <>
      {main} <span className="text-muted-foreground/50">/</span> {sub}
    </>
  ) : (
    main
  );
}

function CategoryCell({
  t,
  onCategorize,
}: {
  t: TransactionRow;
  onCategorize?: (categoryId: number | null) => void;
}) {
  if (t.isTransfer) {
    return <span className="text-muted-foreground">Virement interne</span>;
  }
  if (t.splitCount > 0) {
    return (
      <span className="flex items-center gap-1.5 text-muted-foreground">
        <Split className="size-3.5" aria-hidden="true" />
        Ventilée en {t.splitCount}
      </span>
    );
  }
  const content = !t.category ? (
    needsCategory(t) ? (
      <span className="w-fit rounded-md border border-dashed border-expense/50 px-2 py-0.5 text-[12.5px] font-medium text-expense">
        {onCategorize ? "Choisir une catégorie" : "À catégoriser"}
      </span>
    ) : (
      <span className="text-muted-foreground/60">Sans catégorie</span>
    )
  ) : (
    <span className="min-w-0 truncate text-muted-foreground">{categoryLabel(t.category)}</span>
  );

  if (!onCategorize || !isActive(t)) return content;
  return (
    <CategoryPicker
      value={t.category}
      income={t.amount > 0}
      onSelect={onCategorize}
      triggerClassName="-ml-1 px-1 py-0.5 hover:bg-foreground/[0.05]"
    >
      {content}
    </CategoryPicker>
  );
}

export function MonthLedger({
  title,
  rows,
  showBalance,
  showAccount,
  filter,
  onFilter,
  query,
  onQuery,
  counts,
  emptyState,
  currency = "EUR",
  onAdvance,
  onCategorize,
  onEdit,
  actions,
}: {
  /** Ouvre la modification d'une opération ; absent = lecture seule. */
  onEdit?: (t: TransactionRow) => void;
  /** Boutons affichés à côté du titre (ajout d'une opération…). */
  actions?: ReactNode;
  /** Clic sur le point de pointage ; absent = lecture seule. */
  onAdvance?: (t: TransactionRow) => void;
  /** Choix d'une catégorie dans la ligne ; absent = lecture seule. */
  onCategorize?: (t: TransactionRow, categoryId: number | null) => void;
  /** Devise du compte affiché. */
  currency?: string;
  title: string;
  rows: TransactionRow[];
  /** Le solde courant n'a de sens que pour un seul compte. */
  showBalance: boolean;
  showAccount: boolean;
  filter: LedgerFilter;
  onFilter: (f: LedgerFilter) => void;
  query: string;
  onQuery: (q: string) => void;
  counts: { all: number; uncategorized: number; unchecked: number };
  /** Remplace le message par défaut quand le filtre ne montre plus rien. */
  emptyState?: ReactNode;
}) {
  const filters: { value: LedgerFilter; label: string; count: number }[] = [
    { value: "all", label: "Toutes", count: counts.all },
    { value: "uncategorized", label: "À catégoriser", count: counts.uncategorized },
    { value: "unchecked", label: "À pointer", count: counts.unchecked },
  ];
  const columns = showBalance
    ? "grid-cols-[2.25rem_4.5rem_minmax(0,1.3fr)_minmax(0,1fr)_7.5rem_7.5rem]"
    : "grid-cols-[2.25rem_4.5rem_minmax(0,1.3fr)_minmax(0,1fr)_7.5rem]";

  return (
    <section aria-labelledby="operations-du-mois" className="flex min-w-0 flex-col gap-3">
      <div className="flex flex-wrap items-center justify-between gap-3">
        <div className="flex items-center gap-3">
          <h2 id="operations-du-mois" className="text-[15px] font-semibold">
            {title}
          </h2>
          {actions}
        </div>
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
            columns,
          )}
        >
          <span>
            <span className="sr-only">Pointage</span>
          </span>
          <span>Date</span>
          <span>Tiers</span>
          <span>Catégorie</span>
          <span className="text-right">Montant</span>
          {showBalance && <span className="pr-2 text-right">Solde</span>}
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
            {rows.map((t) => {
              const muted = !isActive(t);
              return (
                <li
                  key={t.id}
                  className={cn(
                    "grid min-h-10 items-center border-b border-border/50 px-2 text-[13.5px] transition-colors last:border-0 hover:bg-foreground/[0.025]",
                    columns,
                    needsCategory(t) && "bg-expense/[0.03]",
                    muted && "text-muted-foreground",
                  )}
                >
                  <StatusDot
                    status={dotStatus(t.status)}
                    onAdvance={onAdvance && !muted ? () => onAdvance(t) : undefined}
                    className="justify-self-center"
                  />
                  <span className="text-muted-foreground tabular">
                    {formatShortDay(t.date).replace(/^\S+ /, "")}
                  </span>
                  {onEdit && editable(t) ? (
                    <button
                      type="button"
                      onClick={() => onEdit(t)}
                      title="Modifier l'opération"
                      className="-ml-1 min-w-0 truncate rounded-md px-1 py-0.5 pr-3 text-left hover:bg-foreground/[0.05] focus-visible:ring-2 focus-visible:ring-ring focus-visible:outline-none"
                    >
                      <span className={cn("font-medium", t.status === "void" && "line-through")}>
                        {t.payee ?? t.memo ?? "Sans tiers"}
                      </span>
                      {t.payee && t.memo && (
                        <span className="text-muted-foreground">{`  ${t.memo}`}</span>
                      )}
                      {t.status === "remind" && (
                        <span className="ml-2 text-xs text-muted-foreground">(rappel)</span>
                      )}
                      {t.status === "void" && (
                        <span className="ml-2 text-xs text-muted-foreground">(annulée)</span>
                      )}
                      {showAccount && (
                        <span className="ml-2 text-xs text-muted-foreground">{t.accountName}</span>
                      )}
                    </button>
                  ) : (
                    <span className="min-w-0 truncate pr-3">
                      <span className={cn("font-medium", t.status === "void" && "line-through")}>
                        {t.payee ?? t.memo ?? "Sans tiers"}
                      </span>
                      {t.payee && t.memo && (
                        <span className="text-muted-foreground">{`  ${t.memo}`}</span>
                      )}
                      {t.status === "remind" && (
                        <span className="ml-2 text-xs text-muted-foreground">(rappel)</span>
                      )}
                      {t.status === "void" && (
                        <span className="ml-2 text-xs text-muted-foreground">(annulée)</span>
                      )}
                      {showAccount && (
                        <span className="ml-2 text-xs text-muted-foreground">{t.accountName}</span>
                      )}
                    </span>
                  )}
                  <CategoryCell
                    t={t}
                    onCategorize={onCategorize ? (id) => onCategorize(t, id) : undefined}
                  />
                  <Amount
                    cents={t.amount}
                    currency={currency}
                    signed
                    tone={!muted}
                    className={cn("text-right font-medium", t.status === "void" && "line-through")}
                  />
                  {showBalance && (
                    <Amount
                      cents={t.runningBalance}
                      currency={currency}
                      className="pr-2 text-right text-muted-foreground"
                    />
                  )}
                </li>
              );
            })}
          </ul>
        )}
      </div>
    </section>
  );
}
