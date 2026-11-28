import type { CategorySpend } from "@/features/demo/demo-selectors";
import { formatMoney } from "@/lib/format";
import { cn } from "@/lib/utils";

/**
 * Où est parti l'argent : une barre par catégorie, et un trait vertical à la
 * hauteur de ta moyenne sur 12 mois. Ce qui dépasse le trait est en orange.
 */
export function CategoryBreakdown({ items }: { items: CategorySpend[] }) {
  const scale = Math.max(1, ...items.map((c) => Math.max(c.spent, c.average))) * 1.08;
  const pct = (cents: number) => `${(cents / scale) * 100}%`;

  return (
    <section aria-labelledby="ou-est-parti" className="flex flex-col gap-4">
      <div className="flex flex-col gap-0.5">
        <h2 id="ou-est-parti" className="text-[15px] font-semibold">
          Où est parti l'argent
        </h2>
        <p className="text-[13px] text-muted-foreground">
          Le trait marque ta moyenne mensuelle sur 12 mois.
        </p>
      </div>
      <ul className="flex flex-col gap-3.5">
        {items.map((c) => {
          const over = c.average > 0 && c.spent > c.average * 1.1;
          const delta = c.spent - c.average;
          return (
            <li key={c.name} className="flex flex-col gap-1.5">
              <div className="flex items-baseline justify-between gap-3 text-[13.5px]">
                <span className="font-medium">{c.name}</span>
                <span className="tabular">
                  {formatMoney(c.spent)}
                  {c.average > 0 && (
                    <span
                      className={cn(
                        "ml-2 text-xs",
                        over ? "text-expense" : "text-muted-foreground",
                      )}
                    >
                      {delta >= 0 ? "+" : "−"}
                      {formatMoney(Math.abs(delta))}
                    </span>
                  )}
                </span>
              </div>
              <div className="relative h-2 rounded-full bg-foreground/[0.06]" aria-hidden="true">
                <div
                  className={cn(
                    "h-full rounded-full",
                    over ? "bg-expense/85" : "bg-primary/80 dark:bg-dot-soft/80",
                  )}
                  style={{ width: pct(c.spent) }}
                />
                {c.average > 0 && (
                  <div
                    className="absolute -top-1 -bottom-1 w-0.5 rounded-full bg-foreground/70"
                    style={{ left: pct(c.average) }}
                  />
                )}
              </div>
            </li>
          );
        })}
      </ul>
    </section>
  );
}
