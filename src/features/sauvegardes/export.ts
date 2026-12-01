import { open, save } from "@tauri-apps/plugin-dialog";
import { useMutation } from "@tanstack/react-query";
import { commands, type TransactionFilterInput_Deserialize } from "@/lib/bindings";

export type ExportFormat = "xhb" | "qif" | "csv";

const FORMATS: Record<ExportFormat, { name: string; command: (path: string) => Promise<number> }> =
  {
    xhb: { name: "HomeBank", command: (path) => commands.exportXhb(path) },
    qif: { name: "QIF", command: (path) => commands.exportQif(path) },
    csv: { name: "CSV (Excel)", command: (path) => commands.exportCsv(path, null) },
  };

function today() {
  const d = new Date();
  const pad = (n: number) => String(n).padStart(2, "0");
  return `${d.getFullYear()}-${pad(d.getMonth() + 1)}-${pad(d.getDate())}`;
}

/** Où enregistrer l'export ; `null` si l'utilisateur annule. */
function chooseTarget(format: ExportFormat, name: string) {
  return save({
    title: "Exporter",
    defaultPath: `${name} ${today()}.${format}`,
    filters: [{ name: FORMATS[format].name, extensions: [format] }],
  });
}

const done = (count: number) =>
  `${count.toLocaleString("fr-FR")} opération${count > 1 ? "s" : ""} exportée${count > 1 ? "s" : ""}.`;

/**
 * Exporte tout le portefeuille, après le choix du fichier. Renvoie le message
 * à afficher, ou `null` si l'utilisateur a annulé.
 */
export function useExport() {
  return useMutation({
    mutationFn: async (format: ExportFormat) => {
      const path = await chooseTarget(format, "Releveo");
      return path ? done(await FORMATS[format].command(path)) : null;
    },
  });
}

/** Exporte en CSV les opérations retenues par le filtre de l'analyse. */
export function useExportFiltered() {
  return useMutation({
    mutationFn: async (filter: TransactionFilterInput_Deserialize) => {
      const path = await chooseTarget("csv", "Releveo analyse");
      return path ? done(await commands.exportCsv(path, filter)) : null;
    },
  });
}

/** Choix d'un dossier ; `null` si l'utilisateur annule. */
export async function chooseFolder(title: string): Promise<string | null> {
  const path = await open({ title, directory: true, multiple: false });
  return typeof path === "string" ? path : null;
}
