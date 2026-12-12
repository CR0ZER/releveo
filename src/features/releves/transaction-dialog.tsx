import { useQuery } from "@tanstack/react-query";
import { Split } from "lucide-react";
import { useId, useState } from "react";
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
import { CategoryPicker } from "@/features/releves/category-picker";
import { paymentsFor } from "@/features/reglages/preferences";
import { type SplitDraft, splitRemainder } from "@/features/releves/split-draft";
import { SplitEditor } from "@/features/releves/split-editor";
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
import { commands, type TransactionDetail_Serialize as TransactionDetail } from "@/lib/bindings";
import { errorMessage } from "@/lib/errors";
import { formatLongDay, formatShortDay, parseMoneyInput } from "@/lib/format";
import { cn } from "@/lib/utils";

export type TransactionDialogMode =
  { kind: "create"; accountId: number; date: string } | { kind: "edit"; row: TransactionRow };

type Kind = "expense" | "income" | "transfer";

type Form = {
  kind: Kind;
  amount: string;
  date: string;
  accountId: number;
  /** Virement : compte d'arrivée (l'argent part de `accountId`). */
  toAccountId: number | null;
  payee: string;
  categoryId: number | null;
  memo: string;
  number: string;
  payment: string;
  cleared: boolean;
  splitting: boolean;
  splits: SplitDraft[];
};

const toInput = (cents: number) => (Math.abs(cents) / 100).toFixed(2).replace(".", ",");

function initialForm(mode: TransactionDialogMode, detail: TransactionDetail | null): Form {
  if (mode.kind === "create" || !detail) {
    return {
      kind: "expense",
      amount: "",
      date: mode.kind === "create" ? mode.date : mode.row.date,
      accountId: mode.kind === "create" ? mode.accountId : mode.row.accountId,
      toAccountId: null,
      payee: "",
      categoryId: null,
      memo: "",
      number: "",
      payment: "debit_card",
      cleared: false,
      splitting: false,
      splits: [],
    };
  }
  const d = detail;
  const transfer = d.transferAccountId !== null;
  // Un virement se lit toujours « de … vers … », quelle que soit la moitié ouverte.
  const outgoing = d.amount < 0;
  return {
    kind: transfer ? "transfer" : d.amount > 0 ? "income" : "expense",
    amount: toInput(d.amount),
    date: d.date,
    accountId: transfer && !outgoing ? (d.transferAccountId ?? d.accountId) : d.accountId,
    toAccountId: transfer ? (outgoing ? d.transferAccountId : d.accountId) : null,
    payee: d.payee ?? "",
    categoryId: d.categoryId,
    memo: d.memo ?? "",
    number: d.number ?? "",
    payment: d.payment,
    cleared: d.status === "cleared",
    splitting: d.splits.length > 0,
    splits: d.splits.map((s) => ({
      categoryId: s.categoryId,
      amount: toInput(s.amount),
      memo: s.memo ?? "",
    })),
  };
}

const selectClass =
  "h-9 w-full rounded-md border border-input bg-transparent px-3 text-sm shadow-xs outline-none focus-visible:border-ring focus-visible:ring-[3px] focus-visible:ring-ring/50";

const KINDS: { value: Kind; label: string }[] = [
  { value: "expense", label: "Dépense" },
  { value: "income", label: "Revenu" },
  { value: "transfer", label: "Virement" },
];

/**
 * Saisie ou modification d'une opération : simple, ventilée sur plusieurs
 * catégories, ou virement entre deux comptes (les deux moitiés sont gérées
 * ensemble). Le tiers se tape librement : un tiers connu est retrouvé (et
 * propose sa catégorie et son moyen de paiement), un nouveau est créé.
 */
export function TransactionDialog(props: {
  mode: TransactionDialogMode;
  accounts: AccountSummary[];
  onClose: () => void;
  onSaved: (message: string) => void;
}) {
  const id = props.mode.kind === "edit" ? props.mode.row.id : null;
  const detail = useQuery({
    queryKey: ["wallet", "transaction", id],
    queryFn: () => commands.transactionDetail(id ?? 0),
    enabled: id !== null,
    gcTime: 0,
  });
  if (id !== null && !detail.data) {
    return detail.error ? (
      <Dialog open onOpenChange={(o) => !o && props.onClose()}>
        <DialogContent className="sm:max-w-md">
          <DialogHeader>
            <DialogTitle>Modifier l'opération</DialogTitle>
            <DialogDescription>{errorMessage(detail.error)}</DialogDescription>
          </DialogHeader>
        </DialogContent>
      </Dialog>
    ) : null;
  }
  return <TransactionForm {...props} detail={detail.data ?? null} />;
}

function TransactionForm({
  mode,
  accounts,
  detail,
  onClose,
  onSaved,
}: {
  mode: TransactionDialogMode;
  accounts: AccountSummary[];
  detail: TransactionDetail | null;
  onClose: () => void;
  onSaved: (message: string) => void;
}) {
  const ids = useId();
  const categories = useCategories();
  const payees = usePayees();
  const create = useCreateTransaction();
  const update = useUpdateTransaction();
  const remove = useDeleteTransactions();
  const [form, setForm] = useState<Form>(() => initialForm(mode, detail));
  const [showErrors, setShowErrors] = useState(false);
  const [confirmDelete, setConfirmDelete] = useState(false);
  /** Contrepartie choisie : une opération existante, ou « new » pour en créer une. */
  const [linkChoice, setLinkChoice] = useState<number | "new" | null>(null);
  const set = <K extends keyof Form>(key: K, value: Form[K]) =>
    setForm((f) => ({ ...f, [key]: value }));

  const transfer = form.kind === "transfer";
  const cents = parseMoneyInput(form.amount);
  const total = Math.abs(cents ?? 0);
  const splitting = form.splitting && !transfer;
  const errors = [
    (cents === null || cents === 0) && "Saisis un montant, par exemple 12,50.",
    !/^\d{4}-\d{2}-\d{2}$/.test(form.date) && "Choisis une date.",
    transfer && form.toAccountId === null && "Choisis le compte d'arrivée du virement.",
    transfer && form.toAccountId === form.accountId && "Un virement va vers un autre compte.",
    splitting && form.splits.length < 2 && "Une ventilation a au moins deux lignes.",
    splitting &&
      form.splits.some((s) => parseMoneyInput(s.amount) === null) &&
      "Un montant de ligne est illisible.",
    splitting &&
      cents !== null &&
      splitRemainder(total, form.splits) !== 0 &&
      "La somme des lignes doit faire le montant de l'opération.",
  ].filter(Boolean) as string[];
  const categoryName = categories.data?.find((c) => c.id === form.categoryId)?.fullName ?? null;
  const pending = create.isPending || update.isPending || remove.isPending;
  const error = create.error ?? update.error ?? remove.error;
  const locked = detail?.transferReconciled === true;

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

  const startSplitting = () =>
    setForm((f) => ({
      ...f,
      splitting: true,
      splits:
        f.splits.length >= 2
          ? f.splits
          : [
              { categoryId: f.categoryId, amount: f.amount, memo: "" },
              { categoryId: null, amount: "", memo: "" },
            ],
    }));

  const input = (): TransactionInput => {
    const sign = form.kind === "income" ? 1 : -1;
    if (transfer) {
      // La moitié ouverte garde son compte ; l'autre moitié est l'autre compte.
      const incoming =
        mode.kind === "edit" &&
        mode.row.accountId === form.toAccountId &&
        mode.row.accountId !== form.accountId;
      return {
        accountId: incoming ? (form.toAccountId ?? form.accountId) : form.accountId,
        date: form.date,
        amount: incoming ? total : -total,
        payee: form.payee,
        categoryId: null,
        memo: form.memo,
        number: form.number,
        status: form.cleared ? "cleared" : "none",
        payment: "internal_transfer",
        splits: [],
        transferAccountId: incoming ? form.accountId : form.toAccountId,
        linkTo: newTransfer ? linkTo : null,
      };
    }
    return {
      accountId: form.accountId,
      date: form.date,
      amount: total * sign,
      payee: form.payee,
      categoryId: splitting ? null : form.categoryId,
      memo: form.memo,
      number: form.number,
      status: form.cleared ? "cleared" : "none",
      payment: form.payment,
      splits: splitting
        ? form.splits.map((s) => ({
            categoryId: s.categoryId,
            amount: Math.abs(parseMoneyInput(s.amount) ?? 0) * sign,
            memo: s.memo,
          }))
        : [],
      transferAccountId: null,
      linkTo: null,
    };
  };

  // Nouveau virement : l'autre moitié est peut-être déjà dans l'autre compte
  // (relevé importé). On la propose plutôt que d'en créer une deuxième.
  const editedId = mode.kind === "edit" ? mode.row.id : null;
  const newTransfer = transfer && (mode.kind === "create" || detail?.transferAccountId == null);
  // Même répartition que `input()` : l'opération ouverte garde son compte.
  const incomingEdit =
    mode.kind === "edit" &&
    mode.row.accountId === form.toAccountId &&
    mode.row.accountId !== form.accountId;
  const otherAccount = incomingEdit ? form.accountId : form.toAccountId;
  const probe =
    newTransfer && errors.length === 0 && otherAccount !== null
      ? { account: otherAccount, amount: incomingEdit ? total : -total, date: form.date }
      : null;
  const candidates = useQuery({
    queryKey: ["wallet", "transfer-candidates", probe, editedId],
    queryFn: () =>
      probe ? commands.transferCandidates(probe.account, probe.amount, probe.date, editedId) : [],
    enabled: probe !== null,
  });
  const found = probe ? (candidates.data ?? []) : [];
  const linkTo =
    linkChoice === "new"
      ? null
      : (found.find((c) => c.id === linkChoice)?.id ?? found[0]?.id ?? null);

  const save = (another: boolean) => {
    setShowErrors(true);
    if (errors.length) return;
    const label = transfer ? "Virement" : form.payee.trim() || "Opération";
    const message = `${label} du ${formatLongDay(form.date).toLowerCase()}`;
    if (mode.kind === "create") {
      create.mutate(input(), {
        onSuccess: () => {
          onSaved(`${message} ajouté${transfer ? "" : "e"}.`);
          if (another) {
            setForm(
              initialForm({ kind: "create", accountId: form.accountId, date: form.date }, null),
            );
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
            onSaved(`${message} modifié${transfer ? "" : "e"}.`);
            onClose();
          },
        },
      );
    }
  };

  const others = accounts.filter((a) => a.id !== form.accountId);

  return (
    <Dialog open onOpenChange={(open) => !open && onClose()}>
      <DialogContent className="flex max-h-[92vh] flex-col sm:max-w-xl">
        <DialogHeader>
          <DialogTitle>
            {mode.kind === "create" ? "Ajouter une opération" : "Modifier l'opération"}
          </DialogTitle>
          <DialogDescription>
            {locked
              ? "L'autre moitié de ce virement est rapprochée : repasse-la en « pointée » pour le modifier."
              : mode.kind === "create"
                ? "Saisis une opération telle qu'elle figure sur ton relevé."
                : "Les changements s'appliquent tout de suite au registre et aux soldes."}
          </DialogDescription>
        </DialogHeader>

        <form
          className="-mx-1 flex min-h-0 flex-col gap-4 overflow-y-auto px-1"
          onSubmit={(e) => {
            e.preventDefault();
            save(false);
          }}
        >
          <div className="grid grid-cols-[auto_1fr] items-end gap-3">
            <div
              role="radiogroup"
              aria-label="Type d'opération"
              className="flex h-9 rounded-lg bg-foreground/[0.05] p-0.5"
            >
              {KINDS.map((k) => (
                <button
                  key={k.value}
                  type="button"
                  role="radio"
                  aria-checked={form.kind === k.value}
                  onClick={() => set("kind", k.value)}
                  className={cn(
                    "rounded-md px-3 text-[13px] font-medium text-muted-foreground transition-colors focus-visible:ring-2 focus-visible:ring-ring focus-visible:outline-none",
                    form.kind === k.value && "bg-card shadow-sm",
                    form.kind === k.value &&
                      (k.value === "expense"
                        ? "text-expense"
                        : k.value === "income"
                          ? "text-income"
                          : "text-foreground"),
                  )}
                >
                  {k.label}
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
                aria-invalid={showErrors && (cents === null || cents === 0)}
                className="h-9 text-right text-base tabular"
              />
            </div>
          </div>

          <div className="grid grid-cols-2 gap-3">
            <div className="flex flex-col gap-1.5">
              <Label htmlFor={`${ids}-date`}>Date</Label>
              <Input
                id={`${ids}-date`}
                type="date"
                value={form.date}
                onChange={(e) => set("date", e.target.value)}
              />
            </div>
            <div className="flex flex-col gap-1.5">
              <Label htmlFor={`${ids}-compte`}>{transfer ? "Depuis le compte" : "Compte"}</Label>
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

          {transfer && (
            <div className="grid grid-cols-2 gap-3">
              <span className="self-end pb-2 text-sm text-muted-foreground">
                L'argent part de ce compte, et arrive sur :
              </span>
              <div className="flex flex-col gap-1.5">
                <Label htmlFor={`${ids}-vers`}>Vers le compte</Label>
                <select
                  id={`${ids}-vers`}
                  value={form.toAccountId ?? ""}
                  onChange={(e) => set("toAccountId", Number(e.target.value))}
                  className={selectClass}
                >
                  <option value="" disabled>
                    Choisis le compte
                  </option>
                  {others.map((a) => (
                    <option key={a.id} value={a.id}>
                      {a.name}
                    </option>
                  ))}
                </select>
              </div>
            </div>
          )}
          {found.length > 0 && (
            <fieldset className="flex flex-col gap-1.5 rounded-lg bg-foreground/[0.04] px-3.5 py-3 text-sm">
              <legend className="sr-only">Autre moitié du virement</legend>
              <p className="mb-1 font-medium">
                Ce virement est peut-être déjà dans {found[0].accountName} :
              </p>
              {found.map((c) => (
                <label key={c.id} className="flex items-center gap-2.5">
                  <input
                    type="radio"
                    name={`${ids}-contrepartie`}
                    checked={linkTo === c.id}
                    onChange={() => setLinkChoice(c.id)}
                    className="size-4 accent-primary"
                  />
                  <span className="min-w-0 flex-1 truncate">
                    Relier à l'opération du {formatShortDay(c.date)}
                    <span className="ml-2 text-muted-foreground">
                      {[c.payee, c.memo].filter(Boolean).join(" · ")}
                    </span>
                  </span>
                  <Amount cents={c.amount} signed tone className="shrink-0" />
                </label>
              ))}
              <label className="flex items-center gap-2.5">
                <input
                  type="radio"
                  name={`${ids}-contrepartie`}
                  checked={linkTo === null}
                  onChange={() => setLinkChoice("new")}
                  className="size-4 accent-primary"
                />
                Non, créer une nouvelle opération dans {found[0].accountName}
              </label>
            </fieldset>
          )}

          <div className="flex flex-col gap-1.5">
            <Label htmlFor={`${ids}-tiers`}>Tiers</Label>
            <Input
              id={`${ids}-tiers`}
              list={`${ids}-tiers-liste`}
              autoComplete="off"
              placeholder={transfer ? "Facultatif" : "Commerçant, organisme, personne…"}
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

          {!transfer &&
            (splitting ? (
              <SplitEditor
                splits={form.splits}
                total={total}
                income={form.kind === "income"}
                onChange={(splits) => set("splits", splits)}
                onStop={() =>
                  setForm((f) => ({
                    ...f,
                    splitting: false,
                    categoryId: f.categoryId ?? f.splits[0]?.categoryId ?? null,
                  }))
                }
              />
            ) : (
              <div className="grid grid-cols-2 gap-3">
                <div className="flex flex-col gap-1.5">
                  <span className="flex items-center justify-between text-sm leading-none font-medium select-none">
                    Catégorie
                    <button
                      type="button"
                      onClick={startSplitting}
                      className="flex items-center gap-1 text-xs font-normal text-muted-foreground hover:text-foreground"
                    >
                      <Split className="size-3.5" aria-hidden="true" />
                      Ventiler
                    </button>
                  </span>
                  <CategoryPicker
                    value={categoryName}
                    income={form.kind === "income"}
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
                    {paymentsFor(form.payment).map((p) => (
                      <option key={p.value} value={p.value}>
                        {p.label}
                      </option>
                    ))}
                  </select>
                </div>
              </div>
            ))}

          <div className="grid grid-cols-[1fr_9rem] gap-3">
            <div className="flex flex-col gap-1.5">
              <Label htmlFor={`${ids}-memo`}>Description</Label>
              <Input
                id={`${ids}-memo`}
                autoComplete="off"
                placeholder={
                  transfer
                    ? "Épargne du mois, remboursement…"
                    : "Ce que c'est : un livre, un resto entre amis…"
                }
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

          {showErrors && errors.length > 0 && (
            <p role="alert" className="text-sm text-expense">
              {errors[0]}
            </p>
          )}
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
                disabled={pending || locked}
                onClick={() => {
                  if (!confirmDelete) {
                    setConfirmDelete(true);
                    return;
                  }
                  remove.mutate([mode.row.id], {
                    onSuccess: () => {
                      onSaved(transfer ? "Virement supprimé." : "Opération supprimée.");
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
              <Button type="submit" disabled={pending || locked}>
                {mode.kind === "create" ? "Ajouter" : "Enregistrer"}
              </Button>
            </div>
          </DialogFooter>
        </form>
      </DialogContent>
    </Dialog>
  );
}
