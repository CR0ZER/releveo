import type { Status } from "@/components/money/status";
import { cn } from "@/lib/utils";

const LABELS: Record<Status, string> = {
  none: "Non pointée",
  cleared: "Pointée",
  reconciled: "Rapprochée",
};

/**
 * Pointage d'une opération, en point qui se remplit (rappel du logo) :
 * ○ non pointée → ◐ pointée → ● rapprochée. Simple indicateur : le pointage
 * se fait sur la sélection (barre, clic droit, touche P).
 */
export function StatusDot({ status, className }: { status: Status; className?: string }) {
  const glyph = (
    <svg viewBox="0 0 16 16" className="size-4" aria-hidden="true">
      <circle
        cx="8"
        cy="8"
        r="5.5"
        fill="none"
        strokeWidth="1.5"
        className={cn(
          "transition-colors duration-150",
          status === "none" ? "stroke-muted-foreground/60" : "stroke-primary dark:stroke-dot-soft",
        )}
      />
      <path
        d="M8 2.5 A5.5 5.5 0 0 1 8 13.5 Z"
        className={cn(
          "fill-primary transition-opacity duration-150 dark:fill-dot-soft",
          status === "none" ? "opacity-0" : "opacity-100",
        )}
      />
      <path
        d="M8 2.5 A5.5 5.5 0 0 0 8 13.5 Z"
        className={cn(
          "fill-primary transition-opacity duration-150 dark:fill-dot-soft",
          status === "reconciled" ? "opacity-100" : "opacity-0",
        )}
      />
    </svg>
  );

  return (
    <span role="img" aria-label={LABELS[status]} data-tip={LABELS[status]} className={className}>
      {glyph}
    </span>
  );
}
