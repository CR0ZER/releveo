import { formatMoney, splitMoney } from "@/lib/format";
import { cn } from "@/lib/utils";

/**
 * Montant affiché. Les chiffres sont toujours tabulaires (alignés en colonne).
 * `tone` colore selon le signe : sarcelle pour un revenu, orange pour une dépense.
 * `currency` : code ISO de la devise (euro par défaut).
 */
export function Amount({
  cents,
  signed = false,
  tone = false,
  currency = "EUR",
  className,
}: {
  cents: number;
  signed?: boolean;
  tone?: boolean;
  currency?: string;
  className?: string;
}) {
  return (
    <span
      data-amount
      className={cn(
        "whitespace-nowrap tabular",
        tone && cents > 0 && "text-income",
        tone && cents < 0 && "text-expense",
        className,
      )}
    >
      {formatMoney(cents, { signed, currency })}
    </span>
  );
}

/**
 * Grand montant typographique (Lexend) : les euros en grand, les centimes
 * plus petits et plus clairs. Le montant est l'élément graphique de la page.
 */
export function DisplayAmount({ cents, className }: { cents: number; className?: string }) {
  const { units, fraction, currency } = splitMoney(cents);
  return (
    <span
      data-amount
      className={cn(
        "font-display leading-none font-semibold tracking-[-0.035em] tabular",
        className,
      )}
      aria-label={formatMoney(cents)}
    >
      <span aria-hidden="true">{units}</span>
      <span
        aria-hidden="true"
        className="ml-[0.04em] text-[0.46em] tracking-normal text-muted-foreground"
      >
        ,{fraction} {currency}
      </span>
    </span>
  );
}
