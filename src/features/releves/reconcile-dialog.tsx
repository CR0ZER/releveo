import { Check } from "lucide-react";
import { useState } from "react";
import { Amount } from "@/components/money/amount";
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
import { Input } from "@/components/ui/input";
import { Label } from "@/components/ui/label";
import { useReconcileMonth } from "@/features/wallet/queries";
import type { Reconciliation_Serialize as Reconciliation } from "@/lib/bindings";
import { errorMessage } from "@/lib/errors";
import { formatMoney, parseMoneyInput } from "@/lib/format";
import { monthName } from "@/lib/months";
import { cn } from "@/lib/utils";

/**
 * Rapprochement d'un mois : on saisit le solde de fin du relevé bancaire, l'app
 * montre l'écart avec le solde pointé en direct. À zéro, les opérations
 * pointées deviennent rapprochées et le mois est marqué rapproché.
 */
export function ReconcileDialog({
  open,
  onOpenChange,
  month,
  accountName,
  currency,
  reconciliation,
  onReconciled,
}: {
  open: boolean;
  onOpenChange: (open: boolean) => void;
  month: string;
  accountName: string;
  currency: string;
  reconciliation: Reconciliation;
  onReconciled: (count: number) => void;
}) {
  const r = reconciliation;
  const [input, setInput] = useState(() =>
    r.statementClosing === null ? "" : (r.statementClosing / 100).toFixed(2).replace(".", ","),
  );
  const reconcile = useReconcileMonth();

  const closing = parseMoneyInput(input);
  const gap = closing === null ? null : closing - r.clearedBalanceAtEnd;
  const balanced = gap === 0;

  const submit = () => {
    if (closing === null || !balanced) return;
    reconcile.mutate(
      { accountId: r.accountId, month, closingBalance: closing },
      {
        onSuccess: (count) => {
          onOpenChange(false);
          onReconciled(count);
        },
      },
    );
  };

  return (
    <Dialog open={open} onOpenChange={onOpenChange}>
      <DialogContent className="sm:max-w-md">
        <DialogHeader>
          <DialogTitle>Rapprocher {monthName(month)}</DialogTitle>
          <DialogDescription>
            Saisis le solde de fin indiqué sur le relevé de {accountName}. Quand l'écart est nul,{" "}
            {r.clearedCount === 0
              ? "le mois est marqué rapproché."
              : r.clearedCount === 1
                ? "l'opération pointée du mois devient rapprochée."
                : `les ${r.clearedCount} opérations pointées du mois deviennent rapprochées.`}
          </DialogDescription>
        </DialogHeader>

        <form
          className="flex flex-col gap-5"
          onSubmit={(e) => {
            e.preventDefault();
            submit();
          }}
        >
          <div className="flex flex-col gap-2">
            <Label htmlFor="solde-releve">Solde de fin du relevé</Label>
            <Input
              id="solde-releve"
              inputMode="decimal"
              autoFocus
              autoComplete="off"
              placeholder="Ex. 2 140,52"
              value={input}
              onChange={(e) => setInput(e.target.value)}
              aria-invalid={input !== "" && closing === null}
              className="h-11 text-lg tabular"
            />
            {input !== "" && closing === null && (
              <p className="text-sm text-expense">
                Montant illisible : écris par exemple 2 140,52.
              </p>
            )}
          </div>

          <dl className="grid grid-cols-[1fr_auto] gap-y-2 rounded-lg bg-foreground/[0.04] px-4 py-3 text-sm">
            <dt className="text-muted-foreground">Solde pointé au dernier jour du mois</dt>
            <dd className="text-right">
              <Amount cents={r.clearedBalanceAtEnd} currency={currency} />
            </dd>
            <dt className="font-medium">Écart</dt>
            <dd
              className={cn(
                "text-right font-semibold tabular",
                gap === null && "text-muted-foreground",
                gap === 0 && "text-income",
                gap !== null && gap !== 0 && "text-expense",
              )}
              aria-live="polite"
            >
              {gap === null ? (
                "—"
              ) : gap === 0 ? (
                <span className="inline-flex items-center gap-1.5">
                  <Check className="size-4" strokeWidth={2.5} aria-hidden="true" />
                  Aucun
                </span>
              ) : (
                formatMoney(gap, { signed: true, currency })
              )}
            </dd>
          </dl>
          {gap !== null && gap !== 0 && (
            <p className="text-sm text-muted-foreground">
              Un écart vient souvent d'une opération du relevé pas encore pointée, ou pointée par
              erreur. Vérifie le registre puis reviens ici.
            </p>
          )}
          {reconcile.error && (
            <p role="alert" className="text-sm text-expense">
              {errorMessage(reconcile.error)}
            </p>
          )}

          <DialogFooter>
            <DialogClose asChild>
              <Button type="button" variant="outline">
                Annuler
              </Button>
            </DialogClose>
            <Button type="submit" disabled={!balanced || reconcile.isPending}>
              Rapprocher
            </Button>
          </DialogFooter>
        </form>
      </DialogContent>
    </Dialog>
  );
}
