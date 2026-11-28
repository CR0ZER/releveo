import { Check, ChevronDown } from "lucide-react";
import { type ReactNode, useState } from "react";
import {
  Command,
  CommandEmpty,
  CommandGroup,
  CommandInput,
  CommandItem,
  CommandList,
} from "@/components/ui/command";
import { Popover, PopoverContent, PopoverTrigger } from "@/components/ui/popover";
import { useCategories } from "@/features/wallet/queries";
import { cn } from "@/lib/utils";

/**
 * Choix d'une catégorie avec recherche (« cour » trouve Alimentation / Courses).
 * Les catégories du sens de l'opération (dépense ou revenu) sont proposées en
 * premier ; les catégories masquées ne sont pas proposées.
 */
export function CategoryPicker({
  value,
  income,
  onSelect,
  children,
  triggerClassName,
}: {
  value: string | null;
  /** Montant positif : les catégories de revenu passent en premier. */
  income: boolean;
  onSelect: (categoryId: number | null) => void;
  children: ReactNode;
  triggerClassName?: string;
}) {
  const [open, setOpen] = useState(false);
  const categories = useCategories();
  const visible = (categories.data ?? []).filter((c) => !c.hidden);
  const preferred = income ? "income" : "expense";
  const groups = [
    { kind: preferred, label: income ? "Revenus" : "Dépenses" },
    { kind: income ? "expense" : "income", label: income ? "Dépenses" : "Revenus" },
  ];

  const pick = (id: number | null) => {
    setOpen(false);
    onSelect(id);
  };

  return (
    <Popover open={open} onOpenChange={setOpen}>
      <PopoverTrigger
        // Choisir une catégorie ne change pas la sélection des lignes du registre.
        onClick={(e) => e.stopPropagation()}
        onDoubleClick={(e) => e.stopPropagation()}
        className={cn(
          "group flex min-w-0 items-center gap-1 rounded-md text-left focus-visible:ring-2 focus-visible:ring-ring focus-visible:outline-none",
          triggerClassName,
        )}
      >
        {children}
        <ChevronDown
          className="size-3.5 shrink-0 opacity-0 transition-opacity group-hover:opacity-60 group-focus-visible:opacity-60"
          aria-hidden="true"
        />
      </PopoverTrigger>
      <PopoverContent className="w-72 p-0" align="start">
        <Command>
          <CommandInput placeholder="Chercher une catégorie…" />
          <CommandList className="max-h-72">
            <CommandEmpty>Aucune catégorie ne correspond.</CommandEmpty>
            {groups.map((g) => {
              const items = visible.filter((c) => c.kind === g.kind);
              if (items.length === 0) return null;
              return (
                <CommandGroup key={g.kind} heading={g.label}>
                  {items.map((c) => (
                    <CommandItem
                      key={c.id}
                      value={c.fullName}
                      keywords={[c.name]}
                      onSelect={() => pick(c.id)}
                      className={cn(c.parentId !== null && "pl-6")}
                    >
                      <span className="min-w-0 flex-1 truncate">
                        {c.parentId !== null ? c.name : c.fullName}
                        {c.parentId !== null && (
                          <span className="ml-2 text-xs text-muted-foreground">
                            {c.fullName.split(":")[0]}
                          </span>
                        )}
                      </span>
                      {value === c.fullName && <Check className="size-4" aria-hidden="true" />}
                    </CommandItem>
                  ))}
                </CommandGroup>
              );
            })}
            {value && (
              <CommandGroup>
                <CommandItem value="__aucune__" onSelect={() => pick(null)}>
                  Retirer la catégorie
                </CommandItem>
              </CommandGroup>
            )}
          </CommandList>
        </Command>
      </PopoverContent>
    </Popover>
  );
}
