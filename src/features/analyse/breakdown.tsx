import { Button } from "@/components/ui/button";
import { ChevronRight } from "lucide-react";
import { useState } from "react";
import { Amount } from "@/components/money/amount";
import type {
  Bucket_Serialize as Bucket,
  FilterResult_Serialize as FilterResult,
} from "@/lib/bindings";
import { type Interval, TimeColumns, type TimeSide } from "@/features/analyse/time-columns";
import { formatMoney } from "@/lib/format";
import { cn } from "@/lib/utils";

/** Nombre de lignes affichées avant « Autres ». */
const TOP = 12;

type View = "categories" | "payees" | "time";
type Side = "expense" | "income";

const INTERVALS: { value: Interval; label: string }[] = [
  { value: "week", label: "Semaine" },
  { value: "month", label: "Mois" },
  { value: "quarter", label: "Trimestre" },
  { value: "year", label: "Année" },
];

const VIEWS: { value: View; label: string }[] = [
  { value: "categories", label: "Catégories" },
  { value: "payees", label: "Tiers" },
  { value: "time", label: "Dans le temps" },
];

function Segmented<T extends string>({
  label,
  value,
  options,
  onChange,
}: {
  label: string;
  value: T;
  options: { value: T; label: string }[];
  onChange: (v: T) => void;
}) {
  return (
    <div
      role="radiogroup"
      aria-label={label}
      className="flex h-8 rounded-lg border border-input bg-card p-0.5"
    >
      {options.map((o) => (
        <button
          key={o.value}
          type="button"
          role="radio"
          aria-checked={value === o.value}
          onClick={() => onChange(o.value)}
          className={cn(
            "rounded-md px-2.5 text-[13px] text-muted-foreground focus-visible:ring-2 focus-visible:ring-ring focus-visible:outline-none",
            value === o.value && "bg-primary/[0.08] font-medium text-foreground",
          )}
        >
          {o.label}
        </button>
      ))}
    </div>
  );
}

/** Barres horizontales : nom, montant, part du total. */
function BarList({
  items,
  side,
  total,
  onPick,
  pickLabel,
}: {
  items: { key: string; name: string; cents: number; count: number; drill?: boolean }[];
  side: Side;
  total: number;
  onPick: (key: string) => void;
  pickLabel: (name: string, drill: boolean) => string;
}) {
  const max = Math.max(1, ...items.map((i) => i.cents));
  return (
    <ul className="flex flex-col gap-1">
      {items.map((i) => (
        <li key={i.key}>
          <button
            type="button"
            onClick={() => onPick(i.key)}
            aria-label={pickLabel(i.name, i.drill === true)}
            className="group flex w-full flex-col gap-1.5 rounded-lg px-2 py-1.5 text-left hover:bg-foreground/[0.03] focus-visible:ring-2 focus-visible:ring-ring focus-visible:outline-none"
          >
            <span className="flex items-baseline justify-between gap-3 text-[13.5px]">
              <span className="flex min-w-0 items-center gap-1 font-medium">
                <span className="truncate">{i.name}</span>
                {i.drill && (
                  <ChevronRight
                    className="size-3.5 shrink-0 text-muted-foreground"
                    aria-hidden="true"
                  />
                )}
                <span className="shrink-0 text-xs font-normal text-muted-foreground">
                  {i.count} op.
                </span>
              </span>
              <span className="shrink-0 tabular">
                <span data-amount>{formatMoney(i.cents)}</span>
                <span className="ml-2 inline-block w-10 text-right text-xs text-muted-foreground">
                  {total > 0 ? `${Math.round((i.cents / total) * 100)} %` : ""}
                </span>
              </span>
            </span>
            <span className="h-2 rounded-full bg-foreground/[0.06]" aria-hidden="true">
              <span
                className={cn(
                  "block h-full rounded-full",
                  side === "expense"
                    ? "bg-expense/75 group-hover:bg-expense"
                    : "bg-income/75 group-hover:bg-income",
                )}
                style={{ width: `${(i.cents / max) * 100}%` }}
              />
            </span>
          </button>
        </li>
      ))}
    </ul>
  );
}

/**
 * Répartition de ce qui est retenu par le filtre : par catégorie (avec ses
 * sous-catégories), par tiers ou par mois, côté sorties ou côté entrées. Un
 * clic resserre le filtre sur l'élément choisi.
 */
export function Breakdown({
  result,
  range,
  defaultSide,
  onCategory,
  onPayee,
  onRange,
}: {
  result: FilterResult;
  /** Période du filtre, `AAAA-MM-JJ` (`null` : sans limite). */
  range: [string | null, string | null];
  defaultSide: Side;
  onCategory: (id: number | null) => void;
  onPayee: (id: number | null) => void;
  /** Resserre la période sur ces dates (`AAAA-MM-JJ`). */
  onRange: (from: string, to: string) => void;
}) {
  const [view, setView] = useState<View>("categories");
  const [interval, setInterval] = useState<Interval>("month");
  const [cumulative, setCumulative] = useState(false);
  const [side, setSide] = useState<Side>(defaultSide);
  // Comparaison entrées / sorties : seulement dans le temps.
  const [compare, setCompare] = useState(false);
  const timeSide: TimeSide = compare ? "both" : side;
  const [parent, setParent] = useState<Bucket | null>(null);
  const total =
    view === "time" && compare
      ? result.income + result.expense
      : side === "expense"
        ? result.expense
        : result.income;

  const toItems = (buckets: Bucket[], drill: (b: Bucket) => boolean, empty: string) => {
    const kept = buckets.filter((b) => b[side] > 0);
    const shown = kept.slice(0, TOP);
    const rest = kept.slice(TOP);
    const items = shown.map((b) => ({
      key: String(b.id ?? "none"),
      name: b.name ?? empty,
      cents: b[side],
      count: b.count,
      drill: drill(b),
    }));
    if (rest.length > 0) {
      items.push({
        key: "others",
        name: `Autres (${rest.length})`,
        cents: rest.reduce((s, b) => s + b[side], 0),
        count: rest.reduce((s, b) => s + b.count, 0),
        drill: false,
      });
    }
    return items;
  };

  const hasChildren = (b: Bucket) =>
    b.id !== null && result.categories.some((c) => c.parentId === b.id);
  const categoryRows = parent
    ? result.categories.filter((c) => c.parentId === parent.id)
    : result.categories.filter((c) => c.parentId === null);

  return (
    <section
      aria-label="Répartition"
      className="flex flex-col gap-4 rounded-xl border border-border bg-card p-5"
    >
      <div className="flex flex-wrap items-center justify-between gap-3">
        <div className="flex items-center gap-3">
          <h2 className="text-[15px] font-semibold">Répartition</h2>
          <Segmented
            label="Répartir par"
            value={view}
            options={VIEWS}
            onChange={(v) => {
              setView(v);
              setParent(null);
            }}
          />
        </div>
        <div className="flex flex-wrap items-center gap-3">
          {view === "time" && (
            <>
              <Segmented
                label="Intervalle"
                value={interval}
                options={INTERVALS}
                onChange={setInterval}
              />
              <label className="flex items-center gap-1.5 text-[13px] text-muted-foreground">
                <input
                  type="checkbox"
                  checked={cumulative}
                  onChange={(e) => setCumulative(e.target.checked)}
                  className="size-3.5 accent-primary"
                />
                Cumulé
              </label>
            </>
          )}
          {view === "time" ? (
            <Segmented
              label="Sens"
              value={timeSide}
              options={[
                { value: "expense", label: "Sorties" },
                { value: "income", label: "Entrées" },
                { value: "both", label: "Comparaison" },
              ]}
              onChange={(v) => {
                setCompare(v === "both");
                if (v !== "both") setSide(v);
              }}
            />
          ) : (
            <Segmented
              label="Sens"
              value={side}
              options={[
                { value: "expense", label: "Sorties" },
                { value: "income", label: "Entrées" },
              ]}
              onChange={setSide}
            />
          )}
        </div>
      </div>

      {total === 0 ? (
        <p className="text-sm text-muted-foreground">
          {view === "time" && compare
            ? "Aucune opération"
            : side === "expense"
              ? "Aucune sortie"
              : "Aucune entrée"}{" "}
          dans ce qui est retenu.
        </p>
      ) : view === "time" ? (
        <TimeColumns
          days={result.days}
          range={range}
          side={timeSide}
          interval={interval}
          cumulative={cumulative}
          onPick={onRange}
        />
      ) : view === "payees" ? (
        <BarList
          items={toItems(result.payees, () => false, "Sans tiers")}
          side={side}
          total={total}
          onPick={(key) => key !== "others" && onPayee(key === "none" ? null : Number(key))}
          pickLabel={(name) => `Filtrer sur ${name}`}
        />
      ) : (
        <div className="flex flex-col gap-2">
          {parent && (
            <nav aria-label="Catégorie affichée" className="flex items-center gap-1 text-sm">
              <Button
                type="button"
                size="sm"
                variant="outline"
                onClick={() => setParent(null)}
                className="h-7 px-2.5 text-[12.5px]"
              >
                Toutes les catégories
              </Button>
              <ChevronRight className="size-3.5 text-muted-foreground" aria-hidden="true" />
              <span className="font-medium">{parent.name}</span>
              <span className="ml-2 text-muted-foreground">
                <Amount cents={parent[side]} />
              </span>
              <Button
                type="button"
                size="sm"
                variant="outline"
                onClick={() => onCategory(parent.id)}
                className="ml-auto h-7 px-2.5 text-[12.5px]"
              >
                Filtrer sur {parent.name}
              </Button>
            </nav>
          )}
          <BarList
            items={toItems(categoryRows, hasChildren, "Sans catégorie")}
            side={side}
            total={parent ? parent[side] : total}
            onPick={(key) => {
              if (key === "others") return;
              const bucket = categoryRows.find((b) => String(b.id ?? "none") === key);
              if (!bucket) return;
              if (!parent && hasChildren(bucket)) setParent(bucket);
              else onCategory(bucket.id);
            }}
            pickLabel={(name, drill) =>
              drill ? `Voir les sous-catégories de ${name}` : `Filtrer sur ${name}`
            }
          />
        </div>
      )}
      <p className="text-xs text-muted-foreground">
        {view === "time"
          ? "Un clic sur une colonne resserre la période sur ces dates."
          : view === "categories" && !parent
            ? "Un clic sur une catégorie montre ses sous-catégories, ou resserre le filtre."
            : "Un clic resserre le filtre sur l'élément choisi."}
      </p>
    </section>
  );
}
