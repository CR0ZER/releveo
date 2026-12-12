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
import { Input } from "@/components/ui/input";
import { Label } from "@/components/ui/label";
import { useWalletMutation } from "@/features/wallet/queries";
import { type BudgetCategory, type BudgetLine, commands } from "@/lib/bindings";
import { errorMessage } from "@/lib/errors";
import { formatMoney, parseMoneyInput } from "@/lib/format";
import { monthName } from "@/lib/months";
import { cn } from "@/lib/utils";

const selectClass =
  "h-9 w-full rounded-md border border-input bg-transparent px-2.5 text-sm outline-none focus-visible:ring-2 focus-visible:ring-ring";

const toInput = (cents: number) =>
  cents
    ? (cents / 100).toLocaleString("fr-FR", { maximumFractionDigits: 2, useGrouping: false })
    : "";

/**
 * Fixer le budget d'une catégorie : par mois ou par an, pour toute l'année
 * ou pour ce mois seulement.
 */
export function BudgetDialog({
  year,
  month,
  line,
  categoryId,
  categories,
  onClose,
  onSaved,
}: {
  year: number;
  /** Mois affiché (1 à 12), `null` : vue de l'année. */
  month: number | null;
  /** Budget existant à modifier. */
  line?: BudgetLine;
  /** Catégorie proposée (ajout depuis « Hors budget »). */
  categoryId?: number | null;
  categories: BudgetCategory[];
  onClose: () => void;
  onSaved: (message: string) => void;
}) {
  const ids = useId();
  const available = categories.filter((c) => !c.budgeted || c.id === line?.categoryId);
  const [category, setCategory] = useState<number | null>(
    line?.categoryId ?? categoryId ?? available[0]?.id ?? null,
  );
  const chosen = categories.find((c) => c.id === category);
  const monthly = month !== null && line ? line.budget : line ? Math.round(line.budget / 12) : 0;
  const [mode, setMode] = useState<"month" | "year">(
    month === null && line && !line.sameEveryMonth ? "year" : "month",
  );
  const [amount, setAmount] = useState(
    toInput(mode === "year" && line ? line.budget : monthly || (chosen?.monthlyAverage ?? 0)),
  );
  const [onlyThisMonth, setOnlyThisMonth] = useState(false);
  const cents = parseMoneyInput(amount);
  const invalid = cents === null || cents <= 0 || category === null;
  const monthLabel = month
    ? `${monthName(`${year}-${String(month).padStart(2, "0")}`)} ${year}`
    : "";

  const save = useWalletMutation(() =>
    commands.setBudget(
      category ?? 0,
      year,
      mode === "month" && onlyThisMonth ? month : null,
      Math.abs(cents ?? 0),
      mode === "year",
    ),
  );
  const remove = useWalletMutation(() => commands.removeBudget(category ?? 0, year));
  const name = chosen?.name ?? line?.name ?? "";

  return (
    <Dialog open onOpenChange={(o) => !o && onClose()}>
      <DialogContent className="sm:max-w-md">
        <DialogHeader>
          <DialogTitle>{line ? `Budget ${line.name}` : "Ajouter au budget"}</DialogTitle>
          <DialogDescription>
            Ce que tu prévois de dépenser dans cette catégorie, sous-catégories comprises.
          </DialogDescription>
        </DialogHeader>
        <form
          className="flex flex-col gap-4"
          onSubmit={(e) => {
            e.preventDefault();
            if (invalid) return;
            save.mutate(undefined, {
              onSuccess: () => {
                onSaved(`Budget ${name} enregistré.`);
                onClose();
              },
            });
          }}
        >
          {!line && (
            <div className="flex flex-col gap-1.5">
              <Label htmlFor={`${ids}-cat`}>Catégorie</Label>
              <select
                id={`${ids}-cat`}
                value={category ?? ""}
                onChange={(e) => {
                  const id = Number(e.target.value);
                  setCategory(id);
                  const avg = categories.find((c) => c.id === id)?.monthlyAverage ?? 0;
                  setAmount(toInput(mode === "year" ? avg * 12 : avg));
                }}
                className={selectClass}
              >
                {available.map((c) => (
                  <option key={c.id} value={c.id}>
                    {c.name}
                  </option>
                ))}
              </select>
            </div>
          )}

          <div className="grid grid-cols-[1fr_auto] items-end gap-3">
            <div className="flex flex-col gap-1.5">
              <Label htmlFor={`${ids}-montant`}>Montant</Label>
              <Input
                id={`${ids}-montant`}
                autoFocus
                inputMode="decimal"
                autoComplete="off"
                placeholder="0"
                value={amount}
                onChange={(e) => setAmount(e.target.value)}
                className="text-right tabular"
              />
            </div>
            <div
              role="radiogroup"
              aria-label="Période du montant"
              className="flex h-9 rounded-lg bg-foreground/[0.05] p-0.5"
            >
              {(["month", "year"] as const).map((m) => (
                <button
                  key={m}
                  type="button"
                  role="radio"
                  aria-checked={mode === m}
                  onClick={() => {
                    if (m === mode) return;
                    setMode(m);
                    if (cents)
                      setAmount(toInput(m === "year" ? cents * 12 : Math.round(cents / 12)));
                  }}
                  className={cn(
                    "rounded-md px-3 text-[13px] font-medium text-muted-foreground focus-visible:ring-2 focus-visible:ring-ring focus-visible:outline-none",
                    mode === m && "bg-card text-foreground shadow-sm",
                  )}
                >
                  {m === "month" ? "par mois" : "par an"}
                </button>
              ))}
            </div>
          </div>

          {chosen && chosen.monthlyAverage > 0 && (
            <p className="-mt-2 text-sm text-muted-foreground">
              Ta moyenne sur 12 mois : {formatMoney(chosen.monthlyAverage)} par mois.
            </p>
          )}

          {mode === "month" && month !== null && (
            <label className="flex items-center gap-2 text-sm">
              <input
                type="checkbox"
                checked={onlyThisMonth}
                onChange={(e) => setOnlyThisMonth(e.target.checked)}
                className="size-4 accent-primary"
              />
              Seulement pour {monthLabel} (sinon, chaque mois de {year})
            </label>
          )}
          {mode === "year" && (
            <p className="-mt-2 text-sm text-muted-foreground">
              Réparti sur les 12 mois de {year}
              {cents ? `, soit ${formatMoney(Math.round(cents / 12))} par mois` : ""}. Pratique pour
              une dépense qui tombe en une fois (vacances, impôts).
            </p>
          )}

          {(save.error ?? remove.error) && (
            <p role="alert" className="text-sm text-expense">
              {errorMessage(save.error ?? remove.error)}
            </p>
          )}

          <DialogFooter className="items-center gap-2 sm:justify-between">
            {line ? (
              <Button
                type="button"
                variant="outline"
                className="text-expense hover:text-expense"
                disabled={remove.isPending}
                onClick={() =>
                  remove.mutate(undefined, {
                    onSuccess: () => {
                      onSaved(`${line.name} retiré du budget ${year}.`);
                      onClose();
                    },
                  })
                }
              >
                Retirer du budget {year}
              </Button>
            ) : (
              <span />
            )}
            <div className="flex gap-2">
              <DialogClose asChild>
                <Button type="button" variant="outline">
                  Annuler
                </Button>
              </DialogClose>
              <Button type="submit" disabled={invalid || save.isPending}>
                Enregistrer
              </Button>
            </div>
          </DialogFooter>
        </form>
      </DialogContent>
    </Dialog>
  );
}
