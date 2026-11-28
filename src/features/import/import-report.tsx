import { Check, TriangleAlert } from "lucide-react";
import { Amount } from "@/components/money/amount";
import { Button } from "@/components/ui/button";
import type { ImportReport } from "@/features/wallet/queries";
import type { AnomalyKind } from "@/lib/bindings";
import { cn } from "@/lib/utils";

const KIND_LABEL: Record<AnomalyKind, string> = {
  unreadable_value: "Valeurs illisibles",
  unknown_code: "Codes inconnus",
  missing_reference: "Références introuvables",
  unbalanced_split: "Ventilations déséquilibrées",
  unpaired_transfer: "Virements sans contrepartie",
  ignored: "Éléments ignorés",
};

function plural(n: number, one: string, many: string) {
  return `${n.toLocaleString("fr-FR")} ${n > 1 ? many : one}`;
}

/** Rapport affiché juste après l'import, pour vérifier les soldes avec HomeBank. */
export function ImportReportView({
  report,
  onContinue,
}: {
  report: ImportReport;
  onContinue: () => void;
}) {
  const s = report.stats;
  const groups = new Map<AnomalyKind, string[]>();
  for (const a of report.anomalies) {
    groups.set(a.kind, [...(groups.get(a.kind) ?? []), a.detail]);
  }
  const accounts = report.accounts.filter((a) => !a.closed);
  const closed = report.accounts.length - accounts.length;

  return (
    <div className="mx-auto flex w-full max-w-[1040px] flex-col gap-10 px-8 pt-12 pb-16">
      <header className="flex flex-col gap-3">
        <p className="flex items-center gap-2 text-[15px] font-medium text-income">
          <Check className="size-4" strokeWidth={2.5} aria-hidden="true" />
          Import terminé
        </p>
        <h1 className="font-display text-[40px] leading-[1.05] font-semibold tracking-[-0.035em]">
          Vérifie tes soldes avec HomeBank
        </h1>
        <p className="max-w-[68ch] text-[15px] leading-relaxed text-muted-foreground">
          {plural(s.transactions, "opération", "opérations")} sur{" "}
          {plural(s.accounts, "compte", "comptes")},{" "}
          {plural(s.categories, "catégorie", "catégories")}, {plural(s.payees, "tiers", "tiers")},{" "}
          {plural(s.rules, "règle", "règles")} et {plural(s.templates, "modèle", "modèles")}.
          Compare chaque solde ci-dessous avec celui que HomeBank affiche : ils doivent être
          identiques au centime.
        </p>
      </header>

      <section aria-labelledby="soldes" className="flex flex-col gap-3">
        <h2 id="soldes" className="text-[15px] font-semibold">
          Soldes par compte
        </h2>
        <div className="overflow-hidden rounded-xl border border-border bg-card">
          <table className="w-full text-[13.5px]">
            <thead>
              <tr className="border-b border-border text-xs text-muted-foreground">
                <th scope="col" className="px-4 py-2 text-left font-normal">
                  Compte
                </th>
                <th scope="col" className="px-4 py-2 text-right font-normal">
                  Rapproché
                </th>
                <th scope="col" className="px-4 py-2 text-right font-normal">
                  Pointé
                </th>
                <th scope="col" className="px-4 py-2 text-right font-normal">
                  Aujourd'hui
                </th>
                <th scope="col" className="px-4 py-2 text-right font-normal">
                  Futur
                </th>
              </tr>
            </thead>
            <tbody>
              {accounts.map((a) => (
                <tr key={a.id} className="border-b border-border/50 last:border-0">
                  <th scope="row" className="px-4 py-2.5 text-left font-medium">
                    {a.name}
                    {a.currency !== "EUR" && (
                      <span className="ml-2 text-xs text-muted-foreground">{a.currency}</span>
                    )}
                  </th>
                  {[a.balanceReconciled, a.balanceCleared, a.balanceToday, a.balanceFuture].map(
                    (b, i) => (
                      <td key={i} className="px-4 py-2.5 text-right">
                        <Amount
                          cents={b}
                          currency={a.currency}
                          className={cn(i === 2 && "font-semibold", b < 0 && "text-expense")}
                        />
                      </td>
                    ),
                  )}
                </tr>
              ))}
            </tbody>
          </table>
        </div>
        {closed > 0 && (
          <p className="text-[13px] text-muted-foreground">
            {plural(closed, "compte clôturé importé", "comptes clôturés importés")}, masqué
            {closed > 1 ? "s" : ""} ici.
          </p>
        )}
      </section>

      <section aria-labelledby="ecarts" className="flex flex-col gap-3">
        <h2 id="ecarts" className="text-[15px] font-semibold">
          Écarts détectés
        </h2>
        {groups.size === 0 ? (
          <p className="flex items-center gap-2 text-sm">
            <Check className="size-4 text-income" strokeWidth={2.5} aria-hidden="true" />
            Aucun : tout a été importé tel quel.
          </p>
        ) : (
          <ul className="flex flex-col gap-2">
            {[...groups.entries()].map(([kind, details]) => (
              <li key={kind} className="rounded-lg border border-border bg-card">
                <details>
                  <summary className="flex cursor-pointer items-center gap-2.5 px-4 py-2.5 text-[13.5px] font-medium">
                    <TriangleAlert className="size-4 text-expense" aria-hidden="true" />
                    {KIND_LABEL[kind]}
                    <span className="text-muted-foreground tabular">{details.length}</span>
                  </summary>
                  <ul className="flex flex-col gap-1 border-t border-border/60 px-4 py-3 text-[13px] text-muted-foreground">
                    {details.map((d, i) => (
                      <li key={i}>{d}</li>
                    ))}
                  </ul>
                </details>
              </li>
            ))}
          </ul>
        )}
      </section>

      <div>
        <Button size="lg" onClick={onContinue} className="h-11 rounded-lg px-5 text-[15px]">
          Ouvrir mes relevés
        </Button>
      </div>
    </div>
  );
}
