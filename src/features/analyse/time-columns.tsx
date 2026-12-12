import type { DayBucket } from "@/lib/bindings";
import { formatMoney, parseIsoDate } from "@/lib/format";
import { cn } from "@/lib/utils";

export type Interval = "week" | "month" | "quarter" | "year";

/** Au plus tant de colonnes : au-delà, on garde les plus récentes. */
const MAX_COLUMNS = 120;

const iso = (d: Date) =>
  `${d.getFullYear()}-${String(d.getMonth() + 1).padStart(2, "0")}-${String(d.getDate()).padStart(2, "0")}`;

const SHORT_MONTH = new Intl.DateTimeFormat("fr-FR", { month: "short" });
const LONG_MONTH = new Intl.DateTimeFormat("fr-FR", { month: "long", year: "numeric" });
const DAY_MONTH = new Intl.DateTimeFormat("fr-FR", { day: "numeric", month: "short" });

/** Une période de l'intervalle : ses bornes et ses libellés. */
type Slot = { from: string; to: string; short: string; long: string };

/** La période de l'intervalle qui contient `date`. */
function slotOf(date: Date, interval: Interval): Slot {
  const y = date.getFullYear();
  const m = date.getMonth();
  switch (interval) {
    case "week": {
      // Semaines du lundi au dimanche.
      const monday = new Date(y, m, date.getDate() - ((date.getDay() + 6) % 7));
      const sunday = new Date(monday.getFullYear(), monday.getMonth(), monday.getDate() + 6);
      return {
        from: iso(monday),
        to: iso(sunday),
        short: DAY_MONTH.format(monday),
        long: `Semaine du ${DAY_MONTH.format(monday)} au ${DAY_MONTH.format(sunday)}`,
      };
    }
    case "month":
      return {
        from: iso(new Date(y, m, 1)),
        to: iso(new Date(y, m + 1, 0)),
        short: m === 0 ? String(y) : SHORT_MONTH.format(date),
        long: LONG_MONTH.format(date).replace(/^./, (c) => c.toUpperCase()),
      };
    case "quarter": {
      const q = Math.floor(m / 3);
      return {
        from: iso(new Date(y, q * 3, 1)),
        to: iso(new Date(y, q * 3 + 3, 0)),
        short: `T${q + 1} ${String(y).slice(2)}`,
        long: `${q + 1}${q === 0 ? "er" : "e"} trimestre ${y}`,
      };
    }
    case "year":
      return { from: `${y}-01-01`, to: `${y}-12-31`, short: String(y), long: String(y) };
  }
}

/** Les périodes de `from` à `to`, vides comprises. */
function slots(from: string, to: string, interval: Interval): Slot[] {
  const out: Slot[] = [];
  let slot = slotOf(parseIsoDate(from), interval);
  while (out.length < 2000) {
    out.push(slot);
    if (slot.to >= to) break;
    const next = parseIsoDate(slot.to);
    slot = slotOf(new Date(next.getFullYear(), next.getMonth(), next.getDate() + 1), interval);
  }
  return out;
}

/** Ce qu'on montre : les sorties, les entrées, ou les deux côte à côte. */
export type TimeSide = "expense" | "income" | "both";

const BAR: Record<"expense" | "income", string> = {
  expense: "bg-expense/75 group-hover:bg-expense",
  income: "bg-income/75 group-hover:bg-income",
};

/**
 * Colonnes dans le temps, périodes vides comprises, sur la période du
 * filtre. En mode cumulé, chaque colonne ajoute les précédentes. En
 * comparaison, entrées et sorties côte à côte.
 */
export function TimeColumns({
  days,
  range,
  side,
  interval,
  cumulative,
  onPick,
}: {
  days: DayBucket[];
  range: [string | null, string | null];
  side: TimeSide;
  interval: Interval;
  cumulative: boolean;
  onPick: (from: string, to: string) => void;
}) {
  const first = range[0] ?? days[0]?.date;
  const last = range[1] ?? days.at(-1)?.date;
  if (!first || !last) return null;

  const columns = slots(first, last, interval).map((s) => ({
    ...s,
    income: 0,
    expense: 0,
    shown: { income: 0, expense: 0 },
  }));
  let i = 0;
  for (const d of days) {
    while (i < columns.length && columns[i].to < d.date) i += 1;
    if (i < columns.length && d.date >= columns[i].from) {
      columns[i].income += d.income;
      columns[i].expense += d.expense;
    }
  }
  const running = { income: 0, expense: 0 };
  for (const c of columns) {
    running.income += c.income;
    running.expense += c.expense;
    c.shown = cumulative ? { ...running } : { income: c.income, expense: c.expense };
  }
  const sides: ("income" | "expense")[] = side === "both" ? ["income", "expense"] : [side];
  const shown = columns.slice(-MAX_COLUMNS);
  const max = Math.max(1, ...shown.flatMap((c) => sides.map((k) => c.shown[k])));
  // Libellés : au plus une vingtaine, régulièrement espacés.
  const every = Math.ceil(shown.length / 20);

  const describe = (c: (typeof columns)[number]) => {
    const one = (k: "income" | "expense") =>
      `${k === "income" ? "entrées" : "sorties"} ${formatMoney(c.shown[k])}`;
    const parts = sides.map(one).join(", ");
    const net =
      side === "both"
        ? `, bilan ${formatMoney(c.shown.income - c.shown.expense, { signed: true })}`
        : "";
    return `${c.long}${cumulative ? " (cumulé)" : ""} : ${parts}${net}`;
  };

  return (
    <div className="flex flex-col gap-2">
      {side === "both" && (
        <div className="flex items-center gap-4 text-xs text-muted-foreground">
          <span className="flex items-center gap-1.5">
            <span className="size-2.5 rounded-[3px] bg-income/75" aria-hidden="true" />
            Entrées
          </span>
          <span className="flex items-center gap-1.5">
            <span className="size-2.5 rounded-[3px] bg-expense/75" aria-hidden="true" />
            Sorties
          </span>
        </div>
      )}
      <div
        className="grid h-44 items-end gap-[2px]"
        style={{ gridTemplateColumns: `repeat(${shown.length}, minmax(0, 1fr))` }}
      >
        {shown.map((c) => {
          const label = describe(c);
          const empty = sides.every((k) => c.shown[k] === 0);
          return (
            <button
              key={c.from}
              type="button"
              onClick={() => onPick(c.from, c.to)}
              data-tip={label}
              aria-label={label}
              disabled={empty}
              className="group flex h-full items-end justify-center gap-[2px] rounded-md hover:bg-foreground/[0.04] focus-visible:ring-2 focus-visible:ring-ring focus-visible:outline-none disabled:hover:bg-transparent"
            >
              {sides.map((k) => (
                <span
                  key={k}
                  className={cn(
                    "w-full rounded-t-[4px]",
                    side === "both" ? "max-w-4" : "max-w-8",
                    BAR[k],
                  )}
                  style={{
                    height: `${(c.shown[k] / max) * 100}%`,
                    minHeight: c.shown[k] > 0 ? 2 : 0,
                  }}
                />
              ))}
            </button>
          );
        })}
      </div>
      <div
        className="grid gap-[2px] text-center text-[11px] text-muted-foreground"
        style={{ gridTemplateColumns: `repeat(${shown.length}, minmax(0, 1fr))` }}
        aria-hidden="true"
      >
        {shown.map((c, n) => (
          <span key={c.from} className="overflow-visible whitespace-nowrap">
            {n % every === 0 ? c.short : ""}
          </span>
        ))}
      </div>
      {columns.length > shown.length && (
        <p className="text-xs text-muted-foreground">
          Les {MAX_COLUMNS} dernières périodes sont affichées : choisis un intervalle plus long pour
          tout voir.
        </p>
      )}
    </div>
  );
}
