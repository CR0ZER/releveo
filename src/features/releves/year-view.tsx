import { useQuery } from "@tanstack/react-query";
import { ArrowLeft, ChevronDown, ChevronLeft, ChevronRight } from "lucide-react";
import { type ReactNode, useState } from "react";
import { Amount } from "@/components/money/amount";
import { Button } from "@/components/ui/button";
import {
  commands,
  type YearCategoryRow_Serialize as YearCategoryRow,
  type YearView_Serialize as YearViewData,
} from "@/lib/bindings";
import { errorMessage } from "@/lib/errors";
import { cn } from "@/lib/utils";

const MONTHS = [
  "janv.",
  "févr.",
  "mars",
  "avr.",
  "mai",
  "juin",
  "juil.",
  "août",
  "sept.",
  "oct.",
  "nov.",
  "déc.",
];

const whole = new Intl.NumberFormat("fr-FR", { maximumFractionDigits: 0 });
/** Centimes → euros entiers, sans symbole (« 1 235 »), pour les tableaux. */
const euros = (cents: number) => whole.format(Math.round(cents / 100));

/** « +12 % » entre deux totaux, `null` si l'année d'avant est vide. */
function change(now: number, before: number) {
  if (before === 0) return null;
  return Math.round(((now - before) / Math.abs(before)) * 100);
}

function useYearView(year: number, accountId: number | null) {
  return useQuery({
    queryKey: ["wallet", "year", year, accountId],
    queryFn: () => commands.yearView(year, accountId),
    placeholderData: (previous) => previous,
  });
}

function Cell({ cents, muted, className }: { cents: number; muted?: boolean; className?: string }) {
  return (
    <td
      className={cn(
        "px-2 py-1.5 text-right whitespace-nowrap tabular",
        cents === 0 && "text-muted-foreground/50",
        muted && "text-muted-foreground/60",
        className,
      )}
    >
      {cents === 0 ? "–" : euros(cents)}
    </td>
  );
}

/** En-tête des tableaux : les 12 mois (un clic ouvre le relevé), puis le total. */
function MonthHeader({
  first,
  data,
  onOpenMonth,
  extra,
}: {
  first: string;
  data: YearViewData;
  onOpenMonth: (month: string) => void;
  extra?: ReactNode;
}) {
  return (
    <thead>
      <tr className="border-b border-border text-xs text-muted-foreground">
        <th scope="col" className="w-48 px-3 py-2 text-left font-medium">
          {first}
        </th>
        {data.months.map((m, i) => (
          <th key={m.month} scope="col" className="px-2 py-2 text-right font-medium">
            <button
              type="button"
              onClick={() => onOpenMonth(m.month)}
              disabled={m.future || m.count === 0}
              className="hover:text-foreground hover:underline disabled:no-underline disabled:opacity-50"
            >
              {MONTHS[i]}
            </button>
          </th>
        ))}
        <th scope="col" className="px-3 py-2 text-right font-medium text-foreground">
          Total
        </th>
        {extra}
      </tr>
    </thead>
  );
}

/** Sens d'affichage d'une catégorie : les dépenses en positif. */
const shown = (row: YearCategoryRow, cents: number) => (row.kind === "income" ? cents : -cents);

function CategoryTable({
  data,
  onOpenMonth,
}: {
  data: YearViewData;
  onOpenMonth: (month: string) => void;
}) {
  const [open, setOpen] = useState<Set<number>>(new Set());
  const sections = [
    { kind: "income", title: "Revenus" },
    { kind: "expense", title: "Dépenses" },
    { kind: "none", title: "Sans catégorie" },
  ] as const;
  const hasChildren = (id: number | null) =>
    id !== null && data.categories.some((c) => c.parentId === id);
  const toggle = (id: number) =>
    setOpen((s) => {
      const next = new Set(s);
      if (next.has(id)) next.delete(id);
      else next.add(id);
      return next;
    });

  return (
    <div className="overflow-x-auto rounded-xl border border-border bg-card">
      <table className="w-full min-w-[1000px] border-collapse text-[12.5px]">
        <MonthHeader
          first="Catégorie"
          data={data}
          onOpenMonth={onOpenMonth}
          extra={
            data.previous && (
              <th scope="col" className="px-3 py-2 text-right font-medium">
                vs {data.year - 1}
              </th>
            )
          }
        />
        {sections.map((section) => {
          const rows = data.categories.filter((c) => c.kind === section.kind);
          if (rows.length === 0) return null;
          return (
            <tbody key={section.kind} className="border-b border-border last:border-0">
              {section.kind !== "none" && (
                <tr className="bg-foreground/[0.03]">
                  <th
                    scope="rowgroup"
                    colSpan={14 + (data.previous ? 1 : 0)}
                    className="px-3 py-1.5 text-left text-xs font-semibold text-muted-foreground"
                  >
                    {section.title}
                  </th>
                </tr>
              )}
              {rows.map((r) => {
                if (r.parentId !== null && !open.has(r.parentId)) return null;
                const expandable = hasChildren(r.categoryId);
                const pct = change(shown(r, r.total), shown(r, r.previousTotal));
                const worse = pct !== null && (r.kind === "income" ? pct < 0 : pct > 0);
                return (
                  <tr
                    key={r.categoryId ?? "none"}
                    className={cn(
                      "border-t border-border/40",
                      r.parentId !== null && "text-muted-foreground",
                    )}
                  >
                    <th scope="row" className="px-3 py-1.5 text-left font-normal">
                      {expandable && r.categoryId !== null ? (
                        <button
                          type="button"
                          onClick={() => toggle(r.categoryId as number)}
                          aria-expanded={open.has(r.categoryId)}
                          className="flex items-center gap-1 text-left hover:text-foreground"
                        >
                          <ChevronDown
                            className={cn(
                              "size-3.5 shrink-0 transition-transform",
                              !open.has(r.categoryId) && "-rotate-90",
                            )}
                            aria-hidden="true"
                          />
                          <span className="truncate">{r.name}</span>
                        </button>
                      ) : (
                        <span
                          className={cn(
                            "block truncate",
                            r.parentId !== null ? "pl-7" : "pl-[18px]",
                          )}
                        >
                          {r.name}
                        </span>
                      )}
                    </th>
                    {r.months.map((cents, i) => (
                      <Cell key={i} cents={shown(r, cents)} muted={data.months[i].future} />
                    ))}
                    <Cell cents={shown(r, r.total)} className="px-3 font-medium text-foreground" />
                    {data.previous && (
                      <td
                        className={cn(
                          "px-3 py-1.5 text-right text-xs whitespace-nowrap tabular",
                          pct === null
                            ? "text-muted-foreground/50"
                            : worse
                              ? "text-expense"
                              : "text-income",
                        )}
                      >
                        {pct === null ? "–" : `${pct > 0 ? "+" : ""}${pct} %`}
                      </td>
                    )}
                  </tr>
                );
              })}
            </tbody>
          );
        })}
      </table>
    </div>
  );
}

/**
 * Les comptes à l'année : les 12 mois côte à côte (entrées, sorties,
 * épargne), puis les catégories mois par mois, comparées à l'année d'avant.
 */
export function YearView({
  year,
  accountId,
  currency,
  accountsStrip,
  onYear,
  onOpenMonth,
  onBack,
}: {
  year: number;
  accountId: number | null;
  currency: string;
  accountsStrip: ReactNode;
  onYear: (year: number) => void;
  onOpenMonth: (month: string) => void;
  onBack: () => void;
}) {
  const view = useYearView(year, accountId);
  const data = view.data;
  const thisYear = new Date().getFullYear();
  const first = data?.years[0] ?? year;
  const last = Math.max(thisYear, data?.years.at(-1) ?? year);
  const lastMonth = data?.months.filter((m) => !m.future).at(-1);

  const rows: {
    label: string;
    pick: (m: YearViewData["months"][number]) => number;
    total: number;
    strong?: boolean;
  }[] = data
    ? [
        { label: "Entrées", pick: (m) => m.income, total: data.totals.income },
        { label: "Sorties", pick: (m) => m.expense, total: data.totals.expense },
        { label: "Épargne", pick: (m) => m.net, total: data.totals.net, strong: true },
      ]
    : [];

  return (
    <div className="mx-auto flex w-full max-w-[1240px] flex-col gap-8 px-8 pt-8 pb-12">
      <div className="flex flex-col gap-4">
        <Button variant="ghost" size="sm" onClick={onBack} className="-ml-2 self-start">
          <ArrowLeft />
          Revenir au mois
        </Button>
        <header className="flex flex-wrap items-end justify-between gap-6">
          <div className="flex flex-col gap-3">
            <div className="flex items-center gap-3">
              <Button
                variant="outline"
                size="icon"
                aria-label={`Année ${year - 1}`}
                disabled={year <= first}
                onClick={() => onYear(year - 1)}
                className="size-9"
              >
                <ChevronLeft />
              </Button>
              <h1 className="font-display text-[44px] leading-none font-semibold tracking-[-0.035em] tabular">
                {year}
              </h1>
              <Button
                variant="outline"
                size="icon"
                aria-label={`Année ${year + 1}`}
                disabled={year >= last}
                onClick={() => onYear(year + 1)}
                className="size-9"
              >
                <ChevronRight />
              </Button>
            </div>
            {data && (
              <p className="text-[15px] text-muted-foreground">
                <Amount
                  cents={data.totals.net}
                  currency={currency}
                  signed
                  tone
                  className="font-display text-[22px] font-semibold"
                />{" "}
                {data.totals.net >= 0 ? "épargnés" : "dépensés en plus"} sur l'année
              </p>
            )}
          </div>
          {data && (
            <p className="text-sm text-muted-foreground">
              Solde{" "}
              <Amount cents={data.openingBalance} currency={currency} className="text-foreground" />{" "}
              au 1er janvier →{" "}
              <Amount
                cents={data.closingBalance}
                currency={currency}
                className="font-medium text-foreground"
              />{" "}
              {data.monthsElapsed >= 12
                ? "au 31 décembre"
                : lastMonth
                  ? `fin ${MONTHS[Number(lastMonth.month.slice(5)) - 1]}`
                  : ""}
            </p>
          )}
        </header>
      </div>

      {accountsStrip}

      {view.error && (
        <p role="alert" className="text-sm text-expense">
          {errorMessage(view.error)}
        </p>
      )}

      {data && (
        <>
          <section aria-label="Mois par mois" className="flex flex-col gap-3">
            <h2 className="text-[15px] font-semibold">Mois par mois</h2>
            <div className="overflow-x-auto rounded-xl border border-border bg-card">
              <table className="w-full min-w-[1000px] border-collapse text-[12.5px]">
                <MonthHeader first="En euros" data={data} onOpenMonth={onOpenMonth} />
                <tbody>
                  {rows.map((r) => (
                    <tr
                      key={r.label}
                      className={cn("border-t border-border/40", r.strong && "font-semibold")}
                    >
                      <th scope="row" className="px-3 py-1.5 text-left font-normal">
                        <span className={cn(r.strong && "font-semibold")}>{r.label}</span>
                      </th>
                      {data.months.map((m) => {
                        const cents = r.pick(m);
                        return (
                          <Cell
                            key={m.month}
                            cents={cents}
                            muted={m.future}
                            className={cn(
                              r.strong && cents > 0 && "text-income",
                              r.strong && cents < 0 && "text-expense",
                            )}
                          />
                        );
                      })}
                      <Cell
                        cents={r.total}
                        className={cn(
                          "px-3 font-medium",
                          r.strong && r.total > 0 && "text-income",
                          r.strong && r.total < 0 && "text-expense",
                        )}
                      />
                    </tr>
                  ))}
                </tbody>
              </table>
            </div>
            <p className="text-xs text-muted-foreground">
              Épargne : entrées moins sorties, sans les virements entre tes comptes. Un clic sur un
              mois ouvre son relevé.
            </p>
          </section>

          <section aria-label="Catégories mois par mois" className="flex flex-col gap-3">
            <h2 className="text-[15px] font-semibold">Catégories mois par mois</h2>
            {data.categories.length === 0 ? (
              <p className="text-sm text-muted-foreground">Aucune opération cette année.</p>
            ) : (
              <CategoryTable data={data} onOpenMonth={onOpenMonth} />
            )}
          </section>
        </>
      )}
    </div>
  );
}
