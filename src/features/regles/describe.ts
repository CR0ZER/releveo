import { PAYMENTS } from "@/features/releves/payments";
import type { RuleAdmin_Serialize as RuleAdmin } from "@/lib/bindings";
import { formatMoney } from "@/lib/format";

/** Comment une règle remplit un champ. */
export const MODES = [
  { value: "if_empty", label: "s'il est vide" },
  { value: "overwrite", label: "toujours" },
] as const;

export const paymentLabel = (p: string | null) =>
  PAYMENTS.find((m) => m.value === p)?.label ?? null;

/** « Si le libellé contient », le motif, puis « et le montant vaut -42,00 € ». */
export function conditionParts(r: Pick<RuleAdmin, "field" | "pattern" | "isRegex" | "amount">) {
  const where = r.field === "payee" ? "le tiers" : "le libellé";
  const how = r.isRegex ? "correspond à" : "contient";
  return {
    before: `Si ${where} ${how}`,
    pattern: r.pattern,
    after: r.amount !== null ? `et le montant vaut ${formatMoney(r.amount)}` : "",
  };
}

/** Ce que la règle donne : « Tiers EDF · Logement / Énergie (toujours) ». */
export function actionParts(r: RuleAdmin) {
  const mode = (m: string) => (m === "overwrite" ? "toujours" : "si vide");
  const parts: { label: string; value: string; mode: string }[] = [];
  if (r.payeeMode !== "off" && r.payee) {
    parts.push({ label: "Tiers", value: r.payee, mode: mode(r.payeeMode) });
  }
  if (r.categoryMode !== "off" && r.category) {
    parts.push({
      label: "Catégorie",
      value: r.category.replace(":", " / "),
      mode: mode(r.categoryMode),
    });
  }
  const payment = paymentLabel(r.payment);
  if (r.paymentMode !== "off" && payment) {
    parts.push({ label: "Paiement", value: payment, mode: mode(r.paymentMode) });
  }
  if (r.transferAccount) {
    parts.push({ label: "Virement avec", value: r.transferAccount, mode: "" });
  }
  return parts;
}
