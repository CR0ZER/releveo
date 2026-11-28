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

/**
 * Découpe un montant pour un affichage typographique :
 * `-123456` → `{ units: "-1 234", fraction: "56", currency: "€" }`.
 */
export function splitMoney(cents: number, currency = "EUR") {
  const parts = moneyFormatter(currency, "auto").formatToParts(cents / 100);
  const pick = (...types: string[]) =>
    parts
      .filter((p) => types.includes(p.type))
      .map((p) => p.value)
      .join("");
  return {
    units: pick("minusSign", "integer", "group").trim(),
    fraction: pick("fraction"),
    currency: pick("currency"),
  };
}

/**
 * Lit un montant saisi par l'utilisateur et le renvoie en centimes, ou `null`
 * s'il est illisible. Accepte `1 234,56`, `-12.5`, `+3`, `1234,5 €`.
 */
export function parseMoneyInput(input: string): number | null {
  const cleaned = input.replace(/[\s€]/g, "").replace(",", ".");
  if (!/^[-+]?(\d+(\.\d{0,2})?|\.\d{1,2})$/.test(cleaned)) return null;
  const cents = Math.round(Number.parseFloat(cleaned) * 100);
  return Number.isSafeInteger(cents) ? cents : null;
}

const LONG_DAY = new Intl.DateTimeFormat("fr-FR", {
  weekday: "long",
  day: "numeric",
  month: "long",
});
const SHORT_DAY = new Intl.DateTimeFormat("fr-FR", {
  weekday: "short",
  day: "numeric",
  month: "short",
});

/** Date ISO `AAAA-MM-JJ` en date locale, sans décalage de fuseau. */
export function parseIsoDate(iso: string): Date {
  const [y, m, d] = iso.split("-").map(Number);
  return new Date(y, m - 1, d);
}

/** `2026-11-25` → `Mercredi 25 novembre`. */
export function formatLongDay(iso: string): string {
  const s = LONG_DAY.format(parseIsoDate(iso));
  return s.charAt(0).toUpperCase() + s.slice(1);
}

/** `2026-12-01` → `mar. 1 déc.`. */
export function formatShortDay(iso: string): string {
  return SHORT_DAY.format(parseIsoDate(iso));
}
