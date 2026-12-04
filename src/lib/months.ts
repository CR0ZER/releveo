/**
 * Utilitaires pour les mois au format `AAAA-MM`. Une année seule (`AAAA`,
 * dans la vue par année) s'affiche telle quelle.
 */

const LONG = new Intl.DateTimeFormat("fr-FR", { month: "long", year: "numeric" });
const SHORT = new Intl.DateTimeFormat("fr-FR", { month: "short" });
const NAME = new Intl.DateTimeFormat("fr-FR", { month: "long" });

function toDate(month: string) {
  const [y, m] = month.split("-").map(Number);
  return new Date(y, m - 1, 1);
}

const capitalize = (s: string) => s.charAt(0).toUpperCase() + s.slice(1);

const isYear = (period: string) => !period.includes("-");

/** `2026-11` → `Novembre 2026` ; `2026` → `2026`. */
export const monthTitle = (month: string) =>
  isYear(month) ? month : capitalize(LONG.format(toDate(month)));
/** `2026-11` → `nov.` ; `2026` → `2026`. */
export const monthShort = (month: string) => (isYear(month) ? month : SHORT.format(toDate(month)));
/** `2026-11` → `novembre`. */
export const monthName = (month: string) => NAME.format(toDate(month));
/** L'année à afficher au-dessus de janvier dans la frise. */
export const yearMarker = (month: string) => (month.endsWith("-01") ? month.slice(0, 4) : null);

/** `2026-12` → `2027-01`. */
export function nextMonth(month: string): string {
  const d = toDate(month);
  d.setMonth(d.getMonth() + 1);
  return `${d.getFullYear()}-${String(d.getMonth() + 1).padStart(2, "0")}`;
}

/** Le mois en cours, `AAAA-MM`. */
export function currentMonth(now = new Date()): string {
  return `${now.getFullYear()}-${String(now.getMonth() + 1).padStart(2, "0")}`;
}
