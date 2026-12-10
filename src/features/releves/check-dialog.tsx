import { useQuery } from "@tanstack/react-query";
import { Check } from "lucide-react";
import { useState } from "react";
import { Amount } from "@/components/money/amount";
import { Button } from "@/components/ui/button";
import {
  Dialog,
  DialogContent,
  DialogDescription,
  DialogHeader,
  DialogTitle,
} from "@/components/ui/dialog";
import { CategoryPicker } from "@/features/releves/category-picker";
import {
  useDeleteTransactions,
  useSetCategory,
  useWalletMutation,
} from "@/features/wallet/queries";
import { type CheckOp_Serialize as CheckOp, commands } from "@/lib/bindings";
import { errorMessage } from "@/lib/errors";
import { formatShortDay } from "@/lib/format";

/** Tiers et description d'une opération, sur une ligne. */
function label(o: CheckOp) {
  return [o.payee, o.memo].filter(Boolean).join(" · ") || "Sans tiers ni description";
}

function OpLine({
  op,
  currency,
  children,
}: {
  op: CheckOp;
  currency: string;
  children?: React.ReactNode;
}) {
  return (
    <div className="flex items-center gap-3 px-3 py-2 text-sm">
      <span className="w-24 shrink-0 text-muted-foreground tabular">{formatShortDay(op.date)}</span>
      <span className="min-w-0 flex-1 truncate">
        {label(op)}
        {op.category && (
          <span className="ml-2 text-xs text-muted-foreground">
            {op.category.replace(":", " / ")}
          </span>
        )}
        {op.status === "reconciled" && (
          <span className="ml-2 text-xs text-muted-foreground">(rapprochée)</span>
        )}
        {op.pending && <span className="ml-2 text-xs text-muted-foreground">(en attente)</span>}
      </span>
      <Amount cents={op.amount} currency={currency} signed tone className="shrink-0" />
      {children}
    </div>
  );
}

/** Supprimer en deux clics, pour ne pas supprimer par erreur. */
function DeleteButton({ op, onDelete }: { op: CheckOp; onDelete: () => void }) {
  const [armed, setArmed] = useState(false);
  if (op.status === "reconciled") return <span className="w-28 shrink-0" />;
  return (
    <Button
      size="sm"
      variant={armed ? "destructive" : "ghost"}
      className="h-7 w-28 shrink-0 text-[12.5px]"
      onClick={() => (armed ? onDelete() : setArmed(true))}
      onBlur={() => setArmed(false)}
    >
      {armed ? "Confirmer" : "Supprimer"}
    </Button>
  );
}

/**
 * Vérifier un compte : les doublons probables (même montant, dates à 3 jours
 * près) et les catégories dans le mauvais sens. Ce qu'on écarte n'est plus
 * proposé.
 */
export function CheckDialog({
  accountId,
  accountName,
  currency,
  onClose,
}: {
  accountId: number;
  accountName: string;
  currency: string;
  onClose: () => void;
}) {
  const checks = useQuery({
    queryKey: ["wallet", "checks", accountId],
    queryFn: () => commands.accountChecks(accountId),
  });
  const remove = useDeleteTransactions();
  const setCategory = useSetCategory();
  const ignoreDuplicate = useWalletMutation((p: { first: number; second: number }) =>
    commands.ignoreDuplicate(p.first, p.second),
  );
  const ignoreSign = useWalletMutation((id: number) => commands.ignoreWrongSign(id));
  const error = remove.error ?? setCategory.error ?? ignoreDuplicate.error ?? ignoreSign.error;
  const c = checks.data;

  return (
    <Dialog open onOpenChange={(o) => !o && onClose()}>
      <DialogContent className="flex max-h-[92vh] flex-col sm:max-w-3xl">
        <DialogHeader>
          <DialogTitle>Vérifier {accountName}</DialogTitle>
          <DialogDescription>
            Les opérations peut-être en double, et celles rangées dans une catégorie du mauvais
            sens. Ce que tu écartes n'est plus proposé.
          </DialogDescription>
        </DialogHeader>

        {checks.error ? (
          <p role="alert" className="text-sm text-expense">
            {errorMessage(checks.error)}
          </p>
        ) : !c ? null : c.duplicates.length === 0 && c.wrongSign.length === 0 ? (
          <p className="flex items-center gap-2 py-6 font-medium text-income">
            <Check className="size-4" strokeWidth={2.5} aria-hidden="true" />
            Rien à signaler : pas de doublon probable, et toutes les catégories sont dans le bon
            sens.
          </p>
        ) : (
          <div className="-mx-1 flex min-h-0 flex-col gap-6 overflow-y-auto px-1">
            {c.duplicates.length > 0 && (
              <section className="flex flex-col gap-2">
                <h3 className="text-sm font-semibold">
                  Doublons probables{" "}
                  <span className="font-normal text-muted-foreground">({c.duplicates.length})</span>
                </h3>
                <p className="text-xs text-muted-foreground">
                  Même montant, à 3 jours près au plus. Garde la bonne, supprime l'autre, ou indique
                  que ce sont deux opérations distinctes.
                </p>
                <ul className="flex flex-col gap-2">
                  {c.duplicates.map((p) => (
                    <li
                      key={`${p.first.id}-${p.second.id}`}
                      className="rounded-lg border border-border/70"
                    >
                      {[p.first, p.second].map((op) => (
                        <OpLine key={op.id} op={op} currency={currency}>
                          <DeleteButton op={op} onDelete={() => remove.mutate([op.id])} />
                        </OpLine>
                      ))}
                      <div className="flex justify-end border-t border-border/50 px-3 py-1.5">
                        <Button
                          size="sm"
                          variant="ghost"
                          className="h-7 text-[12.5px] text-muted-foreground"
                          onClick={() =>
                            ignoreDuplicate.mutate({ first: p.first.id, second: p.second.id })
                          }
                        >
                          Ce n'est pas un doublon
                        </Button>
                      </div>
                    </li>
                  ))}
                </ul>
              </section>
            )}

            {c.wrongSign.length > 0 && (
              <section className="flex flex-col gap-2">
                <h3 className="text-sm font-semibold">
                  Catégorie dans le mauvais sens{" "}
                  <span className="font-normal text-muted-foreground">({c.wrongSign.length})</span>
                </h3>
                <p className="text-xs text-muted-foreground">
                  Une sortie rangée dans une catégorie de revenu, ou une entrée dans une catégorie
                  de dépense. C'est parfois normal, pour un remboursement par exemple.
                </p>
                <ul className="flex flex-col divide-y divide-border/50 rounded-lg border border-border/70">
                  {c.wrongSign.map((op) => (
                    <li key={op.id}>
                      <OpLine op={op} currency={currency}>
                        <CategoryPicker
                          value={op.category}
                          income={op.amount > 0}
                          onSelect={(categoryId) => setCategory.mutate({ id: op.id, categoryId })}
                          triggerClassName="h-7 shrink-0 rounded-md border border-input px-2.5 text-[12.5px]"
                        >
                          Changer la catégorie
                        </CategoryPicker>
                        <Button
                          size="sm"
                          variant="ghost"
                          className="h-7 shrink-0 text-[12.5px] text-muted-foreground"
                          onClick={() => ignoreSign.mutate(op.id)}
                        >
                          C'est normal
                        </Button>
                      </OpLine>
                    </li>
                  ))}
                </ul>
              </section>
            )}
          </div>
        )}

        {error != null && (
          <p role="alert" className="text-sm text-expense">
            {errorMessage(error)}
          </p>
        )}
      </DialogContent>
    </Dialog>
  );
}
