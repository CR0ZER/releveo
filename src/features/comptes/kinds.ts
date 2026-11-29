/** Types de compte, dans l'ordre où on les propose. */
export const ACCOUNT_KINDS: { value: string; label: string }[] = [
  { value: "checking", label: "Compte courant" },
  { value: "savings", label: "Épargne" },
  { value: "bank", label: "Compte bancaire" },
  { value: "credit_card", label: "Carte de crédit" },
  { value: "cash", label: "Espèces" },
  { value: "asset", label: "Bien, placement" },
  { value: "liability", label: "Emprunt, dette" },
];

export function accountKindLabel(kind: string) {
  return ACCOUNT_KINDS.find((k) => k.value === kind)?.label ?? kind;
}
