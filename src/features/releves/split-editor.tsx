import { Plus, X } from "lucide-react";
import { Amount } from "@/components/money/amount";
import { Button } from "@/components/ui/button";
import { Input } from "@/components/ui/input";
import { CategoryPicker } from "@/features/releves/category-picker";
import { useCategories } from "@/features/wallet/queries";
import { parseMoneyInput } from "@/lib/format";
import { type SplitDraft, splitRemainder } from "@/features/releves/split-draft";
import { cn } from "@/lib/utils";

/**
 * Lignes d'une opération ventilée : une catégorie, un montant et une
 * description par ligne. La somme doit faire le montant de l'opération.
 */
export function SplitEditor({
  splits,
  total,
  income,
  onChange,
  onStop,
}: {
  splits: SplitDraft[];
  /** Montant de l'opération, sans signe, en centimes. */
  total: number;
  income: boolean;
  onChange: (splits: SplitDraft[]) => void;
  onStop: () => void;
}) {
  const categories = useCategories();
  const nameOf = (id: number | null) => categories.data?.find((c) => c.id === id)?.fullName ?? null;
  const set = (i: number, patch: Partial<SplitDraft>) =>
    onChange(splits.map((s, j) => (j === i ? { ...s, ...patch } : s)));
  const rest = splitRemainder(total, splits);

  return (
    <div className="flex flex-col gap-2 rounded-xl border border-border p-3">
      <div className="flex items-center justify-between">
        <span className="text-sm font-medium">Ventilation</span>
        <button
          type="button"
          onClick={onStop}
          className="text-xs text-muted-foreground underline-offset-2 hover:text-foreground hover:underline"
        >
          Ne plus ventiler
        </button>
      </div>
      <ul className="flex flex-col gap-2">
        {splits.map((s, i) => {
          const name = nameOf(s.categoryId);
          return (
            <li key={i} className="grid grid-cols-[minmax(0,1fr)_7rem_minmax(0,1fr)_2rem] gap-2">
              <CategoryPicker
                value={name}
                income={income}
                onSelect={(id) => set(i, { categoryId: id })}
                triggerClassName="h-9 w-full justify-between rounded-md border border-input px-2.5 text-sm"
              >
                <span className={cn("truncate", !name && "text-muted-foreground")}>
                  {name?.replace(":", " / ") ?? "Catégorie…"}
                </span>
              </CategoryPicker>
              <Input
                aria-label={`Montant de la ligne ${i + 1}`}
                inputMode="decimal"
                autoComplete="off"
                placeholder="0,00"
                value={s.amount}
                onChange={(e) => set(i, { amount: e.target.value })}
                aria-invalid={s.amount.trim() !== "" && parseMoneyInput(s.amount) === null}
                className="text-right tabular"
              />
              <Input
                aria-label={`Description de la ligne ${i + 1}`}
                autoComplete="off"
                placeholder="Description"
                value={s.memo}
                onChange={(e) => set(i, { memo: e.target.value })}
              />
              <Button
                type="button"
                variant="ghost"
                size="icon"
                aria-label={`Retirer la ligne ${i + 1}`}
                disabled={splits.length <= 2}
                onClick={() => onChange(splits.filter((_, j) => j !== i))}
                className="size-9"
              >
                <X />
              </Button>
            </li>
          );
        })}
      </ul>
      <div className="flex items-center justify-between gap-3">
        <Button
          type="button"
          variant="outline"
          size="sm"
          onClick={() =>
            onChange([
              ...splits,
              {
                categoryId: null,
                amount: rest > 0 ? (rest / 100).toFixed(2).replace(".", ",") : "",
                memo: "",
              },
            ])
          }
        >
          <Plus />
          Ajouter une ligne
        </Button>
        <span className={cn("text-sm", rest === 0 ? "text-muted-foreground" : "text-expense")}>
          {rest === 0 ? (
            "Tout est réparti"
          ) : (
            <>
              {rest > 0 ? "Reste à répartir" : "Trop réparti"}{" "}
              <Amount cents={Math.abs(rest)} className="font-medium" />
            </>
          )}
        </span>
      </div>
    </div>
  );
}
