import { Check, X } from "lucide-react";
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
import {
  type StatementCheck,
  type StatementInput,
  useReconcileStatement,
  useStatementCheck,
  useStatementStart,
} from "@/features/wallet/queries";
import type {
  GapHint_Serialize as GapHint,
  SuspectOp_Serialize as SuspectOp,
} from "@/lib/bindings";
import { errorMessage } from "@/lib/errors";
import { formatMoney, formatShortDay, parseIsoDate, parseMoneyInput } from "@/lib/format";
import { cn } from "@/lib/utils";

const DAY_MONTH = new Intl.DateTimeFormat("fr-FR", { day: "numeric", month: "long" });
/** `2026-10-12` → `12 octobre`. */
const dayMonth = (date: string) => DAY_MONTH.format(parseIsoDate(date));

const plural = (n: number, one: string, many: string) => `${n} ${n > 1 ? many : one}`;

const iso = (d: Date) =>
  `${d.getFullYear()}-${String(d.getMonth() + 1).padStart(2, "0")}-${String(d.getDate()).padStart(2, "0")}`;

/** Le même jour, un mois plus tard (le 31 janvier donne le 28 ou le 29 février). */
function monthLater(date: string) {
  const [y, m, d] = date.split("-").map(Number);
  const lastDay = new Date(y, m + 1, 0).getDate();
  return iso(new Date(y, m, Math.min(d, lastDay)));
}

/** Sans relevé précédent : du dernier jour du mois d'avant au dernier jour du mois. */
function monthBounds(month: string) {
  const [y, m] = month.split("-").map(Number);
  return { start: iso(new Date(y, m - 1, 0)), end: iso(new Date(y, m, 0)) };
}

/** Les montants saisis s'affichent comme le reste de l'app. */
function toInput(cents: number) {
  return (cents / 100).toFixed(2).replace(".", ",");
}

/**
 * Rapprocher un relevé bancaire : on recopie ses dates et ses deux soldes,
 * Releveo compare, et si tout correspond, rapproche toutes les opérations
 * de la période. Sinon il donne des pistes pour trouver l'écart.
 */
export function StatementDialog({
  accountId,
  accountName,
  currency,
  month,
  onClose,
  onSaved,
}: {
  accountId: number;
  accountName: string;
  currency: string;
  /** Mois affiché, pour proposer des dates s'il n'y a pas de relevé précédent. */
  month: string;
  onClose: () => void;
  onSaved: (message: string) => void;
}) {
  const start = useStatementStart(accountId);
  return (
    <Dialog open onOpenChange={(o) => !o && onClose()}>
      <DialogContent className="max-h-[92vh] overflow-y-auto sm:max-w-xl">
        <DialogHeader>
          <DialogTitle>Rapprocher un relevé de {accountName}</DialogTitle>
          <DialogDescription>
            Recopie l'ancien et le nouveau solde de ton relevé, avec leurs dates. Si tout
            correspond, toutes les opérations entre les deux sont rapprochées.
          </DialogDescription>
        </DialogHeader>
        {start.data && (
          <StatementForm
            accountId={accountId}
            currency={currency}
            initialStart={start.data.startOn ?? monthBounds(month).start}
            initialEnd={
              start.data.startOn ? monthLater(start.data.startOn) : monthBounds(month).end
            }
            initialBalance={start.data.startBalance}
            onClose={onClose}
            onSaved={onSaved}
          />
        )}
      </DialogContent>
    </Dialog>
  );
}

function StatementForm({
  accountId,
  currency,
  initialStart,
  initialEnd,
  initialBalance,
  onClose,
  onSaved,
}: {
  accountId: number;
  currency: string;
  initialStart: string;
  initialEnd: string;
  initialBalance: number | null;
  onClose: () => void;
  onSaved: (message: string) => void;
}) {
  const ids = useId();
  const [form, setForm] = useState(() => ({
    startOn: initialStart,
    startBalance: initialBalance === null ? "" : toInput(initialBalance),
    endOn: initialEnd,
    endBalance: "",
  }));
  const set = (key: keyof typeof form, value: string) => setForm((f) => ({ ...f, [key]: value }));

  const startBalance = parseMoneyInput(form.startBalance);
  const endBalance = parseMoneyInput(form.endBalance);
  const datesOk = form.startOn !== "" && form.endOn !== "" && form.startOn <= form.endOn;
  const input: StatementInput | null =
    datesOk && startBalance !== null && endBalance !== null
      ? { accountId, startOn: form.startOn, startBalance, endOn: form.endOn, endBalance }
      : null;
  const check = useStatementCheck(input);
  const reconcile = useReconcileStatement();
  const c = input ? check.data : undefined;
  const matches = c !== undefined && c.startGap === 0 && c.endGap === 0;

  const submit = (e: React.FormEvent) => {
    e.preventDefault();
    if (!input || !matches || c.toReconcile === 0) return;
    reconcile.mutate(input, {
      onSuccess: (n) => {
        onSaved(
          `Relevé rapproché : ${plural(n, "opération rapprochée", "opérations rapprochées")}.`,
        );
        onClose();
      },
    });
  };

  const field = (
    key: "startOn" | "endOn" | "startBalance" | "endBalance",
    label: string,
    hint?: string,
  ) => {
    const date = key === "startOn" || key === "endOn";
    const bad = !date && form[key].trim() !== "" && parseMoneyInput(form[key]) === null;
    return (
      <div className="flex flex-col gap-1.5">
        <Label htmlFor={`${ids}-${key}`}>{label}</Label>
        <Input
          id={`${ids}-${key}`}
          type={date ? "date" : "text"}
          inputMode={date ? undefined : "decimal"}
          autoComplete="off"
          placeholder={date ? undefined : "0,00"}
          value={form[key]}
          aria-invalid={bad || undefined}
          onChange={(e) => set(key, e.target.value)}
          className={cn(!date && "text-right tabular")}
        />
        {hint && <p className="text-xs text-muted-foreground">{hint}</p>}
      </div>
    );
  };

  return (
    <form onSubmit={submit} className="flex flex-col gap-5">
      <div className="grid grid-cols-2 gap-x-6 gap-y-4">
        <fieldset className="flex flex-col gap-3">
          <legend className="mb-3 text-sm font-medium">Ancien solde</legend>
          {field("startOn", "Au")}
          {field(
            "startBalance",
            "Montant",
            form.startOn ? `Après les opérations du ${dayMonth(form.startOn)}` : undefined,
          )}
        </fieldset>
        <fieldset className="flex flex-col gap-3">
          <legend className="mb-3 text-sm font-medium">Nouveau solde</legend>
          {field("endOn", "Au")}
          {field(
            "endBalance",
            "Montant",
            form.endOn ? `Après les opérations du ${dayMonth(form.endOn)}` : undefined,
          )}
        </fieldset>
      </div>
      {!datesOk && form.startOn !== "" && form.endOn !== "" && (
        <p role="alert" className="text-sm text-expense">
          La date du nouveau solde est avant celle de l'ancien solde.
        </p>
      )}

      {c && input && <Comparison check={c} input={input} currency={currency} />}
      {check.error && input && (
        <p role="alert" className="text-sm text-expense">
          {errorMessage(check.error)}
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
            {matches && c.toReconcile === 0 ? "Fermer" : "Annuler"}
          </Button>
        </DialogClose>
        {matches && c.toReconcile > 0 && (
          <Button type="submit" disabled={reconcile.isPending}>
            Rapprocher {plural(c.toReconcile, "opération", "opérations")}
          </Button>
        )}
      </DialogFooter>
    </form>
  );
}

function Mark({ ok }: { ok: boolean }) {
  return ok ? (
    <Check className="size-4 text-income" strokeWidth={2.5} aria-label="Correspond" />
  ) : (
    <X className="size-4 text-expense" strokeWidth={2.5} aria-label="Ne correspond pas" />
  );
}

function Comparison({
  check: c,
  input,
  currency,
}: {
  check: StatementCheck;
  input: StatementInput;
  currency: string;
}) {
  const money = (cents: number, signed = false) => formatMoney(cents, { currency, signed });
  const crossed = input.startBalance + c.credits - c.debits;
  const matches = c.startGap === 0 && c.endGap === 0;
  const gapLine = (gap: number) =>
    gap === 0 ? null : <span className="text-expense">écart {money(gap, true)}</span>;

  return (
    <div className="flex flex-col gap-4">
      <div className="rounded-lg bg-foreground/[0.04] px-4 py-3 text-sm">
        <div className="grid grid-cols-[1fr_auto_auto_1.25rem] items-baseline gap-x-5 gap-y-2">
          <span />
          <span className="text-right text-xs text-muted-foreground">Banque</span>
          <span className="text-right text-xs text-muted-foreground">Releveo</span>
          <span />

          <span className="text-muted-foreground">Ancien solde</span>
          <Amount cents={input.startBalance} currency={currency} className="text-right" />
          <Amount cents={c.startBalance} currency={currency} className="text-right" />
          <Mark ok={c.startGap === 0} />

          <span className="text-muted-foreground">Nouveau solde</span>
          <Amount cents={input.endBalance} currency={currency} className="text-right" />
          <Amount cents={c.endBalance} currency={currency} className="text-right" />
          <Mark ok={c.endGap === 0} />
        </div>

        <div className="mt-3 grid grid-cols-[1fr_auto] gap-y-1.5 border-t border-border/70 pt-3">
          <span className="text-muted-foreground">
            Entrées de la période ({plural(c.count, "opération", "opérations")} dans Releveo)
          </span>
          <Amount cents={c.credits} currency={currency} signed className="text-right" />
          <span className="text-muted-foreground">Sorties de la période</span>
          <Amount cents={-c.debits} currency={currency} signed className="text-right" />
          <span className="flex items-center gap-2 text-muted-foreground">
            Ancien solde de la banque + entrées − sorties
          </span>
          <span className="flex items-center justify-end gap-2">
            <Amount cents={crossed} currency={currency} />
            <Mark ok={c.periodGap === 0} />
          </span>
        </div>
      </div>

      {matches ? (
        <p role="status" className="flex items-center gap-2 text-[15px] font-medium text-income">
          <Check className="size-4" strokeWidth={2.5} aria-hidden="true" />
          {c.toReconcile === 0
            ? "Tout correspond, et ce relevé est déjà rapproché."
            : c.count > c.toReconcile
              ? `Tout correspond. ${plural(c.count - c.toReconcile, "opération est", "opérations sont")} déjà rapprochée${c.count - c.toReconcile > 1 ? "s" : ""}.`
              : "Tout correspond."}
        </p>
      ) : (
        <Diagnosis
          check={c}
          currency={currency}
          money={money}
          gapLine={gapLine}
          startOn={input.startOn}
        />
      )}
    </div>
  );
}

function Diagnosis({
  check: c,
  currency,
  money,
  gapLine,
  startOn,
}: {
  check: StatementCheck;
  currency: string;
  money: (cents: number, signed?: boolean) => string;
  gapLine: (gap: number) => React.ReactNode;
  startOn: string;
}) {
  return (
    <div className="flex flex-col gap-3 text-sm">
      {c.startGap !== 0 && (
        <p>
          <span className="font-medium">L'ancien solde ne correspond pas</span> (
          {gapLine(c.startGap)}) : la différence date du {dayMonth(startOn)} ou d'avant. Vérifie le
          relevé précédent
          {c.periodGap === 0 ? ", les opérations de cette période sont justes." : "."}
        </p>
      )}
      {c.periodGap !== 0 && (
        <>
          <p>
            <span className="font-medium">
              Sur la période, la banque a {money(Math.abs(c.periodGap))} de{" "}
              {c.periodGap > 0 ? "plus" : "moins"} que Releveo.
            </span>{" "}
            Pistes à vérifier :
          </p>
          <ul className="flex flex-col gap-3">
            {c.hints.map((h) => (
              <Hint key={h.kind} hint={h} currency={currency} money={money} />
            ))}
          </ul>
        </>
      )}
    </div>
  );
}

function hintText(h: GapHint, money: (cents: number, signed?: boolean) => string) {
  const abs = money(Math.abs(h.amount));
  switch (h.kind) {
    case "extra":
      return `Une opération de ${money(h.amount, true)} est peut-être en trop dans Releveo : en double, ou pas encore passée à la banque.`;
    case "wrong_sign":
      return h.amount < 0
        ? "Cette opération est peut-être dans le mauvais sens : saisie en sortie au lieu d'une entrée."
        : "Cette opération est peut-être dans le mauvais sens : saisie en entrée au lieu d'une sortie.";
    case "digits":
      return h.ops.length > 0
        ? "Deux chiffres ont peut-être été inversés dans ce montant."
        : `L'écart est un multiple de 9 : deux chiffres ont peut-être été inversés dans un montant.`;
    case "missing":
      return h.ops.length > 0
        ? `Il manque peut-être une ${h.amount > 0 ? "entrée" : "sortie"} de ${abs}. Celle-ci a ce montant, mais elle est datée hors du relevé :`
        : `Il manque peut-être une ${h.amount > 0 ? "entrée" : "sortie"} de ${abs} dans Releveo.`;
    case "duplicate":
      return "Même jour, même montant : un doublon ?";
  }
}

function Hint({
  hint: h,
  currency,
  money,
}: {
  hint: GapHint;
  currency: string;
  money: (cents: number, signed?: boolean) => string;
}) {
  return (
    <li className="flex flex-col gap-1.5">
      <p>{hintText(h, money)}</p>
      {h.ops.length > 0 && (
        <ul className="flex flex-col rounded-lg border border-border/70">
          {h.ops.map((o) => (
            <SuspectLine key={o.id} op={o} currency={currency} />
          ))}
        </ul>
      )}
    </li>
  );
}

function SuspectLine({ op, currency }: { op: SuspectOp; currency: string }) {
  const label = [op.payee, op.memo].filter(Boolean).join(" · ") || "Sans tiers ni description";
  return (
    <li className="flex items-baseline gap-3 border-b border-border/50 px-3 py-1.5 last:border-b-0">
      <span className="w-20 shrink-0 text-muted-foreground tabular">{formatShortDay(op.date)}</span>
      <span className="min-w-0 flex-1 truncate">{label}</span>
      <Amount cents={op.amount} currency={currency} signed tone />
    </li>
  );
}
