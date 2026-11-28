import { createRootRoute, createRoute, createRouter } from "@tanstack/react-router";
import { CalendarClock, ChartColumn, PiggyBank, ReceiptText } from "lucide-react";
import { AppShell } from "@/components/layout/app-shell";
import { ComingSoon } from "@/components/layout/coming-soon";
import { AccueilPage } from "@/features/accueil/accueil-page";
import { ReglagesPage } from "@/features/reglages/reglages-page";

const rootRoute = createRootRoute({ component: AppShell });

const routes = [
  createRoute({ getParentRoute: () => rootRoute, path: "/", component: AccueilPage }),
  createRoute({
    getParentRoute: () => rootRoute,
    path: "/operations",
    component: () => (
      <ComingSoon
        icon={ReceiptText}
        title="Opérations"
        description="Le registre de toutes tes opérations, avec recherche, filtres et pointage."
        step="Étape 3"
      />
    ),
  }),
  createRoute({
    getParentRoute: () => rootRoute,
    path: "/planifiees",
    component: () => (
      <ComingSoon
        icon={CalendarClock}
        title="Opérations planifiées"
        description="Loyer, abonnements, salaire : saisis une fois, insérés automatiquement."
        step="Étape 4"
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
        description="Un budget par catégorie et par mois, comparé à tes dépenses réelles."
        step="Étape 5"
      />
    ),
  }),
  createRoute({
    getParentRoute: () => rootRoute,
    path: "/rapports",
    component: () => (
      <ComingSoon
        icon={ChartColumn}
        title="Rapports"
        description="Où part ton argent : par catégorie, par tiers, mois après mois."
        step="Étape 5"
      />
    ),
  }),
  createRoute({ getParentRoute: () => rootRoute, path: "/reglages", component: ReglagesPage }),
];

export const router = createRouter({ routeTree: rootRoute.addChildren(routes) });

declare module "@tanstack/react-router" {
  interface Register {
    router: typeof router;
  }
}
