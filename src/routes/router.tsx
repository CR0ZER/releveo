import { createRootRoute, createRoute, createRouter } from "@tanstack/react-router";
import { AppShell } from "@/components/layout/app-shell";
import { AnalysePage } from "@/features/analyse/analyse-page";
import { BudgetPage } from "@/features/budget/budget-page";
import { EcheancesPage } from "@/features/echeances/echeances-page";
import { ReglagesPage } from "@/features/reglages/reglages-page";
import { RelevesPage } from "@/features/releves/releves-page";
import { TableauDeBordPage } from "@/features/tableau-de-bord/tableau-de-bord-page";
import { VeillePage } from "@/features/veille/veille-page";

const rootRoute = createRootRoute({ component: AppShell });

const routes = [
  createRoute({ getParentRoute: () => rootRoute, path: "/", component: RelevesPage }),
  createRoute({
    getParentRoute: () => rootRoute,
    path: "/tableau-de-bord",
    component: TableauDeBordPage,
  }),
  createRoute({ getParentRoute: () => rootRoute, path: "/analyse", component: AnalysePage }),
  createRoute({ getParentRoute: () => rootRoute, path: "/budget", component: BudgetPage }),
  createRoute({ getParentRoute: () => rootRoute, path: "/echeances", component: EcheancesPage }),
  createRoute({ getParentRoute: () => rootRoute, path: "/veille", component: VeillePage }),
  createRoute({ getParentRoute: () => rootRoute, path: "/reglages", component: ReglagesPage }),
];

export const router = createRouter({ routeTree: rootRoute.addChildren(routes) });

declare module "@tanstack/react-router" {
  interface Register {
    router: typeof router;
  }
}
