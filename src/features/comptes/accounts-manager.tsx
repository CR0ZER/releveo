import { Plus } from "lucide-react";
import { useState } from "react";
import { Button } from "@/components/ui/button";
import { AccountDialog } from "@/features/comptes/account-dialog";
import { accountKindLabel } from "@/features/comptes/kinds";
import { Feedback, ManagerHeader, RowMenu } from "@/features/referentiels/shared";
import { useAccounts, useAccountsAdmin, useWalletMutation } from "@/features/wallet/queries";
import { type AccountAdmin_Serialize as AccountAdmin, commands } from "@/lib/bindings";
import { formatMoney } from "@/lib/format";
import { cn } from "@/lib/utils";

/** Gestion des comptes : créer, modifier, ranger, clôturer. */
export function AccountsManager() {
  const accounts = useAccountsAdmin();
  const balances = useAccounts();
  const [editing, setEditing] = useState<AccountAdmin | "new" | null>(null);
  const [notice, setNotice] = useState<string | null>(null);

  const setClosed = useWalletMutation((a: { id: number; closed: boolean }) =>
    commands.setAccountClosed(a.id, a.closed),
  );
  const reorder = useWalletMutation((ids: number[]) => commands.reorderAccounts(ids));
  const remove = useWalletMutation((id: number) => commands.deleteAccount(id));
  const error = setClosed.error ?? reorder.error ?? remove.error;

  const all = accounts.data ?? [];
  const open = all.filter((a) => !a.closed);
  const closed = all.filter((a) => a.closed);
  const balance = (id: number) => balances.data?.find((b) => b.id === id)?.balanceToday;

  /** Déplace un compte ouvert d'un cran ; les clôturés restent à la fin. */
  const move = (a: AccountAdmin, delta: -1 | 1) => {
    const ids = open.map((x) => x.id);
    const i = ids.indexOf(a.id);
    const j = i + delta;
    if (j < 0 || j >= ids.length) return;
    [ids[i], ids[j]] = [ids[j], ids[i]];
    reorder.mutate([...ids, ...closed.map((x) => x.id)], {
      onSuccess: () => setNotice(null),
    });
  };

  const row = (a: AccountAdmin, index: number) => {
    const today = balance(a.id);
    const details = [
      accountKindLabel(a.kind),
      a.institution,
      a.groupName && `groupe ${a.groupName}`,
    ]
      .filter(Boolean)
      .join(" · ");
    return (
      <li
        key={a.id}
        onDoubleClick={() => setEditing(a)}
        className={cn(
          "group flex min-h-14 items-center gap-4 border-b border-border/50 px-4 py-2 last:border-0",
          a.closed && "text-muted-foreground",
        )}
      >
        <div className="flex min-w-0 flex-1 flex-col">
          <span className="truncate text-[14px] font-semibold">
            {a.name}
            {a.excludeReports && (
              <span className="ml-2 text-xs font-normal text-muted-foreground">suivi à part</span>
            )}
          </span>
          <span className="truncate text-xs text-muted-foreground">{details}</span>
        </div>
        {today !== undefined && (
          <span
            className={cn(
              "text-[14px] font-medium tabular",
              !a.closed && today < 0 && "text-expense",
            )}
          >
            {formatMoney(today, { currency: a.currency })}
          </span>
        )}
        <RowMenu
          label={a.name}
          actions={[
            { label: "Modifier…", onSelect: () => setEditing(a) },
            ...(a.closed
              ? []
              : [
                  {
                    label: "Monter",
                    disabled: index === 0,
                    onSelect: () => move(a, -1),
                  },
                  {
                    label: "Descendre",
                    disabled: index === open.length - 1,
                    onSelect: () => move(a, 1),
                  },
                ]),
            {
              label: a.closed ? "Rouvrir le compte" : "Clôturer le compte",
              separated: true,
              onSelect: () =>
                setClosed.mutate(
                  { id: a.id, closed: !a.closed },
                  {
                    onSuccess: () =>
                      setNotice(
                        a.closed
                          ? `« ${a.name} » est rouvert.`
                          : `« ${a.name} » est clôturé : il n'apparaît plus dans les relevés, son historique est conservé.`,
                      ),
                  },
                ),
            },
            {
              label: a.usage > 0 ? "Supprimer (a des opérations : clôture-le)" : "Supprimer",
              destructive: true,
              disabled: a.usage > 0,
              onSelect: () =>
                remove.mutate(a.id, { onSuccess: () => setNotice(`« ${a.name} » supprimé.`) }),
            },
          ]}
        />
      </li>
    );
  };

  return (
    <section className="flex flex-col gap-5" aria-label="Comptes">
      <ManagerHeader
        title="Comptes"
        description="Double-clique sur un compte pour le modifier. Un compte qui a des opérations ne se supprime pas : clôture-le, son historique reste consultable."
      >
        <Button size="sm" onClick={() => setEditing("new")}>
          <Plus />
          Nouveau compte
        </Button>
      </ManagerHeader>
      <Feedback error={error} notice={notice} />

      <ul className="overflow-hidden rounded-xl border border-border bg-card">
        {open.map(row)}
        {open.length === 0 && (
          <li className="px-4 py-8 text-sm text-muted-foreground">
            Aucun compte ouvert. Crée-en un pour commencer.
          </li>
        )}
      </ul>

      {closed.length > 0 && (
        <div className="flex flex-col gap-2">
          <h3 className="text-sm font-medium text-muted-foreground">
            Comptes clôturés ({closed.length})
          </h3>
          <ul className="overflow-hidden rounded-xl border border-border bg-card">
            {closed.map(row)}
          </ul>
        </div>
      )}

      {editing && (
        <AccountDialog
          account={editing === "new" ? undefined : editing}
          onClose={() => setEditing(null)}
          onSaved={() => setNotice(editing === "new" ? "Compte créé." : "Compte enregistré.")}
        />
      )}
    </section>
  );
}
