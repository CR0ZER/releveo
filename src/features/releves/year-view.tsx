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
  const pct = Math.round(((now - before) / Math.abs(before)) * 100);
  return pct;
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
  const elapsed = Math.max(1, data.monthsElapsed);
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
      <table className="w-full min-w-[1080px] border-collapse text-[12.5px]">
        <thead>
          <tr className="border-b border-border text-xs text-muted-foreground">
            <th scope="col" className="w-48 px-3 py-2 text-left font-medium">
              Catégorie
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
            <th scope="col" className="px-2 py-2 text-right font-medium text-foreground">
              Total
            </th>
            <th scope="col" className="px-2 py-2 text-right font-medium">
              Moyenne
            </th>
            <th scope="col" className="px-3 py-2 text-right font-medium">
              vs {data.year - 1}
            </th>
          </tr>
        </thead>
        {sections.map((section) => {
          const rows = data.categories.filter((c) => c.kind === section.kind);
          if (rows.length === 0) return null;
          const tops = rows.filter((r) => r.parentId === null);
          const sum = (pick: (r: YearCategoryRow) => number) =>
            tops.reduce((s, r) => s + pick(r), 0);
          return (
            <tbody key={section.kind} className="border-b border-border last:border-0">
              <tr className="bg-foreground/[0.03] font-semibold">
                <th scope="rowgroup" className="px-3 py-1.5 text-left">
                  {section.title}
                </th>
                {data.months.map((m, i) => (
                  <Cell key={m.month} cents={sum((r) => shown(r, r.months[i]))} muted={m.future} />
                ))}
                <Cell cents={sum((r) => shown(r, r.total))} />
                <Cell cents={Math.round(sum((r) => shown(r, r.total)) / elapsed)} />
                <td />
              </tr>
              {rows.map((r) => {
                // « Sans catégorie » n'a qu'une ligne : celle de la section suffit.
                if (section.kind === "none") return null;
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
                    <Cell cents={shown(r, r.total)} className="font-medium text-foreground" />
                    <Cell cents={Math.round(shown(r, r.total) / elapsed)} />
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
 * Les comptes à l'année : les 12 mois côte à côte (entrées, sorties, épargne,
 * solde de fin de mois), puis les catégories mois par mois avec le total, la
 * moyenne et la comparaison avec l'année d'avant.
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
  const elapsed = Math.max(1, data?.monthsElapsed ?? 12);
  const prev = data?.previous;
  const pct = (now: number, before: number | undefined) =>
    before === undefined ? null : change(now, before);
  const lastMonth = data?.months.filter((m) => !m.future).at(-1);

  const rows: {
    label: string;
    pick: (m: YearViewData["months"][number]) => number;
    total?: number;
    strong?: boolean;
  }[] = data
    ? [
        { label: "Entrées", pick: (m) => m.income, total: data.totals.income },
        { label: "Sorties", pick: (m) => m.expense, total: data.totals.expense },
        { label: "Épargne", pick: (m) => m.net, total: data.totals.net, strong: true },
        { label: "Solde de fin de mois", pick: (m) => m.closingBalance },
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
              <p className="flex flex-wrap items-baseline gap-x-6 gap-y-1 text-[15px] text-muted-foreground">
                <span>
                  <Amount
                    cents={data.totals.net}
                    currency={currency}
                    signed
                    tone
                    className="font-display text-[22px] font-semibold"
                  />{" "}
                  {data.totals.net >= 0 ? "épargnés" : "dépensés en plus"} sur l'année
                </span>
                <span>
                  Entrées{" "}
                  <Amount
                    cents={data.totals.income}
                    currency={currency}
                    className="font-medium text-foreground"
                  />
                </span>
                <span>
                  Sorties{" "}
                  <Amount
                    cents={data.totals.expense}
                    currency={currency}
                    className="font-medium text-foreground"
                  />
                </span>
              </p>
            )}
          </div>
          {data && (
            <dl className="grid grid-cols-[auto_auto] gap-x-4 gap-y-1 text-sm">
              <dt className="text-muted-foreground">Solde au 1er janvier</dt>
              <dd className="text-right">
                <Amount cents={data.openingBalance} currency={currency} className="font-medium" />
              </dd>
              <dt className="text-muted-foreground">
                {data.monthsElapsed >= 12
                  ? "Solde au 31 décembre"
                  : lastMonth
                    ? `Solde fin ${MONTHS[Number(lastMonth.month.slice(5)) - 1]}`
                    : "Solde"}
              </dt>
              <dd className="text-right">
                <Amount cents={data.closingBalance} currency={currency} className="font-medium" />
              </dd>
            </dl>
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
          {prev && (
            <p className="-mt-4 flex flex-wrap gap-x-6 gap-y-1 text-sm text-muted-foreground">
              <span>Par rapport à {year - 1} :</span>
              {[
                { label: "entrées", now: data.totals.income, before: prev.income, good: 1 },
                { label: "sorties", now: data.totals.expense, before: prev.expense, good: -1 },
              ].map((c) => {
                const p = pct(c.now, c.before);
                return (
                  <span key={c.label}>
                    {c.label}{" "}
                    {p === null ? (
                      "–"
                    ) : (
                      <span
                        className={cn(
                          "font-medium",
                          p * c.good >= 0 ? "text-income" : "text-expense",
                        )}
                      >
                        {p > 0 ? "+" : ""}
                        {p} %
                      </span>
                    )}
                  </span>
                );
              })}
              {data.monthsElapsed < 12 && data.monthsElapsed > 0 && (
                <span>(année en cours : {data.monthsElapsed} mois sur 12)</span>
              )}
            </p>
          )}

          <section aria-label="Mois par mois" className="flex flex-col gap-3">
            <h2 className="text-[15px] font-semibold">Mois par mois</h2>
            <div className="overflow-x-auto rounded-xl border border-border bg-card">
              <table className="w-full min-w-[1080px] border-collapse text-[12.5px]">
                <thead>
                  <tr className="border-b border-border text-xs text-muted-foreground">
                    <th scope="col" className="w-48 px-3 py-2 text-left font-medium">
                      En euros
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
                    <th scope="col" className="px-2 py-2 text-right font-medium text-foreground">
                      Total
                    </th>
                    <th scope="col" className="px-2 py-2 text-right font-medium">
                      Moyenne
                    </th>
                    <th scope="col" className="px-3 py-2 text-right font-medium">
                      vs {year - 1}
                    </th>
                  </tr>
                </thead>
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
                        const balance = r.total === undefined;
                        return (
                          <Cell
                            key={m.month}
                            cents={m.future && balance ? 0 : cents}
                            muted={m.future}
                            className={cn(
                              r.strong && cents > 0 && "text-income",
                              r.strong && cents < 0 && "text-expense",
                              balance && cents < 0 && "text-expense",
                            )}
                          />
                        );
                      })}
                      {r.total === undefined ? (
                        <>
                          <td />
                          <td />
                          <td />
                        </>
                      ) : (
                        <>
                          <Cell cents={r.total} className="font-medium" />
                          <Cell cents={Math.round(r.total / elapsed)} />
                          <td className="px-3 py-1.5 text-right text-xs text-muted-foreground tabular">
                            {(() => {
                              const before =
                                r.label === "Entrées"
                                  ? prev?.income
                                  : r.label === "Sorties"
                                    ? prev?.expense
                                    : prev?.net;
                              const p = pct(r.total, before);
                              return p === null ? "–" : `${p > 0 ? "+" : ""}${p} %`;
                            })()}
                          </td>
                        </>
                      )}
                    </tr>
                  ))}
                </tbody>
              </table>
            </div>
            <p className="text-xs text-muted-foreground">
              L'épargne, c'est les entrées moins les sorties, sans les virements entre tes comptes.
              Un clic sur un mois ouvre son relevé.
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
