import { useEffect, useRef } from "react";

/** Ce qu'une autre page demande d'afficher dans les relevés. */
export type OpenRequest = {
  /** `AAAA-MM` */
  month?: string;
  /** `null` : tous les comptes ; absent : le compte affiché. */
  accountId?: number | null;
  /** Filtre du registre. */
  filter?: "all" | "uncategorized" | "unchecked";
  /** Opération à sélectionner une fois le mois affiché. */
  transactionId?: number;
};

/** Demande venue d'une autre page (tableau de bord) : la page des relevés
 * l'applique dès qu'elle est affichée. */
let pending: OpenRequest | null = null;
const listeners = new Set<(r: OpenRequest) => void>();

export function requestOpen(request: OpenRequest) {
  if (listeners.size > 0) listeners.forEach((l) => l(request));
  else pending = request;
}

export function useOpenRequests(onRequest: (r: OpenRequest) => void) {
  const callback = useRef(onRequest);
  useEffect(() => {
    callback.current = onRequest;
  });
  useEffect(() => {
    const listener = (r: OpenRequest) => callback.current(r);
    listeners.add(listener);
    if (pending) {
      const r = pending;
      pending = null;
      listener(r);
    }
    return () => {
      listeners.delete(listener);
    };
  }, []);
}
