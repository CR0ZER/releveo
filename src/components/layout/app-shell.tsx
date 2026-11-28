import { Link, Outlet, useRouterState } from "@tanstack/react-router";
import { Monitor, Moon, Sun } from "lucide-react";
import { useCallback, useState } from "react";
import { Logo } from "@/components/brand/logo";
import { CommandPalette } from "@/components/layout/command-palette";
import { TitleBar } from "@/components/layout/title-bar";
import { Amount } from "@/components/money/amount";
import {
  DropdownMenu,
  DropdownMenuContent,
  DropdownMenuRadioGroup,
  DropdownMenuRadioItem,
  DropdownMenuTrigger,
} from "@/components/ui/dropdown-menu";
import { ScrollArea } from "@/components/ui/scroll-area";
import { DEMO_ACCOUNTS } from "@/features/demo/demo-data";
import { useCommandPaletteShortcut } from "@/hooks/use-command-palette-shortcut";
import { type Theme, useTheme } from "@/hooks/use-theme";
import { MAIN_NAV, type NavItem, SETTINGS_NAV } from "@/routes/nav";

const navLinkClass =
  "flex h-8 items-center gap-3 rounded-md px-2.5 text-[13.5px] font-medium text-sidebar-foreground/75 " +
  "transition-colors hover:bg-sidebar-accent/70 hover:text-sidebar-foreground " +
  "data-[status=active]:bg-sidebar-accent data-[status=active]:text-sidebar-accent-foreground " +
  "focus-visible:ring-2 focus-visible:ring-sidebar-ring focus-visible:outline-none";

function NavLink({ item }: { item: NavItem }) {
  const Icon = item.icon;
  return (
    <Link to={item.to} className={navLinkClass} activeOptions={{ exact: item.to === "/" }}>
      <Icon className="size-4 shrink-0" strokeWidth={1.75} aria-hidden="true" />
      {item.label}
    </Link>
  );
}

const THEME_ICONS: Record<Theme, typeof Sun> = { light: Sun, dark: Moon, system: Monitor };
const THEME_LABELS: Record<Theme, string> = {
  light: "Thème clair",
  dark: "Thème sombre",
  system: "Thème comme Windows",
};

function ThemeMenu() {
  const { theme, setTheme } = useTheme();
  const Icon = THEME_ICONS[theme];
  return (
    <DropdownMenu>
      <DropdownMenuTrigger
        aria-label={THEME_LABELS[theme]}
        title={THEME_LABELS[theme]}
        className="flex size-8 items-center justify-center rounded-md text-sidebar-foreground/70 transition-colors hover:bg-sidebar-accent/70 hover:text-sidebar-foreground focus-visible:ring-2 focus-visible:ring-sidebar-ring focus-visible:outline-none"
      >
        <Icon className="size-4" strokeWidth={1.75} />
      </DropdownMenuTrigger>
      <DropdownMenuContent align="end" side="top">
        <DropdownMenuRadioGroup value={theme} onValueChange={(v) => setTheme(v as Theme)}>
          <DropdownMenuRadioItem value="light">Clair</DropdownMenuRadioItem>
          <DropdownMenuRadioItem value="dark">Sombre</DropdownMenuRadioItem>
          <DropdownMenuRadioItem value="system">Comme Windows</DropdownMenuRadioItem>
        </DropdownMenuRadioGroup>
      </DropdownMenuContent>
    </DropdownMenu>
  );
}

function AccountsList() {
  const groups = ["Courant", "Épargne"] as const;
  return (
    <section aria-labelledby="comptes-titre" className="mt-7 px-3">
      <h2
        id="comptes-titre"
        className="mb-1.5 px-2.5 font-sans text-xs font-medium text-sidebar-foreground/55"
      >
        Comptes
      </h2>
      {groups.map((group) => (
        <ul key={group} className="mb-3 flex flex-col">
          {DEMO_ACCOUNTS.filter((a) => a.group === group).map((account) => (
            <li key={account.id}>
              <Link
                to="/operations"
                className="flex h-8 items-center gap-2 rounded-md px-2.5 text-[13px] text-sidebar-foreground/85 transition-colors hover:bg-sidebar-accent/70 focus-visible:ring-2 focus-visible:ring-sidebar-ring focus-visible:outline-none"
              >
                <span className="min-w-0 flex-1 truncate">{account.name}</span>
                <Amount
                  cents={account.balance}
                  className="text-[12.5px] text-sidebar-foreground/60"
                />
              </Link>
            </li>
          ))}
        </ul>
      ))}
    </section>
  );
}

export function AppShell() {
  const [paletteOpen, setPaletteOpen] = useState(false);
  const togglePalette = useCallback(() => setPaletteOpen((open) => !open), []);
  useCommandPaletteShortcut(togglePalette);

  const pathname = useRouterState({ select: (s) => s.location.pathname });
  const current = [...MAIN_NAV, SETTINGS_NAV].find((n) => n.to === pathname);

  return (
    <div className="flex h-full">
      <aside className="flex w-60 shrink-0 flex-col border-r border-sidebar-border bg-sidebar">
        {/* Haut de la barre latérale : fait aussi partie de la zone de titre */}
        <div data-tauri-drag-region className="flex h-11 shrink-0 items-center px-5 pt-1">
          <Logo className="pointer-events-none" />
        </div>

        <ScrollArea className="mt-4 min-h-0 flex-1">
          <nav aria-label="Navigation principale" className="flex flex-col gap-px px-3">
            {MAIN_NAV.map((item) => (
              <NavLink key={item.to} item={item} />
            ))}
          </nav>
          <AccountsList />
        </ScrollArea>

        <div className="flex items-center gap-1 border-t border-sidebar-border p-3">
          <div className="flex-1">
            <NavLink item={SETTINGS_NAV} />
          </div>
          <ThemeMenu />
        </div>
      </aside>

      <div className="flex min-w-0 flex-1 flex-col">
        <TitleBar title={current?.label ?? "Releveo"} onSearch={() => setPaletteOpen(true)} />
        <main className="min-h-0 flex-1 overflow-auto">
          <Outlet />
        </main>
      </div>

      <CommandPalette open={paletteOpen} onOpenChange={setPaletteOpen} />
    </div>
  );
}
