import { Outlet } from "@tanstack/react-router";
import { useCallback, useState } from "react";
import { CommandPalette } from "@/components/layout/command-palette";
import { TopBar } from "@/components/layout/top-bar";
import { UpdateBanner } from "@/features/mises-a-jour/update-banner";
import { useCommandPaletteShortcut } from "@/hooks/use-command-palette-shortcut";

/** Une seule surface : la barre du haut (qui sert de barre de titre), puis la page. */
export function AppShell() {
  const [paletteOpen, setPaletteOpen] = useState(false);
  const togglePalette = useCallback(() => setPaletteOpen((open) => !open), []);
  useCommandPaletteShortcut(togglePalette);

  return (
    <div className="flex h-full flex-col">
      <TopBar onSearch={() => setPaletteOpen(true)} />
      <UpdateBanner />
      <main className="min-h-0 flex-1 overflow-auto">
        <Outlet />
      </main>
      <CommandPalette open={paletteOpen} onOpenChange={setPaletteOpen} />
    </div>
  );
}
