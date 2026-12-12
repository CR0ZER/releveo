import { useNavigate } from "@tanstack/react-router";
import { ArrowRight, CalendarClock, Check } from "lucide-react";
import { useMemo } from "react";
import { Amount } from "@/components/money/amount";
import { Button } from "@/components/ui/button";
import { daysUntil } from "@/features/echeances/describe";
import { CategoryBreakdown } from "@/features/releves/category-breakdown";
import { type OpenRequest, requestOpen } from "@/features/releves/open-request";
import { type BilanPoint, BilanChart } from "@/features/tableau-de-bord/bilan-chart";
import {
  useAccounts,
  useAccountsAdmin,
  useMonthDetail,
  useMonths,
  useSchedules,
} from "@/features/wallet/queries";
import { formatShortDay } from "@/lib/format";
import { currentMonth, monthName, monthTitle } from "@/lib/months";
import { cn } from "@/lib/utils";

const MONTHS_SHOWN = 12;

/** Les 12 derniers mois jusqu'à `last` inclus, `AAAA-MM`. */
function lastMonths(last: string, n: number) {
  const out = [last];
  while (out.length < n) {
    const [y, m] = out[0].split("-").map(Number);
    const d = new Date(y, m - 2, 1);
    out.unshift(`${d.getFullYear()}-${String(d.getMonth() + 1).padStart(2, "0")}`);
  }
  return out;
}

function Section({
  title,
  action,
  children,
  className,
}: {
  title: string;
  action?: React.ReactNode;
  children: React.ReactNode;
  className?: string;
}) {
  return (
    <section
      aria-label={title}
      className={cn("flex flex-col gap-4 rounded-xl border border-border bg-card p-5", className)}
    >
      <div className="flex items-baseline justify-between gap-3">
        <h2 className="text-[15px] font-semibold">{title}</h2>
        {action}
      </div>
      {children}
    </section>
  );
}

/**
 * Tableau de bord : tes soldes, le mois en cours (bilan, ce qui reste à
 * faire, où est parti l'argent), le bilan des 12 derniers mois et, s'il y en
 * a, les échéances des 30 prochains jours.
 */
export function TableauDeBordPage() {
  const navigate = useNavigate();
  const accounts = useAccounts();
  const admin = useAccountsAdmin();
  const months = useMonths(null);
  const month = currentMonth();
  const detail = useMonthDetail(month, null);
  const schedules = useSchedules();

  const open = (request: OpenRequest) => {
    requestOpen(request);
    void navigate({ to: "/" });
  };

  // Soldes : comptes ouverts et suivis, regroupés par devise.
  const reported = useMemo(() => {
    const excluded = new Set((admin.data ?? []).filter((a) => a.excludeReports).map((a) => a.id));
    return (accounts.data ?? []).filter((a) => !a.closed && !excluded.has(a.id));
  }, [accounts.data, admin.data]);
  const byCurrency = new Map<string, number>();
  for (const a of reported)
    byCurrency.set(a.currency, (byCurrency.get(a.currency) ?? 0) + a.balanceToday);
  const [mainCurrency, mainTotal] = [...byCurrency.entries()].sort(
    (a, b) =>
      reported.filter((x) => x.currency === b[0]).length -
      reported.filter((x) => x.currency === a[0]).length,
  )[0] ?? ["EUR", 0];
  const others = [...byCurrency.entries()].filter(([c]) => c !== mainCurrency);

  const points: BilanPoint[] = useMemo(() => {
    const byMonth = new Map((months.data ?? []).map((m) => [m.month, m]));
    return lastMonths(month, MONTHS_SHOWN).map((m) => {
      const s = byMonth.get(m);
      return { month: m, net: s?.net ?? 0, income: s?.income ?? 0, expense: s?.expense ?? 0 };
    });
  }, [months.data, month]);
  const year = points.filter((p) => p.month.startsWith(month.slice(0, 4)));
  const d = detail.data;

  const upcoming = (schedules.data ?? [])
    .filter((s) => s.nextEffective && daysUntil(s.nextEffective) <= 30)
    .slice(0, 5);

  if (accounts.isPending) return null;

  return (
    <div className="mx-auto flex w-full max-w-[1240px] flex-col gap-8 px-8 pt-10 pb-12">
      <header className="flex flex-wrap items-end justify-between gap-6">
        <div className="flex flex-col gap-3">
          <h1 className="font-display text-[36px] leading-none font-semibold tracking-[-0.035em]">
            Tableau de bord
          </h1>
          <p className="text-[15px] text-muted-foreground">
            <Amount
              cents={mainTotal}
              currency={mainCurrency}
              className="font-display text-[22px] font-semibold text-foreground"
            />{" "}
            sur tes comptes aujourd'hui
            {others.map(([currency, total]) => (
              <span key={currency}>
                {" "}
                · <Amount cents={total} currency={currency} className="text-foreground" />
              </span>
            ))}
          </p>
        </div>
      </header>

      <ul className="flex flex-wrap gap-2" aria-label="Comptes">
        {reported.map((a) => (
          <li key={a.id}>
            <button
              type="button"
              onClick={() => open({ accountId: a.id })}
              className="flex h-9 items-center gap-2.5 rounded-full border border-border bg-card px-3.5 text-[13px] text-muted-foreground transition-colors hover:border-foreground/20 hover:text-foreground focus-visible:ring-2 focus-visible:ring-ring focus-visible:outline-none"
            >
              {a.name}
              <Amount
                cents={a.balanceToday}
                currency={a.currency}
                className={cn("font-medium text-foreground", a.balanceToday < 0 && "text-expense")}
              />
            </button>
          </li>
        ))}
      </ul>

      <div className="grid grid-cols-1 gap-6 lg:grid-cols-[minmax(0,1fr)_minmax(0,1fr)]">
        <Section
          title={monthTitle(month)}
          action={
            <Button variant="outline" size="sm" onClick={() => open({ month, accountId: null })}>
              Ouvrir le relevé
              <ArrowRight />
            </Button>
          }
        >
          {d && d.summary.count > 0 ? (
            <>
              <p className="flex flex-wrap items-baseline gap-x-6 gap-y-1 text-[15px] text-muted-foreground">
                <span>
                  <Amount
                    cents={d.summary.net}
                    currency={mainCurrency}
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
                    currency={mainCurrency}
                    className="font-medium text-foreground"
                  />
                </span>
                <span>
                  Sorties{" "}
                  <Amount
                    cents={d.summary.expense}
                    currency={mainCurrency}
                    className="font-medium text-foreground"
                  />
                </span>
              </p>
              {d.toCategorize + d.toCheck > 0 ? (
                <div className="flex flex-wrap gap-2">
                  {d.toCategorize > 0 && (
                    <Button
                      size="sm"
                      onClick={() => open({ month, accountId: null, filter: "uncategorized" })}
                    >
                      {d.toCategorize} opération{d.toCategorize > 1 ? "s" : ""} à catégoriser
                    </Button>
                  )}
                  {d.toCheck > 0 && (
                    <Button
                      size="sm"
                      variant="outline"
                      onClick={() => open({ month, accountId: null, filter: "unchecked" })}
                    >
                      {d.toCheck} à pointer
                    </Button>
                  )}
                </div>
              ) : (
                <p className="flex items-center gap-2 text-sm font-medium text-income">
                  <Check className="size-4" strokeWidth={2.5} aria-hidden="true" />
                  Tout est catégorisé et pointé.
                </p>
              )}
            </>
          ) : (
            <p className="text-sm text-muted-foreground">
              Aucune opération en {monthName(month)} pour l'instant. Importe ton relevé pour
              commencer le mois.
            </p>
          )}
          {d && d.categories.length > 0 && (
            <CategoryBreakdown
              items={d.categories.slice(0, 6).map((c) => ({
                name: c.name ?? "Sans catégorie",
                spent: c.spent,
                average: c.average,
              }))}
            />
          )}
        </Section>

        <div className="flex flex-col gap-6">
          <Section
            title="Bilan des 12 derniers mois"
            action={
              <span className="text-sm text-muted-foreground">
                {month.slice(0, 4)} :{" "}
                <Amount
                  cents={year.reduce((s, p) => s + p.net, 0)}
                  currency={mainCurrency}
                  signed
                  tone
                  className="font-medium"
                />
              </span>
            }
          >
            <BilanChart
              points={points}
              currency={mainCurrency}
              onOpen={(m) => open({ month: m, accountId: null })}
            />
            <p className="text-xs text-muted-foreground">
              Entrées moins sorties, tous comptes, sans les virements entre eux. Un clic sur un mois
              ouvre son relevé.
            </p>
          </Section>

          {upcoming.length > 0 && (
            <Section
              title="Échéances à venir"
              action={
                <Button
                  variant="outline"
                  size="sm"
                  onClick={() => void navigate({ to: "/echeances" })}
                >
                  Toutes
                  <ArrowRight />
                </Button>
              }
            >
              <ul className="flex flex-col gap-2">
                {upcoming.map((s) => (
                  <li key={s.id} className="flex items-center gap-3 text-[13.5px]">
                    <CalendarClock
                      className="size-4 shrink-0 text-muted-foreground"
                      aria-hidden="true"
                    />
                    <span className="w-24 shrink-0 text-muted-foreground tabular">
                      {s.nextEffective && formatShortDay(s.nextEffective)}
                    </span>
                    <span className="min-w-0 flex-1 truncate">
                      {s.payee ?? s.memo ?? "Échéance"}
                    </span>
                    <Amount cents={s.amount} signed tone className="font-medium" />
                  </li>
                ))}
              </ul>
            </Section>
          )}
        </div>
      </div>
    </div>
  );
}
