import { Check, Ellipsis, Search } from "lucide-react";
import { type ReactNode, useState } from "react";
import { Button } from "@/components/ui/button";
import {
  Command,
  CommandEmpty,
  CommandInput,
  CommandItem,
  CommandList,
} from "@/components/ui/command";
import {
  Dialog,
  DialogClose,
  DialogContent,
  DialogDescription,
  DialogFooter,
  DialogHeader,
  DialogTitle,
} from "@/components/ui/dialog";
import {
  DropdownMenu,
  DropdownMenuContent,
  DropdownMenuItem,
  DropdownMenuSeparator,
  DropdownMenuTrigger,
} from "@/components/ui/dropdown-menu";
import { Input } from "@/components/ui/input";
import { errorMessage } from "@/lib/errors";
import { cn } from "@/lib/utils";

/** Recherche dans un écran de gestion. */
export function SearchField({
  value,
  onChange,
  placeholder,
}: {
  value: string;
  onChange: (value: string) => void;
  placeholder: string;
}) {
  return (
    <label className="flex h-8 w-56 items-center gap-2 rounded-lg border border-input bg-card px-2.5 focus-within:ring-2 focus-within:ring-ring">
      <Search className="size-3.5 text-muted-foreground" aria-hidden="true" />
      <span className="sr-only">{placeholder}</span>
      <input
        value={value}
        onChange={(e) => onChange(e.target.value)}
        placeholder={placeholder}
        className="min-w-0 flex-1 bg-transparent text-[13px] outline-none placeholder:text-muted-foreground"
      />
    </label>
  );
}

/** Saisie d'un nom dans la ligne : Entrée valide, Échap annule. */
export function InlineName({
  initial,
  label,
  onSubmit,
  onCancel,
}: {
  initial: string;
  label: string;
  onSubmit: (name: string) => void;
  onCancel: () => void;
}) {
  const [value, setValue] = useState(initial);
  return (
    <form
      className="flex min-w-0 flex-1 items-center gap-2"
      onSubmit={(e) => {
        e.preventDefault();
        if (value.trim() && value.trim() !== initial) onSubmit(value.trim());
        else onCancel();
      }}
    >
      <Input
        autoFocus
        aria-label={label}
        value={value}
        onChange={(e) => setValue(e.target.value)}
        onKeyDown={(e) => e.key === "Escape" && onCancel()}
        onBlur={onCancel}
        className="h-8 max-w-80"
      />
    </form>
  );
}

export type RowAction = {
  label: string;
  onSelect: () => void;
  destructive?: boolean;
  disabled?: boolean;
  /** Ligne de séparation avant l'action. */
  separated?: boolean;
};

/** Menu « … » d'une ligne, visible au survol ou au clavier. */
export function RowMenu({ label, actions }: { label: string; actions: RowAction[] }) {
  return (
    <DropdownMenu>
      <DropdownMenuTrigger asChild>
        <Button
          variant="ghost"
          size="icon"
          aria-label={`Actions pour ${label}`}
          className="size-7 opacity-0 group-hover:opacity-100 focus-visible:opacity-100 data-[state=open]:opacity-100"
        >
          <Ellipsis />
        </Button>
      </DropdownMenuTrigger>
      <DropdownMenuContent align="end" className="w-56">
        {actions.map((a) => (
          <div key={a.label}>
            {a.separated && <DropdownMenuSeparator />}
            <DropdownMenuItem
              onSelect={a.onSelect}
              disabled={a.disabled}
              variant={a.destructive ? "destructive" : "default"}
            >
              {a.label}
            </DropdownMenuItem>
          </div>
        ))}
      </DropdownMenuContent>
    </DropdownMenu>
  );
}

export type MergeCandidate = { id: number; label: string; hint?: string };

/**
 * Fusion : on choisit l'élément qui reste ; tout ce qui utilisait l'autre
 * passe dessus, puis l'autre est supprimé.
 */
export function MergeDialog({
  what,
  source,
  candidates,
  onClose,
  onMerge,
  pending,
  error,
}: {
  what: "catégorie" | "tiers" | "tag";
  source: string;
  candidates: MergeCandidate[];
  onClose: () => void;
  onMerge: (intoId: number) => void;
  pending: boolean;
  error: unknown;
}) {
  const [target, setTarget] = useState<MergeCandidate | null>(null);
  const article = what === "catégorie" ? "la catégorie" : what === "tiers" ? "le tiers" : "le tag";

  return (
    <Dialog open onOpenChange={(open) => !open && onClose()}>
      <DialogContent className="sm:max-w-md">
        <DialogHeader>
          <DialogTitle>Fusionner « {source} »</DialogTitle>
          <DialogDescription>
            Choisis {article} qui reste. Tout ce qui utilisait « {source} » passera dessus, puis «{" "}
            {source} » sera supprimé.
          </DialogDescription>
        </DialogHeader>
        <Command className="rounded-lg border">
          <CommandInput placeholder="Chercher…" />
          <CommandList className="max-h-60">
            <CommandEmpty>Aucun résultat.</CommandEmpty>
            {candidates.map((c) => (
              <CommandItem
                key={c.id}
                value={`${c.label} ${c.id}`}
                onSelect={() => setTarget(c)}
                className={cn(target?.id === c.id && "bg-accent text-accent-foreground")}
              >
                <Check
                  aria-hidden="true"
                  className={cn("size-3.5", target?.id === c.id ? "opacity-100" : "opacity-0")}
                />
                <span className="min-w-0 flex-1 truncate">{c.label}</span>
                {c.hint && <span className="text-xs text-muted-foreground">{c.hint}</span>}
              </CommandItem>
            ))}
          </CommandList>
        </Command>
        {target && (
          <p className="text-sm">
            « {source} » sera fusionné dans <span className="font-medium">« {target.label} »</span>.
          </p>
        )}
        {error != null && (
          <p role="alert" className="text-sm text-expense">
            {errorMessage(error)}
          </p>
        )}
        <DialogFooter>
          <DialogClose asChild>
            <Button variant="outline">Annuler</Button>
          </DialogClose>
          <Button disabled={!target || pending} onClick={() => target && onMerge(target.id)}>
            Fusionner
          </Button>
        </DialogFooter>
      </DialogContent>
    </Dialog>
  );
}

/** Message d'erreur ou de confirmation sous l'en-tête d'un écran de gestion. */
export function Feedback({ error, notice }: { error: unknown; notice: string | null }) {
  if (error != null) {
    return (
      <p role="alert" className="text-sm text-expense">
        {errorMessage(error)}
      </p>
    );
  }
  if (notice) {
    return (
      <p role="status" className="text-sm text-income">
        {notice}
      </p>
    );
  }
  return null;
}

/** En-tête d'un écran de gestion : titre, description, outils. */
export function ManagerHeader({
  title,
  description,
  children,
}: {
  title: string;
  description: string;
  children?: ReactNode;
}) {
  return (
    <div className="flex flex-wrap items-end justify-between gap-4">
      <div className="flex flex-col gap-1">
        <h2 className="text-lg font-semibold">{title}</h2>
        <p className="max-w-[60ch] text-sm text-muted-foreground">{description}</p>
      </div>
      <div className="flex flex-wrap items-center gap-2">{children}</div>
    </div>
  );
}
