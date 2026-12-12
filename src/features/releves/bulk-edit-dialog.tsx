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
import { CategoryPicker } from "@/features/releves/category-picker";
import { paymentsFor } from "@/features/reglages/preferences";
import {
  type TransactionRow,
  useCategories,
  usePayees,
  useWalletMutation,
} from "@/features/wallet/queries";
import { type BulkEditInput_Deserialize as BulkEditInput, commands } from "@/lib/bindings";
import { errorMessage } from "@/lib/errors";
import { cn } from "@/lib/utils";

const selectClass =
  "h-9 w-full rounded-md border border-input bg-transparent px-2.5 text-sm outline-none focus-visible:ring-2 focus-visible:ring-ring disabled:opacity-50";

/** La valeur commune aux opérations, ou `null` si elles diffèrent. */
function common<T>(rows: TransactionRow[], pick: (t: TransactionRow) => T): T | null {
  const values = new Set(rows.map(pick));
  return values.size === 1 ? (values.values().next().value ?? null) : null;
}

/**
 * Modifier plusieurs opérations d'un coup : on coche les champs à changer.
 * Les champs sont pré-remplis avec la valeur commune, s'il y en a une.
 */
export function BulkEditDialog({
  rows,
  onClose,
  onSaved,
}: {
  rows: TransactionRow[];
  onClose: () => void;
  onSaved: (message: string) => void;
}) {
  const ids = useId();
  const categories = useCategories();
  const payees = usePayees();
  const categoryIdOf = (name: string | null) =>
    categories.data?.find((c) => c.fullName === name)?.id ?? null;
  const [form, setForm] = useState(() => ({
    setPayee: false,
    payee: common(rows, (t) => t.payee) ?? "",
    setCategory: false,
    categoryId: categoryIdOf(common(rows, (t) => t.category)),
    setPayment: false,
    payment: common(rows, (t) => t.payment) ?? "debit_card",
    setMemo: false,
    memo: common(rows, (t) => t.memo) ?? "",
  }));
  const set = <K extends keyof typeof form>(key: K, value: (typeof form)[K]) =>
    setForm((f) => ({ ...f, [key]: value }));
  const categoryName = categories.data?.find((c) => c.id === form.categoryId)?.fullName ?? null;
  const fixed = rows.filter((t) => t.splitCount > 0 || t.isTransfer).length;
  const anything = form.setPayee || form.setCategory || form.setPayment || form.setMemo;

  const save = useWalletMutation((input: BulkEditInput) =>
    commands.editTransactions(
      rows.map((t) => t.id),
      input,
    ),
  );
  const submit = () =>
    save.mutate(
      {
        setPayee: form.setPayee,
        payee: form.payee,
        setCategory: form.setCategory,
        categoryId: form.categoryId,
        payment: form.setPayment ? form.payment : null,
        setMemo: form.setMemo,
        memo: form.memo,
      },
      {
        onSuccess: (out) => {
          onSaved(
            `${out.changed} opération${out.changed > 1 ? "s" : ""} modifiée${out.changed > 1 ? "s" : ""}` +
              (out.keptCategory > 0
                ? ` ; ${out.keptCategory} ventilée${out.keptCategory > 1 ? "s" : ""} ou virement${out.keptCategory > 1 ? "s" : ""} sans changement de catégorie.`
                : "."),
          );
          onClose();
        },
      },
    );

  const row = (
    field: "setPayee" | "setCategory" | "setPayment" | "setMemo",
    label: string,
    control: React.ReactNode,
  ) => (
    <div className="grid grid-cols-[9rem_minmax(0,1fr)] items-center gap-3">
      <label className="flex items-center gap-2 text-sm">
        <input
          type="checkbox"
          checked={form[field]}
          onChange={(e) => set(field, e.target.checked)}
          className="size-4 accent-primary"
        />
        {label}
      </label>
      <div className={cn(!form[field] && "opacity-60")}>{control}</div>
    </div>
  );

  return (
    <Dialog open onOpenChange={(o) => !o && onClose()}>
      <DialogContent className="sm:max-w-lg">
        <DialogHeader>
          <DialogTitle>Modifier {rows.length} opérations</DialogTitle>
          <DialogDescription>
            Coche ce qui doit changer : le reste ne bouge pas.
            {fixed > 0 &&
              ` ${fixed} ${fixed > 1 ? "sont ventilées ou des virements" : "est ventilée ou un virement"} : leur catégorie ne change pas.`}
          </DialogDescription>
        </DialogHeader>

        <form
          className="flex flex-col gap-3"
          onSubmit={(e) => {
            e.preventDefault();
            if (anything) submit();
          }}
        >
          {row(
            "setPayee",
            "Tiers",
            <>
              <Input
                aria-label="Tiers"
                list={`${ids}-tiers`}
                autoComplete="off"
                placeholder="Vide : retirer le tiers"
                value={form.payee}
                onChange={(e) => {
                  set("payee", e.target.value);
                  set("setPayee", true);
                }}
              />
              <datalist id={`${ids}-tiers`}>
                {(payees.data ?? [])
                  .filter((p) => !p.hidden)
                  .map((p) => (
                    <option key={p.id} value={p.name} />
                  ))}
              </datalist>
            </>,
          )}
          {row(
            "setCategory",
            "Catégorie",
            <>
              <CategoryPicker
                value={categoryName}
                income={rows.every((t) => t.amount > 0)}
                onSelect={(id) => {
                  set("categoryId", id);
                  set("setCategory", true);
                }}
                triggerClassName="h-9 w-full justify-between rounded-md border border-input px-2.5 text-sm"
              >
                <span className={cn("truncate", !categoryName && "text-muted-foreground")}>
                  {categoryName?.replace(":", " / ") ?? "Aucune"}
                </span>
              </CategoryPicker>
            </>,
          )}
          {row(
            "setPayment",
            "Paiement",
            <>
              <select
                aria-label="Paiement"
                value={form.payment}
                onChange={(e) => {
                  set("payment", e.target.value);
                  set("setPayment", true);
                }}
                className={selectClass}
              >
                {paymentsFor(form.payment).map((p) => (
                  <option key={p.value} value={p.value}>
                    {p.label}
                  </option>
                ))}
              </select>
            </>,
          )}
          {row(
            "setMemo",
            "Description",
            <>
              <Input
                aria-label="Description"
                autoComplete="off"
                placeholder="Vide : retirer la description"
                value={form.memo}
                onChange={(e) => {
                  set("memo", e.target.value);
                  set("setMemo", true);
                }}
              />
            </>,
          )}

          {save.error && (
            <p role="alert" className="text-sm text-expense">
              {errorMessage(save.error)}
            </p>
          )}
          <DialogFooter>
            <DialogClose asChild>
              <Button type="button" variant="outline">
                Annuler
              </Button>
            </DialogClose>
            <Button type="submit" disabled={!anything || save.isPending}>
              Modifier les {rows.length} opérations
            </Button>
          </DialogFooter>
        </form>
      </DialogContent>
    </Dialog>
  );
}
