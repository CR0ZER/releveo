import {
  DEMO_ACCOUNTS,
  DEMO_SCHEDULED,
  DEMO_TODAY,
  DEMO_TRANSACTIONS,
  type DemoTransaction,
} from "./demo-data";

// Calculs faits ici en JavaScript uniquement pour la démonstration : dans l'app
// réelle, ils viendront du cœur Rust (soldes, prévision), testés.

const MONTH = DEMO_TODAY.slice(0, 7); // "2026-11"
const inMonth = (iso: string) => iso.startsWith(MONTH);

export const netWorth = () => DEMO_ACCOUNTS.reduce((sum, a) => sum + a.balance, 0);

/** Variation du patrimoine depuis le 1er du mois (hors virements internes). */
export const monthChange = () =>
  DEMO_TRANSACTIONS.filter((t) => inMonth(t.date) && !t.transfer).reduce(
    (sum, t) => sum + t.amount,
    0,
  );

/** Patrimoine prévu au dernier jour du mois, avec les opérations planifiées. */
export const endOfMonthEstimate = () =>
  netWorth() +
  DEMO_SCHEDULED.filter((s) => inMonth(s.date) && s.date > DEMO_TODAY).reduce(
    (sum, s) => sum + s.amount,
    0,
  );

export type DayCell = {
  date: string;
  day: number;
  spent: number; // centimes, positif
  scheduled: number; // centimes, dépenses planifiées (positif)
  isToday: boolean;
  isFuture: boolean;
};

/** Les jours du mois avec leurs dépenses, pour le calendrier en points. */
export function monthDays(): DayCell[] {
  const [y, m] = MONTH.split("-").map(Number);
  const count = new Date(y, m, 0).getDate();
  return Array.from({ length: count }, (_, i) => {
    const date = `${MONTH}-${String(i + 1).padStart(2, "0")}`;
    const spent = DEMO_TRANSACTIONS.filter(
      (t) => t.date === date && t.amount < 0 && !t.transfer,
    ).reduce((sum, t) => sum - t.amount, 0);
    const scheduled = DEMO_SCHEDULED.filter((s) => s.date === date && s.amount < 0).reduce(
      (sum, s) => sum - s.amount,
      0,
    );
    return {
      date,
      day: i + 1,
      spent,
      scheduled,
      isToday: date === DEMO_TODAY,
      isFuture: date > DEMO_TODAY,
    };
  });
}

/** Lundi = 0 … dimanche = 6, pour aligner le premier jour du mois. */
export function firstWeekdayOfMonth() {
  const [y, m] = MONTH.split("-").map(Number);
  return (new Date(y, m - 1, 1).getDay() + 6) % 7;
}

export const monthLabel = () => {
  const [y, m] = MONTH.split("-").map(Number);
  const s = new Intl.DateTimeFormat("fr-FR", { month: "long", year: "numeric" }).format(
    new Date(y, m - 1, 1),
  );
  return s.charAt(0).toUpperCase() + s.slice(1);
};

export const upcoming = () =>
  DEMO_SCHEDULED.filter((s) => s.date > DEMO_TODAY).sort((a, b) => a.date.localeCompare(b.date));

export const byDateDesc = (a: DemoTransaction, b: DemoTransaction) =>
  b.date.localeCompare(a.date) || a.id.localeCompare(b.id);
