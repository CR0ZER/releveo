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
import { cn } from "@/lib/utils";

export type Option = {
  /** Identifiant, ou une clé spéciale (« sans catégorie »). */
  value: string;
  label: string;
  /** Décalage (sous-catégorie). */
  indent?: boolean;
  hint?: string;
};

/**
 * Choix de plusieurs éléments avec recherche. Le bouton indique « Tous »,
 * le nom choisi, ou « 3 choisis ».
 */
export function MultiSelect({
  label,
  all,
  options,
  selected,
  onChange,
  placeholder,
}: {
  label: string;
  /** Texte quand rien n'est choisi. */
  all: string;
  options: Option[];
  selected: string[];
  onChange: (values: string[]) => void;
  placeholder: string;
}) {
  const [open, setOpen] = useState(false);
  const toggle = (value: string) =>
    onChange(selected.includes(value) ? selected.filter((v) => v !== value) : [...selected, value]);
  const summary =
    selected.length === 0
      ? all
      : selected.length === 1
        ? (options.find((o) => o.value === selected[0])?.label ?? "1 choisi")
        : `${selected.length} choisis`;

  return (
    <Popover open={open} onOpenChange={setOpen}>
      <PopoverTrigger
        aria-label={`${label} : ${summary}`}
        className={cn(
          "flex h-8 max-w-56 items-center gap-1.5 rounded-lg border px-2.5 text-[13px] focus-visible:ring-2 focus-visible:ring-ring focus-visible:outline-none",
          selected.length > 0
            ? "border-primary/40 bg-primary/[0.06] text-foreground"
            : "border-input bg-card text-muted-foreground hover:text-foreground",
        )}
      >
        <span className="shrink-0">{label}</span>
        <span className={cn("truncate", selected.length > 0 && "font-medium")}>{summary}</span>
        <ChevronDown className="size-3.5 shrink-0 opacity-60" aria-hidden="true" />
      </PopoverTrigger>
      <PopoverContent className="w-72 p-0" align="start">
        <Command>
          <CommandInput placeholder={placeholder} />
          <CommandList className="max-h-72">
            <CommandEmpty>Rien ne correspond.</CommandEmpty>
            <CommandGroup>
              {options.map((o) => (
                <CommandItem
                  key={o.value}
                  value={`${o.label} ${o.value}`}
                  onSelect={() => toggle(o.value)}
                  className={cn(o.indent && "pl-6")}
                >
                  <span
                    className={cn(
                      "flex size-4 shrink-0 items-center justify-center rounded border",
                      selected.includes(o.value)
                        ? "border-primary bg-primary text-primary-foreground"
                        : "border-input",
                    )}
                    aria-hidden="true"
                  >
                    {selected.includes(o.value) && <Check className="size-3" />}
                  </span>
                  <span className="min-w-0 flex-1 truncate">{o.label}</span>
                  {o.hint && <span className="text-xs text-muted-foreground">{o.hint}</span>}
                </CommandItem>
              ))}
            </CommandGroup>
            {selected.length > 0 && (
              <CommandGroup>
                <CommandItem value="__tout__" onSelect={() => onChange([])}>
                  Tout désélectionner
                </CommandItem>
              </CommandGroup>
            )}
          </CommandList>
        </Command>
      </PopoverContent>
    </Popover>
  );
}
