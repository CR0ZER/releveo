import { createRootRoute, createRoute, createRouter } from "@tanstack/react-router";
import { ChartColumn, PiggyBank } from "lucide-react";
import { AppShell } from "@/components/layout/app-shell";
import { ComingSoon } from "@/components/layout/coming-soon";
import { EcheancesPage } from "@/features/echeances/echeances-page";
import { ReglagesPage } from "@/features/reglages/reglages-page";
import { RelevesPage } from "@/features/releves/releves-page";
import { TableauDeBordPage } from "@/features/tableau-de-bord/tableau-de-bord-page";

const rootRoute = createRootRoute({ component: AppShell });

const routes = [
  createRoute({ getParentRoute: () => rootRoute, path: "/", component: RelevesPage }),
  createRoute({
    getParentRoute: () => rootRoute,
    path: "/tableau-de-bord",
    component: TableauDeBordPage,
  }),
  createRoute({
    getParentRoute: () => rootRoute,
    path: "/analyse",
    component: () => (
      <ComingSoon
        icon={ChartColumn}
        title="Analyse"
        description="Tes mois comparés entre eux : tendances par catégorie, par tiers, d'une année sur l'autre."
        step="Étape 5"
      />
    ),
  }),
  createRoute({
    getParentRoute: () => rootRoute,
    path: "/budget",
    component: () => (
      <ComingSoon
        icon={PiggyBank}
        title="Budget"
        description="Un budget par catégorie et par mois, comparé à chaque relevé."
        step="Étape 5"
      />
    ),
  }),
  createRoute({ getParentRoute: () => rootRoute, path: "/echeances", component: EcheancesPage }),
  createRoute({ getParentRoute: () => rootRoute, path: "/reglages", component: ReglagesPage }),
];

export const router = createRouter({ routeTree: rootRoute.addChildren(routes) });

declare module "@tanstack/react-router" {
  interface Register {
    router: typeof router;
  }
}
