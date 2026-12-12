import { X } from "lucide-react";
import { Amount } from "@/components/money/amount";
import { Button } from "@/components/ui/button";
import { Kbd } from "@/components/ui/kbd";
import type { TransactionRow } from "@/features/wallet/queries";
import { cn } from "@/lib/utils";

/** Ce qu'on peut faire sur la sélection en cours. */
export type SelectionActions = {
  point?: () => void;
  unpoint?: () => void;
  reconcile?: () => void;
  unreconcile?: () => void;
  edit?: () => void;
  remove?: () => void;
  /** Applique les règles d'affectation aux opérations sélectionnées. */
  applyRules?: () => void;
  /** Crée une règle à partir de l'opération sélectionnée. */
  createRule?: () => void;
  /** Crée une échéance à partir de l'opération sélectionnée. */
  createSchedule?: () => void;
  /** Explique pourquoi une action est indisponible (affiché au survol). */
  reconcileBlocked?: string;
  removeBlocked?: string;
};

/**
 * Barre affichée en bas dès qu'au moins une opération est sélectionnée : le
 * nombre, le **total** de la sélection (à comparer avec le relevé) et les
 * actions.
 */
export function SelectionBar({
  rows,
  currency,
  actions,
  onClear,
}: {
  rows: TransactionRow[];
  currency: string;
  actions: SelectionActions;
  onClear: () => void;
}) {
  const total = rows.reduce((sum, t) => sum + t.amount, 0);
  const n = rows.length;

  return (
    <div
      role="region"
      aria-label="Sélection"
      className="sticky bottom-4 z-20 mx-auto flex w-fit max-w-full flex-wrap items-center gap-x-5 gap-y-2 rounded-2xl border border-border bg-popover/95 py-2 pr-2 pl-5 text-popover-foreground shadow-[0_8px_30px_rgb(14_27_61/0.14)] backdrop-blur"
    >
      <p className="flex items-baseline gap-3 text-sm" aria-live="polite">
        <span className="text-muted-foreground">
          {n} opération{n > 1 ? "s" : ""}
        </span>
        <span className="font-medium">
          Total{" "}
          <Amount
            cents={total}
            currency={currency}
            signed
            tone
            className="font-display text-[17px] font-semibold"
          />
        </span>
      </p>

      <div className="flex flex-wrap items-center gap-1.5">
        {actions.point && (
          <Button size="sm" onClick={actions.point} data-tip="Pointer" data-tip-key="P">
            Pointer
          </Button>
        )}
        {actions.unpoint && (
          <Button
            size="sm"
            variant="outline"
            onClick={actions.unpoint}
            data-tip="Dé-pointer"
            data-tip-key="P"
          >
            Dé-pointer
          </Button>
        )}
        {(actions.reconcile || actions.reconcileBlocked) && (
          <Button
            size="sm"
            variant="outline"
            onClick={actions.reconcile}
            disabled={!actions.reconcile}
            data-tip={actions.reconcileBlocked}
          >
            Rapprocher…
          </Button>
        )}
        {actions.unreconcile && (
          <Button size="sm" variant="outline" onClick={actions.unreconcile}>
            Dé-rapprocher…
          </Button>
        )}
        {actions.edit && (
          <Button
            size="sm"
            variant="outline"
            onClick={actions.edit}
            data-tip="Modifier"
            data-tip-key="Entrée"
          >
            Modifier
          </Button>
        )}
        {actions.applyRules && (
          <Button
            size="sm"
            variant="outline"
            onClick={actions.applyRules}
            data-tip="Donner tiers et catégorie d'après les règles"
          >
            Appliquer les règles
          </Button>
        )}
        {(actions.remove || actions.removeBlocked) && (
          <Button
            size="sm"
            variant="outline"
            onClick={actions.remove}
            disabled={!actions.remove}
            data-tip={actions.removeBlocked ?? "Supprimer"}
            data-tip-key={actions.removeBlocked ? undefined : "Suppr"}
            className={cn(actions.remove && "text-expense hover:text-expense")}
          >
            Supprimer…
          </Button>
        )}
        <span aria-hidden="true" className="mx-1 h-5 w-px bg-border" />
        <Button
          size="icon"
          variant="ghost"
          onClick={onClear}
          aria-label="Tout désélectionner (Échap)"
          data-tip="Tout désélectionner"
          data-tip-key="Échap"
          className="size-8"
        >
          <X />
        </Button>
      </div>

      <p className="hidden w-full gap-3 text-xs text-muted-foreground xl:flex">
        <span>
          <Kbd>P</Kbd> pointer
        </span>
        <span>
          <Kbd>Entrée</Kbd> modifier
        </span>
        <span>
          <Kbd>Suppr</Kbd> supprimer
        </span>
        <span>
          <Kbd>Ctrl A</Kbd> tout le mois
        </span>
      </p>
    </div>
  );
}
