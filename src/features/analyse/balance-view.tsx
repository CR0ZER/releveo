import { useQuery } from "@tanstack/react-query";
import { Download, EyeOff, LoaderCircle, Printer } from "lucide-react";
import { useId, useMemo, useState } from "react";
import { Amount } from "@/components/money/amount";
import { Button } from "@/components/ui/button";
import {
  DropdownMenu,
  DropdownMenuContent,
  DropdownMenuItem,
  DropdownMenuTrigger,
} from "@/components/ui/dropdown-menu";
import {
  EMPTY_FILTER,
  PERIODS,
  type Period,
  periodRange,
  rememberedFilter,
} from "@/features/analyse/filters";
import { decimal, exportReport, printPage } from "@/features/analyse/report-export";
import { useAccounts } from "@/features/wallet/queries";
import {
  type BalanceHistory_Serialize as BalanceHistory,
  type BalancePoint,
  commands,
} from "@/lib/bindings";
import { errorMessage } from "@/lib/errors";
import { formatMoney, parseIsoDate } from "@/lib/format";
import { cn } from "@/lib/utils";

/**
 * Mois de prévision demandés au Rust. La prévision (échéances, opérations à
 * venir) n'est pas montrée pour l'instant : elle arrivera avec l'IA légère
 * (v2), d'après les habitudes. La courbe sait déjà l'afficher en pointillé.
 */
const FORECAST_MONTHS = 0;

const selectClass =
  "h-8 rounded-lg border border-input bg-card px-2.5 text-[13px] outline-none focus-visible:ring-2 focus-visible:ring-ring";

const DAY = new Intl.DateTimeFormat("fr-FR", { day: "numeric", month: "long", year: "numeric" });
const SHORT_MONTH = new Intl.DateTimeFormat("fr-FR", { month: "short" });
const MONTH_YEAR = new Intl.DateTimeFormat("fr-FR", { month: "long", year: "numeric" });

const dayLabel = (iso: string) => DAY.format(parseIsoDate(iso));
/** Numéro du jour, pour placer les dates sur l'axe. */
const dayNumber = (iso: string) => Math.round(parseIsoDate(iso).getTime() / 86_400_000);

/** Le choix est gardé quand on change de page. */
let remembered: {
  accountId: number | null | undefined;
  period: Period;
  from: string;
  to: string;
} = {
  accountId: undefined,
  period: rememberedFilter().period,
  from: "",
  to: "",
};

/** Un pas « rond » pour les graduations : 1, 2 ou 5 × 10^n. */
function niceStep(span: number, count: number) {
  const raw = span / count;
  const power = 10 ** Math.floor(Math.log10(Math.max(raw, 1)));
  const n = raw / power;
  return (n <= 1 ? 1 : n <= 2 ? 2 : n <= 5 ? 5 : 10) * power;
}

/** Solde en fin de journée à la date `day`, d'après les points (en escalier). */
function balanceAt(points: BalancePoint[], day: number) {
  let found: BalancePoint | undefined;
  for (const p of points) {
    if (dayNumber(p.date) > day) break;
    found = p;
  }
  return found;
}

/**
 * Solde : la courbe d'un compte (ou de tous les comptes suivis) jour par jour,
 * avec les jours sous le découvert en rouge.
 */
export function BalanceView() {
  const accounts = useAccounts();
  const open = useMemo(() => (accounts.data ?? []).filter((a) => !a.closed), [accounts.data]);
  const [choice, setChoiceState] = useState(remembered);
  const setChoice = (patch: Partial<typeof choice>) => {
    remembered = { ...choice, ...patch };
    setChoiceState(remembered);
  };
  const accountId = choice.accountId === undefined ? (open[0]?.id ?? null) : choice.accountId;
  const currency = open.find((a) => a.id === accountId)?.currency ?? "EUR";
  const [from, to] = periodRange({
    ...EMPTY_FILTER,
    period: choice.period,
    from: choice.from,
    to: choice.to,
  });
  const history = useQuery({
    queryKey: ["wallet", "balance", accountId, from, to],
    queryFn: () => commands.balanceHistory(accountId, from, to, FORECAST_MONTHS),
    placeholderData: (previous) => previous,
    enabled: !accounts.isPending,
  });
  const h = history.data;
  const ids = useId();
  const [notice, setNotice] = useState<string | null>(null);
  const accountName =
    accountId === null ? "tous les comptes" : (open.find((a) => a.id === accountId)?.name ?? "");
  const exportPoints = () => {
    if (!h) return;
    setNotice(null);
    const rows = [
      ["Date", "Solde"],
      ...h.points
        .filter((p) => !p.forecast)
        .map((p) => [p.date.split("-").reverse().join("/"), decimal(p.balance)]),
    ];
    exportReport(`solde ${accountName}`, rows)
      .then((message) => message && setNotice(message))
      .catch((e: unknown) => setNotice(errorMessage(e)));
  };

  return (
    <section
      aria-label="Solde"
      className="flex flex-col gap-5 rounded-xl border border-border bg-card p-5"
    >
      <div className="flex flex-wrap items-center gap-2">
        <select
          aria-label="Compte"
          value={accountId ?? ""}
          onChange={(e) =>
            setChoice({ accountId: e.target.value === "" ? null : Number(e.target.value) })
          }
          className={selectClass}
        >
          {open.map((a) => (
            <option key={a.id} value={a.id}>
              {a.name}
            </option>
          ))}
          {open.length > 1 && <option value="">Tous les comptes suivis</option>}
        </select>
        <select
          aria-label="Période"
          value={choice.period}
          onChange={(e) => setChoice({ period: e.target.value as Period })}
          className={selectClass}
        >
          {PERIODS.map((p) => (
            <option key={p.value} value={p.value}>
              {p.label}
            </option>
          ))}
        </select>
        {choice.period === "custom" && (
          <>
            <input
              type="date"
              aria-label="Du"
              value={choice.from}
              onChange={(e) => setChoice({ from: e.target.value })}
              className={selectClass}
            />
            <input
              type="date"
              aria-label="Au"
              value={choice.to}
              onChange={(e) => setChoice({ to: e.target.value })}
              className={selectClass}
            />
          </>
        )}
        <span data-print="hide" className="ml-auto flex items-center gap-3">
          {notice && (
            <span role="status" className="text-sm text-muted-foreground">
              {notice}
            </span>
          )}
          <DropdownMenu>
            <DropdownMenuTrigger asChild>
              <Button size="sm" variant="outline" disabled={!h || h.points.length === 0}>
                <Download />
                Exporter
              </Button>
            </DropdownMenuTrigger>
            <DropdownMenuContent align="end" className="w-64">
              <DropdownMenuItem onSelect={exportPoints}>
                Le solde jour par jour (CSV)
              </DropdownMenuItem>
              <DropdownMenuItem onSelect={() => printPage()}>
                <Printer />
                Imprimer ou enregistrer en PDF
              </DropdownMenuItem>
              <DropdownMenuItem onSelect={() => printPage({ hideAmounts: true })}>
                <EyeOff />
                Imprimer sans les montants
              </DropdownMenuItem>
            </DropdownMenuContent>
          </DropdownMenu>
        </span>
        {history.isFetching && (
          <LoaderCircle
            className="size-4 animate-spin text-muted-foreground"
            aria-label="Mise à jour"
          />
        )}
      </div>

      {history.error ? (
        <p role="alert" className="text-sm text-expense">
          {errorMessage(history.error)}
        </p>
      ) : h && h.points.length > 0 ? (
        <>
          <Summary history={h} currency={currency} />
          <BalanceChart history={h} currency={currency} />
          <MonthEnds history={h} currency={currency} id={`${ids}-fins`} />
        </>
      ) : (
        h && <p className="text-sm text-muted-foreground">Aucune opération sur cette période.</p>
      )}
    </section>
  );
}

function Summary({ history: h, currency }: { history: BalanceHistory; currency: string }) {
  const real = h.points.filter((p) => !p.forecast);
  const forecast = h.points.filter((p) => p.forecast);
  const end = real.at(-1);
  const forecastEnd = forecast.at(-1);
  const overdraft = h.overdraft;
  return (
    <div className="flex flex-wrap gap-x-8 gap-y-2 text-[14px] text-muted-foreground">
      {end && (
        <p>
          Solde au {dayLabel(end.date)}{" "}
          <Amount
            cents={end.balance}
            currency={currency}
            className={cn(
              "font-display text-[20px] font-semibold text-foreground",
              end.balance < 0 && "text-expense",
            )}
          />
        </p>
      )}
      {h.lowest && (
        <p>
          Au plus bas{" "}
          <Amount
            cents={h.lowest.balance}
            currency={currency}
            className="font-medium text-foreground"
          />{" "}
          le {dayLabel(h.lowest.date)}
        </p>
      )}
      {overdraft !== null && (
        <p className={cn(h.daysBelow > 0 ? "font-medium text-expense" : "")}>
          {h.daysBelow > 0
            ? `${h.daysBelow} jour${h.daysBelow > 1 ? "s" : ""} sous le découvert`
            : "Jamais sous le découvert"}{" "}
          (<span data-amount>{formatMoney(overdraft, { currency })}</span>)
        </p>
      )}
      {forecastEnd && (
        <p>
          Prévu au {dayLabel(forecastEnd.date)}{" "}
          <Amount
            cents={forecastEnd.balance}
            currency={currency}
            className="font-medium text-foreground"
          />
          {overdraft !== null && h.forecastDaysBelow > 0 && (
            <span className="font-medium text-expense">
              , dont {h.forecastDaysBelow} jour{h.forecastDaysBelow > 1 ? "s" : ""} sous le
              découvert
            </span>
          )}
        </p>
      )}
    </div>
  );
}

const W = 1000;
const H = 260;

function BalanceChart({ history: h, currency }: { history: BalanceHistory; currency: string }) {
  const clip = useId();
  const [hover, setHover] = useState<number | null>(null);
  const points = h.points;
  const firstDay = dayNumber(points[0].date);
  const lastDay = Math.max(firstDay + 1, dayNumber(points.at(-1)!.date));
  const values = points.map((p) => p.balance);
  const extremes = [...values, 0, ...(h.overdraft !== null ? [h.overdraft] : [])];
  let lo = Math.min(...extremes);
  let hi = Math.max(...extremes);
  const step = niceStep(Math.max(hi - lo, 100), 4);
  lo = Math.floor(lo / step) * step;
  hi = Math.ceil(hi / step) * step;
  if (hi === lo) hi = lo + step;

  const x = (day: number) => ((day - firstDay) / (lastDay - firstDay)) * W;
  const y = (cents: number) => H - ((cents - lo) / (hi - lo)) * H;

  // Escalier : le solde change le jour de l'opération.
  const path = (list: BalancePoint[]) =>
    list
      .map((p, i) => {
        const px = x(dayNumber(p.date));
        if (i === 0) return `M${px},${y(p.balance)}`;
        return `L${px},${y(list[i - 1].balance)} L${px},${y(p.balance)}`;
      })
      .join(" ");
  const real = points.filter((p) => !p.forecast);
  const forecast = points.filter((p) => p.forecast);
  const forecastPath = forecast.length > 0 ? path([...real.slice(-1), ...forecast]) : null;
  const today = dayNumber(h.today);

  const ticks: number[] = [];
  for (let v = lo; v <= hi + 1; v += step) ticks.push(v);

  // Graduations du temps : le 1er de chaque mois, au plus une douzaine.
  const months: { day: number; label: string }[] = [];
  const start = parseIsoDate(points[0].date);
  for (let d = new Date(start.getFullYear(), start.getMonth() + 1, 1); ;) {
    const n = Math.round(d.getTime() / 86_400_000);
    if (n > lastDay) break;
    months.push({
      day: n,
      label: d.getMonth() === 0 ? String(d.getFullYear()) : SHORT_MONTH.format(d),
    });
    d = new Date(d.getFullYear(), d.getMonth() + 1, 1);
  }
  const every = Math.ceil(months.length / 12);

  const hovered = hover !== null ? balanceAt(points, hover) : undefined;
  const pct = (day: number) => `${(x(day) / W) * 100}%`;

  return (
    <div className="grid grid-cols-[4.5rem_minmax(0,1fr)] gap-x-2">
      {/* Graduations des montants */}
      <div
        className="relative h-[260px] text-right text-[11px] text-muted-foreground tabular"
        aria-hidden="true"
      >
        {ticks.map((t) => (
          <span
            key={t}
            data-amount
            className="absolute right-0 -translate-y-1/2"
            style={{ top: `${(y(t) / H) * 100}%` }}
          >
            {formatMoney(t, { currency }).replace(/,00/, "")}
          </span>
        ))}
      </div>

      <div
        className="relative h-[260px]"
        onMouseMove={(e) => {
          const r = e.currentTarget.getBoundingClientRect();
          const ratio = Math.min(1, Math.max(0, (e.clientX - r.left) / r.width));
          setHover(Math.round(firstDay + ratio * (lastDay - firstDay)));
        }}
        onMouseLeave={() => setHover(null)}
        role="img"
        aria-label={`Courbe du solde, de ${formatMoney(points[0].balance, { currency })} le ${dayLabel(points[0].date)} à ${formatMoney(points.at(-1)!.balance, { currency })} le ${dayLabel(points.at(-1)!.date)}`}
      >
        <svg
          viewBox={`0 0 ${W} ${H}`}
          preserveAspectRatio="none"
          className="absolute inset-0 size-full overflow-visible"
          aria-hidden="true"
        >
          <defs>
            {h.overdraft !== null && (
              <clipPath id={clip}>
                <rect x={0} y={y(h.overdraft)} width={W} height={H - y(h.overdraft)} />
              </clipPath>
            )}
          </defs>
          {ticks.map((t) => (
            <line
              key={t}
              x1={0}
              x2={W}
              y1={y(t)}
              y2={y(t)}
              className={t === 0 ? "stroke-foreground/25" : "stroke-foreground/[0.07]"}
              vectorEffect="non-scaling-stroke"
            />
          ))}
          {h.overdraft !== null && (
            <>
              <rect
                x={0}
                y={y(h.overdraft)}
                width={W}
                height={H - y(h.overdraft)}
                className="fill-expense/[0.06]"
              />
              <line
                x1={0}
                x2={W}
                y1={y(h.overdraft)}
                y2={y(h.overdraft)}
                strokeDasharray="4 4"
                className="stroke-expense/60"
                vectorEffect="non-scaling-stroke"
              />
            </>
          )}
          {forecast.length > 0 && today >= firstDay && (
            <line
              x1={x(today)}
              x2={x(today)}
              y1={0}
              y2={H}
              className="stroke-foreground/20"
              vectorEffect="non-scaling-stroke"
            />
          )}
          <path
            d={path(real)}
            fill="none"
            strokeWidth={2}
            strokeLinejoin="round"
            className="stroke-primary dark:stroke-dot-soft"
            vectorEffect="non-scaling-stroke"
          />
          {forecastPath && (
            <path
              d={forecastPath}
              fill="none"
              strokeWidth={2}
              strokeDasharray="5 4"
              className="stroke-primary/60 dark:stroke-dot-soft/60"
              vectorEffect="non-scaling-stroke"
            />
          )}
          {h.overdraft !== null && (
            <g clipPath={`url(#${clip})`}>
              <path
                d={path(real)}
                fill="none"
                strokeWidth={2.5}
                className="stroke-expense"
                vectorEffect="non-scaling-stroke"
              />
              {forecastPath && (
                <path
                  d={forecastPath}
                  fill="none"
                  strokeWidth={2.5}
                  strokeDasharray="5 4"
                  className="stroke-expense/80"
                  vectorEffect="non-scaling-stroke"
                />
              )}
            </g>
          )}
        </svg>

        {h.overdraft !== null && (
          <span
            className="pointer-events-none absolute left-1 -translate-y-full pb-0.5 text-[11px] text-expense"
            style={{ top: `${(y(h.overdraft) / H) * 100}%` }}
          >
            Découvert <span data-amount>{formatMoney(h.overdraft, { currency })}</span>
          </span>
        )}
        {forecast.length > 0 && today >= firstDay && (
          <span
            className="pointer-events-none absolute top-0 pl-1.5 text-[11px] text-muted-foreground"
            style={{ left: pct(today) }}
          >
            Prévision
          </span>
        )}

        {hovered && hover !== null && (
          <>
            <div
              className="pointer-events-none absolute inset-y-0 w-px bg-foreground/40"
              style={{ left: pct(hover) }}
            />
            <div
              className="pointer-events-none absolute size-2.5 -translate-x-1/2 -translate-y-1/2 rounded-full border-2 border-card bg-primary dark:bg-dot-soft"
              style={{ left: pct(hover), top: `${(y(hovered.balance) / H) * 100}%` }}
            />
            <div
              className={cn(
                "pointer-events-none absolute top-2 z-10 rounded-lg border border-border bg-popover px-3 py-2 text-[13px] shadow-sm",
                x(hover) > W * 0.6 ? "-translate-x-[calc(100%+10px)]" : "translate-x-[10px]",
              )}
              style={{ left: pct(hover) }}
            >
              <p className="text-muted-foreground">
                {dayLabel(new Date(hover * 86_400_000).toISOString().slice(0, 10))}
                {hover > today && " · prévu"}
              </p>
              <Amount
                cents={hovered.balance}
                currency={currency}
                className={cn("font-semibold", hovered.balance < 0 && "text-expense")}
              />
            </div>
          </>
        )}
      </div>

      {/* Graduations du temps */}
      <div />
      <div className="relative h-5 text-[11px] text-muted-foreground" aria-hidden="true">
        {months.map((m, n) =>
          n % every === 0 ? (
            <span
              key={m.day}
              className="absolute top-1 -translate-x-1/2"
              style={{ left: pct(m.day) }}
            >
              {m.label}
            </span>
          ) : null,
        )}
      </div>
    </div>
  );
}

/** Le solde en fin de mois, en tableau (lisible sans le graphique). */
function MonthEnds({
  history: h,
  currency,
  id,
}: {
  history: BalanceHistory;
  currency: string;
  id: string;
}) {
  const rows = useMemo(() => {
    const out: { month: string; point: BalancePoint }[] = [];
    const last = h.points.at(-1)!;
    const start = parseIsoDate(h.points[0].date);
    for (let d = new Date(start.getFullYear(), start.getMonth() + 1, 0); ;) {
      const iso = `${d.getFullYear()}-${String(d.getMonth() + 1).padStart(2, "0")}-${String(d.getDate()).padStart(2, "0")}`;
      const end = iso > last.date ? last.date : iso;
      const point = balanceAt(h.points, dayNumber(end));
      if (point) out.push({ month: MONTH_YEAR.format(d), point: { ...point, date: end } });
      if (iso >= last.date) break;
      d = new Date(d.getFullYear(), d.getMonth() + 2, 0);
    }
    return out;
  }, [h]);
  return (
    <details className="group text-sm">
      <summary className="cursor-pointer text-muted-foreground select-none hover:text-foreground">
        Voir le solde de fin de chaque mois
      </summary>
      <table aria-labelledby={id} className="mt-3 w-full max-w-md text-left">
        <caption id={id} className="sr-only">
          Solde de fin de mois
        </caption>
        <tbody>
          {rows.map((r) => (
            <tr key={r.month} className="border-b border-border/50 last:border-b-0">
              <th scope="row" className="py-1.5 font-normal capitalize">
                {r.month}
                {r.point.forecast && (
                  <span className="ml-2 text-xs text-muted-foreground">prévu</span>
                )}
              </th>
              <td className="py-1.5 text-right">
                <Amount
                  cents={r.point.balance}
                  currency={currency}
                  className={cn(r.point.balance < 0 && "text-expense")}
                />
              </td>
            </tr>
          ))}
        </tbody>
      </table>
    </details>
  );
}
