import "@/styles/index.css";

import { QueryClient, QueryClientProvider } from "@tanstack/react-query";
import { RouterProvider } from "@tanstack/react-router";
import { StrictMode } from "react";
import { createRoot } from "react-dom/client";
import { TooltipProvider } from "@/components/ui/tooltip";
import { installApercu } from "@/dev/apercu";
import { ThemeProvider } from "@/lib/theme";
import { router } from "@/routes/router";

// Aperçu dans un navigateur, avec des données fictives (développement seulement ;
// retiré du build de production).
if (import.meta.env.DEV && !("__TAURI_INTERNALS__" in window)) {
  installApercu();
}

const queryClient = new QueryClient({
  defaultOptions: {
    // Données locales : pas besoin de recharger quand la fenêtre reprend le focus.
    queries: { refetchOnWindowFocus: false, retry: false },
  },
});

const root = document.getElementById("root");
if (!root) throw new Error("élément #root introuvable");

createRoot(root).render(
  <StrictMode>
    <ThemeProvider>
      <QueryClientProvider client={queryClient}>
        <TooltipProvider delayDuration={400}>
          <RouterProvider router={router} />
        </TooltipProvider>
      </QueryClientProvider>
    </ThemeProvider>
  </StrictMode>,
);
