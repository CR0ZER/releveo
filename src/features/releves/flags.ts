/** Les 6 drapeaux de couleur (comme dans HomeBank), pour marquer une opération. */
export const FLAGS = [
  { value: "red", label: "Rouge", className: "text-red-500" },
  { value: "orange", label: "Orange", className: "text-orange-500" },
  { value: "yellow", label: "Jaune", className: "text-amber-400" },
  { value: "green", label: "Vert", className: "text-emerald-500" },
  { value: "blue", label: "Bleu", className: "text-sky-500" },
  { value: "purple", label: "Violet", className: "text-violet-500" },
] as const;

export type FlagValue = (typeof FLAGS)[number]["value"];

export const flagOf = (value: string | null | undefined) =>
  FLAGS.find((f) => f.value === value) ?? null;
