import { ChevronRight } from "lucide-react";
import { useState } from "react";
import { Amount } from "@/components/money/amount";
import type {
  Bucket_Serialize as Bucket,
  FilterResult_Serialize as FilterResult,
} from "@/lib/bindings";
import { formatMoney } from "@/lib/format";
import { monthShort, monthTitle } from "@/lib/months";
import { cn } from "@/lib/utils";

/** Nombre de lignes affichées avant « Autres ». */
const TOP = 12;

type View = "categories" | "payees" | "months";
type Side = "expense" | "income";

const VIEWS: { value: View; label: string }[] = [
  { value: "categories", label: "Catégories" },
  { value: "payees", label: "Tiers" },
  { value: "months", label: "Mois" },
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
                {formatMoney(i.cents)}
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

/** Tous les mois de `from` à `to` (`AAAA-MM`), au plus 120. */
function monthSpan(from: string, to: string) {
  const out: string[] = [];
  let [y, m] = from.split("-").map(Number);
  while (out.length < 120) {
    const key = `${y}-${String(m).padStart(2, "0")}`;
    out.push(key);
    if (key >= to) break;
    m += 1;
    if (m > 12) {
      m = 1;
      y += 1;
    }
  }
  return out;
}

/** Colonnes par mois, mois vides compris, sur la période du filtre. */
function MonthColumns({
  months: found,
  range,
  side,
  onPick,
}: {
  months: FilterResult["months"];
  range: [string | null, string | null];
  side: Side;
  onPick: (month: string) => void;
}) {
  const first = range[0]?.slice(0, 7) ?? found[0]?.month;
  const last = range[1]?.slice(0, 7) ?? found.at(-1)?.month;
  const byMonth = new Map(found.map((m) => [m.month, m]));
  const months =
    first && last
      ? monthSpan(first, last).map(
          (month) => byMonth.get(month) ?? { month, income: 0, expense: 0 },
        )
      : found;
  const max = Math.max(1, ...months.map((m) => m[side]));
  return (
    <div className="flex flex-col gap-2">
      <div
        className="grid h-44 items-end gap-1.5"
        style={{ gridTemplateColumns: `repeat(${months.length}, minmax(0, 1fr))` }}
      >
        {months.map((m) => (
          <button
            key={m.month}
            type="button"
            onClick={() => onPick(m.month)}
            title={`${monthTitle(m.month)} : ${formatMoney(m[side])}`}
            aria-label={`${monthTitle(m.month)} : ${formatMoney(m[side])}`}
            disabled={m[side] === 0}
            className="group flex h-full flex-col justify-end rounded-md hover:bg-foreground/[0.04] focus-visible:ring-2 focus-visible:ring-ring focus-visible:outline-none disabled:hover:bg-transparent"
          >
            <span
              className={cn(
                "mx-auto w-full max-w-8 rounded-t-[4px]",
                side === "expense"
                  ? "bg-expense/75 group-hover:bg-expense"
                  : "bg-income/75 group-hover:bg-income",
              )}
              style={{ height: `${(m[side] / max) * 100}%`, minHeight: m[side] > 0 ? 2 : 0 }}
            />
          </button>
        ))}
      </div>
      <div
        className="grid gap-1.5 text-center text-[11px] text-muted-foreground"
        style={{ gridTemplateColumns: `repeat(${months.length}, minmax(0, 1fr))` }}
        aria-hidden="true"
      >
        {months.map((m) => (
          <span key={m.month}>{monthShort(m.month)}</span>
        ))}
      </div>
    </div>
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
  onMonth,
}: {
  result: FilterResult;
  /** Période du filtre, `AAAA-MM-JJ` (`null` : sans limite). */
  range: [string | null, string | null];
  defaultSide: Side;
  onCategory: (id: number | null) => void;
  onPayee: (id: number | null) => void;
  onMonth: (month: string) => void;
}) {
  const [view, setView] = useState<View>("categories");
  const [side, setSide] = useState<Side>(defaultSide);
  const [parent, setParent] = useState<Bucket | null>(null);
  const total = side === "expense" ? result.expense : result.income;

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
        <Segmented
          label="Sens"
          value={side}
          options={[
            { value: "expense", label: "Sorties" },
            { value: "income", label: "Entrées" },
          ]}
          onChange={setSide}
        />
      </div>

      {total === 0 ? (
        <p className="text-sm text-muted-foreground">
          {side === "expense" ? "Aucune sortie" : "Aucune entrée"} dans ce qui est retenu.
        </p>
      ) : view === "months" ? (
        <MonthColumns months={result.months} range={range} side={side} onPick={onMonth} />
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
              <button
                type="button"
                onClick={() => setParent(null)}
                className="text-muted-foreground underline-offset-2 hover:text-foreground hover:underline"
              >
                Toutes les catégories
              </button>
              <ChevronRight className="size-3.5 text-muted-foreground" aria-hidden="true" />
              <span className="font-medium">{parent.name}</span>
              <span className="ml-2 text-muted-foreground">
                <Amount cents={parent[side]} />
              </span>
              <button
                type="button"
                onClick={() => onCategory(parent.id)}
                className="ml-auto text-xs text-muted-foreground underline-offset-2 hover:text-foreground hover:underline"
              >
                Filtrer sur {parent.name}
              </button>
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
        {view === "months"
          ? "Un clic sur un mois resserre la période sur ce mois."
          : view === "categories" && !parent
            ? "Un clic sur une catégorie montre ses sous-catégories, ou resserre le filtre."
            : "Un clic resserre le filtre sur l'élément choisi."}
      </p>
    </section>
  );
}
