import { Link, Outlet } from "@tanstack/react-router";
import { Monitor, Moon, Search, Sun, Wallet } from "lucide-react";
import { useCallback, useState } from "react";
import { Logo } from "@/components/brand/logo";
import { CommandPalette } from "@/components/layout/command-palette";
import { Button } from "@/components/ui/button";
import {
  DropdownMenu,
  DropdownMenuContent,
  DropdownMenuRadioGroup,
  DropdownMenuRadioItem,
  DropdownMenuTrigger,
} from "@/components/ui/dropdown-menu";
import { Kbd } from "@/components/ui/kbd";
import { ScrollArea } from "@/components/ui/scroll-area";
import { Tooltip, TooltipContent, TooltipTrigger } from "@/components/ui/tooltip";
import { useCommandPaletteShortcut } from "@/hooks/use-command-palette-shortcut";
import { type Theme, useTheme } from "@/hooks/use-theme";
import { MAIN_NAV, type NavItem, SETTINGS_NAV } from "@/routes/nav";

const navLinkClass =
  "flex h-9 items-center gap-3 rounded-md px-3 text-sm font-medium text-sidebar-foreground/80 " +
  "transition-colors hover:bg-sidebar-accent hover:text-sidebar-accent-foreground " +
  "data-[status=active]:bg-sidebar-accent data-[status=active]:text-sidebar-accent-foreground " +
  "focus-visible:ring-2 focus-visible:ring-sidebar-ring focus-visible:outline-none";

function NavLink({ item }: { item: NavItem }) {
  const Icon = item.icon;
  return (
    <Link to={item.to} className={navLinkClass} activeOptions={{ exact: item.to === "/" }}>
      <Icon className="size-4 shrink-0" aria-hidden="true" />
      {item.label}
    </Link>
  );
}

const THEME_ICONS: Record<Theme, typeof Sun> = { light: Sun, dark: Moon, system: Monitor };

function ThemeMenu() {
  const { theme, setTheme } = useTheme();
  const Icon = THEME_ICONS[theme];
  return (
    <DropdownMenu>
      <Tooltip>
        <TooltipTrigger asChild>
          <DropdownMenuTrigger asChild>
            <Button variant="ghost" size="icon" aria-label="Thème">
              <Icon />
            </Button>
          </DropdownMenuTrigger>
        </TooltipTrigger>
        <TooltipContent>Thème</TooltipContent>
      </Tooltip>
      <DropdownMenuContent align="start" side="top">
        <DropdownMenuRadioGroup value={theme} onValueChange={(v) => setTheme(v as Theme)}>
          <DropdownMenuRadioItem value="light">Clair</DropdownMenuRadioItem>
          <DropdownMenuRadioItem value="dark">Sombre</DropdownMenuRadioItem>
          <DropdownMenuRadioItem value="system">Comme Windows</DropdownMenuRadioItem>
        </DropdownMenuRadioGroup>
      </DropdownMenuContent>
    </DropdownMenu>
  );
}

export function AppShell() {
  const [paletteOpen, setPaletteOpen] = useState(false);
  const togglePalette = useCallback(() => setPaletteOpen((open) => !open), []);
  useCommandPaletteShortcut(togglePalette);

  return (
    <div className="flex h-full">
      <aside className="flex w-64 shrink-0 flex-col border-r border-sidebar-border bg-sidebar">
        <div className="px-5 pt-5 pb-4">
          <Logo />
        </div>

        <div className="px-3 pb-3">
          <button
            type="button"
            onClick={() => setPaletteOpen(true)}
            className="flex h-9 w-full items-center gap-2 rounded-md border border-input bg-background px-3 text-sm text-muted-foreground transition-colors hover:text-foreground focus-visible:ring-2 focus-visible:ring-ring focus-visible:outline-none"
          >
            <Search className="size-4" aria-hidden="true" />
            <span className="flex-1 text-left">Rechercher…</span>
            <Kbd>Ctrl K</Kbd>
          </button>
        </div>

        <ScrollArea className="min-h-0 flex-1">
          <nav aria-label="Navigation principale" className="flex flex-col gap-0.5 px-3">
            {MAIN_NAV.map((item) => (
              <NavLink key={item.to} item={item} />
            ))}
          </nav>

          <section aria-labelledby="comptes-titre" className="mt-6 px-3">
            <h2
              id="comptes-titre"
              className="mb-2 px-3 font-sans text-xs font-semibold tracking-wide text-muted-foreground uppercase"
            >
              Comptes
            </h2>
            <div className="flex items-center gap-3 rounded-md px-3 py-2 text-sm text-muted-foreground">
              <Wallet className="size-4 shrink-0" aria-hidden="true" />
              Aucun compte
            </div>
          </section>
        </ScrollArea>

        <div className="flex items-center gap-1 border-t border-sidebar-border p-3">
          <div className="flex-1">
            <NavLink item={SETTINGS_NAV} />
          </div>
          <ThemeMenu />
        </div>
      </aside>

      <main className="min-w-0 flex-1 overflow-auto">
        <Outlet />
      </main>

      <CommandPalette open={paletteOpen} onOpenChange={setPaletteOpen} />
    </div>
  );
}
