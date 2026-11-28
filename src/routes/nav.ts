import {
  CalendarClock,
  ChartColumn,
  House,
  type LucideIcon,
  PiggyBank,
  ReceiptText,
  Settings,
} from "lucide-react";

export type NavItem = {
  to: "/" | "/operations" | "/planifiees" | "/budget" | "/rapports" | "/reglages";
  label: string;
  icon: LucideIcon;
  /** Mots-clés supplémentaires pour la palette de commandes. */
  keywords?: string[];
};

export const MAIN_NAV: NavItem[] = [
  { to: "/", label: "Accueil", icon: House, keywords: ["tableau de bord", "soldes"] },
  { to: "/operations", label: "Opérations", icon: ReceiptText, keywords: ["registre"] },
  { to: "/planifiees", label: "Planifiées", icon: CalendarClock, keywords: ["récurrentes"] },
  { to: "/budget", label: "Budget", icon: PiggyBank },
  { to: "/rapports", label: "Rapports", icon: ChartColumn, keywords: ["statistiques"] },
];

export const SETTINGS_NAV: NavItem = {
  to: "/reglages",
  label: "Réglages",
  icon: Settings,
  keywords: ["préférences", "paramètres"],
};
