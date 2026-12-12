import { useEffect, useRef } from "react";
import { formatMoney } from "@/lib/format";
import { monthShort, monthTitle, yearMarker } from "@/lib/months";
import { cn } from "@/lib/utils";

const BAR_MAX = 34; // hauteur max d'une demi-barre, en px

/** État du relevé d'un mois dans la frise. */
export type RailState = "reconciled" | "in_progress" | "empty" | "awaiting";

export type RailMonth = {
  month: string;
  income: number;
  expense: number;
  state: RailState;
};

const STATE_LABEL: Record<RailState, string> = {
  reconciled: "rapproché",
  in_progress: "en cours de traitement",
  empty: "aucune opération",
  awaiting: "relevé pas encore importé",
};

/** État du relevé, avec les points du logo : ● rapproché, ◐ en cours, ○ en attente. */
function StateMark({ state }: { state: RailState }) {
  const muted = state === "awaiting" || state === "empty";
  return (
    <svg viewBox="0 0 10 10" className="size-2.5" aria-hidden="true">
      <circle
        cx="5"
        cy="5"
        r="4"
        className={cn(
          "fill-none stroke-[1.3]",
          muted ? "stroke-muted-foreground/50" : "stroke-dot-strong",
        )}
      />
      {state === "reconciled" && <circle cx="5" cy="5" r="4" className="fill-dot-strong" />}
      {state === "in_progress" && <path d="M5 1a4 4 0 0 1 0 8z" className="fill-dot-strong" />}
    </svg>
  );
}

/**
 * La frise des relevés : navigation et vue d'ensemble. Chaque mois montre une
 * barre de solde (sarcelle vers le haut = excédent, orange vers le bas =
 * déficit) et l'état de son relevé. Elle défile horizontalement et s'ouvre sur
 * le mois sélectionné.
 */
export function MonthRail({
  months,
  selected,
  label = "Relevés par mois",
  discreet = false,
  onSelect,
}: {
  months: RailMonth[];
  selected: string | null;
  label?: string;
  /** Mode discret : pas de montant dans les infobulles. */
  discreet?: boolean;
  onSelect: (month: string) => void;
}) {
  const max = Math.max(1, ...months.map((m) => Math.abs(m.income - m.expense)));
  const selectedRef = useRef<HTMLButtonElement>(null);

  useEffect(() => {
    selectedRef.current?.scrollIntoView({ block: "nearest", inline: "center" });
  }, [selected]);

  return (
    <nav aria-label={label} className="flex items-stretch gap-1 overflow-x-auto pb-1">
      {months.map((m, i) => {
        const net = m.income - m.expense;
        const silent = m.state === "awaiting" || m.state === "empty";
        const h = silent ? 0 : Math.max(2, (Math.abs(net) / max) * BAR_MAX);
        const isSelected = m.month === selected;
        const year = yearMarker(m.month);
        const label =
          silent || discreet
            ? `${monthTitle(m.month)} : ${STATE_LABEL[m.state]}`
            : `${monthTitle(m.month)} : ${formatMoney(net, { signed: true })}, ${STATE_LABEL[m.state]}`;
        // Animation d'ouverture limitée aux 12 derniers mois.
        const delay = Math.max(0, i - Math.max(0, months.length - 12)) * 35;

        return (
          <button
            key={m.month}
            ref={isSelected ? selectedRef : undefined}
            type="button"
            aria-label={label}
            aria-current={isSelected ? "page" : undefined}
            data-tip={label}
            disabled={m.state === "awaiting"}
            onClick={() => onSelect(m.month)}
            className={cn(
              "group relative flex max-w-[96px] min-w-[58px] flex-1 shrink-0 flex-col items-center gap-1.5 rounded-xl pt-2 pb-2.5 transition-colors",
              "hover:bg-foreground/[0.04] focus-visible:ring-2 focus-visible:ring-ring focus-visible:outline-none",
              "disabled:cursor-default disabled:hover:bg-transparent",
              isSelected && "bg-card shadow-[0_1px_2px_rgb(14_27_61/0.06),0_0_0_1px_var(--border)]",
            )}
          >
            {year && (
              <span className="absolute -top-0.5 left-1.5 text-[10px] font-medium text-muted-foreground">
                {year}
              </span>
            )}
            <span
              className="relative flex h-[72px] w-full flex-col items-center"
              aria-hidden="true"
            >
              <span className="flex h-1/2 w-full items-end justify-center">
                {net > 0 && !silent && (
                  <span
                    className="rail-bar block w-3 rounded-t-[3px] bg-income/80 group-aria-[current=page]:bg-income"
                    style={{ height: h, animationDelay: `${delay}ms` }}
                  />
                )}
              </span>
              <span className="h-px w-8 bg-border" />
              <span className="flex h-1/2 w-full items-start justify-center">
                {net < 0 && !silent && (
                  <span
                    className="rail-bar rail-bar-down block w-3 rounded-b-[3px] bg-expense/75 group-aria-[current=page]:bg-expense"
                    style={{ height: h, animationDelay: `${delay}ms` }}
                  />
                )}
              </span>
            </span>
            <span
              className={cn(
                "flex items-center gap-1.5 text-[12.5px] tabular",
                isSelected ? "font-semibold text-foreground" : "text-muted-foreground",
              )}
            >
              <StateMark state={m.state} />
              {monthShort(m.month)}
            </span>
          </button>
        );
      })}
    </nav>
  );
}
