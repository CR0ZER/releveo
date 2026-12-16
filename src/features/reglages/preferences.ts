import { useSyncExternalStore } from "react";
import { PAYMENTS } from "@/features/releves/payments";

/**
 * Préférences d'affichage, gardées sur ce PC (stockage local de l'app) :
 * les moyens de paiement proposés à la saisie, la période par défaut
 * d'Analyse, et l'onglet Veille (actif par défaut, présenté une fois).
 */
const HIDDEN_PAYMENTS = "releveo.paiements-masques";
const ANALYSE_PERIOD = "releveo.periode-analyse";
const VEILLE = "releveo.veille";
const VEILLE_PRESENTED = "releveo.veille.presentee";

const listeners = new Set<() => void>();
const notify = () => listeners.forEach((l) => l());
const subscribe = (l: () => void) => {
  listeners.add(l);
  return () => listeners.delete(l);
};

function readHidden(): string[] {
  try {
    const v = JSON.parse(localStorage.getItem(HIDDEN_PAYMENTS) ?? "[]") as unknown;
    return Array.isArray(v) ? v.filter((x): x is string => typeof x === "string") : [];
  } catch {
    return [];
  }
}

// Instantané stable pour useSyncExternalStore : relu seulement après un changement.
let hiddenSnapshot = readHidden();
let periodSnapshot = localStorage.getItem(ANALYSE_PERIOD) ?? "12-months";
let veilleSnapshot = localStorage.getItem(VEILLE) !== "non";
let presentedSnapshot = localStorage.getItem(VEILLE_PRESENTED) === "oui";

export function setHiddenPayments(values: string[]) {
  localStorage.setItem(HIDDEN_PAYMENTS, JSON.stringify(values));
  hiddenSnapshot = values;
  notify();
}

export function setAnalysePeriod(value: string) {
  localStorage.setItem(ANALYSE_PERIOD, value);
  periodSnapshot = value;
  notify();
}

/** Onglet Veille : actif par défaut ; le couper le fait disparaître. */
export function setVeilleEnabled(on: boolean) {
  localStorage.setItem(VEILLE, on ? "oui" : "non");
  veilleSnapshot = on;
  notify();
}

export function useVeilleEnabled() {
  return useSyncExternalStore(subscribe, () => veilleSnapshot);
}

/** La carte « Nouveau : Veille » ne s'affiche qu'une fois. */
export function setVeillePresented() {
  localStorage.setItem(VEILLE_PRESENTED, "oui");
  presentedSnapshot = true;
  notify();
}

export function useVeillePresented() {
  return useSyncExternalStore(subscribe, () => presentedSnapshot);
}

/** Période par défaut d'Analyse (valeur de `PERIODS`). */
export const analysePeriod = () => periodSnapshot;

export function useHiddenPayments() {
  return useSyncExternalStore(subscribe, () => hiddenSnapshot);
}

export function useAnalysePeriod() {
  return useSyncExternalStore(subscribe, () => periodSnapshot);
}

/**
 * Les moyens de paiement à proposer : sans ceux masqués dans les Réglages,
 * mais toujours avec `current` (la valeur déjà choisie), pour ne rien perdre.
 * Lu à l'ouverture des fenêtres : pas besoin d'être réactif.
 */
export function paymentsFor(current?: string | null) {
  return PAYMENTS.filter((p) => !hiddenSnapshot.includes(p.value) || p.value === current);
}
