import { createRootRoute, createRoute, createRouter } from "@tanstack/react-router";
import { PiggyBank } from "lucide-react";
import { AppShell } from "@/components/layout/app-shell";
import { ComingSoon } from "@/components/layout/coming-soon";
import { AnalysePage } from "@/features/analyse/analyse-page";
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
  createRoute({ getParentRoute: () => rootRoute, path: "/analyse", component: AnalysePage }),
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
