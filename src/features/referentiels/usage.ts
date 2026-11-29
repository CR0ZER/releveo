/** « 12 opérations », « aucune opération ». */
export function usageLabel(n: number) {
  if (n === 0) return "aucune opération";
  return `${n.toLocaleString("fr-FR")} opération${n > 1 ? "s" : ""}`;
}
