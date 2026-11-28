import { Link } from "@tanstack/react-router";
import { useMemo, useState } from "react";
import { Amount, DisplayAmount } from "@/components/money/amount";
import { StatusDot } from "@/components/money/status-dot";
import { DotCalendar } from "@/features/accueil/dot-calendar";
import { accountName, DEMO_TRANSACTIONS } from "@/features/demo/demo-data";
import { DemoNotice } from "@/features/demo/demo-notice";
import {
  byDateDesc,
  endOfMonthEstimate,
  firstWeekdayOfMonth,
  monthChange,
  monthDays,
  monthLabel,
  netWorth,
  upcoming,
} from "@/features/demo/demo-selectors";
import { formatLongDay, formatMoney, formatShortDay } from "@/lib/format";

function Summary() {
  const change = monthChange();
  const estimate = endOfMonthEstimate();
  return (
    <section aria-labelledby="patrimoine" className="flex flex-col gap-3">
      <h1 id="patrimoine" className="font-sans text-[15px] font-medium text-muted-foreground">
        Patrimoine aujourd'hui
      </h1>
      <DisplayAmount cents={netWorth()} className="text-[56px]" />
      <p className="text-[15px] text-muted-foreground">
        <Amount cents={change} signed tone className="font-medium" /> depuis le 1ᵉʳ du mois. Fin de
        mois estimée à <Amount cents={estimate} className="font-medium text-foreground" />, salaire
        compris.
      </p>
    </section>
  );
}

function Upcoming() {
  const items = upcoming();
  return (
    <section aria-labelledby="a-venir" className="flex flex-col gap-3">
      <h2 id="a-venir" className="text-[15px] font-semibold">
        À venir
      </h2>
      <ul className="flex flex-col">
        {items.map((s) => (
          <li
            key={s.id}
            className="flex items-baseline gap-3 border-b border-border/70 py-2.5 text-sm last:border-0"
          >
            <span className="w-20 shrink-0 text-muted-foreground">{formatShortDay(s.date)}</span>
            <span className="min-w-0 flex-1 truncate">{s.payee}</span>
            <Amount cents={s.amount} signed tone />
          </li>
        ))}
      </ul>
      <Link
        to="/planifiees"
        className="self-start rounded text-sm font-medium text-primary underline-offset-4 hover:underline focus-visible:ring-2 focus-visible:ring-ring focus-visible:outline-none dark:text-dot-soft"
      >
        Voir toutes les opérations planifiées
      </Link>
    </section>
  );
}

function DayOperations({ day }: { day: string | null }) {
  const rows = useMemo(() => {
    const all = [...DEMO_TRANSACTIONS].sort(byDateDesc);
    return day ? all.filter((t) => t.date === day) : all.slice(0, 7);
  }, [day]);

  return (
    <section aria-labelledby="operations-recentes" className="flex flex-col gap-2">
      <h2 id="operations-recentes" className="text-[15px] font-semibold">
        {day ? formatLongDay(day) : "Dernières opérations"}
      </h2>
      {rows.length === 0 ? (
        <p className="py-4 text-sm text-muted-foreground">Aucune opération ce jour-là.</p>
      ) : (
        <ul className="flex flex-col">
          {rows.map((t) => (
            <li
              key={t.id}
              className="grid grid-cols-[1.75rem_5rem_1fr_auto] items-center gap-3 border-b border-border/70 py-2 text-sm last:border-0"
            >
              <StatusDot status={t.status} />
              <span className="text-muted-foreground">{formatShortDay(t.date)}</span>
              <span className="min-w-0 truncate">
                <span className="font-medium">{t.payee}</span>
                <span className="text-muted-foreground">
                  {"  "}
                  {t.category.split(":").pop()}
                  {t.accountId !== "courant" && `, ${accountName(t.accountId)}`}
                </span>
              </span>
              <Amount cents={t.amount} signed tone className="text-right" />
            </li>
          ))}
        </ul>
      )}
    </section>
  );
}

export function AccueilPage() {
  const [day, setDay] = useState<string | null>(null);
  const days = useMemo(() => monthDays(), []);
  const spent = days.reduce((sum, d) => sum + d.spent, 0);

  return (
    <div className="mx-auto flex max-w-[1080px] flex-col gap-12 px-10 pt-6 pb-12">
      <Summary />

      <div className="grid grid-cols-1 gap-12 lg:grid-cols-[minmax(0,1fr)_300px]">
        <section aria-labelledby="mois" className="flex flex-col gap-4">
          <div className="flex flex-col gap-1">
            <h2 id="mois" className="text-[15px] font-semibold">
              {monthLabel()}
            </h2>
            <p className="text-sm text-muted-foreground">
              {formatMoney(spent)} dépensés. Plus le point est gros, plus la journée a coûté ; les
              cercles montrent ce qui est prévu.
            </p>
          </div>
          <DotCalendar
            days={days}
            offset={firstWeekdayOfMonth()}
            selected={day}
            onSelect={setDay}
          />
        </section>
        <Upcoming />
      </div>

      <DayOperations day={day} />
      <DemoNotice />
    </div>
  );
}
