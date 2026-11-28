/**
 * Données d'exemple, fictives, pour présenter l'interface avant l'import de tes
 * vraies données (étape 2). Tout ce module disparaîtra quand les écrans seront
 * branchés sur la base.
 *
 * Scénario : début décembre 2026, le relevé de novembre vient d'être importé
 * depuis le fichier OFX de la banque. Il reste à catégoriser, pointer, rapprocher.
 */

import type { Status } from "@/components/money/status";

export type { Status };

export type DemoAccount = {
  id: string;
  name: string;
  balance: number; // centimes, solde à la fin du dernier relevé
};

export type DemoTransaction = {
  id: string;
  date: string; // AAAA-MM-JJ
  accountId: string;
  payee: string;
  /** Vide = l'app n'a pas su catégoriser : à faire par l'utilisateur. */
  category: string;
  memo?: string;
  amount: number; // centimes, négatif = dépense
  status: Status;
  transfer?: boolean;
};

/** État du relevé d'un mois. */
export type MonthState = "reconciled" | "in-progress" | "awaiting";

export type DemoMonth = {
  month: string; // AAAA-MM
  income: number; // centimes, positif
  expense: number; // centimes, positif
  state: MonthState;
};

export const DEMO_ACCOUNTS: DemoAccount[] = [
  { id: "courant", name: "Compte courant", balance: 341_287 },
  { id: "especes", name: "Espèces", balance: 8_500 },
  { id: "livret", name: "Livret A", balance: 925_000 },
  { id: "av", name: "Assurance vie", balance: 120_483 },
];

type Row = [
  day: number,
  payee: string,
  category: string,
  euros: number,
  status?: Status,
  memo?: string,
];

// Relevé de novembre 2026, compte courant. Montants en euros pour la lisibilité.
// Les libellés en majuscules sont des libellés bruts de la banque, non reconnus.
const NOVEMBER: Row[] = [
  [2, "Boulangerie du marché", "Alimentation:Boulangerie", -6.4, "cleared"],
  [2, "Loyer", "Logement:Loyer", -780, "cleared"],
  [3, "Box internet", "Logement:Internet", -29.99, "cleared"],
  [3, "Pharmacie", "Santé:Pharmacie", -18.7, "cleared"],
  [4, "Supermarché", "Alimentation:Courses", -87.35, "cleared"],
  [5, "Streaming vidéo", "Loisirs:Abonnements", -13.49, "cleared"],
  [5, "Assurance auto", "Transport:Assurance", -48.6, "cleared"],
  [6, "Station-service", "Transport:Carburant", -62.1, "cleared"],
  [7, "Restaurant Le Comptoir", "Alimentation:Restaurant", -42, "cleared"],
  [8, "Marché", "Alimentation:Courses", -23.8, "cleared"],
  [10, "Opérateur mobile", "Logement:Téléphone", -15.99, "cleared"],
  [11, "Supermarché", "Alimentation:Courses", -64.2, "cleared"],
  [12, "Librairie", "Loisirs:Livres", -27.9, "cleared"],
  [13, "Électricité", "Logement:Énergie", -89, "cleared"],
  [14, "Cinéma", "Loisirs:Sorties", -21, "cleared"],
  [15, "Remboursement santé", "Santé:Remboursements", 14.2, "cleared"],
  [16, "Boulangerie du marché", "Alimentation:Boulangerie", -8.1, "cleared"],
  [17, "Magasin de sport", "Loisirs:Sport", -129.99, "cleared", "Chaussures de course"],
  [18, "Supermarché", "Alimentation:Courses", -112.45, "none"],
  [19, "Station-service", "Transport:Carburant", -58.3, "none"],
  [19, "PRLV SEPA ASSOC SPORTIVE 4471", "", -35, "none"],
  [20, "Virement vers Livret A", "Virement", -200, "none"],
  [21, "Restaurant Le Comptoir", "Alimentation:Restaurant", -36.5, "none"],
  [22, "CB MARCHE NOEL 2211", "", -27.4, "none"],
  [24, "Pharmacie", "Santé:Pharmacie", -9.9, "none"],
  [25, "Supermarché", "Alimentation:Courses", -71.15, "none"],
  [25, "VIR INST M DURAND", "", 45, "none"],
  [26, "Boulangerie du marché", "Alimentation:Boulangerie", -5.2, "none"],
  [27, "Garage", "Transport:Entretien", -186.4, "none", "Révision annuelle"],
  [28, "Salaire", "Revenus:Salaire", 2450, "none"],
];

const pad = (n: number) => String(n).padStart(2, "0");
const toCents = (euros: number) => Math.round(euros * 100);

export const DEMO_TRANSACTIONS: DemoTransaction[] = NOVEMBER.map(
  ([day, payee, category, euros, status = "none", memo], i) => ({
    id: `t${i}`,
    date: `2026-11-${pad(day)}`,
    accountId: "courant",
    payee,
    category,
    memo,
    amount: toCents(euros),
    status,
    transfer: category === "Virement",
  }),
);

/** Le mois détaillé dans les données d'exemple. */
export const DEMO_CURRENT_MONTH = "2026-11";

/** Les 11 mois précédents (déjà rapprochés), novembre, puis décembre en attente. */
export const DEMO_MONTHS: DemoMonth[] = [
  { month: "2025-12", income: 290_000, expense: 301_240, state: "reconciled" },
  { month: "2026-01", income: 245_000, expense: 218_310, state: "reconciled" },
  { month: "2026-02", income: 245_000, expense: 199_870, state: "reconciled" },
  { month: "2026-03", income: 252_400, expense: 207_520, state: "reconciled" },
  { month: "2026-04", income: 245_000, expense: 231_090, state: "reconciled" },
  { month: "2026-05", income: 245_000, expense: 196_400, state: "reconciled" },
  { month: "2026-06", income: 260_150, expense: 214_880, state: "reconciled" },
  { month: "2026-07", income: 245_000, expense: 287_630, state: "reconciled" },
  { month: "2026-08", income: 245_000, expense: 263_150, state: "reconciled" },
  { month: "2026-09", income: 245_000, expense: 205_770, state: "reconciled" },
  { month: "2026-10", income: 245_000, expense: 221_340, state: "reconciled" },
  { month: DEMO_CURRENT_MONTH, income: 0, expense: 0, state: "in-progress" }, // calculé
  { month: "2026-12", income: 0, expense: 0, state: "awaiting" },
];

/** Dépenses moyennes par mois et par catégorie, sur les 12 derniers mois (centimes). */
export const DEMO_CATEGORY_AVERAGES: Record<string, number> = {
  Logement: 91_500,
  Alimentation: 52_000,
  Transport: 21_000,
  Loisirs: 15_500,
  Santé: 4_000,
  Cadeaux: 3_500,
};
