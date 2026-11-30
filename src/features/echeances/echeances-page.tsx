import { CalendarClock, Plus } from "lucide-react";
import { useState } from "react";
import { Amount } from "@/components/money/amount";
import { Button } from "@/components/ui/button";
import { daysUntil, frequencyLabel, whenLabel } from "@/features/echeances/describe";
import { ScheduleDialog } from "@/features/echeances/schedule-dialog";
import { Feedback, RowMenu } from "@/features/referentiels/shared";
import { useSchedules, useWalletMutation } from "@/features/wallet/queries";
import { commands, type ScheduleRow_Serialize as ScheduleRow } from "@/lib/bindings";
import { formatShortDay } from "@/lib/format";
import { cn } from "@/lib/utils";

/**
 * Échéances : ce qui revient (loyer, abonnements, salaire). À sa date, une
 * échéance s'ajoute au registre, à pointer ; le relevé de la banque s'y relie.
 */
export function EcheancesPage() {
  const schedules = useSchedules();
  const [editing, setEditing] = useState<ScheduleRow | "new" | null>(null);
  const [notice, setNotice] = useState<string | null>(null);
  const skip = useWalletMutation((id: number) => commands.skipSchedule(id));
  const insertNow = useWalletMutation((id: number) => commands.insertScheduleNow(id));
  const remove = useWalletMutation((id: number) => commands.deleteSchedule(id));
  const error = skip.error ?? insertNow.error ?? remove.error;

  const all = schedules.data ?? [];
  const soon = all.filter((s) => s.upcomingCount > 0);
  const total = (sign: 1 | -1) =>
    soon
      .filter((s) => Math.sign(s.amount) === sign)
      .reduce((sum, s) => sum + s.amount * s.upcomingCount, 0);
  const name = (s: ScheduleRow) => s.payee ?? s.memo ?? "Échéance";

  return (
    <div className="mx-auto flex w-full max-w-5xl flex-col gap-8 px-8 pt-10 pb-12">
      <div className="flex flex-wrap items-end justify-between gap-6">
        <div className="flex flex-col gap-3">
          <h1 className="font-display text-[36px] leading-none font-semibold tracking-[-0.035em]">
            Échéances
          </h1>
          {all.length > 0 && (
            <p className="flex flex-wrap items-baseline gap-x-6 gap-y-1 text-[15px] text-muted-foreground">
              <span>Dans les 30 prochains jours :</span>
              <span>
                Sorties <Amount cents={total(-1)} className="font-medium text-foreground" />
              </span>
              <span>
                Entrées <Amount cents={total(1)} className="font-medium text-foreground" />
              </span>
            </p>
          )}
        </div>
        <Button size="sm" onClick={() => setEditing("new")}>
          <Plus />
          Nouvelle échéance
        </Button>
      </div>
      <Feedback error={error} notice={notice} />

      {all.length === 0 && !schedules.isPending ? (
        <div className="flex flex-col items-start gap-3 rounded-xl border border-dashed border-border px-6 py-10">
          <CalendarClock className="size-6 text-muted-foreground" aria-hidden="true" />
          <p className="font-medium">Aucune échéance pour l'instant.</p>
          <p className="max-w-[60ch] text-sm text-muted-foreground">
            Loyer, abonnements, salaire : crée-les ici, ou depuis le registre avec un clic droit sur
            une opération, « Créer une échéance ». À leur date, elles s'ajoutent toutes seules au
            registre, à pointer, et le relevé de la banque vient s'y relier.
          </p>
        </div>
      ) : (
        <ul className="overflow-hidden rounded-xl border border-border bg-card">
          <li className="grid grid-cols-[9rem_minmax(0,1fr)_minmax(0,14rem)_8rem_2rem] gap-3 border-b border-border px-4 py-2 text-xs text-muted-foreground">
            <span>Prochaine fois</span>
            <span>Échéance</span>
            <span>Fréquence</span>
            <span className="text-right">Montant</span>
            <span />
          </li>
          {all.map((s) => {
            const late = s.nextEffective !== null && daysUntil(s.nextEffective) < 0;
            return (
              <li
                key={s.id}
                onDoubleClick={() => setEditing(s)}
                className="group grid min-h-14 grid-cols-[9rem_minmax(0,1fr)_minmax(0,14rem)_8rem_2rem] items-center gap-3 border-b border-border/50 px-4 py-2 text-[13.5px] last:border-0"
              >
                <span className="flex flex-col">
                  <span className="tabular">
                    {s.nextEffective ? formatShortDay(s.nextEffective) : "—"}
                  </span>
                  {s.nextEffective && (
                    <span className={cn("text-xs text-muted-foreground", late && "text-expense")}>
                      {whenLabel(s.nextEffective)}
                    </span>
                  )}
                </span>
                <button
                  type="button"
                  onClick={() => setEditing(s)}
                  className="flex min-w-0 flex-col items-start text-left"
                >
                  <span className="max-w-full truncate font-medium">{name(s)}</span>
                  <span className="max-w-full truncate text-xs text-muted-foreground">
                    {[
                      s.category?.replace(":", " / "),
                      s.payee && s.memo,
                      s.transferAccountName
                        ? `${s.accountName} → ${s.transferAccountName}`
                        : s.accountName,
                    ]
                      .filter(Boolean)
                      .join(" · ")}
                  </span>
                </button>
                <span className="flex min-w-0 flex-col text-muted-foreground">
                  <span className="truncate">{frequencyLabel(s)}</span>
                  {s.remaining !== null && (
                    <span className="text-xs">encore {s.remaining} fois</span>
                  )}
                </span>
                <Amount cents={s.amount} signed tone className="text-right font-medium" />
                <RowMenu
                  label={name(s)}
                  actions={[
                    { label: "Modifier…", onSelect: () => setEditing(s) },
                    {
                      label: "Ajouter au registre maintenant",
                      separated: true,
                      disabled: s.splitCount > 0 && s.accountId === null,
                      onSelect: () =>
                        insertNow.mutate(s.id, {
                          onSuccess: () =>
                            setNotice(
                              `${name(s)} ajouté au registre au ${s.nextEffective ? formatShortDay(s.nextEffective) : ""}, à pointer.`,
                            ),
                        }),
                    },
                    {
                      label: "Passer cette fois",
                      onSelect: () =>
                        skip.mutate(s.id, {
                          onSuccess: () => setNotice(`${name(s)} : la prochaine fois est passée.`),
                        }),
                    },
                    {
                      label: "Supprimer l'échéance",
                      destructive: true,
                      separated: true,
                      onSelect: () =>
                        remove.mutate(s.id, {
                          onSuccess: () =>
                            setNotice(
                              `Échéance « ${name(s)} » supprimée. Les opérations déjà ajoutées restent dans le registre.`,
                            ),
                        }),
                    },
                  ]}
                />
              </li>
            );
          })}
        </ul>
      )}

      {editing && (
        <ScheduleDialog
          schedule={editing === "new" ? undefined : editing}
          onClose={() => setEditing(null)}
          onSaved={setNotice}
        />
      )}
    </div>
  );
}
