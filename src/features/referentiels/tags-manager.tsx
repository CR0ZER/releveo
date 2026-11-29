import { Plus } from "lucide-react";
import { useState } from "react";
import { Button } from "@/components/ui/button";
import { Input } from "@/components/ui/input";
import {
  Feedback,
  InlineName,
  ManagerHeader,
  MergeDialog,
  RowMenu,
} from "@/features/referentiels/shared";
import { usageLabel } from "@/features/referentiels/usage";
import { useTagsAdmin, useWalletMutation } from "@/features/wallet/queries";
import { commands, type TagAdmin } from "@/lib/bindings";

/** Gestion des tags : un second axe de classement (vacances, travaux…). */
/** Un tag est un seul mot : les espaces deviennent des tirets. */
const tagName = (name: string) => name.trim().replace(/\s+/g, "-");

export function TagsManager() {
  const tags = useTagsAdmin();
  const [newName, setNewName] = useState("");
  const [renaming, setRenaming] = useState<number | null>(null);
  const [merging, setMerging] = useState<TagAdmin | null>(null);
  const [notice, setNotice] = useState<string | null>(null);

  const create = useWalletMutation((name: string) => commands.createTag(name));
  const rename = useWalletMutation((a: { id: number; name: string }) =>
    commands.renameTag(a.id, a.name),
  );
  const merge = useWalletMutation((a: { from: number; into: number }) =>
    commands.mergeTags(a.from, a.into),
  );
  const remove = useWalletMutation((id: number) => commands.deleteTag(id));
  const error = create.error ?? rename.error ?? remove.error;
  const all = tags.data ?? [];

  const done = (message: string) => ({
    onSuccess: () => {
      setNotice(message);
      setRenaming(null);
    },
  });

  return (
    <section className="flex flex-col gap-5" aria-label="Tags">
      <ManagerHeader
        title="Tags"
        description="Un tag regroupe des opérations de catégories différentes : un voyage, des travaux, un projet. Un tag est un seul mot ; utilise un tiret pour en relier plusieurs (été-2026)."
      />
      <form
        className="flex items-center gap-2"
        onSubmit={(e) => {
          e.preventDefault();
          if (!newName.trim()) return;
          create.mutate(tagName(newName), done(`Tag « ${tagName(newName)} » ajouté.`));
          setNewName("");
        }}
      >
        <Input
          aria-label="Nom du nouveau tag"
          placeholder="Nouveau tag"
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
        {all.map((t) => (
          <li
            key={t.id}
            className="group flex min-h-11 items-center gap-3 border-b border-border/50 px-4 text-[13.5px] last:border-0"
          >
            {renaming === t.id ? (
              <InlineName
                initial={t.name}
                label={`Nouveau nom de ${t.name}`}
                onCancel={() => setRenaming(null)}
                onSubmit={(name) =>
                  rename.mutate(
                    { id: t.id, name: tagName(name) },
                    done(`Tag renommé en « ${tagName(name)} ».`),
                  )
                }
              />
            ) : (
              <button
                type="button"
                onDoubleClick={() => setRenaming(t.id)}
                className="min-w-0 flex-1 truncate text-left font-medium"
              >
                #{t.name}
              </button>
            )}
            <span className="w-32 text-right text-xs text-muted-foreground tabular">
              {usageLabel(t.usage)}
            </span>
            <RowMenu
              label={t.name}
              actions={[
                { label: "Renommer", onSelect: () => setRenaming(t.id) },
                { label: "Fusionner dans…", onSelect: () => setMerging(t) },
                {
                  label: t.usage > 0 ? `Supprimer (retiré de ${usageLabel(t.usage)})` : "Supprimer",
                  destructive: true,
                  separated: true,
                  onSelect: () => remove.mutate(t.id, done(`Tag « ${t.name} » supprimé.`)),
                },
              ]}
            />
          </li>
        ))}
        {all.length === 0 && (
          <li className="px-4 py-8 text-sm text-muted-foreground">
            Aucun tag pour l'instant. Ajoute-en un ci-dessus.
          </li>
        )}
      </ul>

      {merging && (
        <MergeDialog
          what="tag"
          source={merging.name}
          candidates={all
            .filter((t) => t.id !== merging.id)
            .map((t) => ({ id: t.id, label: t.name, hint: usageLabel(t.usage) }))}
          pending={merge.isPending}
          error={merge.error}
          onClose={() => setMerging(null)}
          onMerge={(into) =>
            merge.mutate(
              { from: merging.id, into },
              {
                onSuccess: () => {
                  setNotice(
                    `« ${merging.name} » a été fusionné dans « ${all.find((t) => t.id === into)?.name} ».`,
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
