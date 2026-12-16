import { useQueryClient } from "@tanstack/react-query";
import { open, save } from "@tauri-apps/plugin-dialog";
import { Download, Upload } from "lucide-react";
import { useState } from "react";
import { Button } from "@/components/ui/button";
import { PERIODS } from "@/features/analyse/filters";
import {
  setAnalysePeriod,
  setHiddenPayments,
  setVeilleEnabled,
  useAnalysePeriod,
  useHiddenPayments,
  useVeilleEnabled,
} from "@/features/reglages/preferences";
import { PAYMENTS } from "@/features/releves/payments";
import { commands, type ListImport } from "@/lib/bindings";
import { errorMessage } from "@/lib/errors";

const selectClass =
  "h-9 rounded-md border border-input bg-transparent px-2.5 text-sm outline-none focus-visible:ring-2 focus-visible:ring-ring";

const LISTS = [
  { value: "categories", label: "Catégories", file: "catégories" },
  { value: "payees", label: "Tiers", file: "tiers" },
  { value: "budget", label: "Budget", file: "budget" },
] as const;

function today() {
  const d = new Date();
  const pad = (n: number) => String(n).padStart(2, "0");
  return `${d.getFullYear()}-${pad(d.getMonth() + 1)}-${pad(d.getDate())}`;
}

const plural = (n: number, one: string, many: string) => `${n} ${n > 1 ? many : one}`;

function importMessage(r: ListImport) {
  const parts = [
    plural(r.added, "ajoutée", "ajoutées"),
    r.existing > 0 && `${r.existing} déjà là`,
    r.skipped.length > 0 && plural(r.skipped.length, "ligne ignorée", "lignes ignorées"),
  ].filter(Boolean);
  return `${parts.join(", ")}.`;
}

function Section({
  id,
  title,
  description,
  children,
}: {
  id: string;
  title: string;
  description: string;
  children: React.ReactNode;
}) {
  return (
    <section aria-labelledby={id} className="flex flex-col gap-4 rounded-xl border bg-card p-6">
      <div className="flex flex-col gap-1">
        <h2 id={id} className="text-lg font-semibold">
          {title}
        </h2>
        <p className="text-sm text-muted-foreground">{description}</p>
      </div>
      {children}
    </section>
  );
}

/**
 * Préférences : les moyens de paiement proposés à la saisie, la période
 * d'Analyse à l'ouverture, et l'import ou l'export des listes en CSV.
 */
export function PreferencesSection() {
  const hidden = useHiddenPayments();
  const period = useAnalysePeriod();
  const veille = useVeilleEnabled();
  const client = useQueryClient();
  const [notices, setNotices] = useState<
    Record<string, { text: string; error?: boolean; details?: string[] }>
  >({});
  const notice = (
    list: string,
    text: string,
    extra: { error?: boolean; details?: string[] } = {},
  ) => setNotices((n) => ({ ...n, [list]: { text, ...extra } }));

  const exportList = async (list: (typeof LISTS)[number]) => {
    try {
      const path = await save({
        title: `Exporter : ${list.label.toLowerCase()}`,
        defaultPath: `Releveo ${list.file} ${today()}.csv`,
        filters: [{ name: "CSV (Excel)", extensions: ["csv"] }],
      });
      if (!path) return;
      const n = await commands.exportListCsv(list.value, path);
      notice(list.value, `${plural(n, "ligne exportée", "lignes exportées")}.`);
    } catch (e) {
      notice(list.value, errorMessage(e), { error: true });
    }
  };

  const importList = async (list: (typeof LISTS)[number]) => {
    try {
      const path = await open({
        title: `Importer : ${list.label.toLowerCase()}`,
        multiple: false,
        filters: [{ name: "CSV", extensions: ["csv", "txt"] }],
      });
      if (typeof path !== "string") return;
      const r = await commands.importListCsv(list.value, path);
      await client.invalidateQueries({ queryKey: ["wallet"] });
      notice(list.value, importMessage(r), { details: r.skipped.slice(0, 5) });
    } catch (e) {
      notice(list.value, errorMessage(e), { error: true });
    }
  };

  return (
    <div className="flex flex-col gap-6">
      <Section
        id="paiements"
        title="Moyens de paiement"
        description="Décoche ceux que tu n'utilises jamais : ils ne seront plus proposés à la saisie. Les opérations qui les utilisent ne changent pas."
      >
        <div className="grid grid-cols-2 gap-x-6 gap-y-2.5 sm:grid-cols-3">
          {PAYMENTS.filter((p) => p.value !== "none").map((p) => (
            <label key={p.value} className="flex items-center gap-2.5 text-sm">
              <input
                type="checkbox"
                checked={!hidden.includes(p.value)}
                onChange={(e) =>
                  setHiddenPayments(
                    e.target.checked ? hidden.filter((v) => v !== p.value) : [...hidden, p.value],
                  )
                }
                className="size-4 accent-primary"
              />
              {p.label}
            </label>
          ))}
        </div>
      </Section>

      <Section
        id="veille"
        title="Veille"
        description="L'onglet Veille repère tes abonnements, leurs hausses de prix et les dépenses inhabituelles. Tout est calculé sur ton PC, et rien ne change dans tes opérations sans toi. Le couper fait disparaître l'onglet."
      >
        <label className="flex items-center gap-2.5 text-sm">
          <input
            type="checkbox"
            checked={veille}
            onChange={(e) => setVeilleEnabled(e.target.checked)}
            className="size-4 accent-primary"
          />
          Afficher l'onglet Veille
        </label>
      </Section>

      <Section
        id="periode"
        title="Période d'Analyse"
        description="La période choisie à l'ouverture de l'app, dans Analyse (opérations et solde)."
      >
        <select
          aria-label="Période par défaut"
          value={period}
          onChange={(e) => setAnalysePeriod(e.target.value)}
          className={`${selectClass} w-64`}
        >
          {PERIODS.filter((p) => p.value !== "custom").map((p) => (
            <option key={p.value} value={p.value}>
              {p.label}
            </option>
          ))}
        </select>
      </Section>

      <Section
        id="listes"
        title="Listes en CSV"
        description="Pour les retoucher dans Excel ou les reprendre d'un autre logiciel. L'import ajoute ce qui manque et complète les tiers, sans rien supprimer ; le budget du fichier est fixé tel quel."
      >
        <ul className="flex flex-col divide-y divide-border/70">
          {LISTS.map((list) => {
            const n = notices[list.value];
            return (
              <li key={list.value} className="flex flex-col gap-1.5 py-3 first:pt-0 last:pb-0">
                <div className="flex flex-wrap items-center gap-3">
                  <span className="w-28 font-medium">{list.label}</span>
                  <Button size="sm" variant="outline" onClick={() => void exportList(list)}>
                    <Download />
                    Exporter
                  </Button>
                  <Button size="sm" variant="outline" onClick={() => void importList(list)}>
                    <Upload />
                    Importer…
                  </Button>
                  {n && (
                    <span
                      role={n.error ? "alert" : "status"}
                      className={n.error ? "text-sm text-expense" : "text-sm text-muted-foreground"}
                    >
                      {n.text}
                    </span>
                  )}
                </div>
                {n?.details && n.details.length > 0 && (
                  <ul className="ml-31 text-xs text-muted-foreground">
                    {n.details.map((d) => (
                      <li key={d}>{d}</li>
                    ))}
                  </ul>
                )}
              </li>
            );
          })}
        </ul>
      </Section>
    </div>
  );
}
