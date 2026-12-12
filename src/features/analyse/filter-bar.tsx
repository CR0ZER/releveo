import { Search, SlidersHorizontal, X } from "lucide-react";
import { useEffect, useState } from "react";
import { Button } from "@/components/ui/button";
import { Input } from "@/components/ui/input";
import { Popover, PopoverContent, PopoverTrigger } from "@/components/ui/popover";
import {
  activeCount,
  EMPTY_FILTER,
  type FilterState,
  PERIODS,
  type Period,
} from "@/features/analyse/filters";
import { MultiSelect } from "@/features/analyse/multi-select";
import { useAccounts, useCategories, usePayees } from "@/features/wallet/queries";
import { cn } from "@/lib/utils";

const STATUSES = [
  { value: "none", label: "À pointer" },
  { value: "cleared", label: "Pointées" },
  { value: "reconciled", label: "Rapprochées" },
];

const KINDS = [
  { value: "all", label: "Tout" },
  { value: "expense", label: "Dépenses" },
  { value: "income", label: "Revenus" },
] as const;

const control =
  "h-8 rounded-lg border border-input bg-card px-2.5 text-[13px] outline-none focus-visible:ring-2 focus-visible:ring-ring";

/**
 * Barre de filtres, sur une ligne : période, comptes, catégories, tiers,
 * sens, texte, et « Plus » (statut, montant, virements).
 */
export function FilterBar({
  value,
  onChange,
}: {
  value: FilterState;
  onChange: (f: FilterState) => void;
}) {
  const accounts = useAccounts();
  const categories = useCategories();
  const payees = usePayees();
  const set = <K extends keyof FilterState>(key: K, v: FilterState[K]) =>
    onChange({ ...value, [key]: v });

  // Le texte est appliqué après une courte pause de frappe.
  const [text, setText] = useState(value.text);
  useEffect(() => {
    const timer = window.setTimeout(() => {
      if (text !== value.text) onChange({ ...value, text });
    }, 250);
    return () => window.clearTimeout(timer);
  });

  const more =
    value.statuses.length +
    (value.minAmount.trim() || value.maxAmount.trim() ? 1 : 0) +
    (value.includeTransfers ? 1 : 0) +
    (value.flagged ? 1 : 0);
  const count = activeCount(value);

  return (
    <div className="flex flex-col gap-3">
      <div className="flex flex-wrap items-center gap-2">
        <select
          aria-label="Période"
          value={value.period}
          onChange={(e) => set("period", e.target.value as Period)}
          className={cn(control, "font-medium")}
        >
          {PERIODS.map((p) => (
            <option key={p.value} value={p.value}>
              {p.label}
            </option>
          ))}
        </select>
        {value.period === "custom" && (
          <span className="flex items-center gap-1.5 text-[13px] text-muted-foreground">
            du
            <input
              type="date"
              aria-label="Du"
              value={value.from}
              onChange={(e) => set("from", e.target.value)}
              className={control}
            />
            au
            <input
              type="date"
              aria-label="Au"
              value={value.to}
              onChange={(e) => set("to", e.target.value)}
              className={control}
            />
          </span>
        )}

        <MultiSelect
          label="Comptes"
          all="tous"
          placeholder="Chercher un compte…"
          options={(accounts.data ?? [])
            .filter((a) => !a.closed)
            .map((a) => ({ value: String(a.id), label: a.name }))}
          selected={value.accountIds.map(String)}
          onChange={(v) => set("accountIds", v.map(Number))}
        />
        <MultiSelect
          label="Catégories"
          all="toutes"
          placeholder="Chercher une catégorie…"
          options={[
            ...(categories.data ?? [])
              .filter((c) => !c.hidden)
              .map((c) => ({
                value: String(c.id),
                label: c.parentId !== null ? c.name : c.fullName,
                indent: c.parentId !== null,
                hint: c.parentId === null ? undefined : c.fullName.split(":")[0],
              })),
            { value: "none", label: "Sans catégorie" },
          ]}
          selected={[...value.categoryIds.map(String), ...(value.uncategorized ? ["none"] : [])]}
          onChange={(v) =>
            onChange({
              ...value,
              categoryIds: v.filter((x) => x !== "none").map(Number),
              uncategorized: v.includes("none"),
            })
          }
        />
        <MultiSelect
          label="Tiers"
          all="tous"
          placeholder="Chercher un tiers…"
          options={(payees.data ?? []).map((p) => ({ value: String(p.id), label: p.name }))}
          selected={value.payeeIds.map(String)}
          onChange={(v) => set("payeeIds", v.map(Number))}
        />

        <div
          role="radiogroup"
          aria-label="Sens"
          className="flex h-8 rounded-lg border border-input bg-card p-0.5"
        >
          {KINDS.map((k) => (
            <button
              key={k.value}
              type="button"
              role="radio"
              aria-checked={value.kind === k.value}
              onClick={() => set("kind", k.value)}
              className={cn(
                "rounded-md px-2.5 text-[13px] text-muted-foreground focus-visible:ring-2 focus-visible:ring-ring focus-visible:outline-none",
                value.kind === k.value && "bg-primary/[0.08] font-medium text-foreground",
              )}
            >
              {k.label}
            </button>
          ))}
        </div>

        <Popover>
          <PopoverTrigger
            className={cn(
              "flex h-8 items-center gap-1.5 rounded-lg border px-2.5 text-[13px] focus-visible:ring-2 focus-visible:ring-ring focus-visible:outline-none",
              more > 0
                ? "border-primary/40 bg-primary/[0.06] font-medium"
                : "border-input bg-card text-muted-foreground hover:text-foreground",
            )}
          >
            <SlidersHorizontal className="size-3.5" aria-hidden="true" />
            Plus{more > 0 && ` (${more})`}
          </PopoverTrigger>
          <PopoverContent className="flex w-72 flex-col gap-4" align="start">
            <fieldset className="flex flex-col gap-1.5">
              <legend className="mb-1 text-xs font-medium text-muted-foreground">Statut</legend>
              {STATUSES.map((s) => (
                <label key={s.value} className="flex items-center gap-2 text-sm">
                  <input
                    type="checkbox"
                    checked={value.statuses.includes(s.value)}
                    onChange={(e) =>
                      set(
                        "statuses",
                        e.target.checked
                          ? [...value.statuses, s.value]
                          : value.statuses.filter((x) => x !== s.value),
                      )
                    }
                    className="size-4 accent-primary"
                  />
                  {s.label}
                </label>
              ))}
            </fieldset>
            <fieldset className="flex flex-col gap-1.5">
              <legend className="mb-1 text-xs font-medium text-muted-foreground">
                Montant, en euros
              </legend>
              <div className="flex items-center gap-2 text-sm text-muted-foreground">
                entre
                <Input
                  aria-label="Montant minimal"
                  inputMode="decimal"
                  placeholder="0"
                  value={value.minAmount}
                  onChange={(e) => set("minAmount", e.target.value)}
                  className="h-8 text-right tabular"
                />
                et
                <Input
                  aria-label="Montant maximal"
                  inputMode="decimal"
                  placeholder="∞"
                  value={value.maxAmount}
                  onChange={(e) => set("maxAmount", e.target.value)}
                  className="h-8 text-right tabular"
                />
              </div>
            </fieldset>
            <label className="flex items-start gap-2 text-sm">
              <input
                type="checkbox"
                checked={value.flagged}
                onChange={(e) => set("flagged", e.target.checked)}
                className="mt-0.5 size-4 accent-primary"
              />
              <span>
                Seulement les opérations avec un drapeau
                <span className="block text-xs text-muted-foreground">
                  Pose un drapeau d'un clic droit dans les relevés.
                </span>
              </span>
            </label>
            <label className="flex items-start gap-2 text-sm">
              <input
                type="checkbox"
                checked={value.includeTransfers}
                onChange={(e) => set("includeTransfers", e.target.checked)}
                className="mt-0.5 size-4 accent-primary"
              />
              <span>
                Inclure les virements entre mes comptes
                <span className="block text-xs text-muted-foreground">
                  Ils ne sont ni des dépenses ni des revenus.
                </span>
              </span>
            </label>
          </PopoverContent>
        </Popover>

        <label className="flex h-8 min-w-48 flex-1 items-center gap-2 rounded-lg border border-input bg-card px-2.5 focus-within:ring-2 focus-within:ring-ring">
          <Search className="size-3.5 text-muted-foreground" aria-hidden="true" />
          <span className="sr-only">Texte</span>
          <input
            value={text}
            onChange={(e) => setText(e.target.value)}
            placeholder="Tiers, description, libellé…"
            className="min-w-0 flex-1 bg-transparent text-[13px] outline-none placeholder:text-muted-foreground"
          />
        </label>

        {count > 0 && (
          <Button
            variant="outline"
            size="sm"
            onClick={() => {
              setText("");
              onChange({ ...EMPTY_FILTER, period: value.period, from: value.from, to: value.to });
            }}
          >
            <X />
            Effacer
          </Button>
        )}
      </div>
    </div>
  );
}
