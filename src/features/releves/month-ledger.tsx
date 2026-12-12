import { Search, Split } from "lucide-react";
import type { KeyboardEvent, ReactNode } from "react";
import { Amount } from "@/components/money/amount";
import type { Status } from "@/components/money/status";
import { StatusDot } from "@/components/money/status-dot";
import { ContextMenu, ContextMenuContent, ContextMenuTrigger } from "@/components/ui/context-menu";
import { CategoryPicker } from "@/features/releves/category-picker";
import { isActive, needsCategory } from "@/features/releves/transaction-state";
import type { Selection } from "@/features/releves/use-selection";
import type { TransactionRow } from "@/features/wallet/queries";
import { formatMoney, formatShortDay } from "@/lib/format";
import { FlagMark } from "@/features/releves/flag-mark";
import { cn } from "@/lib/utils";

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
      <span className="w-fit max-w-full truncate rounded-md border border-dashed border-expense/50 px-2 py-0.5 text-[12.5px] font-medium whitespace-nowrap text-expense">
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

/** Raccourcis du registre, traités par la page. */
export type LedgerShortcut = "point" | "delete" | "open";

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
  onCategorize,
  actions,
  selection,
  onShortcut,
  renderMenu,
}: {
  /** Boutons affichés à côté du titre (ajout d'une opération…). */
  actions?: ReactNode;
  /** Choix d'une catégorie dans la ligne ; absent = lecture seule. */
  onCategorize?: (t: TransactionRow, categoryId: number | null) => void;
  /** Sélection des lignes (clic, Ctrl, Maj, clavier). */
  selection: Selection;
  /** Raccourci clavier ou double-clic, appliqué à la sélection. */
  onShortcut: (shortcut: LedgerShortcut) => void;
  /** Contenu du menu du clic droit, pour la sélection en cours. */
  renderMenu: () => ReactNode;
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
    ? "grid-cols-[2.25rem_4.5rem_minmax(0,0.9fr)_minmax(0,1.15fr)_minmax(0,1.4fr)_6.5rem_6.5rem]"
    : "grid-cols-[2.25rem_4.5rem_minmax(0,0.9fr)_minmax(0,1.15fr)_minmax(0,1.4fr)_6.5rem]";

  const order = rows.map((t) => t.id);
  const { selected, active } = selection;

  const move = (delta: number, extend: boolean) => {
    if (order.length === 0) return;
    const index = active === null ? (delta > 0 ? -1 : order.length) : order.indexOf(active);
    const next = order[Math.min(order.length - 1, Math.max(0, index + delta))];
    selection.select(next, extend ? "range" : "single");
    document.getElementById(`op-${next}`)?.scrollIntoView({ block: "nearest" });
  };

  const onKeyDown = (e: KeyboardEvent<HTMLUListElement>) => {
    const key = e.key.toLowerCase();
    if (e.key === "ArrowDown" || e.key === "ArrowUp") {
      e.preventDefault();
      move(e.key === "ArrowDown" ? 1 : -1, e.shiftKey);
    } else if (key === "a" && (e.ctrlKey || e.metaKey)) {
      e.preventDefault();
      selection.selectAll();
    } else if (e.key === "Escape") {
      selection.clear();
    } else if (e.key === " " && active !== null) {
      e.preventDefault();
      selection.select(active, "toggle");
    } else if (e.key === "Enter") {
      e.preventDefault();
      onShortcut("open");
    } else if (key === "p" && !e.ctrlKey && !e.metaKey && !e.altKey) {
      e.preventDefault();
      onShortcut("point");
    } else if (e.key === "Delete") {
      e.preventDefault();
      onShortcut("delete");
    }
  };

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
            <span className="sr-only">Rechercher dans ces opérations</span>
            <input
              value={query}
              onChange={(e) => onQuery(e.target.value)}
              placeholder="Tiers, catégorie, description…"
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
          <span>Description</span>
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
          <ContextMenu>
            <ContextMenuTrigger asChild>
              <ul
                role="listbox"
                aria-label={title}
                aria-multiselectable="true"
                aria-activedescendant={active !== null ? `op-${active}` : undefined}
                tabIndex={0}
                onKeyDown={onKeyDown}
                className="outline-none focus-visible:ring-2 focus-visible:ring-ring focus-visible:ring-inset"
              >
                {rows.map((t) => {
                  const muted = !isActive(t);
                  const isSelected = selected.has(t.id);
                  return (
                    <li
                      key={t.id}
                      id={`op-${t.id}`}
                      role="option"
                      aria-selected={isSelected}
                      aria-label={[
                        formatShortDay(t.date),
                        t.payee ?? "sans tiers",
                        t.memo,
                        formatMoney(t.amount, { signed: true, currency }),
                      ]
                        .filter(Boolean)
                        .join(", ")}
                      onClick={(e) =>
                        selection.select(
                          t.id,
                          e.shiftKey ? "range" : e.ctrlKey || e.metaKey ? "toggle" : "single",
                        )
                      }
                      onDoubleClick={() => {
                        selection.select(t.id, "single");
                        onShortcut("open");
                      }}
                      onContextMenu={() => {
                        if (!isSelected) selection.select(t.id, "single");
                      }}
                      className={cn(
                        "relative grid min-h-10 cursor-default items-center border-b border-border/50 px-2 text-[13.5px] transition-colors last:border-0",
                        columns,
                        !isSelected && "hover:bg-foreground/[0.03]",
                        !isSelected && needsCategory(t) && "bg-expense/[0.03]",
                        isSelected &&
                          "bg-primary/[0.09] before:absolute before:inset-y-0 before:left-0 before:w-0.5 before:bg-primary dark:bg-dot-soft/[0.12] dark:before:bg-dot-soft",
                        active === t.id && "outline-1 -outline-offset-1 outline-primary/30",
                        muted && "text-muted-foreground",
                      )}
                    >
                      <StatusDot status={dotStatus(t.status)} className="justify-self-center" />
                      <span className="text-muted-foreground tabular">
                        {formatShortDay(t.date).replace(/^\S+ /, "")}
                      </span>
                      <span
                        className="min-w-0 truncate pr-3"
                        data-tip={t.payee ?? undefined}
                        data-tip-overflow
                      >
                        <FlagMark flag={t.flag} className="-mt-0.5 mr-1.5" />
                        {t.payee ? (
                          <span
                            className={cn("font-medium", t.status === "void" && "line-through")}
                          >
                            {t.payee}
                          </span>
                        ) : (
                          <span className="text-muted-foreground/70">Sans tiers</span>
                        )}
                        {showAccount && (
                          <span className="ml-2 text-xs text-muted-foreground">
                            {t.accountName}
                          </span>
                        )}
                      </span>
                      <CategoryCell
                        t={t}
                        onCategorize={onCategorize ? (id) => onCategorize(t, id) : undefined}
                      />
                      <span
                        className={cn(
                          "min-w-0 truncate pr-3",
                          !t.payee && "text-foreground",
                          t.payee && !muted && "text-foreground/80",
                        )}
                        data-tip={t.memo ?? undefined}
                        data-tip-overflow
                      >
                        {t.pending && (
                          <span className="mr-2 rounded-full bg-foreground/[0.07] px-1.5 py-px text-[11px] text-muted-foreground">
                            en attente
                          </span>
                        )}
                        <span className={cn(t.status === "void" && "line-through")}>{t.memo}</span>
                        {t.status === "remind" && (
                          <span className="ml-2 text-xs text-muted-foreground">(rappel)</span>
                        )}
                        {t.status === "void" && (
                          <span className="ml-2 text-xs text-muted-foreground">(annulée)</span>
                        )}
                      </span>
                      <Amount
                        cents={t.amount}
                        currency={currency}
                        signed
                        tone={!muted}
                        className={cn(
                          "text-right font-medium",
                          t.status === "void" && "line-through",
                        )}
                      />
                      {showBalance && (
                        <Amount
                          cents={t.runningBalance}
                          currency={currency}
                          className="discret pr-2 text-right text-muted-foreground"
                        />
                      )}
                    </li>
                  );
                })}
              </ul>
            </ContextMenuTrigger>
            <ContextMenuContent className="w-64">{renderMenu()}</ContextMenuContent>
          </ContextMenu>
        )}
      </div>
    </section>
  );
}
