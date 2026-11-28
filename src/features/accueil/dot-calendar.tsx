import type { DayCell } from "@/features/demo/demo-selectors";
import { formatLongDay, formatMoney } from "@/lib/format";
import { cn } from "@/lib/utils";

const WEEKDAYS = ["Lun.", "Mar.", "Mer.", "Jeu.", "Ven.", "Sam.", "Dim."];
const MAX_R = 15; // rayon max d'un point, en px (case de 40 px)
const MIN_R = 2;

/**
 * Le calendrier en points : chaque jour est un point dont l'aire est
 * proportionnelle aux dépenses du jour. Les jours à venir montrent en cercle
 * creux les dépenses planifiées. C'est le logo, dessiné par tes données.
 */
export function DotCalendar({
  days,
  offset,
  selected,
  onSelect,
}: {
  days: DayCell[];
  /** Position du 1er du mois dans la semaine (lundi = 0). */
  offset: number;
  selected: string | null;
  onSelect: (date: string | null) => void;
}) {
  // Échelle plafonnée au 90ᵉ centile : un seul gros jour (le loyer) ne doit pas
  // réduire tous les autres à des têtes d'épingle. Au-delà, le point est au maximum.
  const values = days
    .map((d) => (d.isFuture ? d.scheduled : d.spent))
    .filter((v) => v > 0)
    .sort((a, b) => b - a);
  const max = Math.max(1, values[Math.floor(values.length * 0.1)] ?? 1);
  const radius = (cents: number) =>
    cents <= 0 ? MIN_R : Math.max(3, MAX_R * Math.sqrt(Math.min(1, cents / max)));

  return (
    <div className="grid grid-cols-7 gap-x-1 gap-y-1.5">
      {WEEKDAYS.map((w) => (
        <div key={w} className="pb-1 text-center text-xs text-muted-foreground">
          {w}
        </div>
      ))}
      {Array.from({ length: offset }, (_, i) => (
        <div key={`vide-${i}`} />
      ))}
      {days.map((d, i) => {
        const value = d.isFuture ? d.scheduled : d.spent;
        const r = radius(value);
        const strong = value > max * 0.35;
        const isSelected = selected === d.date;
        const label = d.isFuture
          ? `${formatLongDay(d.date)} : ${d.scheduled ? `${formatMoney(d.scheduled)} de dépenses planifiées` : "rien de planifié"}`
          : `${formatLongDay(d.date)} : ${d.spent ? `${formatMoney(d.spent)} de dépenses` : "aucune dépense"}`;

        return (
          <button
            key={d.date}
            type="button"
            aria-label={label}
            aria-pressed={isSelected}
            title={label}
            onClick={() => onSelect(isSelected ? null : d.date)}
            className={cn(
              "flex h-[58px] flex-col items-center justify-center gap-0.5 rounded-lg transition-colors",
              "hover:bg-foreground/[0.04] focus-visible:ring-2 focus-visible:ring-ring focus-visible:outline-none",
              isSelected && "bg-primary/[0.08] hover:bg-primary/[0.1]",
            )}
          >
            <svg viewBox="0 0 40 40" className="size-9" aria-hidden="true">
              {d.isToday && (
                <circle
                  cx="20"
                  cy="20"
                  r="18"
                  fill="none"
                  strokeWidth="1.25"
                  className="stroke-primary/50"
                />
              )}
              {d.isFuture ? (
                <circle
                  cx="20"
                  cy="20"
                  r={r}
                  fill="none"
                  strokeWidth="1.5"
                  strokeDasharray={d.scheduled ? undefined : "1 2.5"}
                  className="dot-in stroke-dot-soft"
                  style={{ animationDelay: `${i * 22}ms` }}
                />
              ) : (
                <circle
                  cx="20"
                  cy="20"
                  r={r}
                  className={cn("dot-in", strong ? "fill-dot-strong" : "fill-dot-soft")}
                  style={{ animationDelay: `${i * 22}ms` }}
                />
              )}
            </svg>
            <span
              className={cn(
                "text-[10px] leading-none tabular",
                d.isToday
                  ? "font-semibold text-primary dark:text-dot-soft"
                  : "text-muted-foreground/70",
              )}
            >
              {d.day}
            </span>
          </button>
        );
      })}
    </div>
  );
}
