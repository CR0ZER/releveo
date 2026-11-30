import { useState } from "react";
import { formatMoney } from "@/lib/format";
import { monthShort, monthTitle } from "@/lib/months";
import { cn } from "@/lib/utils";

export type BilanPoint = { month: string; net: number; income: number; expense: number };

/**
 * Bilan des derniers mois : une barre par mois, vers le haut en vert quand les
 * entrées dépassent les sorties, vers le bas en orange sinon. Survol : le
 * détail du mois ; un clic ouvre son relevé.
 */
export function BilanChart({
  points,
  currency,
  onOpen,
}: {
  points: BilanPoint[];
  currency: string;
  onOpen: (month: string) => void;
}) {
  const [hover, setHover] = useState<number | null>(null);
  const max = Math.max(1, ...points.map((p) => Math.abs(p.net)));
  const hasNegative = points.some((p) => p.net < 0);
  const hasPositive = points.some((p) => p.net > 0);
  // Hauteur réservée de chaque côté de la ligne du zéro.
  const up = hasPositive ? (hasNegative ? 60 : 100) : 0;
  const down = 100 - up;
  const shown = hover === null ? null : points[hover];

  return (
    <div className="flex flex-col gap-3">
      <div className="relative">
        <div
          className="grid h-44 items-stretch gap-1.5"
          style={{ gridTemplateColumns: `repeat(${points.length}, minmax(0, 1fr))` }}
          onMouseLeave={() => setHover(null)}
        >
          {points.map((p, i) => {
            const h = (Math.abs(p.net) / max) * (p.net >= 0 ? up : down);
            return (
              <button
                key={p.month}
                type="button"
                onMouseEnter={() => setHover(i)}
                onFocus={() => setHover(i)}
                onBlur={() => setHover(null)}
                onClick={() => onOpen(p.month)}
                aria-label={`${monthTitle(p.month)} : bilan ${formatMoney(p.net, { currency, signed: true })}`}
                className={cn(
                  "group relative flex h-full flex-col rounded-md focus-visible:ring-2 focus-visible:ring-ring focus-visible:outline-none",
                  hover === i && "bg-foreground/[0.04]",
                )}
              >
                <span className="flex flex-col justify-end" style={{ height: `${up}%` }}>
                  {p.net > 0 && (
                    <span
                      className="mx-auto w-full max-w-7 rounded-t-[4px] bg-income/80 group-hover:bg-income"
                      style={{ height: `${(h / up) * 100}%`, minHeight: 2 }}
                    />
                  )}
                </span>
                <span className="flex flex-col justify-start" style={{ height: `${down}%` }}>
                  {p.net < 0 && (
                    <span
                      className="mx-auto w-full max-w-7 rounded-b-[4px] bg-expense/80 group-hover:bg-expense"
                      style={{ height: `${(h / down) * 100}%`, minHeight: 2 }}
                    />
                  )}
                </span>
              </button>
            );
          })}
        </div>
        {/* Ligne du zéro. */}
        <div
          aria-hidden="true"
          className="pointer-events-none absolute inset-x-0 h-px bg-border"
          style={{ top: `${up}%` }}
        />
        {shown && (
          <div
            role="status"
            className="pointer-events-none absolute top-0 z-10 w-48 rounded-lg border border-border bg-popover px-3 py-2 text-xs shadow-md"
            style={{
              ...((hover ?? 0) < points.length / 2
                ? { left: `calc(${((hover ?? 0) + 1) / points.length} * 100% + 0.5rem)` }
                : {
                    right: `calc(${(points.length - (hover ?? 0)) / points.length} * 100% + 0.5rem)`,
                  }),
            }}
          >
            <p className="mb-1 font-semibold">{monthTitle(shown.month)}</p>
            <p className="flex justify-between gap-3">
              <span className="text-muted-foreground">Entrées</span>
              <span className="tabular">{formatMoney(shown.income, { currency })}</span>
            </p>
            <p className="flex justify-between gap-3">
              <span className="text-muted-foreground">Sorties</span>
              <span className="tabular">{formatMoney(shown.expense, { currency })}</span>
            </p>
            <p className="mt-1 flex justify-between gap-3 border-t border-border pt-1 font-medium">
              <span>Bilan</span>
              <span className="tabular">{formatMoney(shown.net, { currency, signed: true })}</span>
            </p>
          </div>
        )}
      </div>
      <div
        className="grid gap-1.5 text-center text-[11px] text-muted-foreground"
        style={{ gridTemplateColumns: `repeat(${points.length}, minmax(0, 1fr))` }}
        aria-hidden="true"
      >
        {points.map((p, i) => (
          <span key={p.month} className={cn(hover === i && "text-foreground")}>
            {monthShort(p.month)}
          </span>
        ))}
      </div>
      <table className="sr-only">
        <caption>Bilan des derniers mois</caption>
        <thead>
          <tr>
            <th scope="col">Mois</th>
            <th scope="col">Entrées</th>
            <th scope="col">Sorties</th>
            <th scope="col">Bilan</th>
          </tr>
        </thead>
        <tbody>
          {points.map((p) => (
            <tr key={p.month}>
              <th scope="row">{monthTitle(p.month)}</th>
              <td>{formatMoney(p.income, { currency })}</td>
              <td>{formatMoney(p.expense, { currency })}</td>
              <td>{formatMoney(p.net, { currency, signed: true })}</td>
            </tr>
          ))}
        </tbody>
      </table>
    </div>
  );
}
