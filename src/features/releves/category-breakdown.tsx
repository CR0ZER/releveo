import { formatMoney } from "@/lib/format";
import { cn } from "@/lib/utils";

export type CategorySpend = { name: string; spent: number; average: number };

/**
 * Où est parti l'argent : une barre par catégorie, et un trait vertical à la
 * hauteur de la référence : moyenne mensuelle sur 12 mois pour un mois,
 * année précédente pour une année. Ce qui dépasse de plus de 10 % est en orange.
 */
export function CategoryBreakdown({
  items,
  period = "month",
}: {
  items: CategorySpend[];
  period?: "month" | "year";
}) {
  const scale = Math.max(1, ...items.map((c) => Math.max(c.spent, c.average))) * 1.08;
  const pct = (cents: number) => `${(cents / scale) * 100}%`;

  return (
    <section aria-labelledby="ou-est-parti" className="flex flex-col gap-4">
      <div className="flex flex-col gap-0.5">
        <h2 id="ou-est-parti" className="text-[15px] font-semibold">
          Où est parti l'argent
        </h2>
        <p className="text-[13px] text-muted-foreground">
          {period === "year"
            ? "Le trait marque tes dépenses de l'année précédente."
            : "Le trait marque ta moyenne mensuelle sur les 12 mois précédents."}
        </p>
      </div>
      {items.length === 0 ? (
        <p className="text-sm text-muted-foreground">
          {period === "year" ? "Aucune dépense cette année." : "Aucune dépense ce mois-ci."}
        </p>
      ) : (
        <ul className="flex flex-col gap-3.5">
          {items.map((c) => {
            const over = c.average > 0 && c.spent > c.average * 1.1;
            const delta = c.spent - c.average;
            return (
              <li key={c.name} className="flex flex-col gap-1.5">
                <div className="flex items-baseline justify-between gap-3 text-[13.5px]">
                  <span className="min-w-0 truncate font-medium">{c.name}</span>
                  <span className="discret shrink-0 tabular">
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
      )}
    </section>
  );
}
