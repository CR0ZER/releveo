import { NEXT_STATUS, type Status } from "@/components/money/status";
import { cn } from "@/lib/utils";

const LABELS: Record<Status, string> = {
  none: "Non pointée",
  cleared: "Pointée",
  reconciled: "Rapprochée",
};

/**
 * Pointage d'une opération, en point qui se remplit (rappel du logo) :
 * ○ non pointée → ◐ pointée → ● rapprochée.
 */
export function StatusDot({
  status,
  onAdvance,
  className,
}: {
  status: Status;
  onAdvance?: () => void;
  className?: string;
}) {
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

  if (!onAdvance) {
    return (
      <span role="img" aria-label={LABELS[status]} title={LABELS[status]} className={className}>
        {glyph}
      </span>
    );
  }

  return (
    <button
      type="button"
      onClick={onAdvance}
      aria-label={`${LABELS[status]} — cliquer pour passer à « ${LABELS[NEXT_STATUS[status]]} »`}
      title={LABELS[status]}
      className={cn(
        "flex size-7 items-center justify-center rounded-full transition-colors hover:bg-primary/10 focus-visible:ring-2 focus-visible:ring-ring focus-visible:outline-none",
        className,
      )}
    >
      {glyph}
    </button>
  );
}
