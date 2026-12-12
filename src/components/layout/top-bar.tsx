import { Link, useNavigate } from "@tanstack/react-router";
import { Monitor, Moon, Search, Settings, Sun } from "lucide-react";
import { AppIcon } from "@/components/brand/logo";
import { WindowControls } from "@/components/layout/window-controls";
import {
  DropdownMenu,
  DropdownMenuContent,
  DropdownMenuItem,
  DropdownMenuLabel,
  DropdownMenuRadioGroup,
  DropdownMenuRadioItem,
  DropdownMenuSeparator,
  DropdownMenuTrigger,
} from "@/components/ui/dropdown-menu";
import { Kbd } from "@/components/ui/kbd";
import { type Theme, useTheme } from "@/hooks/use-theme";
import { MAIN_NAV } from "@/routes/nav";

const THEME_ICONS: Record<Theme, typeof Sun> = { light: Sun, dark: Moon, system: Monitor };

function SettingsMenu() {
  const { theme, setTheme } = useTheme();
  const navigate = useNavigate();
  const ThemeIcon = THEME_ICONS[theme];
  return (
    <DropdownMenu>
      <DropdownMenuTrigger
        aria-label="Réglages et thème"
        data-tip="Réglages et thème"
        className="flex size-8 items-center justify-center rounded-lg text-foreground/60 transition-colors hover:bg-foreground/[0.07] hover:text-foreground focus-visible:ring-2 focus-visible:ring-ring focus-visible:outline-none"
      >
        <Settings className="size-4" strokeWidth={1.6} />
      </DropdownMenuTrigger>
      <DropdownMenuContent align="end" className="w-52">
        <DropdownMenuItem onSelect={() => navigate({ to: "/reglages" })}>
          <Settings />
          Réglages
        </DropdownMenuItem>
        <DropdownMenuSeparator />
        <DropdownMenuLabel className="flex items-center gap-2 text-xs font-normal text-muted-foreground">
          <ThemeIcon className="size-3.5" />
          Thème
        </DropdownMenuLabel>
        <DropdownMenuRadioGroup value={theme} onValueChange={(v) => setTheme(v as Theme)}>
          <DropdownMenuRadioItem value="light">Clair</DropdownMenuRadioItem>
          <DropdownMenuRadioItem value="dark">Sombre</DropdownMenuRadioItem>
          <DropdownMenuRadioItem value="system">Comme Windows</DropdownMenuRadioItem>
        </DropdownMenuRadioGroup>
      </DropdownMenuContent>
    </DropdownMenu>
  );
}

/**
 * Barre du haut, qui sert aussi de barre de titre : on la saisit pour déplacer
 * la fenêtre et on double-clique pour l'agrandir (`data-tauri-drag-region`).
 * Les liens et boutons restent cliquables.
 */
export function TopBar({ onSearch }: { onSearch: () => void }) {
  return (
    <header
      data-print="hide"
      data-tauri-drag-region
      className="flex h-12 shrink-0 items-center gap-6 border-b border-border/70 pr-2 pl-4 select-none"
    >
      <Link
        to="/"
        aria-label="Releveo, accueil"
        className="flex items-center gap-2 rounded-md focus-visible:ring-2 focus-visible:ring-ring focus-visible:outline-none"
      >
        <AppIcon className="size-6" />
        <span className="font-display text-[17px] font-semibold tracking-[-0.03em]">
          <span className="text-brand-wordmark-1">Rele</span>
          <span className="text-brand-wordmark-2">veo</span>
        </span>
      </Link>

      <nav aria-label="Navigation principale" className="flex items-center gap-1">
        {MAIN_NAV.map((item) => (
          <Link
            key={item.to}
            to={item.to}
            activeOptions={{ exact: item.to === "/" }}
            className="relative flex h-8 items-center rounded-lg px-3 text-[13.5px] font-medium text-foreground/60 transition-colors hover:bg-foreground/[0.05] hover:text-foreground focus-visible:ring-2 focus-visible:ring-ring focus-visible:outline-none data-[status=active]:text-foreground data-[status=active]:after:absolute data-[status=active]:after:inset-x-3 data-[status=active]:after:-bottom-2 data-[status=active]:after:h-0.5 data-[status=active]:after:rounded-full data-[status=active]:after:bg-primary dark:data-[status=active]:after:bg-dot-soft"
          >
            {item.label}
          </Link>
        ))}
      </nav>

      <div data-tauri-drag-region className="flex h-full flex-1 items-center justify-end gap-2">
        <button
          type="button"
          onClick={onSearch}
          className="flex h-8 w-64 items-center gap-2 rounded-lg bg-foreground/[0.05] px-2.5 text-[13px] text-muted-foreground transition-colors hover:bg-foreground/[0.08] hover:text-foreground focus-visible:ring-2 focus-visible:ring-ring focus-visible:outline-none"
        >
          <Search className="size-3.5" aria-hidden="true" />
          <span className="flex-1 text-left">Rechercher ou aller à…</span>
          <Kbd>Ctrl K</Kbd>
        </button>
        <SettingsMenu />
        <div aria-hidden="true" className="mx-1 h-5 w-px bg-border" />
        <WindowControls />
      </div>
    </header>
  );
}
