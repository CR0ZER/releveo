import { useId, useState } from "react";
import { Button } from "@/components/ui/button";
import {
  Dialog,
  DialogClose,
  DialogContent,
  DialogDescription,
  DialogFooter,
  DialogHeader,
  DialogTitle,
} from "@/components/ui/dialog";
import { Input } from "@/components/ui/input";
import { Label } from "@/components/ui/label";
import { ACCOUNT_KINDS } from "@/features/comptes/kinds";
import { useAccountsAdmin, useWalletMutation } from "@/features/wallet/queries";
import { type AccountAdmin_Serialize as AccountAdmin, commands } from "@/lib/bindings";
import { errorMessage } from "@/lib/errors";
import { parseMoneyInput } from "@/lib/format";

const selectClass =
  "h-9 w-full rounded-md border border-input bg-transparent px-2.5 text-sm outline-none focus-visible:ring-2 focus-visible:ring-ring";

/** Centimes → saisie (`-1234` → `-12,34`, `0` → ``). */
function toInput(cents: number | null | undefined) {
  if (!cents) return "";
  return (cents / 100).toLocaleString("fr-FR", {
    minimumFractionDigits: 2,
    maximumFractionDigits: 2,
    useGrouping: false,
  });
}

/**
 * Création ou modification d'un compte. `account` absent : création, pré-remplie
 * avec `preset`. `onSaved` reçoit l'identifiant du compte. `ownCategories` : le
 * compte est créé pour un import qui apporte ses catégories, inutile d'ajouter
 * celles de départ.
 */
export function AccountDialog({
  account,
  preset,
  ownCategories = false,
  onClose,
  onSaved,
}: {
  account?: AccountAdmin;
  preset?: { name?: string; kind?: string; initialBalance?: number | null };
  ownCategories?: boolean;
  onClose: () => void;
  onSaved?: (id: number) => void;
}) {
  const ids = useId();
  const all = useAccountsAdmin();
  const groups = [
    ...new Set((all.data ?? []).map((a) => a.groupName).filter((g): g is string => !!g)),
  ];
  const [form, setForm] = useState({
    name: account?.name ?? preset?.name ?? "",
    kind: account?.kind ?? preset?.kind ?? "checking",
    groupName: account?.groupName ?? "",
    institution: account?.institution ?? "",
    number: account?.number ?? "",
    initialBalance: toInput(account?.initialBalance ?? preset?.initialBalance),
    // Saisi en positif (« 500 »), stocké en négatif.
    overdraft: toInput(account?.overdraftLimit ? Math.abs(account.overdraftLimit) : null),
    excludeReports: account?.excludeReports ?? false,
    notes: account?.notes ?? "",
  });
  const [showErrors, setShowErrors] = useState(false);
  const set = <K extends keyof typeof form>(key: K, value: (typeof form)[K]) =>
    setForm((f) => ({ ...f, [key]: value }));

  const initial = form.initialBalance.trim() ? parseMoneyInput(form.initialBalance) : 0;
  const overdraft = form.overdraft.trim() ? parseMoneyInput(form.overdraft) : 0;
  const nameError = form.name.trim() ? null : "Donne un nom au compte.";
  const initialError = initial === null ? "Montant illisible, par exemple 1 234,56." : null;
  const overdraftError = overdraft === null ? "Montant illisible, par exemple 500." : null;

  const save = useWalletMutation(async () => {
    const input = {
      name: form.name,
      kind: form.kind,
      groupName: form.groupName,
      institution: form.institution,
      number: form.number,
      initialBalance: initial ?? 0,
      overdraftLimit: overdraft ? -Math.abs(overdraft) : null,
      excludeReports: form.excludeReports,
      notes: form.notes,
    };
    if (account) {
      await commands.updateAccount(account.id, input);
      return account.id;
    }
    return commands.createAccount(input, !ownCategories);
  });

  const submit = () => {
    setShowErrors(true);
    if (nameError || initialError || overdraftError) return;
    save.mutate(undefined, {
      onSuccess: (id) => {
        onSaved?.(id);
        onClose();
      },
    });
  };

  return (
    <Dialog open onOpenChange={(open) => !open && onClose()}>
      <DialogContent className="sm:max-w-lg">
        <DialogHeader>
          <DialogTitle>{account ? `Modifier « ${account.name} »` : "Nouveau compte"}</DialogTitle>
          <DialogDescription>
            {account
              ? "Le solde initial et le découvert changent tout de suite les soldes affichés."
              : "Le solde initial est celui du compte avant la première opération que tu saisiras."}
          </DialogDescription>
        </DialogHeader>

        <form
          className="flex flex-col gap-4"
          onSubmit={(e) => {
            e.preventDefault();
            submit();
          }}
        >
          <div className="grid grid-cols-[1fr_12rem] gap-3">
            <div className="flex flex-col gap-1.5">
              <Label htmlFor={`${ids}-nom`}>Nom</Label>
              <Input
                id={`${ids}-nom`}
                autoFocus
                autoComplete="off"
                placeholder="Compte courant"
                value={form.name}
                onChange={(e) => set("name", e.target.value)}
                aria-invalid={showErrors && nameError !== null}
              />
            </div>
            <div className="flex flex-col gap-1.5">
              <Label htmlFor={`${ids}-type`}>Type</Label>
              <select
                id={`${ids}-type`}
                value={form.kind}
                onChange={(e) => set("kind", e.target.value)}
                className={selectClass}
              >
                {ACCOUNT_KINDS.map((k) => (
                  <option key={k.value} value={k.value}>
                    {k.label}
                  </option>
                ))}
              </select>
            </div>
          </div>
          {showErrors && nameError && <p className="-mt-2 text-sm text-expense">{nameError}</p>}

          <div className="grid grid-cols-2 gap-3">
            <div className="flex flex-col gap-1.5">
              <Label htmlFor={`${ids}-banque`}>Banque</Label>
              <Input
                id={`${ids}-banque`}
                autoComplete="off"
                value={form.institution}
                onChange={(e) => set("institution", e.target.value)}
              />
            </div>
            <div className="flex flex-col gap-1.5">
              <Label htmlFor={`${ids}-groupe`}>Groupe</Label>
              <Input
                id={`${ids}-groupe`}
                autoComplete="off"
                list={`${ids}-groupes`}
                placeholder="Facultatif"
                value={form.groupName}
                onChange={(e) => set("groupName", e.target.value)}
              />
              <datalist id={`${ids}-groupes`}>
                {groups.map((g) => (
                  <option key={g} value={g} />
                ))}
              </datalist>
            </div>
          </div>

          <div className="grid grid-cols-3 gap-3">
            <div className="flex flex-col gap-1.5">
              <Label htmlFor={`${ids}-solde`}>Solde initial</Label>
              <Input
                id={`${ids}-solde`}
                inputMode="decimal"
                autoComplete="off"
                placeholder="0,00"
                value={form.initialBalance}
                onChange={(e) => set("initialBalance", e.target.value)}
                aria-invalid={showErrors && initialError !== null}
                className="text-right tabular"
              />
            </div>
            <div className="flex flex-col gap-1.5">
              <Label htmlFor={`${ids}-decouvert`}>Découvert autorisé</Label>
              <Input
                id={`${ids}-decouvert`}
                inputMode="decimal"
                autoComplete="off"
                placeholder="Aucun"
                value={form.overdraft}
                onChange={(e) => set("overdraft", e.target.value)}
                aria-invalid={showErrors && overdraftError !== null}
                className="text-right tabular"
              />
            </div>
            <div className="flex flex-col gap-1.5">
              <Label htmlFor={`${ids}-numero`}>Numéro</Label>
              <Input
                id={`${ids}-numero`}
                autoComplete="off"
                placeholder="Facultatif"
                value={form.number}
                onChange={(e) => set("number", e.target.value)}
              />
            </div>
          </div>
          {showErrors && (initialError || overdraftError) && (
            <p className="-mt-2 text-sm text-expense">{initialError ?? overdraftError}</p>
          )}

          <div className="flex flex-col gap-1.5">
            <Label htmlFor={`${ids}-notes`}>Notes</Label>
            <textarea
              id={`${ids}-notes`}
              rows={2}
              value={form.notes}
              onChange={(e) => set("notes", e.target.value)}
              className="resize-none rounded-md border border-input bg-transparent px-3 py-2 text-sm outline-none focus-visible:ring-2 focus-visible:ring-ring"
            />
          </div>

          <label className="flex items-start gap-2.5 text-sm">
            <input
              type="checkbox"
              checked={form.excludeReports}
              onChange={(e) => set("excludeReports", e.target.checked)}
              className="mt-0.5 size-4 accent-primary"
            />
            <span>
              Ne pas compter ce compte dans « Tous les comptes »
              <span className="block text-muted-foreground">
                Utile pour un compte qu'on suit à part : un prêt, un compte joint, un placement.
              </span>
            </span>
          </label>

          {save.error && (
            <p role="alert" className="text-sm text-expense">
              {errorMessage(save.error)}
            </p>
          )}

          <DialogFooter>
            <DialogClose asChild>
              <Button type="button" variant="outline">
                Annuler
              </Button>
            </DialogClose>
            <Button type="submit" disabled={save.isPending}>
              {account ? "Enregistrer" : "Créer le compte"}
            </Button>
          </DialogFooter>
        </form>
      </DialogContent>
    </Dialog>
  );
}
