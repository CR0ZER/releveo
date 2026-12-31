import { EyeOff, Plus } from "lucide-react";
import { useMemo, useState } from "react";
import { Button } from "@/components/ui/button";
import { Input } from "@/components/ui/input";
import {
  Feedback,
  InlineName,
  ManagerHeader,
  MergeDialog,
  RowMenu,
  SearchField,
} from "@/features/referentiels/shared";
import { usageLabel } from "@/features/referentiels/usage";
import { useCategoriesAdmin, useWalletMutation } from "@/features/wallet/queries";
import { type CategoryAdmin_Serialize as CategoryAdmin, commands } from "@/lib/bindings";
import { cn } from "@/lib/utils";

const selectClass =
  "h-8 rounded-md border border-input bg-transparent px-2 text-sm outline-none focus-visible:ring-2 focus-visible:ring-ring";

function NewCategory({
  parents,
  onCreate,
  pending,
}: {
  parents: CategoryAdmin[];
  onCreate: (name: string, parentId: number | null, kind: string) => void;
  pending: boolean;
}) {
  const [name, setName] = useState("");
  const [parent, setParent] = useState("");
  const [kind, setKind] = useState("expense");
  return (
    <form
      className="flex flex-wrap items-center gap-2 rounded-xl border border-dashed border-border px-4 py-3"
      onSubmit={(e) => {
        e.preventDefault();
        if (!name.trim()) return;
        onCreate(name, parent ? Number(parent) : null, kind);
        setName("");
      }}
    >
      <Input
        aria-label="Nom de la nouvelle catégorie"
        placeholder="Nouvelle catégorie"
        value={name}
        onChange={(e) => setName(e.target.value)}
        className="h-8 w-56"
      />
      <select
        aria-label="Catégorie parente"
        value={parent}
        onChange={(e) => setParent(e.target.value)}
        className={selectClass}
      >
        <option value="">Catégorie principale</option>
        {parents.map((p) => (
          <option key={p.id} value={p.id}>
            {/^[aeiouyhéèêàâîôû]/i.test(p.name)
              ? `Sous-catégorie d’${p.name}`
              : `Sous-catégorie de ${p.name}`}
          </option>
        ))}
      </select>
      {!parent && (
        <select
          aria-label="Sens"
          value={kind}
          onChange={(e) => setKind(e.target.value)}
          className={selectClass}
        >
          <option value="expense">Dépense</option>
          <option value="income">Revenu</option>
        </select>
      )}
      <Button size="sm" type="submit" disabled={pending || !name.trim()}>
        <Plus />
        Ajouter
      </Button>
    </form>
  );
}

/** Gestion des catégories (deux niveaux). */
export function CategoriesManager() {
  const categories = useCategoriesAdmin();
  const [query, setQuery] = useState("");
  const [renaming, setRenaming] = useState<number | null>(null);
  const [merging, setMerging] = useState<CategoryAdmin | null>(null);
  const [notice, setNotice] = useState<string | null>(null);

  const create = useWalletMutation((a: { name: string; parentId: number | null; kind: string }) =>
    commands.createCategory(a.name, a.parentId, a.kind),
  );
  const update = useWalletMutation(
    (a: { c: CategoryAdmin; name?: string; hidden?: boolean; kind?: string }) =>
      commands.updateCategory(
        a.c.id,
        a.name ?? a.c.name,
        a.hidden ?? a.c.hidden,
        a.kind ?? a.c.kind,
      ),
  );
  const merge = useWalletMutation((a: { from: number; into: number }) =>
    commands.mergeCategories(a.from, a.into),
  );
  const remove = useWalletMutation((id: number) => commands.deleteCategory(id));
  const addDefaults = useWalletMutation(() => commands.addDefaultCategories());
  const error = addDefaults.error ?? create.error ?? update.error ?? remove.error;

  const all = useMemo(() => categories.data ?? [], [categories.data]);
  const parents = all.filter((c) => c.parentId === null);
  const q = query.trim().toLowerCase();
  const tree = parents
    .map((p) => ({
      parent: p,
      children: all.filter((c) => c.parentId === p.id),
    }))
    .map(({ parent, children }) => {
      if (!q) return { parent, children, show: true };
      const kids = children.filter((c) => c.name.toLowerCase().includes(q));
      return {
        parent,
        children: parent.name.toLowerCase().includes(q) ? children : kids,
        show: parent.name.toLowerCase().includes(q) || kids.length > 0,
      };
    })
    .filter((g) => g.show);

  const done = (message: string) => ({
    onSuccess: () => {
      setNotice(message);
      setRenaming(null);
    },
  });

  const row = (c: CategoryAdmin, child: boolean) => {
    const total = c.usage + c.otherUsage;
    return (
      <li
        key={c.id}
        className={cn(
          "group flex min-h-11 items-center gap-3 border-b border-border/50 pr-3 text-[13.5px] last:border-0",
          child ? "pl-10" : "pl-4",
          c.hidden && "text-muted-foreground",
        )}
      >
        {renaming === c.id ? (
          <InlineName
            initial={c.name}
            label={`Nouveau nom de ${c.fullName}`}
            onCancel={() => setRenaming(null)}
            onSubmit={(name) =>
              update.mutate({ c, name }, done(`Catégorie renommée en « ${name} ».`))
            }
          />
        ) : (
          <button
            type="button"
            onDoubleClick={() => setRenaming(c.id)}
            className={cn("min-w-0 flex-1 truncate text-left", !child && "font-semibold")}
          >
            {c.name}
          </button>
        )}
        {c.hidden && (
          <span className="flex items-center gap-1 text-xs text-muted-foreground">
            <EyeOff className="size-3.5" aria-hidden="true" />
            masquée
          </span>
        )}
        {!child && (
          <span
            className={cn("text-xs", c.kind === "income" ? "text-income" : "text-muted-foreground")}
          >
            {c.kind === "income" ? "Revenu" : "Dépense"}
          </span>
        )}
        <span className="w-32 text-right text-xs text-muted-foreground tabular">
          {usageLabel(c.usage)}
        </span>
        <RowMenu
          label={c.fullName}
          actions={[
            { label: "Renommer", onSelect: () => setRenaming(c.id) },
            ...(!child
              ? [
                  {
                    label: c.kind === "income" ? "Passer en dépense" : "Passer en revenu",
                    onSelect: () =>
                      update.mutate(
                        { c, kind: c.kind === "income" ? "expense" : "income" },
                        done(
                          `« ${c.name} » est maintenant une catégorie de ${c.kind === "income" ? "dépense" : "revenu"}.`,
                        ),
                      ),
                  },
                ]
              : []),
            {
              label: c.hidden ? "Afficher dans les listes" : "Masquer des listes",
              onSelect: () =>
                update.mutate(
                  { c, hidden: !c.hidden },
                  done(
                    c.hidden
                      ? `« ${c.name} » est de nouveau proposée.`
                      : `« ${c.name} » n'est plus proposée.`,
                  ),
                ),
            },
            { label: "Fusionner dans…", onSelect: () => setMerging(c) },
            {
              label:
                c.children > 0
                  ? "Supprimer (a des sous-catégories)"
                  : total > 0
                    ? "Supprimer (utilisée : fusionne-la)"
                    : "Supprimer",
              destructive: true,
              separated: true,
              disabled: total > 0 || c.children > 0,
              onSelect: () => remove.mutate(c.id, done(`Catégorie « ${c.name} » supprimée.`)),
            },
          ]}
        />
      </li>
    );
  };

  return (
    <section className="flex flex-col gap-5" aria-label="Catégories">
      <ManagerHeader
        title="Catégories"
        description="Double-clique sur un nom pour le renommer. Une catégorie utilisée ne se supprime pas : fusionne-la dans une autre. Masquer la retire des listes sans toucher à l'historique."
      >
        <SearchField value={query} onChange={setQuery} placeholder="Chercher une catégorie" />
      </ManagerHeader>
      <NewCategory
        parents={parents}
        pending={create.isPending}
        onCreate={(name, parentId, kind) =>
          create.mutate({ name, parentId, kind }, done(`Catégorie « ${name.trim()} » ajoutée.`))
        }
      />
      <Feedback error={error} notice={notice} />
      <ul className="overflow-hidden rounded-xl border border-border bg-card">
        {tree.map(({ parent, children }) => [
          row(parent, false),
          ...children.map((c) => row(c, true)),
        ])}
        {all.length === 0 && !categories.isPending && (
          <li className="flex flex-col items-start gap-3 px-4 py-8 text-sm">
            <p className="text-muted-foreground">
              Aucune catégorie pour l'instant. Pars d'une liste toute prête (alimentation, logement,
              santé, revenus…), que tu pourras renommer, masquer ou supprimer.
            </p>
            <Button
              size="sm"
              disabled={addDefaults.isPending}
              onClick={() =>
                addDefaults.mutate(undefined, {
                  onSuccess: (r) => setNotice(`${r.added} catégories ajoutées.`),
                })
              }
            >
              <Plus />
              Ajouter les catégories courantes
            </Button>
          </li>
        )}
        {tree.length === 0 && all.length > 0 && (
          <li className="px-4 py-8 text-sm text-muted-foreground">
            Aucune catégorie ne correspond.
          </li>
        )}
      </ul>

      {merging && (
        <MergeDialog
          what="catégorie"
          source={merging.fullName.replace(":", " / ")}
          candidates={all
            .filter(
              (c) =>
                c.id !== merging.id &&
                c.parentId !== merging.id &&
                // Une catégorie avec sous-catégories ne va que dans une principale.
                (merging.children === 0 || c.parentId === null),
            )
            .map((c) => ({
              id: c.id,
              label: c.fullName.replace(":", " / "),
              hint: usageLabel(c.usage),
            }))}
          pending={merge.isPending}
          error={merge.error}
          onClose={() => setMerging(null)}
          onMerge={(into) =>
            merge.mutate(
              { from: merging.id, into },
              {
                onSuccess: () => {
                  setNotice(
                    `« ${merging.name} » a été fusionnée dans « ${all.find((c) => c.id === into)?.name} ».`,
                  );
                  setMerging(null);
                },
              },
            )
          }
        />
      )}
    </section>
  );
}
