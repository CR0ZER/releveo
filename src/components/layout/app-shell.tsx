import { useQuery } from "@tanstack/react-query";
import { Outlet } from "@tanstack/react-router";
import { useCallback, useState } from "react";
import { CommandPalette } from "@/components/layout/command-palette";
import { TopBar } from "@/components/layout/top-bar";
import { StartupProblemScreen } from "@/features/mises-a-jour/startup-problem";
import { UpdateBanner } from "@/features/mises-a-jour/update-banner";
import { VeilleIntro } from "@/features/veille/veille-intro";
import { useCommandPaletteShortcut } from "@/hooks/use-command-palette-shortcut";
import { commands } from "@/lib/bindings";

/** Une seule surface : la barre du haut (qui sert de barre de titre), puis la page. */
export function AppShell() {
  const [paletteOpen, setPaletteOpen] = useState(false);
  const togglePalette = useCallback(() => setPaletteOpen((open) => !open), []);
  useCommandPaletteShortcut(togglePalette);
  // La base n'a pas pu être ouverte (version plus récente…) : un écran
  // l'explique à la place des pages.
  const startup = useQuery({
    queryKey: ["demarrage"],
    queryFn: () => commands.startupProblem(),
    staleTime: Infinity,
  });

  if (startup.isPending) return null;
  if (startup.data) {
    return (
      <div className="flex h-full flex-col">
        <TopBar onSearch={() => {}} live={false} />
        <main className="min-h-0 flex-1 overflow-auto">
          <StartupProblemScreen problem={startup.data} />
        </main>
      </div>
    );
  }

  return (
    <div className="flex h-full flex-col">
      <TopBar onSearch={() => setPaletteOpen(true)} />
      <UpdateBanner />
      <VeilleIntro />
      <main className="min-h-0 flex-1 overflow-auto">
        <Outlet />
      </main>
      <CommandPalette open={paletteOpen} onOpenChange={setPaletteOpen} />
    </div>
  );
}
