import { LoaderCircle } from "lucide-react";
import { useEffect, useId, useMemo, useState } from "react";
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
import { MODES } from "@/features/regles/describe";
import { PayeePicker } from "@/features/regles/payee-picker";
import { CategoryPicker } from "@/features/releves/category-picker";
import { paymentsFor } from "@/features/reglages/preferences";
import {
  useAccounts,
  useCategories,
  useRulePreview,
  useWalletMutation,
} from "@/features/wallet/queries";
import {
  commands,
  type RuleAdmin_Serialize as RuleAdmin,
  type RuleDraft_Serialize as RuleDraft,
  type RuleInput_Deserialize as RuleInput,
} from "@/lib/bindings";
import { errorMessage } from "@/lib/errors";
import { formatShortDay, parseMoneyInput } from "@/lib/format";
import { cn } from "@/lib/utils";

const selectClass =
  "h-9 w-full rounded-md border border-input bg-transparent px-2.5 text-sm outline-none focus-visible:ring-2 focus-visible:ring-ring";

type Form = {
  field: string;
  pattern: string;
  isRegex: boolean;
  caseSensitive: boolean;
  amount: string;
  payeeId: number | null;
  payeeMode: string;
  categoryId: number | null;
  categoryMode: string;
  payment: string;
  paymentMode: string;
  /** Virement avec ce compte ; la catégorie et le paiement sont alors ignorés. */
  transferAccountId: number | null;
  notes: string;
};

const on = (mode: string | undefined) => (mode && mode !== "off" ? mode : "if_empty");

function initialForm(rule?: RuleAdmin, draft?: RuleDraft): Form {
  if (rule) {
    return {
      field: rule.field,
      pattern: rule.pattern,
      isRegex: rule.isRegex,
      caseSensitive: rule.caseSensitive,
      amount:
        rule.amount === null
          ? ""
          : (rule.amount / 100).toLocaleString("fr-FR", {
              minimumFractionDigits: 2,
              useGrouping: false,
            }),
      payeeId: rule.payeeMode === "off" ? null : rule.payeeId,
      payeeMode: on(rule.payeeMode),
      categoryId: rule.categoryMode === "off" ? null : rule.categoryId,
      categoryMode: on(rule.categoryMode),
      payment: rule.paymentMode === "off" ? "" : (rule.payment ?? ""),
      paymentMode: on(rule.paymentMode),
      transferAccountId: rule.transferAccountId,
      notes: rule.notes ?? "",
    };
  }
  return {
    field: "memo",
    pattern: draft?.pattern ?? "",
    isRegex: false,
    caseSensitive: false,
    amount: "",
    payeeId: draft?.payeeId ?? null,
    payeeMode: "if_empty",
    categoryId: draft?.categoryId ?? null,
    categoryMode: "if_empty",
    payment: "",
    paymentMode: "if_empty",
    transferAccountId: draft?.transferAccountId ?? null,
    notes: "",
  };
}

/** La valeur, une fois qu'elle n'a plus bougé pendant `delay` ms. */
function useSettled<T>(value: T, delay = 250): T {
  const [settled, setSettled] = useState(value);
  const key = JSON.stringify(value);
  useEffect(() => {
    const timer = window.setTimeout(() => setSettled(value), delay);
    return () => window.clearTimeout(timer);
    // eslint-disable-next-line react-hooks/exhaustive-deps -- la clé suit la valeur
  }, [key, delay]);
  return settled;
}

function ModeSelect({
  value,
  onChange,
  disabled,
  label,
}: {
  value: string;
  onChange: (mode: string) => void;
  disabled: boolean;
  label: string;
}) {
  return (
    <select
      aria-label={label}
      value={value}
      disabled={disabled}
      onChange={(e) => onChange(e.target.value)}
      className={cn(selectClass, "disabled:opacity-50")}
    >
      {MODES.map((m) => (
        <option key={m.value} value={m.value}>
          {m.label}
        </option>
      ))}
    </select>
  );
}

/**
 * Création ou modification d'une règle d'affectation, avec les opérations
 * qu'elle concerne. `draft` : règle proposée à partir d'une opération.
 */
export function RuleDialog({
  rule,
  draft,
  onClose,
  onSaved,
}: {
  rule?: RuleAdmin;
  draft?: RuleDraft;
  onClose: () => void;
  onSaved: (message: string) => void;
}) {
  const ids = useId();
  const categories = useCategories();
  const accounts = useAccounts();
  const [form, setForm] = useState<Form>(() => initialForm(rule, draft));
  const [apply, setApply] = useState(draft !== undefined);
  const set = <K extends keyof Form>(key: K, value: Form[K]) =>
    setForm((f) => ({ ...f, [key]: value }));

  const amount = form.amount.trim() ? parseMoneyInput(form.amount) : null;
  const amountError = form.amount.trim() && amount === null;
  const transfer = form.transferAccountId !== null;
  const hasAction =
    form.payeeId !== null ||
    transfer ||
    (!transfer && (form.categoryId !== null || form.payment !== ""));
  const input: RuleInput = useMemo(
    () => ({
      pattern: form.pattern,
      field: form.field,
      isRegex: form.isRegex,
      caseSensitive: form.caseSensitive,
      amount,
      payeeId: form.payeeId,
      payeeMode: form.payeeId !== null ? form.payeeMode : "off",
      categoryId: transfer ? null : form.categoryId,
      categoryMode: !transfer && form.categoryId !== null ? form.categoryMode : "off",
      payment: transfer ? null : form.payment || null,
      paymentMode: !transfer && form.payment ? form.paymentMode : "off",
      transferAccountId: form.transferAccountId,
      notes: form.notes,
    }),
    [form, amount, transfer],
  );
  const ready = form.pattern.trim() !== "" && hasAction && !amountError;
  const settled = useSettled(ready ? input : null);
  const preview = useRulePreview(settled);
  const p = preview.data;
  const stale = settled !== null && JSON.stringify(settled) !== JSON.stringify(input);
  const changed = p && !preview.error ? p.changed : 0;

  const categoryName = (id: number | null) =>
    categories.data?.find((c) => c.id === id)?.fullName ?? null;

  const save = useWalletMutation(() =>
    commands.saveRule(rule?.id ?? null, input, apply && changed > 0),
  );
  const submit = () => {
    if (!ready) return;
    save.mutate(undefined, {
      onSuccess: (n) => {
        const what = rule ? "Règle enregistrée" : "Règle créée";
        onSaved(
          n > 0
            ? `${what} ; ${n} opération${n > 1 ? "s" : ""} modifiée${n > 1 ? "s" : ""}.`
            : `${what}.`,
        );
        onClose();
      },
    });
  };

  return (
    <Dialog open onOpenChange={(open) => !open && onClose()}>
      <DialogContent className="flex max-h-[92vh] flex-col sm:max-w-3xl">
        <DialogHeader>
          <DialogTitle>{rule ? "Modifier la règle" : "Nouvelle règle"}</DialogTitle>
          <DialogDescription>
            {draft
              ? `À partir de « ${draft.label} ». Garde les mots qui reconnaissent l'opération, sans les dates ni les références.`
              : "La première règle qui correspond s'applique, à l'import des relevés ou à la demande."}
          </DialogDescription>
        </DialogHeader>

        <form
          className="-mx-1 flex min-h-0 flex-col gap-5 overflow-y-auto px-1"
          onSubmit={(e) => {
            e.preventDefault();
            submit();
          }}
        >
          <fieldset className="flex flex-col gap-3">
            <legend className="mb-2 text-[13px] font-semibold">Quand</legend>
            <div className="grid grid-cols-[10rem_minmax(0,1fr)_9rem] items-end gap-3">
              <div className="flex flex-col gap-1.5">
                <Label htmlFor={`${ids}-champ`}>Chercher dans</Label>
                <select
                  id={`${ids}-champ`}
                  value={form.field}
                  onChange={(e) => set("field", e.target.value)}
                  className={selectClass}
                >
                  <option value="memo">le libellé</option>
                  <option value="payee">le tiers</option>
                </select>
              </div>
              <div className="flex flex-col gap-1.5">
                <Label htmlFor={`${ids}-motif`}>
                  {form.isRegex ? "Expression régulière" : "Le texte contient"}
                </Label>
                <Input
                  id={`${ids}-motif`}
                  autoFocus
                  autoComplete="off"
                  placeholder={form.isRegex ? "^PRLV .*EDF" : "CARREFOUR"}
                  value={form.pattern}
                  onChange={(e) => set("pattern", e.target.value)}
                  className={cn(form.isRegex && "font-mono text-[13px]")}
                />
              </div>
              <div className="flex flex-col gap-1.5">
                <Label htmlFor={`${ids}-montant`}>Montant exact</Label>
                <Input
                  id={`${ids}-montant`}
                  inputMode="decimal"
                  autoComplete="off"
                  placeholder="Tous"
                  value={form.amount}
                  onChange={(e) => set("amount", e.target.value)}
                  aria-invalid={Boolean(amountError)}
                  className="text-right tabular"
                />
              </div>
            </div>
            <div className="flex flex-wrap gap-x-6 gap-y-2 text-sm">
              <label className="flex items-center gap-2">
                <input
                  type="checkbox"
                  checked={form.caseSensitive}
                  onChange={(e) => set("caseSensitive", e.target.checked)}
                  className="size-4 accent-primary"
                />
                Respecter les majuscules
              </label>
              <label className="flex items-center gap-2">
                <input
                  type="checkbox"
                  checked={form.isRegex}
                  onChange={(e) => set("isRegex", e.target.checked)}
                  className="size-4 accent-primary"
                />
                Expression régulière
              </label>
              {amountError && (
                <span className="text-expense">Montant illisible, par exemple -42,50.</span>
              )}
            </div>
            {form.field === "memo" && (
              <p className="-mt-1 text-xs text-muted-foreground">
                Le libellé, c'est la description de l'opération et le libellé de la banque.
              </p>
            )}
          </fieldset>

          <fieldset className="flex flex-col gap-3">
            <legend className="mb-2 text-[13px] font-semibold">Alors donner</legend>
            <div className="grid grid-cols-[6rem_minmax(0,1fr)_10rem] items-center gap-x-3 gap-y-2">
              <Label htmlFor={`${ids}-tiers`}>Tiers</Label>
              <PayeePicker
                id={`${ids}-tiers`}
                value={form.payeeId}
                onSelect={(id) => set("payeeId", id)}
              />
              <ModeSelect
                label="Remplir le tiers"
                value={form.payeeMode}
                disabled={form.payeeId === null}
                onChange={(m) => set("payeeMode", m)}
              />

              <Label htmlFor={`${ids}-virement`}>Virement</Label>
              <select
                id={`${ids}-virement`}
                value={form.transferAccountId ?? ""}
                onChange={(e) =>
                  set("transferAccountId", e.target.value === "" ? null : Number(e.target.value))
                }
                className={selectClass}
              >
                <option value="">Non</option>
                {(accounts.data ?? [])
                  .filter((a) => !a.closed)
                  .map((a) => (
                    <option key={a.id} value={a.id}>
                      Avec le compte {a.name}
                    </option>
                  ))}
              </select>
              <span />

              {transfer ? (
                <p className="col-span-3 text-xs text-muted-foreground">
                  L'opération devient un virement entre tes comptes : sans catégorie, et présente
                  aussi dans l'autre compte. Si l'opération inverse y est déjà (relevé importé), les
                  deux sont reliées au lieu d'être créées en double.
                </p>
              ) : (
                <>
                  <Label>Catégorie</Label>
                  <CategoryPicker
                    value={categoryName(form.categoryId)}
                    income={amount !== null && amount > 0}
                    onSelect={(id) => set("categoryId", id)}
                    triggerClassName="h-9 w-full justify-between rounded-md border border-input px-2.5 text-sm"
                  >
                    <span
                      className={cn(
                        "truncate",
                        form.categoryId === null && "text-muted-foreground",
                      )}
                    >
                      {categoryName(form.categoryId)?.replace(":", " / ") ?? "Aucune"}
                    </span>
                  </CategoryPicker>
                  <ModeSelect
                    label="Remplir la catégorie"
                    value={form.categoryMode}
                    disabled={form.categoryId === null}
                    onChange={(m) => set("categoryMode", m)}
                  />

                  <Label htmlFor={`${ids}-paiement`}>Paiement</Label>
                  <select
                    id={`${ids}-paiement`}
                    value={form.payment}
                    onChange={(e) => set("payment", e.target.value)}
                    className={selectClass}
                  >
                    <option value="">Aucun</option>
                    {paymentsFor(form.payment)
                      .filter((m) => m.value !== "none")
                      .map((m) => (
                        <option key={m.value} value={m.value}>
                          {m.label}
                        </option>
                      ))}
                  </select>
                  <ModeSelect
                    label="Remplir le paiement"
                    value={form.paymentMode}
                    disabled={form.payment === ""}
                    onChange={(m) => set("paymentMode", m)}
                  />
                </>
              )}
            </div>
          </fieldset>

          <section aria-label="Opérations concernées" className="flex flex-col gap-2">
            <h3 className="flex items-center gap-2 text-[13px] font-semibold">
              Opérations concernées
              {(preview.isFetching || stale) && (
                <LoaderCircle
                  className="size-3.5 animate-spin text-muted-foreground"
                  aria-label="Mise à jour"
                />
              )}
            </h3>
            {!ready ? (
              <p className="text-sm text-muted-foreground">
                {form.pattern.trim()
                  ? "Choisis un tiers, une catégorie, un moyen de paiement ou un virement."
                  : "Indique le texte à chercher."}
              </p>
            ) : preview.error ? (
              <p role="alert" className="text-sm text-expense">
                {errorMessage(preview.error)}
              </p>
            ) : p ? (
              <>
                <p className="text-sm">
                  {p.matched === 0 ? (
                    "Aucune opération existante ne correspond pour l'instant."
                  ) : (
                    <>
                      <span className="font-semibold tabular">{p.matched}</span> opération
                      {p.matched > 1 ? "s correspondent" : " correspond"}
                      {" · "}
                      {p.changed === 0 ? (
                        "aucune ne changerait"
                      ) : (
                        <>
                          <span className="font-semibold tabular">{p.changed}</span>{" "}
                          {p.changed > 1 ? "seraient modifiées" : "serait modifiée"}
                        </>
                      )}
                    </>
                  )}
                </p>
                {p.lines.length > 0 && (
                  <ul className="max-h-56 overflow-y-auto rounded-xl border border-border bg-card">
                    {p.lines.map((l) => (
                      <li
                        key={l.id}
                        className={cn(
                          "grid grid-cols-[5.5rem_minmax(0,1fr)_minmax(0,14rem)_6.5rem] items-center gap-3 border-b border-border/50 px-3 py-1.5 text-[13px] last:border-0",
                          !l.changes && "text-muted-foreground",
                        )}
                      >
                        <span className="tabular">{formatShortDay(l.date)}</span>
                        <span className="min-w-0">
                          <span className="block truncate" data-tip={l.label} data-tip-overflow>
                            {l.label || l.payee || "Sans libellé"}
                          </span>
                          <span className="block truncate text-xs text-muted-foreground">
                            {l.accountName}
                          </span>
                        </span>
                        <span className="min-w-0 truncate text-xs">
                          {l.changes ? (
                            <>
                              <span className="text-muted-foreground line-through">
                                {l.category?.replace(":", " / ") ?? "Sans catégorie"}
                              </span>{" "}
                              →{" "}
                              {l.newTransfer
                                ? `Virement avec ${l.newTransfer}`
                                : (l.newCategory?.replace(":", " / ") ?? "Sans catégorie")}
                              {l.newPayee && l.newPayee !== l.payee && ` · ${l.newPayee}`}
                            </>
                          ) : (
                            "Déjà ainsi"
                          )}
                        </span>
                        <Amount
                          cents={l.amount}
                          signed
                          tone={l.changes}
                          className="text-right font-medium"
                        />
                      </li>
                    ))}
                  </ul>
                )}
                {p.matched > p.lines.length && (
                  <p className="text-xs text-muted-foreground">
                    Les {p.lines.length} premières sont affichées.
                  </p>
                )}
              </>
            ) : null}
          </section>

          {save.error && (
            <p role="alert" className="text-sm text-expense">
              {errorMessage(save.error)}
            </p>
          )}

          <DialogFooter className="items-center gap-3 sm:justify-between">
            {changed > 0 ? (
              <label className="flex items-center gap-2 text-sm">
                <input
                  type="checkbox"
                  checked={apply}
                  onChange={(e) => setApply(e.target.checked)}
                  className="size-4 accent-primary"
                />
                {changed > 1
                  ? `Modifier aussi les ${changed} opérations existantes`
                  : "Modifier aussi l'opération existante"}
              </label>
            ) : (
              <span />
            )}
            <div className="flex gap-2">
              <DialogClose asChild>
                <Button type="button" variant="outline">
                  Annuler
                </Button>
              </DialogClose>
              <Button type="submit" disabled={!ready || save.isPending || stale}>
                {rule ? "Enregistrer" : "Créer la règle"}
              </Button>
            </div>
          </DialogFooter>
        </form>
      </DialogContent>
    </Dialog>
  );
}
