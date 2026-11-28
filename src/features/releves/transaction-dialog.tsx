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
import { CategoryPicker } from "@/features/releves/category-picker";
import {
  type AccountSummary,
  type TransactionInput,
  type TransactionRow,
  useCategories,
  useCreateTransaction,
  useDeleteTransactions,
  usePayees,
  useUpdateTransaction,
} from "@/features/wallet/queries";
import { errorMessage } from "@/lib/errors";
import { formatLongDay, parseMoneyInput } from "@/lib/format";
import { cn } from "@/lib/utils";

/** Moyens de paiement proposés, dans l'ordre le plus courant. */
const PAYMENTS: { value: string; label: string }[] = [
  { value: "debit_card", label: "Carte bancaire" },
  { value: "direct_debit", label: "Prélèvement" },
  { value: "bank_transfer", label: "Virement" },
  { value: "standing_order", label: "Virement permanent" },
  { value: "check", label: "Chèque" },
  { value: "cash", label: "Espèces" },
  { value: "deposit", label: "Dépôt" },
  { value: "electronic_payment", label: "Paiement en ligne" },
  { value: "mobile_phone", label: "Paiement mobile" },
  { value: "credit_card", label: "Carte de crédit" },
  { value: "fee", label: "Frais bancaires" },
  { value: "none", label: "Aucun" },
];

export type TransactionDialogMode =
  { kind: "create"; accountId: number; date: string } | { kind: "edit"; row: TransactionRow };

type Form = {
  sign: "expense" | "income";
  amount: string;
  date: string;
  accountId: number;
  payee: string;
  categoryId: number | null;
  memo: string;
  number: string;
  payment: string;
  cleared: boolean;
};

function initialForm(mode: TransactionDialogMode, categoryIdOf: (name: string) => number | null) {
  if (mode.kind === "create") {
    return {
      sign: "expense",
      amount: "",
      date: mode.date,
      accountId: mode.accountId,
      payee: "",
      categoryId: null,
      memo: "",
      number: "",
      payment: "debit_card",
      cleared: false,
    } satisfies Form as Form;
  }
  const r = mode.row;
  return {
    sign: r.amount > 0 ? "income" : "expense",
    amount: (Math.abs(r.amount) / 100).toFixed(2).replace(".", ","),
    date: r.date,
    accountId: r.accountId,
    payee: r.payee ?? "",
    categoryId: r.category ? categoryIdOf(r.category) : null,
    memo: r.memo ?? "",
    number: r.number ?? "",
    payment: r.payment,
    cleared: r.status === "cleared",
  } satisfies Form as Form;
}

const selectClass =
  "h-9 w-full rounded-md border border-input bg-transparent px-3 text-sm shadow-xs outline-none focus-visible:border-ring focus-visible:ring-[3px] focus-visible:ring-ring/50";

/**
 * Saisie ou modification d'une opération. Le tiers se tape librement : un tiers
 * connu est retrouvé (et propose sa catégorie et son moyen de paiement), un
 * nouveau est créé.
 */
export function TransactionDialog({
  mode,
  accounts,
  onClose,
  onSaved,
}: {
  mode: TransactionDialogMode;
  accounts: AccountSummary[];
  onClose: () => void;
  onSaved: (message: string) => void;
}) {
  const ids = useId();
  const categories = useCategories();
  const payees = usePayees();
  const create = useCreateTransaction();
  const update = useUpdateTransaction();
  const remove = useDeleteTransactions();
  const categoryIdOf = (name: string) =>
    categories.data?.find((c) => c.fullName === name)?.id ?? null;
  const [form, setForm] = useState<Form>(() => initialForm(mode, categoryIdOf));
  const [showErrors, setShowErrors] = useState(false);
  const [confirmDelete, setConfirmDelete] = useState(false);
  const set = <K extends keyof Form>(key: K, value: Form[K]) =>
    setForm((f) => ({ ...f, [key]: value }));

  const cents = parseMoneyInput(form.amount);
  const amountError =
    cents === null || cents === 0 ? "Saisis un montant, par exemple 12,50." : null;
  const dateError = /^\d{4}-\d{2}-\d{2}$/.test(form.date) ? null : "Choisis une date.";
  const categoryName = categories.data?.find((c) => c.id === form.categoryId)?.fullName ?? null;
  const pending = create.isPending || update.isPending || remove.isPending;
  const error = create.error ?? update.error ?? remove.error;

  const choosePayee = (name: string) => {
    set("payee", name);
    const known = payees.data?.find((p) => p.name.toLowerCase() === name.trim().toLowerCase());
    if (!known) return;
    setForm((f) => ({
      ...f,
      payee: name,
      categoryId: f.categoryId ?? known.defaultCategoryId,
      payment: known.defaultPayment ?? f.payment,
    }));
  };

  const input = (): TransactionInput => ({
    accountId: form.accountId,
    date: form.date,
    amount: Math.abs(cents ?? 0) * (form.sign === "expense" ? -1 : 1),
    payee: form.payee,
    categoryId: form.categoryId,
    memo: form.memo,
    number: form.number,
    status: form.cleared ? "cleared" : "none",
    payment: form.payment,
  });

  const save = (another: boolean) => {
    if (amountError || dateError) {
      setShowErrors(true);
      return;
    }
    const message = `${form.payee.trim() || "Opération"} du ${formatLongDay(form.date).toLowerCase()}`;
    if (mode.kind === "create") {
      create.mutate(input(), {
        onSuccess: () => {
          onSaved(`${message} ajoutée.`);
          if (another) {
            // On garde la date et le compte : on saisit souvent un relevé ligne à ligne.
            setForm((f) => ({
              ...initialForm(
                { kind: "create", accountId: f.accountId, date: f.date },
                categoryIdOf,
              ),
            }));
            setShowErrors(false);
            document.getElementById(`${ids}-montant`)?.focus();
          } else {
            onClose();
          }
        },
      });
    } else {
      update.mutate(
        { id: mode.row.id, input: input() },
        {
          onSuccess: () => {
            onSaved(`${message} modifiée.`);
            onClose();
          },
        },
      );
    }
  };

  return (
    <Dialog open onOpenChange={(open) => !open && onClose()}>
      <DialogContent className="sm:max-w-lg">
        <DialogHeader>
          <DialogTitle>
            {mode.kind === "create" ? "Ajouter une opération" : "Modifier l'opération"}
          </DialogTitle>
          <DialogDescription>
            {mode.kind === "create"
              ? "Saisis une opération telle qu'elle figure sur ton relevé."
              : "Les changements s'appliquent tout de suite au registre et aux soldes."}
          </DialogDescription>
        </DialogHeader>

        <form
          className="flex flex-col gap-4"
          onSubmit={(e) => {
            e.preventDefault();
            save(false);
          }}
        >
          <div className="grid grid-cols-[auto_1fr] items-end gap-3">
            <div
              role="radiogroup"
              aria-label="Sens"
              className="flex h-9 rounded-lg bg-foreground/[0.05] p-0.5"
            >
              {(["expense", "income"] as const).map((sign) => (
                <button
                  key={sign}
                  type="button"
                  role="radio"
                  aria-checked={form.sign === sign}
                  onClick={() => set("sign", sign)}
                  className={cn(
                    "rounded-md px-3 text-[13px] font-medium text-muted-foreground transition-colors focus-visible:ring-2 focus-visible:ring-ring focus-visible:outline-none",
                    form.sign === sign && "bg-card shadow-sm",
                    form.sign === sign && (sign === "expense" ? "text-expense" : "text-income"),
                  )}
                >
                  {sign === "expense" ? "Dépense" : "Revenu"}
                </button>
              ))}
            </div>
            <div className="flex flex-col gap-1.5">
              <Label htmlFor={`${ids}-montant`}>Montant</Label>
              <Input
                id={`${ids}-montant`}
                inputMode="decimal"
                autoFocus
                autoComplete="off"
                placeholder="0,00"
                value={form.amount}
                onChange={(e) => set("amount", e.target.value)}
                aria-invalid={showErrors && amountError !== null}
                className="h-9 text-right text-base tabular"
              />
            </div>
          </div>
          {showErrors && amountError && <p className="-mt-2 text-sm text-expense">{amountError}</p>}

          <div className="grid grid-cols-2 gap-3">
            <div className="flex flex-col gap-1.5">
              <Label htmlFor={`${ids}-date`}>Date</Label>
              <Input
                id={`${ids}-date`}
                type="date"
                value={form.date}
                onChange={(e) => set("date", e.target.value)}
                aria-invalid={showErrors && dateError !== null}
              />
            </div>
            <div className="flex flex-col gap-1.5">
              <Label htmlFor={`${ids}-compte`}>Compte</Label>
              <select
                id={`${ids}-compte`}
                value={form.accountId}
                onChange={(e) => set("accountId", Number(e.target.value))}
                className={selectClass}
              >
                {accounts.map((a) => (
                  <option key={a.id} value={a.id}>
                    {a.name}
                  </option>
                ))}
              </select>
            </div>
          </div>

          <div className="flex flex-col gap-1.5">
            <Label htmlFor={`${ids}-tiers`}>Tiers</Label>
            <Input
              id={`${ids}-tiers`}
              list={`${ids}-tiers-liste`}
              autoComplete="off"
              placeholder="Commerçant, organisme, personne…"
              value={form.payee}
              onChange={(e) => choosePayee(e.target.value)}
            />
            <datalist id={`${ids}-tiers-liste`}>
              {(payees.data ?? [])
                .filter((p) => !p.hidden)
                .map((p) => (
                  <option key={p.id} value={p.name} />
                ))}
            </datalist>
          </div>

          <div className="grid grid-cols-2 gap-3">
            <div className="flex flex-col gap-1.5">
              <span className="text-sm leading-none font-medium select-none">Catégorie</span>
              <CategoryPicker
                value={categoryName}
                income={form.sign === "income"}
                onSelect={(id) => set("categoryId", id)}
                triggerClassName="h-9 w-full justify-between rounded-md border border-input px-3 text-sm"
              >
                <span className={cn("truncate", !categoryName && "text-muted-foreground")}>
                  {categoryName ? categoryName.replace(":", " / ") : "Choisir…"}
                </span>
              </CategoryPicker>
            </div>
            <div className="flex flex-col gap-1.5">
              <Label htmlFor={`${ids}-paiement`}>Paiement</Label>
              <select
                id={`${ids}-paiement`}
                value={form.payment}
                onChange={(e) => set("payment", e.target.value)}
                className={selectClass}
              >
                {PAYMENTS.map((p) => (
                  <option key={p.value} value={p.value}>
                    {p.label}
                  </option>
                ))}
              </select>
            </div>
          </div>

          <div className="grid grid-cols-[1fr_9rem] gap-3">
            <div className="flex flex-col gap-1.5">
              <Label htmlFor={`${ids}-memo`}>Mémo</Label>
              <Input
                id={`${ids}-memo`}
                autoComplete="off"
                value={form.memo}
                onChange={(e) => set("memo", e.target.value)}
              />
            </div>
            <div className="flex flex-col gap-1.5">
              <Label htmlFor={`${ids}-numero`}>N° (chèque…)</Label>
              <Input
                id={`${ids}-numero`}
                autoComplete="off"
                value={form.number}
                onChange={(e) => set("number", e.target.value)}
              />
            </div>
          </div>

          <label className="flex w-fit items-center gap-2.5 text-sm">
            <input
              type="checkbox"
              checked={form.cleared}
              onChange={(e) => set("cleared", e.target.checked)}
              className="size-4 accent-[var(--primary)]"
            />
            Déjà pointée (elle figure sur le relevé)
          </label>

          {error && (
            <p role="alert" className="text-sm text-expense">
              {errorMessage(error)}
            </p>
          )}

          <DialogFooter className="items-center gap-2 sm:justify-between">
            {mode.kind === "edit" ? (
              <Button
                type="button"
                variant={confirmDelete ? "destructive" : "ghost"}
                disabled={pending}
                onClick={() => {
                  if (!confirmDelete) {
                    setConfirmDelete(true);
                    return;
                  }
                  remove.mutate([mode.row.id], {
                    onSuccess: () => {
                      onSaved("Opération supprimée.");
                      onClose();
                    },
                  });
                }}
                className={cn(!confirmDelete && "text-expense hover:text-expense")}
              >
                {confirmDelete ? "Confirmer la suppression" : "Supprimer"}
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
              {mode.kind === "create" && (
                <Button
                  type="button"
                  variant="outline"
                  disabled={pending}
                  onClick={() => save(true)}
                >
                  Ajouter et continuer
                </Button>
              )}
              <Button type="submit" disabled={pending}>
                {mode.kind === "create" ? "Ajouter" : "Enregistrer"}
              </Button>
            </div>
          </DialogFooter>
        </form>
      </DialogContent>
    </Dialog>
  );
}
