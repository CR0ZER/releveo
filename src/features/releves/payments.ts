/** Modes de paiement, dans l'ordre où on les propose. */
export const PAYMENTS: { value: string; label: string }[] = [
  { value: "debit_card", label: "Carte bancaire" },
  { value: "direct_debit", label: "Prélèvement" },
  { value: "bank_transfer", label: "Virement" },
  { value: "standing_order", label: "Virement permanent" },
  { value: "check", label: "Chèque" },
  { value: "cash", label: "Espèces" },
  { value: "deposit", label: "Dépôt" },
  { value: "electronic_payment", label: "Paiement en ligne" },
  { value: "mobile_phone", label: "Paiement mobile" },
  { value: "credit_card", label: "Carte de crédit" },
  { value: "fee", label: "Frais bancaires" },
  { value: "none", label: "Aucun" },
];
