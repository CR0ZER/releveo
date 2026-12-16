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
import { ORDINALS, UNITS, WEEKDAYS, WEEKEND_RULES } from "@/features/echeances/describe";
import { CategoryPicker } from "@/features/releves/category-picker";
import { paymentsFor } from "@/features/reglages/preferences";
import {
  type TransactionRow,
  useAccounts,
  useCategories,
  usePayees,
  useWalletMutation,
} from "@/features/wallet/queries";
import {
  commands,
  type ScheduleInput,
  type ScheduleRow_Serialize as ScheduleRow,
} from "@/lib/bindings";
import { errorMessage } from "@/lib/errors";
import { parseIsoDate, parseMoneyInput } from "@/lib/format";
import { cn } from "@/lib/utils";

const selectClass =
  "h-9 w-full rounded-md border border-input bg-transparent px-2.5 text-sm outline-none focus-visible:ring-2 focus-visible:ring-ring";

type Form = {
  sign: "expense" | "income";
  amount: string;
  accountId: number;
  payee: string;
  categoryId: number | null;
  memo: string;
  payment: string;
  nextDate: string;
  every: string;
  unit: string;
  byWeekday: boolean;
  ordinal: number;
  weekday: number;
  weekend: string;
  limited: boolean;
  remaining: string;
};

const iso = (d: Date) =>
  `${d.getFullYear()}-${String(d.getMonth() + 1).padStart(2, "0")}-${String(d.getDate()).padStart(2, "0")}`;

/** Le même jour, le mois suivant (fin de mois gardée). */
function nextMonthSameDay(date: string) {
  const d = parseIsoDate(date);
  const last = new Date(d.getFullYear(), d.getMonth() + 2, 0).getDate();
  return iso(new Date(d.getFullYear(), d.getMonth() + 1, Math.min(d.getDate(), last)));
}

const toInput = (cents: number) => (Math.abs(cents) / 100).toFixed(2).replace(".", ",");

/** Quelle place a ce jour dans le mois : 2e mardi, ou dernier vendredi. */
function weekdayPosition(date: string) {
  const d = parseIsoDate(date);
  const weekday = ((d.getDay() + 6) % 7) + 1;
  const last = new Date(d.getFullYear(), d.getMonth() + 1, 0).getDate();
  const ordinal = d.getDate() + 7 > last ? -1 : Math.min(4, Math.ceil(d.getDate() / 7));
  return { ordinal, weekday };
}

/** Échéance proposée à partir d'un abonnement repéré par la Veille. */
export type ScheduleDraft = {
  /** Montant signé, en centimes. */
  amount: number;
  accountId: number;
  payee: string | null;
  categoryId: number | null;
  payment: string;
  /** Prochaine date attendue (ISO). */
  nextDate: string;
  every: number;
  unit: "week" | "month" | "year";
};

function initialForm(
  schedule: ScheduleRow | undefined,
  from: TransactionRow | undefined,
  draft: ScheduleDraft | undefined,
  categoryIdOf: (name: string) => number | null,
  defaultAccount: number,
): Form {
  const base: Form = {
    sign: "expense",
    amount: "",
    accountId: defaultAccount,
    payee: "",
    categoryId: null,
    memo: "",
    payment: "direct_debit",
    nextDate: iso(new Date()),
    every: "1",
    unit: "month",
    byWeekday: false,
    ordinal: 1,
    weekday: 1,
    weekend: "possible",
    limited: false,
    remaining: "12",
  };
  if (schedule) {
    return {
      ...base,
      sign: schedule.amount > 0 ? "income" : "expense",
      amount: toInput(schedule.amount),
      accountId: schedule.accountId ?? defaultAccount,
      payee: schedule.payee ?? "",
      categoryId: schedule.categoryId,
      memo: schedule.memo ?? "",
      payment: schedule.payment,
      nextDate: schedule.nextDate ?? base.nextDate,
      every: String(schedule.every),
      unit: schedule.unit,
      byWeekday: schedule.ordinal !== null && schedule.weekday !== null,
      ordinal: schedule.ordinal ?? 1,
      weekday: schedule.weekday ?? 1,
      weekend: schedule.weekend,
      limited: schedule.remaining !== null,
      remaining: String(schedule.remaining ?? 12),
    };
  }
  if (draft) {
    return {
      ...base,
      sign: draft.amount > 0 ? "income" : "expense",
      amount: toInput(draft.amount),
      accountId: draft.accountId,
      payee: draft.payee ?? "",
      categoryId: draft.categoryId,
      payment: draft.payment,
      nextDate: draft.nextDate,
      every: String(draft.every),
      unit: draft.unit,
    };
  }
  if (from) {
    return {
      ...base,
      sign: from.amount > 0 ? "income" : "expense",
      amount: toInput(from.amount),
      accountId: from.accountId,
      payee: from.payee ?? "",
      categoryId: from.category ? categoryIdOf(from.category) : null,
      memo: from.memo ?? "",
      payment: from.payment,
      nextDate: nextMonthSameDay(from.date),
      ...weekdayPosition(from.date),
    };
  }
  return base;
}

/**
 * Création ou modification d'une échéance. `from` : échéance proposée à
 * partir d'une opération (même montant, tiers et catégorie, le mois suivant).
 * `draft` : à partir d'un abonnement repéré par la Veille.
 */
export function ScheduleDialog({
  schedule,
  from,
  draft,
  onClose,
  onSaved,
}: {
  schedule?: ScheduleRow;
  from?: TransactionRow;
  draft?: ScheduleDraft;
  onClose: () => void;
  onSaved: (message: string) => void;
}) {
  const ids = useId();
  const accounts = useAccounts();
  const categories = useCategories();
  const payees = usePayees();
  const open = (accounts.data ?? []).filter((a) => !a.closed);
  const categoryIdOf = (name: string) =>
    categories.data?.find((c) => c.fullName === name)?.id ?? null;
  const [form, setForm] = useState<Form>(() =>
    initialForm(schedule, from, draft, categoryIdOf, open[0]?.id ?? 0),
  );
  const [showErrors, setShowErrors] = useState(false);
  const set = <K extends keyof Form>(key: K, value: Form[K]) =>
    setForm((f) => ({ ...f, [key]: value }));

  const cents = parseMoneyInput(form.amount);
  const every = Number(form.every);
  const remaining = Number(form.remaining);
  const errors = [
    (cents === null || cents === 0) && "Saisis un montant, par exemple 39,99.",
    !/^\d{4}-\d{2}-\d{2}$/.test(form.nextDate) && "Choisis la prochaine date.",
    !(Number.isInteger(every) && every >= 1 && every <= 366) && "La fréquence va de 1 à 366.",
    form.limited &&
      !(Number.isInteger(remaining) && remaining >= 1) &&
      "Le nombre de fois doit être d'au moins 1.",
    !form.accountId && "Choisis un compte.",
  ].filter(Boolean) as string[];
  const categoryName = categories.data?.find((c) => c.id === form.categoryId)?.fullName ?? null;
  const monthly = form.unit === "month";
  const sameDay = parseIsoDate(form.nextDate).getDate();

  const input = (): ScheduleInput => ({
    accountId: form.accountId,
    amount: Math.abs(cents ?? 0) * (form.sign === "expense" ? -1 : 1),
    payee: form.payee,
    categoryId: form.categoryId,
    memo: form.memo,
    payment: form.payment,
    nextDate: form.nextDate,
    every,
    unit: form.unit,
    ordinal: monthly && form.byWeekday ? form.ordinal : null,
    weekday: monthly && form.byWeekday ? form.weekday : null,
    weekend: form.weekend,
    remaining: form.limited ? remaining : null,
  });

  const save = useWalletMutation(() => commands.saveSchedule(schedule?.id ?? null, input()));
  const submit = () => {
    setShowErrors(true);
    if (errors.length) return;
    save.mutate(undefined, {
      onSuccess: () => {
        const name = form.payee.trim() || form.memo.trim() || "L'échéance";
        onSaved(schedule ? `${name} : échéance enregistrée.` : `${name} : échéance créée.`);
        onClose();
      },
    });
  };

  return (
    <Dialog open onOpenChange={(o) => !o && onClose()}>
      <DialogContent className="flex max-h-[92vh] flex-col sm:max-w-xl">
        <DialogHeader>
          <DialogTitle>{schedule ? "Modifier l'échéance" : "Nouvelle échéance"}</DialogTitle>
          <DialogDescription>
            À sa date, l'opération s'ajoute toute seule au registre, à pointer. Quand le relevé de
            la banque arrive, il s'y relie au lieu de la dupliquer.
          </DialogDescription>
        </DialogHeader>

        <form
          className="-mx-1 flex min-h-0 flex-col gap-4 overflow-y-auto px-1"
          onSubmit={(e) => {
            e.preventDefault();
            submit();
          }}
        >
          <div className="grid grid-cols-[auto_1fr_1fr] items-end gap-3">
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
                className="text-right tabular"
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
                {open.map((a) => (
                  <option key={a.id} value={a.id}>
                    {a.name}
                  </option>
                ))}
              </select>
            </div>
          </div>

          <div className="grid grid-cols-2 gap-3">
            <div className="flex flex-col gap-1.5">
              <Label htmlFor={`${ids}-tiers`}>Tiers</Label>
              <Input
                id={`${ids}-tiers`}
                list={`${ids}-tiers-liste`}
                autoComplete="off"
                placeholder="Orange, propriétaire, employeur…"
                value={form.payee}
                onChange={(e) => set("payee", e.target.value)}
              />
              <datalist id={`${ids}-tiers-liste`}>
                {(payees.data ?? [])
                  .filter((p) => !p.hidden)
                  .map((p) => (
                    <option key={p.id} value={p.name} />
                  ))}
              </datalist>
            </div>
            <div className="flex flex-col gap-1.5">
              <span className="text-sm leading-none font-medium select-none">Catégorie</span>
              <CategoryPicker
                value={categoryName}
                income={form.sign === "income"}
                onSelect={(id) => set("categoryId", id)}
                triggerClassName="h-9 w-full justify-between rounded-md border border-input px-2.5 text-sm"
              >
                <span className={cn("truncate", !categoryName && "text-muted-foreground")}>
                  {categoryName?.replace(":", " / ") ?? "Choisir…"}
                </span>
              </CategoryPicker>
            </div>
          </div>

          <div className="grid grid-cols-[1fr_12rem] gap-3">
            <div className="flex flex-col gap-1.5">
              <Label htmlFor={`${ids}-memo`}>Description</Label>
              <Input
                id={`${ids}-memo`}
                autoComplete="off"
                placeholder="Box internet, loyer de l'appartement…"
                value={form.memo}
                onChange={(e) => set("memo", e.target.value)}
              />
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

          <fieldset className="flex flex-col gap-3 rounded-xl border border-border p-3">
            <legend className="px-1 text-[13px] font-semibold">Quand</legend>
            <div className="grid grid-cols-[10rem_auto_5rem_1fr] items-end gap-3">
              <div className="flex flex-col gap-1.5">
                <Label htmlFor={`${ids}-date`}>Prochaine fois</Label>
                <Input
                  id={`${ids}-date`}
                  type="date"
                  value={form.nextDate}
                  onChange={(e) => {
                    const nextDate = e.target.value;
                    setForm((f) => ({
                      ...f,
                      nextDate,
                      ...(/^\d{4}-\d{2}-\d{2}$/.test(nextDate) ? weekdayPosition(nextDate) : {}),
                    }));
                  }}
                />
              </div>
              <span className="pb-2 text-sm text-muted-foreground">puis tous les</span>
              <Input
                aria-label="Tous les combien"
                inputMode="numeric"
                value={form.every}
                onChange={(e) => set("every", e.target.value)}
                className="text-right tabular"
              />
              <select
                aria-label="Unité"
                value={form.unit}
                onChange={(e) => set("unit", e.target.value)}
                className={selectClass}
              >
                {UNITS.map((u) => (
                  <option key={u.value} value={u.value}>
                    {every > 1 ? u.many : u.one}
                  </option>
                ))}
              </select>
            </div>

            {monthly && (
              <div className="flex flex-col gap-2 text-sm">
                <label className="flex items-center gap-2">
                  <input
                    type="radio"
                    name={`${ids}-jour`}
                    checked={!form.byWeekday}
                    onChange={() => set("byWeekday", false)}
                    className="size-4 accent-primary"
                  />
                  Le {sameDay === 1 ? "1er" : sameDay} de chaque mois
                </label>
                <div className="flex flex-wrap items-center gap-2">
                  <label className="flex items-center gap-2">
                    <input
                      type="radio"
                      name={`${ids}-jour`}
                      checked={form.byWeekday}
                      onChange={() => set("byWeekday", true)}
                      className="size-4 accent-primary"
                    />
                    Le
                  </label>
                  <select
                    aria-label="Lequel"
                    value={form.ordinal}
                    onChange={(e) => {
                      set("ordinal", Number(e.target.value));
                      set("byWeekday", true);
                    }}
                    className={cn(selectClass, "h-8 w-auto")}
                  >
                    {ORDINALS.map((o) => (
                      <option key={o.value} value={o.value}>
                        {o.label}
                      </option>
                    ))}
                  </select>
                  <select
                    aria-label="Jour de la semaine"
                    value={form.weekday}
                    onChange={(e) => {
                      set("weekday", Number(e.target.value));
                      set("byWeekday", true);
                    }}
                    className={cn(selectClass, "h-8 w-auto")}
                  >
                    {WEEKDAYS.map((w, i) => (
                      <option key={w} value={i + 1}>
                        {w}
                      </option>
                    ))}
                  </select>
                  <span>du mois</span>
                </div>
              </div>
            )}

            <div className="grid grid-cols-2 gap-3">
              <div className="flex flex-col gap-1.5">
                <Label htmlFor={`${ids}-weekend`}>Si ça tombe un week-end</Label>
                <select
                  id={`${ids}-weekend`}
                  value={form.weekend}
                  onChange={(e) => set("weekend", e.target.value)}
                  className={selectClass}
                >
                  {WEEKEND_RULES.map((w) => (
                    <option key={w.value} value={w.value}>
                      {w.label}
                    </option>
                  ))}
                </select>
              </div>
              <div className="flex flex-col gap-1.5">
                <Label htmlFor={`${ids}-fois`}>Combien de fois</Label>
                <div className="flex gap-2">
                  <select
                    id={`${ids}-fois`}
                    value={form.limited ? "limited" : "forever"}
                    onChange={(e) => set("limited", e.target.value === "limited")}
                    className={selectClass}
                  >
                    <option value="forever">Sans fin</option>
                    <option value="limited">Un nombre de fois</option>
                  </select>
                  {form.limited && (
                    <Input
                      aria-label="Nombre de fois"
                      inputMode="numeric"
                      value={form.remaining}
                      onChange={(e) => set("remaining", e.target.value)}
                      className="w-20 text-right tabular"
                    />
                  )}
                </div>
              </div>
            </div>
          </fieldset>

          {showErrors && errors.length > 0 && (
            <p role="alert" className="text-sm text-expense">
              {errors[0]}
            </p>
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
            <Button type="submit" disabled={save.isPending}>
              {schedule ? "Enregistrer" : "Créer l'échéance"}
            </Button>
          </DialogFooter>
        </form>
      </DialogContent>
    </Dialog>
  );
}
