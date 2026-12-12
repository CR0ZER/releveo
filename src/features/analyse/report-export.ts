import { save } from "@tauri-apps/plugin-dialog";
import { commands } from "@/lib/bindings";

/** Centimes → « 1234,56 », comme les autres exports (Excel en français). */
export const decimal = (cents: number) => (cents / 100).toFixed(2).replace(".", ",");

function today() {
  const d = new Date();
  const pad = (n: number) => String(n).padStart(2, "0");
  return `${d.getFullYear()}-${pad(d.getMonth() + 1)}-${pad(d.getDate())}`;
}

/**
 * Enregistre un rapport en CSV après le choix du fichier. `rows` commence
 * par l'en-tête. Renvoie le message à afficher, ou `null` si l'utilisateur
 * a annulé.
 */
export async function exportReport(name: string, rows: string[][]): Promise<string | null> {
  const path = await save({
    title: "Exporter",
    defaultPath: `Releveo ${name} ${today()}.csv`,
    filters: [{ name: "CSV (Excel)", extensions: ["csv"] }],
  });
  if (!path) return null;
  const count = await commands.exportReportCsv(path, rows);
  return `${count.toLocaleString("fr-FR")} ligne${count > 1 ? "s" : ""} exportée${count > 1 ? "s" : ""}.`;
}

/**
 * Imprime la page, ou l'enregistre en PDF (« Microsoft Print to PDF »). Avec
 * `hideAmounts`, chaque montant est masqué par une barre grise : restent les
 * pourcentages, les barres et la forme des courbes.
 */
export function printPage({ hideAmounts = false }: { hideAmounts?: boolean } = {}) {
  const root = document.documentElement;
  // La règle ne joue qu'à l'impression (`@media print`) : la laisser jusqu'à
  // la fin de l'impression ne change rien à l'écran.
  root.classList.toggle("masquer-montants", hideAmounts);
  const restore = () => {
    root.classList.remove("masquer-montants");
    window.removeEventListener("afterprint", restore);
  };
  window.addEventListener("afterprint", restore);
  // Le menu se referme avant l'impression.
  window.setTimeout(() => window.print(), 50);
}
