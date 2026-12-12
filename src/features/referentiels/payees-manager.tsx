import { EyeOff, Plus } from "lucide-react";
import { useMemo, useState } from "react";
import { Button } from "@/components/ui/button";
import { Input } from "@/components/ui/input";
import { CategoryPicker } from "@/features/releves/category-picker";
import { paymentsFor } from "@/features/reglages/preferences";
import {
  Feedback,
  InlineName,
  ManagerHeader,
  MergeDialog,
  RowMenu,
  SearchField,
} from "@/features/referentiels/shared";
import { usageLabel } from "@/features/referentiels/usage";
import { useCategories, usePayees, useWalletMutation } from "@/features/wallet/queries";
import { commands, type PayeeOption_Serialize as Payee } from "@/lib/bindings";
import { cn } from "@/lib/utils";

/** Gestion des tiers : nom, catégorie et paiement par défaut, doublons. */
export function PayeesManager() {
  const payees = usePayees();
  const categories = useCategories();
  const [query, setQuery] = useState("");
  const [newName, setNewName] = useState("");
  const [renaming, setRenaming] = useState<number | null>(null);
  const [merging, setMerging] = useState<Payee | null>(null);
  const [notice, setNotice] = useState<string | null>(null);

  const create = useWalletMutation((name: string) => commands.createPayee(name));
  const update = useWalletMutation(
    (a: {
      p: Payee;
      name?: string;
      hidden?: boolean;
      categoryId?: number | null;
      payment?: string | null;
    }) =>
      commands.updatePayee(a.p.id, {
        name: a.name ?? a.p.name,
        hidden: a.hidden ?? a.p.hidden,
        defaultCategoryId: a.categoryId !== undefined ? a.categoryId : a.p.defaultCategoryId,
        defaultPayment: a.payment !== undefined ? a.payment : a.p.defaultPayment,
      }),
  );
  const merge = useWalletMutation((a: { from: number; into: number }) =>
    commands.mergePayees(a.from, a.into),
  );
  const purge = useWalletMutation((ids: number[]) => commands.deleteUnusedPayees(ids));
  const error = create.error ?? update.error ?? purge.error;

  const all = useMemo(() => payees.data ?? [], [payees.data]);
  const unused = all.filter((p) => p.usage === 0);
  const q = query.trim().toLowerCase();
  const visible = all
    .filter((p) => !q || p.name.toLowerCase().includes(q))
    .sort((a, b) => a.name.localeCompare(b.name, "fr", { sensitivity: "base" }));
  const categoryName = (id: number | null) =>
    categories.data?.find((c) => c.id === id)?.fullName ?? null;

  const done = (message: string) => ({
    onSuccess: () => {
      setNotice(message);
      setRenaming(null);
    },
  });

  return (
    <section className="flex flex-col gap-5" aria-label="Tiers">
      <ManagerHeader
        title="Tiers"
        description="La catégorie et le paiement par défaut se remplissent tout seuls quand tu saisis ce tiers. Fusionne les doublons (« AMAZON EU » et « Amazon ») pour regrouper leur historique."
      >
        <SearchField value={query} onChange={setQuery} placeholder="Chercher un tiers" />
        {unused.length > 0 && (
          <Button
            size="sm"
            variant="outline"
            disabled={purge.isPending}
            onClick={() =>
              purge.mutate(
                unused.map((p) => p.id),
                {
                  onSuccess: (n) =>
                    setNotice(
                      `${n} tiers inutilisé${n > 1 ? "s" : ""} supprimé${n > 1 ? "s" : ""}.`,
                    ),
                },
              )
            }
          >
            Supprimer les {unused.length} tiers inutilisés
          </Button>
        )}
      </ManagerHeader>

      <form
        className="flex items-center gap-2"
        onSubmit={(e) => {
          e.preventDefault();
          if (!newName.trim()) return;
          create.mutate(newName, done(`Tiers « ${newName.trim()} » ajouté.`));
          setNewName("");
        }}
      >
        <Input
          aria-label="Nom du nouveau tiers"
          placeholder="Nouveau tiers"
          value={newName}
          onChange={(e) => setNewName(e.target.value)}
          className="h-8 w-56"
        />
        <Button size="sm" type="submit" disabled={create.isPending || !newName.trim()}>
          <Plus />
          Ajouter
        </Button>
      </form>
      <Feedback error={error} notice={notice} />

      <ul className="overflow-hidden rounded-xl border border-border bg-card">
        <li className="grid grid-cols-[minmax(0,1fr)_14rem_11rem_8rem_2rem] gap-3 border-b border-border px-4 py-2 text-xs text-muted-foreground">
          <span>Tiers</span>
          <span>Catégorie par défaut</span>
          <span>Paiement par défaut</span>
          <span className="text-right">Utilisation</span>
          <span />
        </li>
        {visible.map((p) => (
          <li
            key={p.id}
            className={cn(
              "group grid min-h-11 grid-cols-[minmax(0,1fr)_14rem_11rem_8rem_2rem] items-center gap-3 border-b border-border/50 px-4 text-[13.5px] last:border-0",
              p.hidden && "text-muted-foreground",
            )}
          >
            {renaming === p.id ? (
              <InlineName
                initial={p.name}
                label={`Nouveau nom de ${p.name}`}
                onCancel={() => setRenaming(null)}
                onSubmit={(name) =>
                  update.mutate({ p, name }, done(`Tiers renommé en « ${name} ».`))
                }
              />
            ) : (
              <button
                type="button"
                onDoubleClick={() => setRenaming(p.id)}
                className="flex min-w-0 items-center gap-2 text-left font-medium"
              >
                <span className="truncate">{p.name}</span>
                {p.hidden && <EyeOff className="size-3.5 shrink-0" aria-label="masqué" />}
              </button>
            )}
            <CategoryPicker
              value={categoryName(p.defaultCategoryId)}
              income={false}
              onSelect={(id) =>
                update.mutate(
                  { p, categoryId: id },
                  done(`Catégorie par défaut de « ${p.name} » mise à jour.`),
                )
              }
              triggerClassName="-ml-1 px-1 py-0.5 hover:bg-foreground/[0.05]"
            >
              <span
                className={cn(
                  "truncate text-muted-foreground",
                  !p.defaultCategoryId && "text-muted-foreground/60",
                )}
              >
                {categoryName(p.defaultCategoryId)?.replace(":", " / ") ?? "Aucune"}
              </span>
            </CategoryPicker>
            <select
              aria-label={`Paiement par défaut de ${p.name}`}
              value={p.defaultPayment ?? ""}
              onChange={(e) =>
                update.mutate(
                  { p, payment: e.target.value || null },
                  done(`Paiement par défaut de « ${p.name} » mis à jour.`),
                )
              }
              className="h-8 rounded-md border border-transparent bg-transparent px-1 text-sm text-muted-foreground hover:border-input focus-visible:ring-2 focus-visible:ring-ring focus-visible:outline-none"
            >
              <option value="">Aucun</option>
              {paymentsFor(p.defaultPayment)
                .filter((m) => m.value !== "none")
                .map((m) => (
                  <option key={m.value} value={m.value}>
                    {m.label}
                  </option>
                ))}
            </select>
            <span className="text-right text-xs text-muted-foreground tabular">
              {usageLabel(p.usage)}
            </span>
            <RowMenu
              label={p.name}
              actions={[
                { label: "Renommer", onSelect: () => setRenaming(p.id) },
                {
                  label: p.hidden ? "Proposer à la saisie" : "Ne plus proposer à la saisie",
                  onSelect: () =>
                    update.mutate({ p, hidden: !p.hidden }, done(`« ${p.name} » mis à jour.`)),
                },
                { label: "Fusionner dans…", onSelect: () => setMerging(p) },
                {
                  label: p.usage > 0 ? "Supprimer (utilisé : fusionne-le)" : "Supprimer",
                  destructive: true,
                  separated: true,
                  disabled: p.usage > 0,
                  onSelect: () =>
                    purge.mutate([p.id], {
                      onSuccess: () => setNotice(`Tiers « ${p.name} » supprimé.`),
                    }),
                },
              ]}
            />
          </li>
        ))}
        {visible.length === 0 && (
          <li className="px-4 py-8 text-sm text-muted-foreground">Aucun tiers ne correspond.</li>
        )}
      </ul>

      {merging && (
        <MergeDialog
          what="tiers"
          source={merging.name}
          candidates={all
            .filter((p) => p.id !== merging.id)
            .map((p) => ({ id: p.id, label: p.name, hint: usageLabel(p.usage) }))}
          pending={merge.isPending}
          error={merge.error}
          onClose={() => setMerging(null)}
          onMerge={(into) =>
            merge.mutate(
              { from: merging.id, into },
              {
                onSuccess: () => {
                  setNotice(
                    `« ${merging.name} » a été fusionné dans « ${all.find((p) => p.id === into)?.name} ».`,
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
