import type { ScheduleRow_Serialize as ScheduleRow } from "@/lib/bindings";
import { parseIsoDate } from "@/lib/format";

export const UNITS = [
  { value: "day", one: "jour", many: "jours" },
  { value: "week", one: "semaine", many: "semaines" },
  { value: "month", one: "mois", many: "mois" },
  { value: "year", one: "an", many: "ans" },
] as const;

export const ORDINALS = [
  { value: 1, label: "premier" },
  { value: 2, label: "deuxième" },
  { value: 3, label: "troisième" },
  { value: 4, label: "quatrième" },
  { value: -1, label: "dernier" },
] as const;

export const WEEKDAYS = [
  "lundi",
  "mardi",
  "mercredi",
  "jeudi",
  "vendredi",
  "samedi",
  "dimanche",
] as const;

export const WEEKEND_RULES = [
  { value: "possible", label: "Garder la date" },
  { value: "before", label: "Avancer au vendredi" },
  { value: "after", label: "Reporter au lundi" },
] as const;

/** « Tous les mois, le 5 », « Toutes les 2 semaines », « Le dernier vendredi du mois ». */
export function frequencyLabel(
  s: Pick<ScheduleRow, "every" | "unit" | "ordinal" | "weekday" | "nextDate">,
) {
  const unit = UNITS.find((u) => u.value === s.unit) ?? UNITS[2];
  if (s.unit === "month" && s.ordinal !== null && s.weekday !== null) {
    const ordinal = ORDINALS.find((o) => o.value === s.ordinal)?.label ?? "";
    const day = WEEKDAYS[s.weekday - 1] ?? "";
    const every = s.every > 1 ? `, tous les ${s.every} mois` : " du mois";
    return `Le ${ordinal} ${day}${every}`;
  }
  const feminine = s.unit === "week";
  const base =
    s.every === 1
      ? `${feminine ? "Toutes les" : "Tous les"} ${unit.many}`
      : `${feminine ? "Toutes les" : "Tous les"} ${s.every} ${unit.many}`;
  if (s.unit === "month" && s.nextDate) {
    const day = parseIsoDate(s.nextDate).getDate();
    return `${base}, le ${day === 1 ? "1er" : day}`;
  }
  return base;
}

/** Jours entre aujourd'hui et une date ISO (négatif : passée). */
export function daysUntil(iso: string, today = new Date()) {
  const start = new Date(today.getFullYear(), today.getMonth(), today.getDate());
  return Math.round((parseIsoDate(iso).getTime() - start.getTime()) / 86_400_000);
}

export function whenLabel(iso: string) {
  const n = daysUntil(iso);
  if (n < 0) return "en retard";
  if (n === 0) return "aujourd'hui";
  if (n === 1) return "demain";
  return `dans ${n} jours`;
}
