import { useQuery } from "@tanstack/react-query";
import { useState } from "react";
import { Button } from "@/components/ui/button";
import {
  Dialog,
  DialogClose,
  DialogContent,
  DialogDescription,
  DialogFooter,
  DialogHeader,
  DialogTitle,
  DialogTrigger,
} from "@/components/ui/dialog";
import { useResetWallet, useWalletStats } from "@/features/wallet/queries";
import { commands } from "@/lib/bindings";
import { errorMessage } from "@/lib/errors";
import { parseIsoDate } from "@/lib/format";

function useAppInfo() {
  return useQuery({ queryKey: ["app-info"], queryFn: () => commands.appInfo() });
}

function formatDate(iso: string) {
  return new Intl.DateTimeFormat("fr-FR", { dateStyle: "long", timeStyle: "short" }).format(
    new Date(iso),
  );
}

const n = (value: number) => value.toLocaleString("fr-FR");

const DAY = new Intl.DateTimeFormat("fr-FR", { day: "numeric", month: "long", year: "numeric" });
const day = (iso: string) => DAY.format(parseIsoDate(iso));

function WalletSection() {
  const stats = useWalletStats();
  const reset = useResetWallet();
  const [open, setOpen] = useState(false);
  const s = stats.data;

  return (
    <section
      aria-labelledby="portefeuille"
      className="flex flex-col gap-4 rounded-xl border bg-card p-6"
    >
      <h2 id="portefeuille" className="text-lg font-semibold">
        Portefeuille
      </h2>
      {s && s.accounts > 0 ? (
        <dl className="grid grid-cols-[max-content_1fr] gap-x-8 gap-y-3 text-sm">
          <dt className="text-muted-foreground">Comptes</dt>
          <dd className="tabular">{n(s.accounts)}</dd>
          <dt className="text-muted-foreground">Opérations</dt>
          <dd className="tabular">
            {n(s.transactions)}
            {s.firstDate && s.lastDate && (
              <span className="text-muted-foreground">
                {`, du ${day(s.firstDate)} au ${day(s.lastDate)}`}
              </span>
            )}
          </dd>
          <dt className="text-muted-foreground">Catégories, tiers, tags</dt>
          <dd className="tabular">
            {n(s.categories)}, {n(s.payees)}, {n(s.tags)}
          </dd>
          <dt className="text-muted-foreground">Règles, modèles</dt>
          <dd className="tabular">
            {n(s.rules)}, {n(s.templates)}
          </dd>
        </dl>
      ) : (
        <p className="text-sm text-muted-foreground">Le portefeuille est vide.</p>
      )}

      {reset.data && (
        <p role="status" className="text-sm">
          Portefeuille vidé. Sauvegarde faite avant :{" "}
          <span className="font-mono text-xs break-all select-text">{reset.data}</span>
        </p>
      )}
      {reset.error && (
        <p role="alert" className="text-sm text-destructive">
          La réinitialisation n'a pas abouti : {errorMessage(reset.error)}
        </p>
      )}

      {s && s.accounts > 0 && (
        <Dialog open={open} onOpenChange={setOpen}>
          <DialogTrigger asChild>
            <Button variant="outline" className="self-start">
              Réinitialiser le portefeuille
            </Button>
          </DialogTrigger>
          <DialogContent>
            <DialogHeader>
              <DialogTitle>Réinitialiser le portefeuille ?</DialogTitle>
              <DialogDescription>
                Releveo fait d'abord une sauvegarde complète, puis supprime tous les comptes,
                opérations, catégories, tiers, règles et modèles. Tu pourras ensuite refaire un
                import HomeBank. Ton fichier HomeBank n'est pas touché.
              </DialogDescription>
            </DialogHeader>
            <DialogFooter>
              <DialogClose asChild>
                <Button variant="outline">Annuler</Button>
              </DialogClose>
              <Button
                variant="destructive"
                disabled={reset.isPending}
                onClick={() => reset.mutate(undefined, { onSettled: () => setOpen(false) })}
              >
                Sauvegarder et réinitialiser
              </Button>
            </DialogFooter>
          </DialogContent>
        </Dialog>
      )}
    </section>
  );
}

export function ReglagesPage() {
  const { data, error, isPending } = useAppInfo();

  return (
    <div className="mx-auto flex max-w-3xl flex-col gap-8 px-8 pt-10 pb-12">
      <h1 className="font-display text-[36px] leading-none font-semibold tracking-[-0.035em]">
        Réglages
      </h1>

      <WalletSection />

      <section aria-labelledby="a-propos" className="rounded-xl border bg-card p-6">
        <h2 id="a-propos" className="mb-4 text-lg font-semibold">
          À propos
        </h2>
        {isPending && <p className="text-sm text-muted-foreground">Chargement…</p>}
        {error && (
          <p role="alert" className="text-sm text-destructive">
            Impossible de lire les informations : {errorMessage(error)}
          </p>
        )}
        {data && (
          <dl className="grid grid-cols-[max-content_1fr] gap-x-8 gap-y-3 text-sm">
            <dt className="text-muted-foreground">Version</dt>
            <dd className="tabular">{data.version}</dd>
            <dt className="text-muted-foreground">Base de données</dt>
            <dd className="font-mono text-xs break-all select-text">
              {data.dbPath ?? "en mémoire"}
            </dd>
            <dt className="text-muted-foreground">Version du schéma</dt>
            <dd className="tabular">{data.schemaVersion}</dd>
            <dt className="text-muted-foreground">Créée le</dt>
            <dd>{formatDate(data.dbCreatedAt)}</dd>
          </dl>
        )}
      </section>
    </div>
  );
}
