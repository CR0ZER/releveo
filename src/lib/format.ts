/**
 * Formatage pour l'affichage. Les montants arrivent du Rust en **centimes**
 * (entiers) : on ne fait jamais de calcul en nombres à virgule côté interface.
 */

const moneyFormatters = new Map<string, Intl.NumberFormat>();

function moneyFormatter(currency: string, signDisplay: "auto" | "exceptZero") {
  const key = `${currency}:${signDisplay}`;
  let formatter = moneyFormatters.get(key);
  if (!formatter) {
    formatter = new Intl.NumberFormat("fr-FR", {
      style: "currency",
      currency,
      signDisplay,
    });
    moneyFormatters.set(key, formatter);
  }
  return formatter;
}

/**
 * `-123456` → `-1 234,56 €`.
 * Avec `signed`, les montants positifs portent un `+` explicite (`+12,00 €`).
 */
export function formatMoney(
  cents: number,
  { currency = "EUR", signed = false }: { currency?: string; signed?: boolean } = {},
): string {
  if (!Number.isSafeInteger(cents)) {
    throw new RangeError(`montant invalide : ${cents}`);
  }
  return moneyFormatter(currency, signed ? "exceptZero" : "auto").format(cents / 100);
}
