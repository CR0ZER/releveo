import { open } from "@tauri-apps/plugin-dialog";
import { useEffect, useRef } from "react";

/** Demande d'import venue d'ailleurs (palette de commandes) : la page des
 * relevés l'exécute dès qu'elle est affichée. */
let pending = false;
const listeners = new Set<() => void>();

export function requestBankImport() {
  if (listeners.size > 0) listeners.forEach((l) => l());
  else pending = true;
}

export function useBankImportRequests(onRequest: () => void) {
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

/** Choix d'un export Microsoft Money ; `null` si l'utilisateur annule. */
export async function chooseMoneyFile(): Promise<string | null> {
  const path = await open({
    title: "Choisir l'export QIF de Microsoft Money",
    multiple: false,
    directory: false,
    filters: [{ name: "Export QIF", extensions: ["qif"] }],
  });
  return typeof path === "string" ? path : null;
}

/** Choix du fichier de relevé ; `null` si l'utilisateur annule. */
export async function chooseBankFile(): Promise<string | null> {
  const path = await open({
    title: "Choisir un relevé bancaire",
    multiple: false,
    directory: false,
    filters: [
      { name: "Relevé bancaire (OFX, QIF, CSV)", extensions: ["ofx", "qfx", "qif", "csv"] },
    ],
  });
  return typeof path === "string" ? path : null;
}
