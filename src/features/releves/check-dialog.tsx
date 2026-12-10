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
import {
  type CheckOp_Serialize as CheckOp,
  commands,
  type TransferIssue_Serialize as TransferIssue,
  type TransferOp_Serialize as TransferOp,
} from "@/lib/bindings";
import { errorMessage } from "@/lib/errors";
import { formatMoney, formatShortDay } from "@/lib/format";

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
  const transfers = useQuery({
    queryKey: ["wallet", "transfer-issues", accountId],
    queryFn: () => commands.transferIssues(accountId),
  });
  const linkTransfer = useWalletMutation((p: { first: number; second: number }) =>
    commands.linkAsTransfer(p.first, p.second),
  );
  const unlinkTransfer = useWalletMutation((id: number) => commands.unlinkTransfer(id));
  const alignTransfer = useWalletMutation((id: number) => commands.alignTransferAmount(id));
  const error =
    remove.error ??
    setCategory.error ??
    ignoreDuplicate.error ??
    ignoreSign.error ??
    linkTransfer.error ??
    unlinkTransfer.error ??
    alignTransfer.error;
  const c = checks.data;
  const issues = transfers.data ?? [];

  return (
    <Dialog open onOpenChange={(o) => !o && onClose()}>
      <DialogContent className="flex max-h-[92vh] flex-col sm:max-w-3xl">
        <DialogHeader>
          <DialogTitle>Vérifier {accountName}</DialogTitle>
          <DialogDescription>
            Les opérations peut-être en double, celles rangées dans une catégorie du mauvais sens,
            et les virements qui clochent. Ce que tu écartes n'est plus proposé.
          </DialogDescription>
        </DialogHeader>

        {checks.error ? (
          <p role="alert" className="text-sm text-expense">
            {errorMessage(checks.error)}
          </p>
        ) : !c || !transfers.data ? null : c.duplicates.length === 0 &&
          c.wrongSign.length === 0 &&
          issues.length === 0 ? (
          <p className="flex items-center gap-2 py-6 font-medium text-income">
            <Check className="size-4" strokeWidth={2.5} aria-hidden="true" />
            Rien à signaler : pas de doublon probable, les catégories sont dans le bon sens et les
            virements sont cohérents.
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

            {issues.length > 0 && (
              <section className="flex flex-col gap-2">
                <h3 className="text-sm font-semibold">
                  Virements à vérifier{" "}
                  <span className="font-normal text-muted-foreground">({issues.length})</span>
                </h3>
                <ul className="flex flex-col gap-2">
                  {issues.map((i) => (
                    <TransferIssueItem
                      key={`${i.kind}-${i.op.id}`}
                      issue={i}
                      currency={currency}
                      onLink={(a, b) => linkTransfer.mutate({ first: a, second: b })}
                      onUnlink={(id) => unlinkTransfer.mutate(id)}
                      onAlign={(id) => alignTransfer.mutate(id)}
                    />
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

function TransferLine({ op, currency }: { op: TransferOp; currency: string }) {
  return (
    <div className="flex items-center gap-3 px-3 py-2 text-sm">
      <span className="w-24 shrink-0 text-muted-foreground tabular">{formatShortDay(op.date)}</span>
      <span className="w-28 shrink-0 truncate font-medium">{op.accountName}</span>
      <span className="min-w-0 flex-1 truncate text-muted-foreground">
        {[op.payee, op.memo].filter(Boolean).join(" · ")}
      </span>
      <Amount cents={op.amount} currency={currency} signed tone className="shrink-0" />
    </div>
  );
}

const ISSUE_TEXT: Record<TransferIssue["kind"], string> = {
  orphan: "Marquée comme virement, mais l'autre moitié manque.",
  amount: "Les deux moitiés n'ont pas le même montant.",
  broken: "Le lien entre les deux moitiés est faux.",
};

/** Un virement qui cloche, et les corrections possibles. */
function TransferIssueItem({
  issue: i,
  currency,
  onLink,
  onUnlink,
  onAlign,
}: {
  issue: TransferIssue;
  currency: string;
  onLink: (a: number, b: number) => void;
  onUnlink: (id: number) => void;
  onAlign: (id: number) => void;
}) {
  const action = "h-7 text-[12.5px]";
  return (
    <li className="rounded-lg border border-border/70">
      <p className="px-3 pt-2 text-xs text-muted-foreground">{ISSUE_TEXT[i.kind]}</p>
      <TransferLine op={i.op} currency={currency} />
      {i.pair && <TransferLine op={i.pair} currency={currency} />}
      {i.kind === "orphan" && i.candidate && (
        <>
          <p className="px-3 text-xs text-muted-foreground">Contrepartie possible :</p>
          <TransferLine op={i.candidate} currency={currency} />
        </>
      )}
      <div className="flex flex-wrap justify-end gap-1 border-t border-border/50 px-3 py-1.5">
        {i.kind === "orphan" && i.candidate && (
          <Button size="sm" className={action} onClick={() => onLink(i.op.id, i.candidate!.id)}>
            Relier les deux
          </Button>
        )}
        {i.kind === "amount" && i.pair && (
          <>
            <Button size="sm" variant="outline" className={action} onClick={() => onAlign(i.op.id)}>
              Garder {formatMoney(Math.abs(i.op.amount), { currency })}
            </Button>
            <Button
              size="sm"
              variant="outline"
              className={action}
              onClick={() => onAlign(i.pair!.id)}
            >
              Garder {formatMoney(Math.abs(i.pair.amount), { currency })}
            </Button>
          </>
        )}
        {i.kind !== "amount" && (
          <Button
            size="sm"
            variant="ghost"
            className={`${action} text-muted-foreground`}
            onClick={() => onUnlink(i.op.id)}
          >
            {i.kind === "broken" ? "Défaire le lien" : "En faire une opération normale"}
          </Button>
        )}
      </div>
    </li>
  );
}
