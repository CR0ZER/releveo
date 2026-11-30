import { parseMoneyInput } from "@/lib/format";

/** Une ligne de ventilation en cours de saisie (montant sans signe). */
export type SplitDraft = { categoryId: number | null; amount: string; memo: string };

/** Ce qui reste à répartir, en centimes (montant total sans signe). */
export function splitRemainder(total: number, splits: SplitDraft[]) {
  return splits.reduce((rest, s) => rest - Math.abs(parseMoneyInput(s.amount) ?? 0), total);
}
