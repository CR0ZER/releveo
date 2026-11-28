import type { TransactionRow } from "@/features/wallet/queries";

/** Compte dans les soldes et le parcours du relevé : ni rappel, ni annulée, ni en attente. */
export function isActive(t: TransactionRow) {
  return t.status !== "void" && t.status !== "remind" && !t.pending;
}

/** À catégoriser : active, sans catégorie, ni ventilée, ni virement interne. */
export function needsCategory(t: TransactionRow) {
  return isActive(t) && !t.category && t.splitCount === 0 && !t.isTransfer;
}

/** À pointer : active et pas encore vue par la banque. */
export function needsCheck(t: TransactionRow) {
  return isActive(t) && t.status === "none";
}
