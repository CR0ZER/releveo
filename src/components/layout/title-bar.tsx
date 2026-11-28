import { Search } from "lucide-react";
import { WindowControls } from "@/components/layout/window-controls";
import { Kbd } from "@/components/ui/kbd";

/**
 * Zone de titre intégrée à la page : on la saisit pour déplacer la fenêtre,
 * on double-clique pour l'agrandir (comportement de `data-tauri-drag-region`).
 * Les éléments interactifs (recherche, boutons) restent cliquables.
 */
export function TitleBar({ title, onSearch }: { title: string; onSearch: () => void }) {
  return (
    <header data-tauri-drag-region className="flex h-11 shrink-0 items-stretch pl-6 select-none">
      <div data-tauri-drag-region className="flex min-w-0 flex-1 items-center gap-4">
        <span
          data-tauri-drag-region
          className="truncate text-[13px] font-medium text-muted-foreground"
        >
          {title}
        </span>
        <div data-tauri-drag-region className="flex flex-1 justify-end pr-3">
          <button
            type="button"
            onClick={onSearch}
            className="flex h-7 w-64 items-center gap-2 rounded-md bg-foreground/[0.05] px-2.5 text-[13px] text-muted-foreground transition-colors hover:bg-foreground/[0.08] hover:text-foreground focus-visible:ring-2 focus-visible:ring-ring focus-visible:outline-none"
          >
            <Search className="size-3.5" aria-hidden="true" />
            <span className="flex-1 text-left">Rechercher ou aller à…</span>
            <Kbd>Ctrl K</Kbd>
          </button>
        </div>
      </div>
      <WindowControls />
    </header>
  );
}
