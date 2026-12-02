import { AlertTriangle, Plus } from "lucide-react";
import { useState } from "react";
import { Button } from "@/components/ui/button";
import { actionParts, conditionParts } from "@/features/regles/describe";
import { RuleDialog } from "@/features/regles/rule-dialog";
import { Feedback, ManagerHeader, RowMenu, SearchField } from "@/features/referentiels/shared";
import { useRules, useWalletMutation } from "@/features/wallet/queries";
import { commands, type RuleAdmin_Serialize as RuleAdmin } from "@/lib/bindings";
import { cn } from "@/lib/utils";

/**
 * Règles d'affectation : elles donnent un tiers, une catégorie ou un moyen de
 * paiement aux opérations dont le libellé contient un texte, ou en font un
 * virement vers un autre compte. Elles sont
 * essayées dans l'ordre de la liste ; la première qui correspond s'applique.
 */
export function RulesManager() {
  const rules = useRules();
  const [query, setQuery] = useState("");
  const [editing, setEditing] = useState<RuleAdmin | "new" | null>(null);
  const [notice, setNotice] = useState<string | null>(null);

  const reorder = useWalletMutation((ids: number[]) => commands.reorderRules(ids));
  const remove = useWalletMutation((id: number) => commands.deleteRule(id));
  const error = reorder.error ?? remove.error;

  const all = rules.data ?? [];
  const q = query.trim().toLowerCase();
  const matches = (r: RuleAdmin) =>
    !q || [r.pattern, r.payee, r.category, r.notes].some((v) => v?.toLowerCase().includes(q));

  const move = (r: RuleAdmin, to: "up" | "down" | "top" | "bottom") => {
    const ids = all.map((x) => x.id).filter((id) => id !== r.id);
    const i = all.findIndex((x) => x.id === r.id);
    const at = { up: i - 1, down: i + 1, top: 0, bottom: ids.length }[to];
    ids.splice(Math.max(0, Math.min(at, ids.length)), 0, r.id);
    reorder.mutate(ids, { onSuccess: () => setNotice(null) });
  };

  return (
    <section className="flex flex-col gap-5" aria-label="Règles">
      <ManagerHeader
        title="Règles"
        description="Une règle donne un tiers, une catégorie ou un moyen de paiement aux opérations dont le libellé contient un texte, ou en fait un virement vers un autre compte, à l'import des relevés. La première règle de la liste qui correspond s'applique : mets les plus précises en haut."
      >
        <SearchField value={query} onChange={setQuery} placeholder="Chercher une règle" />
        <Button size="sm" onClick={() => setEditing("new")}>
          <Plus />
          Nouvelle règle
        </Button>
      </ManagerHeader>
      <Feedback error={error} notice={notice} />

      <ol className="overflow-hidden rounded-xl border border-border bg-card">
        {all.map((r, i) => {
          if (!matches(r)) return null;
          const parts = actionParts(r);
          return (
            <li
              key={r.id}
              onDoubleClick={() => setEditing(r)}
              className="group grid min-h-14 grid-cols-[2rem_minmax(0,1fr)_2rem] items-center gap-3 border-b border-border/50 px-4 py-2 last:border-0"
            >
              <span className="text-xs text-muted-foreground tabular">{i + 1}</span>
              <button
                type="button"
                onClick={() => setEditing(r)}
                className="flex min-w-0 flex-col items-start gap-0.5 text-left"
              >
                <span className="flex max-w-full items-center gap-2 text-[13.5px] font-medium">
                  <span className="truncate">
                    {conditionParts(r).before} «{" "}
                    <span className={cn(r.isRegex && "font-mono text-[12.5px]")}>{r.pattern}</span>{" "}
                    » {conditionParts(r).after}
                  </span>
                  {!r.valid && (
                    <span className="flex shrink-0 items-center gap-1 text-xs font-normal text-expense">
                      <AlertTriangle className="size-3.5" aria-hidden="true" />
                      invalide, ignorée
                    </span>
                  )}
                </span>
                <span className="flex max-w-full flex-wrap gap-x-3 text-xs text-muted-foreground">
                  {parts.length === 0
                    ? "Ne fait rien"
                    : parts.map((p) => (
                        <span key={p.label}>
                          {p.label} <span className="text-foreground">{p.value}</span>{" "}
                          {p.mode && <span>({p.mode})</span>}
                        </span>
                      ))}
                </span>
              </button>
              <RowMenu
                label={`la règle ${i + 1}`}
                actions={[
                  { label: "Modifier…", onSelect: () => setEditing(r) },
                  {
                    label: "Tout en haut",
                    separated: true,
                    disabled: i === 0,
                    onSelect: () => move(r, "top"),
                  },
                  { label: "Monter", disabled: i === 0, onSelect: () => move(r, "up") },
                  {
                    label: "Descendre",
                    disabled: i === all.length - 1,
                    onSelect: () => move(r, "down"),
                  },
                  {
                    label: "Tout en bas",
                    disabled: i === all.length - 1,
                    onSelect: () => move(r, "bottom"),
                  },
                  {
                    label: "Supprimer",
                    destructive: true,
                    separated: true,
                    onSelect: () =>
                      remove.mutate(r.id, {
                        onSuccess: () =>
                          setNotice(
                            `Règle « ${r.pattern} » supprimée. Les opérations déjà catégorisées ne changent pas.`,
                          ),
                      }),
                  },
                ]}
              />
            </li>
          );
        })}
        {all.length === 0 && !rules.isPending && (
          <li className="px-4 py-8 text-sm text-muted-foreground">
            Aucune règle. Crée-en une ici, ou depuis une opération du registre : clic droit, « Créer
            une règle ».
          </li>
        )}
        {all.length > 0 && !all.some(matches) && (
          <li className="px-4 py-8 text-sm text-muted-foreground">Aucune règle ne correspond.</li>
        )}
      </ol>

      {editing && (
        <RuleDialog
          rule={editing === "new" ? undefined : editing}
          onClose={() => setEditing(null)}
          onSaved={setNotice}
        />
      )}
    </section>
  );
}
