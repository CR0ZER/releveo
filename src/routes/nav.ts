export type NavItem = {
  to: "/" | "/tableau-de-bord" | "/analyse" | "/budget" | "/echeances" | "/veille" | "/reglages";
  label: string;
  /** Mots-clés supplémentaires pour la palette de commandes. */
  keywords?: string[];
};

/** Onglets de la barre du haut. */
export const MAIN_NAV: NavItem[] = [
  { to: "/", label: "Relevés", keywords: ["mois", "opérations", "registre", "import", "pointer"] },
  {
    to: "/tableau-de-bord",
    label: "Tableau de bord",
    keywords: ["accueil", "soldes", "résumé", "bilan"],
  },
  { to: "/analyse", label: "Analyse", keywords: ["statistiques", "rapports", "tendances"] },
  { to: "/budget", label: "Budget" },
  { to: "/echeances", label: "Échéances", keywords: ["planifiées", "récurrentes"] },
  {
    to: "/veille",
    label: "Veille",
    keywords: ["abonnements", "signalements", "hausse de prix", "inhabituel", "surveiller"],
  },
];

/** Les onglets à afficher : sans Veille quand elle est coupée dans les réglages. */
export function visibleNav(veille: boolean) {
  return MAIN_NAV.filter((item) => veille || item.to !== "/veille");
}

export const SETTINGS_NAV: NavItem = {
  to: "/reglages",
  label: "Réglages",
  keywords: ["préférences", "paramètres", "thème"],
};
