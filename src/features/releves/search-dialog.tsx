import { useQuery } from "@tanstack/react-query";
import { LoaderCircle, Search } from "lucide-react";
import { useEffect, useState } from "react";
import { Amount } from "@/components/money/amount";
import {
  Dialog,
  DialogContent,
  DialogDescription,
  DialogHeader,
  DialogTitle,
} from "@/components/ui/dialog";
import type { TransactionRow } from "@/features/wallet/queries";
import { commands } from "@/lib/bindings";
import { errorMessage } from "@/lib/errors";
import { parseIsoDate } from "@/lib/format";
import { cn } from "@/lib/utils";

const DAY = new Intl.DateTimeFormat("fr-FR", { day: "numeric", month: "short", year: "numeric" });

/**
 * Recherche dans toutes les opérations, tous comptes et tous mois : tiers,
 * catégorie, description, libellé de la banque, numéro, montant. Choisir un
 * résultat ouvre son mois.
 */
export function SearchDialog({
  initialQuery,
  onClose,
  onPick,
}: {
  initialQuery: string;
  onClose: () => void;
  onPick: (row: TransactionRow) => void;
}) {
  const [query, setQuery] = useState(initialQuery);
  const [settled, setSettled] = useState(initialQuery.trim());
  useEffect(() => {
    const timer = window.setTimeout(() => setSettled(query.trim()), 200);
    return () => window.clearTimeout(timer);
  }, [query]);
  const result = useQuery({
    queryKey: ["wallet", "search", settled],
    queryFn: () => commands.searchTransactions(settled),
    enabled: settled !== "",
    placeholderData: (previous) => previous,
  });
  const rows = settled ? (result.data?.rows ?? []) : [];
  const total = settled ? (result.data?.total ?? 0) : 0;

  return (
    <Dialog open onOpenChange={(o) => !o && onClose()}>
      <DialogContent className="flex max-h-[88vh] flex-col sm:max-w-3xl">
        <DialogHeader>
          <DialogTitle>Rechercher dans les opérations</DialogTitle>
          <DialogDescription>
            Tous les comptes et tous les mois : tiers, catégorie, description, libellé de la banque,
            numéro ou montant (« 39,99 »).
          </DialogDescription>
        </DialogHeader>
        <label className="flex h-10 items-center gap-2 rounded-lg border border-input bg-card px-3 focus-within:ring-2 focus-within:ring-ring">
          <Search className="size-4 text-muted-foreground" aria-hidden="true" />
          <span className="sr-only">Rechercher</span>
          <input
            autoFocus
            value={query}
            onChange={(e) => setQuery(e.target.value)}
            placeholder="Orange, restaurant, 39,99…"
            className="min-w-0 flex-1 bg-transparent text-sm outline-none placeholder:text-muted-foreground"
          />
          {result.isFetching && (
            <LoaderCircle
              className="size-4 animate-spin text-muted-foreground"
              aria-hidden="true"
            />
          )}
        </label>
        {result.error ? (
          <p role="alert" className="text-sm text-expense">
            {errorMessage(result.error)}
          </p>
        ) : (
          settled && (
            <p className="text-sm text-muted-foreground" aria-live="polite">
              {total === 0
                ? "Aucune opération ne correspond."
                : `${total} opération${total > 1 ? "s" : ""}${total > rows.length ? `, les ${rows.length} plus récentes affichées` : ""}.`}
            </p>
          )
        )}
        <ul className="-mx-1 min-h-0 overflow-y-auto px-1">
          {rows.map((t) => (
            <li key={t.id}>
              <button
                type="button"
                onClick={() => onPick(t)}
                className="grid w-full grid-cols-[6.5rem_minmax(0,1fr)_minmax(0,12rem)_7rem] items-center gap-3 rounded-lg px-2 py-2 text-left text-[13px] hover:bg-foreground/[0.04] focus-visible:ring-2 focus-visible:ring-ring focus-visible:outline-none"
              >
                <span className="text-muted-foreground tabular">
                  {DAY.format(parseIsoDate(t.date))}
                </span>
                <span className="min-w-0">
                  <span className="block truncate font-medium">
                    {t.payee ?? t.memo ?? "Sans tiers"}
                  </span>
                  <span className="block truncate text-xs text-muted-foreground">
                    {[t.payee && t.memo, t.accountName].filter(Boolean).join(" · ")}
                  </span>
                </span>
                <span
                  className={cn(
                    "truncate text-xs",
                    t.category ? "text-muted-foreground" : "text-muted-foreground/60",
                  )}
                >
                  {t.isTransfer
                    ? "Virement"
                    : t.splitCount > 0
                      ? `Ventilée en ${t.splitCount}`
                      : (t.category?.replace(":", " / ") ?? "Sans catégorie")}
                </span>
                <Amount cents={t.amount} signed tone className="text-right font-medium" />
              </button>
            </li>
          ))}
        </ul>
      </DialogContent>
    </Dialog>
  );
}
