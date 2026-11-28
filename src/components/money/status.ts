/** Pointage d'une opération : aucun, pointée (vue par la banque), rapprochée (vérifiée sur le relevé). */
export type Status = "none" | "cleared" | "reconciled";

/** Un clic fait avancer le pointage d'un cran. */
export const NEXT_STATUS: Record<Status, Status> = {
  none: "cleared",
  cleared: "reconciled",
  reconciled: "none",
};
