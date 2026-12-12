import { useQuery } from "@tanstack/react-query";
import { ChevronLeft, ChevronRight, PiggyBank, Plus } from "lucide-react";
import { useState } from "react";
import { Amount } from "@/components/money/amount";
import { Button } from "@/components/ui/button";
import { BudgetDialog } from "@/features/budget/budget-dialog";
import { Feedback } from "@/features/referentiels/shared";
import { commands, type BudgetLine } from "@/lib/bindings";
import { formatMoney } from "@/lib/format";
import { monthTitle } from "@/lib/months";
import { cn } from "@/lib/utils";

type Editing = { line?: BudgetLine; categoryId?: number | null } | null;

/** Une catégorie : dépensé sur budget, et où on devrait en être (année). */
function Row({
  line,
  yearView,
  onEdit,
}: {
  line: BudgetLine;
  yearView: boolean;
  onEdit: () => void;
}) {
  const over = line.spent > line.budget;
  const rest = line.budget - line.spent;
  const scale = Math.max(line.budget, line.spent);
  return (
    <li>
      <button
        type="button"
        onClick={onEdit}
        className="group flex w-full flex-col gap-2 rounded-lg px-3 py-2.5 text-left hover:bg-foreground/[0.03] focus-visible:ring-2 focus-visible:ring-ring focus-visible:outline-none"
      >
        <span className="flex items-baseline justify-between gap-3 text-[14px]">
          <span className="truncate font-medium">{line.name}</span>
          <span className="shrink-0 tabular">
            {formatMoney(line.spent)}
            <span className="text-muted-foreground"> sur {formatMoney(line.budget)}</span>
            <span
              className={cn(
                "ml-3 inline-block min-w-28 text-right text-[13px]",
                over ? "text-expense" : "text-muted-foreground",
              )}
            >
              {over ? `dépassé de ${formatMoney(-rest)}` : `reste ${formatMoney(rest)}`}
            </span>
          </span>
        </span>
        <span className="relative h-2.5 rounded-full bg-foreground/[0.06]" aria-hidden="true">
          <span
            className={cn(
              "block h-full rounded-full",
              over ? "bg-expense/85" : "bg-primary/75 dark:bg-dot-soft/75",
            )}
            style={{ width: `${(Math.min(line.spent, scale) / scale) * 100}%` }}
          />
          {yearView && line.budgetToDate > 0 && line.budgetToDate < line.budget && (
            <span
              className="absolute -top-1 -bottom-1 w-0.5 rounded-full bg-foreground/60"
              style={{ left: `${(line.budgetToDate / scale) * 100}%` }}
              data-tip={`À ce jour : ${formatMoney(line.budgetToDate)}`}
            />
          )}
        </span>
      </button>
    </li>
  );
}

/**
 * Budget : ce que tu prévois de dépenser par catégorie, comparé à ce que tu
 * as dépensé, pour un mois ou pour l'année. Ce qui n'a pas de budget est
 * regroupé dans « Hors budget ».
 */
export function BudgetPage() {
  const now = new Date();
  const [year, setYear] = useState(now.getFullYear());
  const [month, setMonth] = useState<number | null>(now.getMonth() + 1);
  const [lastMonth, setLastMonth] = useState(now.getMonth() + 1);
  const [editing, setEditing] = useState<Editing>(null);
  const [notice, setNotice] = useState<string | null>(null);
  const view = useQuery({
    queryKey: ["wallet", "budget", year, month],
    queryFn: () => commands.budgetView(year, month),
    placeholderData: (previous) => previous,
  });
  const b = view.data;
  const yearView = month === null;
  const rest = b ? b.totalBudget - b.totalSpent : 0;

  const step = (delta: number) => {
    if (month === null) {
      setYear(year + delta);
      return;
    }
    const d = new Date(year, month - 1 + delta, 1);
    setYear(d.getFullYear());
    setMonth(d.getMonth() + 1);
    setLastMonth(d.getMonth() + 1);
  };
  const title =
    month === null ? String(year) : monthTitle(`${year}-${String(month).padStart(2, "0")}`);

  return (
    <div className="mx-auto flex w-full max-w-4xl flex-col gap-6 px-8 pt-10 pb-12">
      <div className="flex flex-wrap items-end justify-between gap-6">
        <div className="flex flex-col gap-3">
          <h1 className="font-display text-[36px] leading-none font-semibold tracking-[-0.035em]">
            Budget
          </h1>
          <div className="flex items-center gap-2">
            <Button
              variant="outline"
              size="icon"
              className="size-8"
              aria-label="Précédent"
              onClick={() => step(-1)}
            >
              <ChevronLeft />
            </Button>
            <span className="min-w-36 text-center text-[17px] font-semibold">{title}</span>
            <Button
              variant="outline"
              size="icon"
              className="size-8"
              aria-label="Suivant"
              onClick={() => step(1)}
            >
              <ChevronRight />
            </Button>
            <div
              role="radiogroup"
              aria-label="Période"
              className="ml-2 flex h-8 rounded-lg border border-input bg-card p-0.5"
            >
              {[
                { value: "month", label: "Mois" },
                { value: "year", label: "Année" },
              ].map((p) => (
                <button
                  key={p.value}
                  type="button"
                  role="radio"
                  aria-checked={(p.value === "year") === yearView}
                  onClick={() => setMonth(p.value === "year" ? null : lastMonth)}
                  className={cn(
                    "rounded-md px-2.5 text-[13px] text-muted-foreground focus-visible:ring-2 focus-visible:ring-ring focus-visible:outline-none",
                    (p.value === "year") === yearView &&
                      "bg-primary/[0.08] font-medium text-foreground",
                  )}
                >
                  {p.label}
                </button>
              ))}
            </div>
          </div>
        </div>
        <Button
          size="sm"
          onClick={() => setEditing({})}
          disabled={!b?.categories.some((c) => !c.budgeted)}
        >
          <Plus />
          Ajouter une catégorie
        </Button>
      </div>

      <Feedback error={view.error} notice={notice} />

      {b && b.lines.length > 0 && (
        <p className="flex flex-wrap items-baseline gap-x-6 gap-y-1 text-[15px] text-muted-foreground">
          <span>
            <Amount
              cents={Math.abs(rest)}
              className={cn(
                "font-display text-[22px] font-semibold",
                rest < 0 ? "text-expense" : "text-income",
              )}
            />{" "}
            {rest < 0 ? "de dépassement" : "restants"}
          </span>
          <span>
            Dépensé <Amount cents={b.totalSpent} className="font-medium text-foreground" /> sur{" "}
            <Amount cents={b.totalBudget} className="font-medium text-foreground" />
          </span>
          {b.unbudgetedSpent > 0 && (
            <span>
              Hors budget{" "}
              <Amount cents={b.unbudgetedSpent} className="font-medium text-foreground" />
            </span>
          )}
        </p>
      )}

      {b && b.lines.length === 0 ? (
        <div className="flex flex-col items-start gap-3 rounded-xl border border-dashed border-border px-6 py-10">
          <PiggyBank className="size-6 text-muted-foreground" aria-hidden="true" />
          <p className="font-medium">Pas encore de budget pour {year}.</p>
          <p className="max-w-[60ch] text-sm text-muted-foreground">
            Choisis une catégorie et ce que tu prévois d'y dépenser, par mois ou pour l'année.
            Releveo te propose ta moyenne des 12 derniers mois.
          </p>
          <Button size="sm" onClick={() => setEditing({})}>
            <Plus />
            Ajouter une catégorie
          </Button>
        </div>
      ) : (
        b && (
          <section
            aria-label="Catégories budgétées"
            className="rounded-xl border border-border bg-card p-2"
          >
            <ul className="flex flex-col">
              {b.lines.map((l) => (
                <Row
                  key={l.categoryId}
                  line={l}
                  yearView={yearView}
                  onEdit={() => setEditing({ line: l })}
                />
              ))}
            </ul>
            {yearView && (
              <p className="px-3 pt-1 pb-2 text-xs text-muted-foreground">
                Le trait marque où tu devrais en être à ce jour.
              </p>
            )}
          </section>
        )
      )}

      {b && b.unbudgeted.length > 0 && (
        <section aria-label="Hors budget" className="flex flex-col gap-3">
          <div className="flex items-baseline justify-between gap-3">
            <h2 className="text-[15px] font-semibold">Hors budget</h2>
            <span className="text-sm text-muted-foreground">
              <Amount cents={b.unbudgetedSpent} /> dépensés sans budget
            </span>
          </div>
          <ul className="overflow-hidden rounded-xl border border-border bg-card">
            {b.unbudgeted.map((u) => (
              <li
                key={u.categoryId ?? "none"}
                className="flex items-center justify-between gap-3 border-b border-border/50 px-4 py-2.5 text-[13.5px] last:border-0"
              >
                <span className={cn("truncate", !u.name && "text-muted-foreground")}>
                  {u.name ?? "Sans catégorie"}
                </span>
                <span className="flex shrink-0 items-center gap-4">
                  <Amount cents={u.spent} className="font-medium" />
                  {u.categoryId !== null ? (
                    <Button
                      size="sm"
                      variant="outline"
                      className="h-7"
                      onClick={() => setEditing({ categoryId: u.categoryId })}
                    >
                      Ajouter au budget
                    </Button>
                  ) : (
                    <span className="w-[8.5rem]" />
                  )}
                </span>
              </li>
            ))}
          </ul>
        </section>
      )}

      {editing && b && (
        <BudgetDialog
          year={year}
          month={month}
          line={editing.line}
          categoryId={editing.categoryId}
          categories={b.categories}
          onClose={() => setEditing(null)}
          onSaved={setNotice}
        />
      )}
    </div>
  );
}
