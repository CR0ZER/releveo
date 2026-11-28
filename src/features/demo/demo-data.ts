/**
 * Données d'exemple, fictives, pour présenter l'interface avant l'import de tes
 * vraies données (étape 2). Tout ce module disparaîtra quand les écrans seront
 * branchés sur la base.
 */

import type { Status } from "@/components/money/status";

export type { Status };

export type DemoAccount = {
  id: string;
  name: string;
  group: "Courant" | "Épargne";
  balance: number; // centimes
};

export type DemoTransaction = {
  id: string;
  date: string; // AAAA-MM-JJ
  accountId: string;
  payee: string;
  category: string;
  memo?: string;
  amount: number; // centimes, négatif = dépense
  status: Status;
  transfer?: boolean;
};

export type DemoScheduled = {
  id: string;
  date: string;
  accountId: string;
  payee: string;
  category: string;
  amount: number;
};

/** « Aujourd'hui » pour les données d'exemple. */
export const DEMO_TODAY = "2026-11-28";

export const DEMO_ACCOUNTS: DemoAccount[] = [
  { id: "courant", name: "Compte courant", group: "Courant", balance: 214_052 },
  { id: "especes", name: "Espèces", group: "Courant", balance: 8_500 },
  { id: "livret", name: "Livret A", group: "Épargne", balance: 905_000 },
  { id: "av", name: "Assurance vie", group: "Épargne", balance: 120_483 },
];

type Row = [
  day: number,
  payee: string,
  category: string,
  euros: number,
  status?: Status,
  memo?: string,
];

// Novembre 2026, compte courant. Montants en euros pour la lisibilité.
const NOVEMBER: Row[] = [
  [2, "Boulangerie du marché", "Alimentation:Boulangerie", -6.4, "reconciled"],
  [2, "Loyer", "Logement:Loyer", -780, "reconciled"],
  [3, "Box internet", "Logement:Internet", -29.99, "reconciled"],
  [3, "Pharmacie", "Santé:Pharmacie", -18.7, "reconciled"],
  [4, "Supermarché", "Alimentation:Courses", -87.35, "reconciled"],
  [5, "Streaming vidéo", "Loisirs:Abonnements", -13.49, "reconciled"],
  [5, "Assurance auto", "Transport:Assurance", -48.6, "reconciled"],
  [6, "Station-service", "Transport:Carburant", -62.1, "reconciled"],
  [7, "Restaurant Le Comptoir", "Alimentation:Restaurant", -42, "reconciled"],
  [8, "Marché", "Alimentation:Courses", -23.8, "reconciled"],
  [10, "Opérateur mobile", "Logement:Téléphone", -15.99, "reconciled"],
  [11, "Supermarché", "Alimentation:Courses", -64.2, "reconciled"],
  [12, "Librairie", "Loisirs:Livres", -27.9, "reconciled"],
  [13, "Électricité", "Logement:Énergie", -89, "reconciled"],
  [14, "Cinéma", "Loisirs:Sorties", -21, "reconciled"],
  [15, "Remboursement santé", "Santé:Remboursements", 14.2, "reconciled"],
  [16, "Boulangerie du marché", "Alimentation:Boulangerie", -8.1, "cleared"],
  [17, "Magasin de sport", "Loisirs:Sport", -129.99, "cleared", "Chaussures de course"],
  [18, "Supermarché", "Alimentation:Courses", -112.45, "cleared"],
  [19, "Station-service", "Transport:Carburant", -58.3, "cleared"],
  [20, "Virement vers Livret A", "Virement", -200, "cleared"],
  [21, "Restaurant Le Comptoir", "Alimentation:Restaurant", -36.5, "cleared"],
  [22, "Marché", "Alimentation:Courses", -19.6, "cleared"],
  [24, "Pharmacie", "Santé:Pharmacie", -9.9, "cleared"],
  [25, "Supermarché", "Alimentation:Courses", -71.15, "none"],
  [25, "Cadeau anniversaire", "Cadeaux", -45, "none", "Pour Julie"],
  [26, "Boulangerie du marché", "Alimentation:Boulangerie", -5.2, "none"],
  [27, "Garage", "Transport:Entretien", -186.4, "none", "Révision annuelle"],
  [27, "Vente d'occasion", "Revenus:Divers", 60, "none", "Vélo"],
  [28, "Supermarché", "Alimentation:Courses", -38.9, "none"],
];

const OCTOBER_SALARY: Row = [31, "Salaire", "Revenus:Salaire", 2450, "reconciled"];

const pad = (n: number) => String(n).padStart(2, "0");
const toCents = (euros: number) => Math.round(euros * 100);

export const DEMO_TRANSACTIONS: DemoTransaction[] = [
  ...NOVEMBER.map(([day, payee, category, euros, status = "none", memo], i) => ({
    id: `t${i}`,
    date: `2026-11-${pad(day)}`,
    accountId: "courant",
    payee,
    category,
    memo,
    amount: toCents(euros),
    status,
    transfer: category === "Virement",
  })),
  {
    id: "t-oct-salary",
    date: `2026-10-${pad(OCTOBER_SALARY[0])}`,
    accountId: "courant",
    payee: OCTOBER_SALARY[1],
    category: OCTOBER_SALARY[2],
    amount: toCents(OCTOBER_SALARY[3]),
    status: "reconciled",
  },
  {
    id: "t-livret",
    date: "2026-11-20",
    accountId: "livret",
    payee: "Virement depuis Compte courant",
    category: "Virement",
    amount: 20_000,
    status: "cleared",
    transfer: true,
  },
  {
    id: "t-especes",
    date: "2026-11-09",
    accountId: "especes",
    payee: "Primeur",
    category: "Alimentation:Courses",
    amount: -1_250,
    status: "none",
  },
];

export const DEMO_SCHEDULED: DemoScheduled[] = [
  {
    id: "s1",
    date: "2026-11-30",
    accountId: "courant",
    payee: "Salaire",
    category: "Revenus:Salaire",
    amount: 245_000,
  },
  {
    id: "s2",
    date: "2026-12-01",
    accountId: "courant",
    payee: "Loyer",
    category: "Logement:Loyer",
    amount: -78_000,
  },
  {
    id: "s3",
    date: "2026-12-03",
    accountId: "courant",
    payee: "Box internet",
    category: "Logement:Internet",
    amount: -2_999,
  },
  {
    id: "s4",
    date: "2026-12-05",
    accountId: "courant",
    payee: "Streaming vidéo",
    category: "Loisirs:Abonnements",
    amount: -1_349,
  },
  {
    id: "s5",
    date: "2026-12-05",
    accountId: "courant",
    payee: "Assurance auto",
    category: "Transport:Assurance",
    amount: -4_860,
  },
];

export const accountName = (id: string) => DEMO_ACCOUNTS.find((a) => a.id === id)?.name ?? id;
