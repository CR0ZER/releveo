import { useQuery } from "@tanstack/react-query";
import { PreferencesSection } from "@/features/reglages/preferences-section";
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
import { AccountsManager } from "@/features/comptes/accounts-manager";
import { CategoriesManager } from "@/features/referentiels/categories-manager";
import { PayeesManager } from "@/features/referentiels/payees-manager";
import { RulesManager } from "@/features/regles/rules-manager";
import { TagsManager } from "@/features/referentiels/tags-manager";
import { useAutoCheck, useInstallUpdate, useUpdate } from "@/features/mises-a-jour/updates";
import { BackupsSection } from "@/features/sauvegardes/backups-section";
import { useResetWallet, useWalletStats } from "@/features/wallet/queries";
import { commands } from "@/lib/bindings";
import { errorMessage } from "@/lib/errors";
import { parseIsoDate } from "@/lib/format";
import { cn } from "@/lib/utils";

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

/** Version publiée plus récente : vérifier, installer, vérification au lancement. */
function UpdatesRow() {
  const [auto, setAuto] = useAutoCheck();
  const update = useUpdate(auto);
  const install = useInstallUpdate();
  const [asked, setAsked] = useState(false);
  const found = update.data;

  return (
    <div className="flex flex-col items-start gap-2">
      <div className="flex flex-wrap items-center gap-3">
        <Button
          size="sm"
          variant="outline"
          disabled={update.isFetching || install.isPending}
          onClick={() => {
            setAsked(true);
            void update.refetch();
          }}
        >
          Rechercher une mise à jour
        </Button>
        {found && (
          <Button size="sm" disabled={install.isPending} onClick={() => install.mutate(found)}>
            Installer la version {found.version}
          </Button>
        )}
      </div>
      {update.isFetching ? (
        <p className="text-muted-foreground">Recherche…</p>
      ) : install.isPending ? (
        <p className="text-muted-foreground">
          Sauvegarde puis installation… Releveo va redémarrer.
        </p>
      ) : install.error != null ? (
        <p role="alert" className="text-expense">
          La mise à jour n'a pas abouti : {errorMessage(install.error)}
        </p>
      ) : asked && update.error != null ? (
        <p role="alert" className="text-expense">
          Impossible de vérifier (pas de connexion ?) : {errorMessage(update.error)}
        </p>
      ) : (
        asked && update.isSuccess && !found && <p className="text-income">Releveo est à jour.</p>
      )}
      <label className="flex items-center gap-2">
        <input
          type="checkbox"
          checked={auto}
          onChange={(e) => setAuto(e.target.checked)}
          className="size-4 accent-primary"
        />
        Vérifier au lancement
      </label>
    </div>
  );
}

function AboutSection() {
  const { data, error, isPending } = useAppInfo();
  return (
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
          <dt className="text-muted-foreground">Mises à jour</dt>
          <dd>
            <UpdatesRow />
          </dd>
          <dt className="text-muted-foreground">Base de données</dt>
          <dd className="font-mono text-xs break-all select-text">{data.dbPath ?? "en mémoire"}</dd>
          <dt className="text-muted-foreground">Version du schéma</dt>
          <dd className="tabular">{data.schemaVersion}</dd>
          <dt className="text-muted-foreground">Créée le</dt>
          <dd>{formatDate(data.dbCreatedAt)}</dd>
        </dl>
      )}
    </section>
  );
}

const SECTIONS = [
  { id: "portefeuille", label: "Portefeuille", render: () => <WalletSection /> },
  { id: "comptes", label: "Comptes", render: () => <AccountsManager /> },
  { id: "categories", label: "Catégories", render: () => <CategoriesManager /> },
  { id: "tiers", label: "Tiers", render: () => <PayeesManager /> },
  { id: "tags", label: "Tags", render: () => <TagsManager /> },
  { id: "regles", label: "Règles", render: () => <RulesManager /> },
  { id: "preferences", label: "Préférences", render: () => <PreferencesSection /> },
  { id: "sauvegardes", label: "Sauvegardes", render: () => <BackupsSection /> },
  { id: "a-propos", label: "À propos", render: () => <AboutSection /> },
] as const;

type SectionId = (typeof SECTIONS)[number]["id"];

export function ReglagesPage() {
  const [current, setCurrent] = useState<SectionId>("portefeuille");
  const section = SECTIONS.find((s) => s.id === current) ?? SECTIONS[0];

  return (
    <div className="mx-auto flex max-w-5xl flex-col gap-8 px-8 pt-10 pb-12">
      <div className="flex flex-wrap items-end justify-between gap-6">
        <h1 className="font-display text-[36px] leading-none font-semibold tracking-[-0.035em]">
          Réglages
        </h1>
        <div
          role="tablist"
          aria-label="Sections des réglages"
          className="flex gap-1 rounded-xl border border-border bg-card p-1"
          onKeyDown={(e) => {
            if (e.key !== "ArrowRight" && e.key !== "ArrowLeft") return;
            const i = SECTIONS.findIndex((s) => s.id === current);
            const next =
              SECTIONS[(i + (e.key === "ArrowRight" ? 1 : SECTIONS.length - 1)) % SECTIONS.length];
            setCurrent(next.id);
            document.getElementById(`onglet-${next.id}`)?.focus();
          }}
        >
          {SECTIONS.map((s) => (
            <button
              key={s.id}
              id={`onglet-${s.id}`}
              type="button"
              role="tab"
              aria-selected={s.id === current}
              aria-controls="section-reglages"
              tabIndex={s.id === current ? 0 : -1}
              onClick={() => setCurrent(s.id)}
              className={cn(
                "rounded-lg px-3 py-1.5 text-[13px] font-medium text-muted-foreground transition-colors hover:text-foreground focus-visible:ring-2 focus-visible:ring-ring focus-visible:outline-none",
                s.id === current &&
                  "bg-primary text-primary-foreground hover:text-primary-foreground",
              )}
            >
              {s.label}
            </button>
          ))}
        </div>
      </div>
      <div id="section-reglages" role="tabpanel" aria-labelledby={`onglet-${section.id}`}>
        {section.render()}
      </div>
    </div>
  );
}
