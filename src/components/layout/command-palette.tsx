import { useNavigate } from "@tanstack/react-router";
import { FileDown, Monitor, Moon, Search, Sun } from "lucide-react";
import {
  CommandDialog,
  CommandEmpty,
  CommandGroup,
  CommandInput,
  CommandItem,
  CommandList,
  CommandSeparator,
} from "@/components/ui/command";
import { requestBankImport } from "@/features/import-bancaire/request";
import { requestSearch } from "@/features/releves/search-request";
import { type Theme, useTheme } from "@/hooks/use-theme";
import { useVeilleEnabled } from "@/features/reglages/preferences";
import { SETTINGS_NAV, visibleNav } from "@/routes/nav";

const THEMES: { value: Theme; label: string; icon: typeof Sun }[] = [
  { value: "light", label: "Thème clair", icon: Sun },
  { value: "dark", label: "Thème sombre", icon: Moon },
  { value: "system", label: "Thème comme Windows", icon: Monitor },
];

export function CommandPalette({
  open,
  onOpenChange,
}: {
  open: boolean;
  onOpenChange: (open: boolean) => void;
}) {
  const navigate = useNavigate();
  const { setTheme } = useTheme();
  const veille = useVeilleEnabled();

  const run = (action: () => void) => {
    onOpenChange(false);
    action();
  };

  return (
    <CommandDialog
      open={open}
      onOpenChange={onOpenChange}
      title="Palette de commandes"
      description="Aller à une page ou lancer une action"
    >
      <CommandInput placeholder="Aller à… ou lancer une action" />
      <CommandList>
        <CommandEmpty>Aucun résultat.</CommandEmpty>
        <CommandGroup heading="Aller à">
          {[...visibleNav(veille), SETTINGS_NAV].map((item) => (
            <CommandItem
              key={item.to}
              keywords={item.keywords}
              onSelect={() => run(() => navigate({ to: item.to }))}
            >
              {item.label}
            </CommandItem>
          ))}
        </CommandGroup>
        <CommandSeparator />
        <CommandGroup heading="Actions">
          <CommandItem
            keywords={["ofx", "qif", "csv", "money", "banque", "import"]}
            onSelect={() =>
              run(() => {
                void navigate({ to: "/" });
                requestBankImport();
              })
            }
          >
            <FileDown />
            Importer un relevé bancaire…
          </CommandItem>
          <CommandItem
            keywords={["chercher", "recherche", "trouver", "opération"]}
            onSelect={() =>
              run(() => {
                void navigate({ to: "/" });
                requestSearch();
              })
            }
          >
            <Search />
            Rechercher dans les opérations…
          </CommandItem>
        </CommandGroup>
        <CommandSeparator />
        <CommandGroup heading="Apparence">
          {THEMES.map((t) => (
            <CommandItem key={t.value} onSelect={() => run(() => setTheme(t.value))}>
              <t.icon />
              {t.label}
            </CommandItem>
          ))}
        </CommandGroup>
      </CommandList>
    </CommandDialog>
  );
}
