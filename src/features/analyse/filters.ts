import { analysePeriod } from "@/features/reglages/preferences";
import type { TransactionFilterInput_Deserialize as FilterInput } from "@/lib/bindings";

/** Périodes toutes prêtes. */
export const PERIODS = [
  { value: "month", label: "Ce mois-ci" },
  { value: "last-month", label: "Le mois dernier" },
  { value: "3-months", label: "Les 3 derniers mois" },
  { value: "year", label: "Cette année" },
  { value: "last-year", label: "L'an dernier" },
  { value: "12-months", label: "Les 12 derniers mois" },
  { value: "all", label: "Tout" },
  { value: "custom", label: "Personnalisée…" },
] as const;

export type Period = (typeof PERIODS)[number]["value"];

export type FilterState = {
  period: Period;
  /** Période personnalisée, `AAAA-MM-JJ`. */
  from: string;
  to: string;
  accountIds: number[];
  categoryIds: number[];
  uncategorized: boolean;
  payeeIds: number[];
  kind: "all" | "expense" | "income";
  statuses: string[];
  minAmount: string;
  maxAmount: string;
  text: string;
  includeTransfers: boolean;
  /** Seulement les opérations avec un drapeau. */
  flagged: boolean;
};

export const EMPTY_FILTER: FilterState = {
  period: "12-months",
  from: "",
  to: "",
  accountIds: [],
  categoryIds: [],
  uncategorized: false,
  payeeIds: [],
  kind: "all",
  statuses: [],
  minAmount: "",
  maxAmount: "",
  text: "",
  includeTransfers: false,
  flagged: false,
};

const iso = (d: Date) =>
  `${d.getFullYear()}-${String(d.getMonth() + 1).padStart(2, "0")}-${String(d.getDate()).padStart(2, "0")}`;

/** Bornes d'une période (`null` : sans limite). */
export function periodRange(f: FilterState, today = new Date()): [string | null, string | null] {
  const y = today.getFullYear();
  const m = today.getMonth();
  const day = (yy: number, mm: number, dd: number) => iso(new Date(yy, mm, dd));
  switch (f.period) {
    case "month":
      return [day(y, m, 1), day(y, m + 1, 0)];
    case "last-month":
      return [day(y, m - 1, 1), day(y, m, 0)];
    case "3-months":
      return [day(y, m - 2, 1), day(y, m + 1, 0)];
    case "year":
      return [day(y, 0, 1), day(y, 11, 31)];
    case "last-year":
      return [day(y - 1, 0, 1), day(y - 1, 11, 31)];
    case "12-months":
      return [day(y, m - 11, 1), day(y, m + 1, 0)];
    case "all":
      return [null, null];
    case "custom":
      return [f.from || null, f.to || null];
  }
}

/** Montant saisi (« 39,99 ») → centimes, `null` si vide ou illisible. */
function cents(text: string): number | null {
  const cleaned = text.replace(/[\s€]/g, "").replace(",", ".");
  if (!cleaned) return null;
  const n = Number(cleaned);
  return Number.isFinite(n) ? Math.round(Math.abs(n) * 100) : null;
}

export function toInput(f: FilterState): FilterInput {
  const [from, to] = periodRange(f);
  return {
    from,
    to,
    accountIds: f.accountIds,
    categoryIds: f.categoryIds,
    uncategorized: f.uncategorized,
    payeeIds: f.payeeIds,
    kind: f.kind,
    statuses: f.statuses,
    minAmount: cents(f.minAmount),
    maxAmount: cents(f.maxAmount),
    text: f.text.trim(),
    includeTransfers: f.includeTransfers,
    flagged: f.flagged,
  };
}

/** Nombre de filtres choisis en plus de la période. */
export function activeCount(f: FilterState) {
  return [
    f.accountIds.length > 0,
    f.categoryIds.length > 0 || f.uncategorized,
    f.payeeIds.length > 0,
    f.kind !== "all",
    f.statuses.length > 0,
    f.minAmount.trim() !== "" || f.maxAmount.trim() !== "",
    f.text.trim() !== "",
    f.includeTransfers,
    f.flagged,
  ].filter(Boolean).length;
}

/** Le filtre est gardé quand on change de page ; au départ, la période
 * choisie dans les Réglages. */
let remembered: FilterState = {
  ...EMPTY_FILTER,
  period: (PERIODS.some((p) => p.value === analysePeriod())
    ? analysePeriod()
    : EMPTY_FILTER.period) as Period,
};
export const rememberedFilter = () => remembered;
export const rememberFilter = (f: FilterState) => {
  remembered = f;
};
