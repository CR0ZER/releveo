import { Check, ChevronDown } from "lucide-react";
import { useState } from "react";
import {
  Command,
  CommandEmpty,
  CommandGroup,
  CommandInput,
  CommandItem,
  CommandList,
} from "@/components/ui/command";
import { Popover, PopoverContent, PopoverTrigger } from "@/components/ui/popover";
import { usePayees } from "@/features/wallet/queries";
import { cn } from "@/lib/utils";

/** Choix d'un tiers existant, avec recherche ; les plus utilisés d'abord. */
export function PayeePicker({
  value,
  onSelect,
  id,
}: {
  value: number | null;
  onSelect: (payeeId: number | null) => void;
  id?: string;
}) {
  const [open, setOpen] = useState(false);
  const payees = usePayees();
  const all = payees.data ?? [];
  const current = all.find((p) => p.id === value);
  const pick = (payeeId: number | null) => {
    setOpen(false);
    onSelect(payeeId);
  };

  return (
    <Popover open={open} onOpenChange={setOpen}>
      <PopoverTrigger
        id={id}
        className="flex h-9 w-full min-w-0 items-center justify-between gap-2 rounded-md border border-input bg-transparent px-2.5 text-left text-sm focus-visible:ring-2 focus-visible:ring-ring focus-visible:outline-none"
      >
        <span className={cn("truncate", !current && "text-muted-foreground")}>
          {current?.name ?? "Aucun"}
        </span>
        <ChevronDown className="size-4 shrink-0 opacity-50" aria-hidden="true" />
      </PopoverTrigger>
      <PopoverContent className="w-72 p-0" align="start">
        <Command>
          <CommandInput placeholder="Chercher un tiers…" />
          <CommandList className="max-h-72">
            <CommandEmpty>Aucun tiers ne correspond.</CommandEmpty>
            <CommandGroup>
              {all
                .filter((p) => !p.hidden || p.id === value)
                .map((p) => (
                  <CommandItem key={p.id} value={`${p.name} ${p.id}`} onSelect={() => pick(p.id)}>
                    <span className="min-w-0 flex-1 truncate">{p.name}</span>
                    {p.id === value && <Check className="size-4" aria-hidden="true" />}
                  </CommandItem>
                ))}
            </CommandGroup>
            {value !== null && (
              <CommandGroup>
                <CommandItem value="__aucun__" onSelect={() => pick(null)}>
                  Aucun tiers
                </CommandItem>
              </CommandGroup>
            )}
          </CommandList>
        </Command>
      </PopoverContent>
    </Popover>
  );
}
