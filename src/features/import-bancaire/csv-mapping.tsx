import { ChevronDown } from "lucide-react";
import { useState } from "react";
import type {
  CsvMapping_Serialize as CsvMapping,
  CsvSetup_Serialize as CsvSetup,
} from "@/lib/bindings";
import { cn } from "@/lib/utils";

const DELIMITERS = [
  { value: ";", label: "Point-virgule ;" },
  { value: ",", label: "Virgule ," },
  { value: "\t", label: "Tabulation" },
  { value: "|", label: "Barre |" },
];

const DATE_ORDERS = [
  { value: "dmy", label: "jj/mm/aaaa" },
  { value: "mdy", label: "mm/jj/aaaa" },
  { value: "ymd", label: "aaaa-mm-jj" },
] as const;

type Role = "date" | "label" | "memo" | "category" | "amount" | "debit" | "credit";

const ROLE_LABELS: Record<Role, string> = {
  date: "Date",
  label: "Libellé",
  memo: "Complément",
  category: "Catégorie",
  amount: "Montant",
  debit: "Débit",
  credit: "Crédit",
};

function roleOf(m: CsvMapping, col: number): Role | null {
  const roles: Role[] = ["date", "label", "memo", "category", "amount", "debit", "credit"];
  return roles.find((r) => m[r] === col) ?? null;
}

function Field({ label, children }: { label: string; children: React.ReactNode }) {
  return (
    <label className="flex min-w-0 flex-col gap-1 text-xs text-muted-foreground">
      {label}
      {children}
    </label>
  );
}

const selectClass =
  "h-8 min-w-0 rounded-md border border-input bg-transparent px-2 text-sm text-foreground outline-none focus-visible:ring-2 focus-visible:ring-ring";

function ColumnSelect({
  value,
  columns,
  optional,
  onChange,
}: {
  value: number | null;
  columns: string[];
  optional?: string;
  onChange: (col: number | null) => void;
}) {
  return (
    <select
      value={value ?? ""}
      onChange={(e) => onChange(e.target.value === "" ? null : Number(e.target.value))}
      className={selectClass}
    >
      {optional !== undefined && <option value="">{optional}</option>}
      {columns.map((c, i) => (
        <option key={i} value={i}>
          {c}
        </option>
      ))}
    </select>
  );
}

/**
 * Correspondance des colonnes d'un relevé CSV : devinée par Releveo, à
 * vérifier sur les premières lignes du fichier, retenue pour les prochains
 * relevés de la même banque.
 */
export function CsvMappingPanel({
  setup,
  pending,
  onChange,
}: {
  setup: CsvSetup;
  pending: boolean;
  onChange: (mapping: CsvMapping) => void;
}) {
  const m = setup.mapping;
  const [open, setOpen] = useState(!setup.remembered || setup.error !== null);
  const set = (patch: Partial<CsvMapping>) => onChange({ ...m, ...patch });
  const split = m.amount === null && (m.debit !== null || m.credit !== null);
  const expanded = open || setup.error !== null;

  const summary = [
    `Date : ${setup.columns[m.date] ?? "?"}`,
    `Libellé : ${setup.columns[m.label] ?? "?"}`,
    split
      ? `Débit / Crédit : ${setup.columns[m.debit ?? -1] ?? "?"} / ${setup.columns[m.credit ?? -1] ?? "?"}`
      : `Montant : ${setup.columns[m.amount ?? -1] ?? "à choisir"}`,
  ].join(" · ");

  return (
    <section
      aria-label="Colonnes du fichier CSV"
      className={cn(
        "flex flex-col gap-3 rounded-xl border border-border bg-muted/30 p-3",
        pending && "opacity-70",
      )}
    >
      <button
        type="button"
        onClick={() => setOpen((o) => !o)}
        aria-expanded={expanded}
        className="flex items-center justify-between gap-3 text-left"
      >
        <span className="flex min-w-0 flex-col gap-0.5">
          <span className="text-[13px] font-semibold">
            Colonnes du fichier
            {setup.remembered && (
              <span className="font-normal text-muted-foreground">
                {" "}
                · réglage retenu de ton dernier import
              </span>
            )}
          </span>
          {!expanded && <span className="truncate text-xs text-muted-foreground">{summary}</span>}
        </span>
        <ChevronDown
          className={cn("size-4 shrink-0 transition-transform", expanded && "rotate-180")}
          aria-hidden="true"
        />
      </button>

      {expanded && (
        <>
          <div className="grid grid-cols-2 gap-3 sm:grid-cols-4">
            <Field label="Date">
              <ColumnSelect
                value={m.date}
                columns={setup.columns}
                onChange={(c) => c !== null && set({ date: c })}
              />
            </Field>
            <Field label="Format des dates">
              <select
                value={m.dateOrder}
                onChange={(e) => set({ dateOrder: e.target.value as CsvMapping["dateOrder"] })}
                className={selectClass}
              >
                {DATE_ORDERS.map((o) => (
                  <option key={o.value} value={o.value}>
                    {o.label}
                  </option>
                ))}
              </select>
            </Field>
            <Field label="Libellé">
              <ColumnSelect
                value={m.label}
                columns={setup.columns}
                onChange={(c) => c !== null && set({ label: c })}
              />
            </Field>
            <Field label="Complément de libellé">
              <ColumnSelect
                value={m.memo}
                columns={setup.columns}
                optional="Aucun"
                onChange={(c) => set({ memo: c })}
              />
            </Field>

            <Field label="Montants">
              <select
                value={split ? "split" : "single"}
                onChange={(e) =>
                  e.target.value === "split"
                    ? set({ amount: null, debit: m.amount ?? m.debit, credit: m.credit })
                    : set({ amount: m.debit ?? m.amount, debit: null, credit: null })
                }
                className={selectClass}
              >
                <option value="single">Une colonne signée</option>
                <option value="split">Débit et crédit</option>
              </select>
            </Field>
            {split ? (
              <>
                <Field label="Débit (dépenses)">
                  <ColumnSelect
                    value={m.debit}
                    columns={setup.columns}
                    optional="Aucune"
                    onChange={(c) => set({ debit: c })}
                  />
                </Field>
                <Field label="Crédit (recettes)">
                  <ColumnSelect
                    value={m.credit}
                    columns={setup.columns}
                    optional="Aucune"
                    onChange={(c) => set({ credit: c })}
                  />
                </Field>
              </>
            ) : (
              <Field label="Montant">
                <ColumnSelect
                  value={m.amount}
                  columns={setup.columns}
                  optional="À choisir"
                  onChange={(c) => set({ amount: c })}
                />
              </Field>
            )}
            <Field label="Séparateur décimal">
              <select
                value={m.decimal}
                onChange={(e) => set({ decimal: e.target.value as CsvMapping["decimal"] })}
                className={selectClass}
              >
                <option value="comma">Virgule : 1 234,56</option>
                <option value="point">Point : 1,234.56</option>
              </select>
            </Field>
            {!split && <span className="hidden sm:block" />}

            <Field label="Catégorie (facultatif)">
              <ColumnSelect
                value={m.category}
                columns={setup.columns}
                optional="Aucune"
                onChange={(c) => set({ category: c })}
              />
            </Field>
            <Field label="Séparateur de colonnes">
              <select
                value={m.delimiter}
                onChange={(e) =>
                  // Les colonnes changent : des colonnes hors du fichier
                  // demandent à Releveo de les redeviner avec ce séparateur.
                  onChange({ ...m, delimiter: e.target.value, date: 9999, label: 9999 })
                }
                className={selectClass}
              >
                {DELIMITERS.map((d) => (
                  <option key={d.value} value={d.value}>
                    {d.label}
                  </option>
                ))}
              </select>
            </Field>
            <Field label="Ligne des titres">
              <select
                value={m.header ?? ""}
                onChange={(e) =>
                  set({ header: e.target.value === "" ? null : Number(e.target.value) })
                }
                className={selectClass}
              >
                <option value="">Pas de titres</option>
                {Array.from({ length: 12 }, (_, i) => (
                  <option key={i} value={i}>
                    Ligne {i + 1}
                  </option>
                ))}
              </select>
            </Field>
          </div>

          <div className="overflow-x-auto rounded-lg border border-border bg-card">
            <table className="w-full text-left text-xs">
              <thead>
                <tr className="border-b border-border">
                  {setup.columns.map((c, i) => {
                    const role = roleOf(m, i);
                    return (
                      <th
                        key={i}
                        scope="col"
                        className={cn(
                          "px-2 py-1.5 align-bottom font-medium whitespace-nowrap",
                          role ? "bg-primary/10 text-foreground" : "text-muted-foreground",
                        )}
                      >
                        {role && (
                          <span className="block text-[11px] font-semibold text-primary">
                            {ROLE_LABELS[role]}
                          </span>
                        )}
                        {c}
                      </th>
                    );
                  })}
                </tr>
              </thead>
              <tbody>
                {setup.sample.map((row, r) => (
                  <tr key={r} className="border-b border-border/50 last:border-0">
                    {setup.columns.map((_, i) => (
                      <td
                        key={i}
                        className={cn(
                          "max-w-56 truncate px-2 py-1 whitespace-nowrap",
                          roleOf(m, i) ? "text-foreground" : "text-muted-foreground",
                        )}
                        data-tip={row[i]}
                        data-tip-overflow
                      >
                        {row[i]}
                      </td>
                    ))}
                  </tr>
                ))}
                {setup.sample.length === 0 && (
                  <tr>
                    <td colSpan={setup.columns.length} className="px-2 py-3 text-muted-foreground">
                      Aucune ligne avec une date lisible dans la colonne choisie.
                    </td>
                  </tr>
                )}
              </tbody>
            </table>
          </div>
        </>
      )}

      {setup.error ? (
        <p role="alert" className="text-xs text-expense">
          {setup.error}
        </p>
      ) : (
        setup.ignored > 0 && (
          <p className="text-xs text-muted-foreground">
            {setup.ignored} ligne{setup.ignored > 1 ? "s" : ""} sans date ou à zéro ignorée
            {setup.ignored > 1 ? "s" : ""} (titres, soldes, informations de la banque).
          </p>
        )
      )}
    </section>
  );
}
