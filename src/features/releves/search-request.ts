import { useEffect, useRef } from "react";

/** Demande de recherche venue d'ailleurs (palette de commandes) : la page des
 * relevés ouvre la recherche dès qu'elle est affichée. */
let pending = false;
const listeners = new Set<() => void>();

export function requestSearch() {
  if (listeners.size > 0) listeners.forEach((l) => l());
  else pending = true;
}

export function useSearchRequests(onRequest: () => void) {
  const callback = useRef(onRequest);
  useEffect(() => {
    callback.current = onRequest;
  });
  useEffect(() => {
    const listener = () => callback.current();
    listeners.add(listener);
    if (pending) {
      pending = false;
      listener();
    }
    return () => {
      listeners.delete(listener);
    };
  }, []);
}
