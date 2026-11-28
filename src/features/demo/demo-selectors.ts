import {
  DEMO_CATEGORY_AVERAGES,
  DEMO_CURRENT_MONTH,
  DEMO_MONTHS,
  DEMO_TRANSACTIONS,
  type DemoMonth,
  type DemoTransaction,
} from "./demo-data";

// Calculs faits en JavaScript uniquement pour la démonstration : dans l'app
// réelle, ils viendront du cœur Rust (totaux, soldes, moyennes), testés.

const inMonth = (t: DemoTransaction, month: string) => t.date.startsWith(month);

export function transactionsOf(month: string) {
  return DEMO_TRANSACTIONS.filter((t) => inMonth(t, month)).sort(
    (a, b) => b.date.localeCompare(a.date) || b.id.localeCompare(a.id),
  );
}

/** Entrées et sorties d'un mois, hors virements internes. */
function totalsOf(month: string) {
  let income = 0;
  let expense = 0;
  for (const t of transactionsOf(month)) {
    if (t.transfer) continue;
    if (t.amount > 0) income += t.amount;
    else expense -= t.amount;
  }
  return { income, expense };
}

/** Les mois de la frise, avec les totaux du mois détaillé calculés. */
export function months(): DemoMonth[] {
  return DEMO_MONTHS.map((m) =>
    m.month === DEMO_CURRENT_MONTH ? { ...m, ...totalsOf(m.month) } : m,
  );
}

export function monthSummary(month: string) {
  const m = months().find((x) => x.month === month);
  if (!m) throw new Error(`mois inconnu : ${month}`);
  const rows = transactionsOf(month);
  return {
    ...m,
    net: m.income - m.expense,
    detailed: rows.length > 0,
    toCategorize: rows.filter((t) => !t.category).length,
    toCheck: rows.filter((t) => t.status === "none").length,
    count: rows.length,
  };
}

export type CategorySpend = { name: string; spent: number; average: number };

/** Dépenses par catégorie principale, comparées à la moyenne mensuelle. */
export function spendingByCategory(rows: DemoTransaction[]): CategorySpend[] {
  const totals = new Map<string, number>();
  for (const t of rows) {
    if (t.amount >= 0 || t.transfer || !t.category) continue;
    const top = t.category.split(":")[0];
    totals.set(top, (totals.get(top) ?? 0) - t.amount);
  }
  return [...totals.entries()]
    .map(([name, spent]) => ({ name, spent, average: DEMO_CATEGORY_AVERAGES[name] ?? 0 }))
    .sort((a, b) => b.spent - a.spent);
}

const MONTH_LONG = new Intl.DateTimeFormat("fr-FR", { month: "long", year: "numeric" });
const MONTH_SHORT = new Intl.DateTimeFormat("fr-FR", { month: "short" });
const MONTH_NAME = new Intl.DateTimeFormat("fr-FR", { month: "long" });

const toDate = (month: string) => {
  const [y, m] = month.split("-").map(Number);
  return new Date(y, m - 1, 1);
};
const capitalize = (s: string) => s.charAt(0).toUpperCase() + s.slice(1);

/** `2026-11` → `Novembre 2026`. */
export const monthTitle = (month: string) => capitalize(MONTH_LONG.format(toDate(month)));
/** `2026-11` → `nov.`. */
export const monthShort = (month: string) => MONTH_SHORT.format(toDate(month));
/** `2026-11` → `novembre`. */
export const monthName = (month: string) => MONTH_NAME.format(toDate(month));
/** Année si elle change dans la frise (janvier), sinon rien. */
export const yearMarker = (month: string) => (month.endsWith("-01") ? month.slice(0, 4) : null);
