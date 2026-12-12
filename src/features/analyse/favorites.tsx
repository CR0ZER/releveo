import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { Star } from "lucide-react";
import { useId, useState } from "react";
import { Button } from "@/components/ui/button";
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
  DropdownMenuLabel,
  DropdownMenuSeparator,
  DropdownMenuSub,
  DropdownMenuSubContent,
  DropdownMenuSubTrigger,
  DropdownMenuTrigger,
} from "@/components/ui/dropdown-menu";
import { Input } from "@/components/ui/input";
import { EMPTY_FILTER, type FilterState } from "@/features/analyse/filters";
import { commands } from "@/lib/bindings";
import { errorMessage } from "@/lib/errors";

type Favorite = { name: string; filter: FilterState };

const KEY = ["wallet", "filtres-favoris"] as const;

/** Les filtres favoris, enregistrés dans le portefeuille. */
function useFavorites() {
  const client = useQueryClient();
  const list = useQuery({
    queryKey: KEY,
    queryFn: async () => {
      const raw = JSON.parse(await commands.savedFilters()) as Partial<Favorite>[];
      return raw
        .filter((f) => typeof f.name === "string" && f.filter)
        .map((f) => ({ name: f.name as string, filter: { ...EMPTY_FILTER, ...f.filter } }));
    },
  });
  const write = useMutation({
    mutationFn: (next: Favorite[]) => commands.setSavedFilters(JSON.stringify(next)),
    onSuccess: () => client.invalidateQueries({ queryKey: KEY }),
  });
  return { list: list.data ?? [], write };
}

/**
 * Menu des filtres favoris : en appliquer un, enregistrer le filtre actuel
 * sous un nom, en supprimer un.
 */
export function FavoritesMenu({
  current,
  onApply,
  onNotice,
}: {
  current: FilterState;
  onApply: (filter: FilterState) => void;
  onNotice: (message: string) => void;
}) {
  const { list, write } = useFavorites();
  const [naming, setNaming] = useState(false);
  const [name, setName] = useState("");
  const ids = useId();
  const trimmed = name.trim();
  const replaces = list.some((f) => f.name.toLowerCase() === trimmed.toLowerCase());

  const saveCurrent = (e: React.FormEvent) => {
    e.preventDefault();
    if (!trimmed) return;
    const next = [
      ...list.filter((f) => f.name.toLowerCase() !== trimmed.toLowerCase()),
      { name: trimmed, filter: current },
    ].sort((a, b) => a.name.localeCompare(b.name, "fr"));
    write.mutate(next, {
      onSuccess: () => {
        setNaming(false);
        onNotice(`Filtre « ${trimmed} » enregistré dans les favoris.`);
      },
    });
  };

  return (
    <>
      <DropdownMenu>
        <DropdownMenuTrigger asChild>
          <Button size="sm" variant="outline">
            <Star />
            Favoris
          </Button>
        </DropdownMenuTrigger>
        <DropdownMenuContent align="end" className="w-64">
          {list.length === 0 ? (
            <DropdownMenuLabel className="text-xs font-normal text-muted-foreground">
              Aucun filtre favori pour l'instant.
            </DropdownMenuLabel>
          ) : (
            list.map((f) => (
              <DropdownMenuItem key={f.name} onSelect={() => onApply(f.filter)}>
                <Star className="fill-current text-amber-400" />
                {f.name}
              </DropdownMenuItem>
            ))
          )}
          <DropdownMenuSeparator />
          <DropdownMenuItem
            onSelect={() => {
              setName("");
              setNaming(true);
            }}
          >
            Enregistrer ce filtre…
          </DropdownMenuItem>
          {list.length > 0 && (
            <DropdownMenuSub>
              <DropdownMenuSubTrigger>Supprimer un favori</DropdownMenuSubTrigger>
              <DropdownMenuSubContent>
                {list.map((f) => (
                  <DropdownMenuItem
                    key={f.name}
                    variant="destructive"
                    onSelect={() =>
                      write.mutate(
                        list.filter((x) => x.name !== f.name),
                        { onSuccess: () => onNotice(`Favori « ${f.name} » supprimé.`) },
                      )
                    }
                  >
                    {f.name}
                  </DropdownMenuItem>
                ))}
              </DropdownMenuSubContent>
            </DropdownMenuSub>
          )}
        </DropdownMenuContent>
      </DropdownMenu>

      <Dialog open={naming} onOpenChange={setNaming}>
        <DialogContent className="sm:max-w-md">
          <DialogHeader>
            <DialogTitle>Enregistrer ce filtre</DialogTitle>
            <DialogDescription>
              La période, les comptes, les catégories et tous les autres critères sont gardés.
            </DialogDescription>
          </DialogHeader>
          <form onSubmit={saveCurrent} className="flex flex-col gap-4">
            <Input
              id={`${ids}-nom`}
              aria-label="Nom du favori"
              autoFocus
              placeholder="Remboursements à recevoir, Vacances 2026…"
              value={name}
              onChange={(e) => setName(e.target.value)}
            />
            {replaces && (
              <p className="text-sm text-muted-foreground">
                Un favori porte déjà ce nom : il sera remplacé.
              </p>
            )}
            {write.error != null && (
              <p role="alert" className="text-sm text-expense">
                {errorMessage(write.error)}
              </p>
            )}
            <DialogFooter>
              <DialogClose asChild>
                <Button type="button" variant="outline">
                  Annuler
                </Button>
              </DialogClose>
              <Button type="submit" disabled={!trimmed || write.isPending}>
                Enregistrer
              </Button>
            </DialogFooter>
          </form>
        </DialogContent>
      </Dialog>
    </>
  );
}
