/** Pointage d'une opération : aucun, pointée (vue par la banque), rapprochée (vérifiée sur le relevé). */
export type Status = "none" | "cleared" | "reconciled";

/**
 * Un clic sur le point bascule le pointage : non pointée ↔ pointée.
 * « Rapprochée » ne s'obtient qu'en rapprochant le mois avec le relevé ; un
 * clic sur une opération rapprochée la ramène à « pointée », après confirmation.
 */
export const NEXT_STATUS: Record<Status, Status> = {
  none: "cleared",
  cleared: "none",
  reconciled: "cleared",
};
