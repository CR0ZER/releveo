import { ArrowDownToLine, ExternalLink, LoaderCircle } from "lucide-react";
import { AppIcon } from "@/components/brand/logo";
import { Button } from "@/components/ui/button";
import { useInstallUpdate, useUpdate } from "@/features/mises-a-jour/updates";
import { commands, type StartupProblem } from "@/lib/bindings";
import { errorMessage } from "@/lib/errors";

/**
 * Affiché à la place des pages quand la base n'a pas pu être ouverte. Le cas
 * attendu : la base a été mise à jour par une version plus récente de
 * Releveo, et celle-ci ne sait pas la lire. La base n'est pas touchée.
 */
export function StartupProblemScreen({ problem }: { problem: StartupProblem }) {
  return (
    <div className="mx-auto flex min-h-full max-w-xl flex-col items-start justify-center gap-8 px-8 py-16">
      <AppIcon className="size-16" />
      {problem.newerDatabase ? (
        <NewerDatabase appVersion={problem.appVersion} />
      ) : (
        <OpenError problem={problem} />
      )}
    </div>
  );
}

function NewerDatabase({ appVersion }: { appVersion: string }) {
  const update = useUpdate(true);
  // La base ne peut pas être ouverte : pas de sauvegarde avant la mise à jour,
  // la base reste telle quelle.
  const install = useInstallUpdate({ backup: false });

  return (
    <>
      <div className="flex flex-col gap-3">
        <h1 className="font-display text-[34px] leading-[1.1] font-semibold tracking-[-0.03em]">
          Mets Releveo à jour pour ouvrir tes comptes
        </h1>
        <p className="text-[15px] leading-relaxed text-muted-foreground">
          Ton portefeuille a été enregistré par une version plus récente de Releveo. Cette version (
          {appVersion}) ne sait pas le lire. Il n'a pas été modifié : tout est là, il suffit de
          mettre Releveo à jour.
        </p>
      </div>

      {update.isPending ? (
        <p className="flex items-center gap-2 text-sm text-muted-foreground">
          <LoaderCircle className="size-4 animate-spin" aria-hidden="true" />
          Recherche de la dernière version…
        </p>
      ) : update.data ? (
        <div className="flex flex-col items-start gap-2">
          <Button
            size="lg"
            disabled={install.isPending}
            onClick={() => install.mutate(update.data!)}
          >
            {install.isPending ? (
              <LoaderCircle className="animate-spin" aria-hidden="true" />
            ) : (
              <ArrowDownToLine />
            )}
            {install.isPending
              ? "Installation… Releveo va redémarrer"
              : `Installer Releveo ${update.data.version}`}
          </Button>
          {install.error != null && (
            <p role="alert" className="text-sm text-expense">
              La mise à jour n'a pas abouti : {errorMessage(install.error)}
            </p>
          )}
        </div>
      ) : (
        <div className="flex flex-col items-start gap-3">
          <p className="text-sm text-muted-foreground">
            {update.error != null
              ? "Releveo n'a pas pu chercher de mise à jour (pas de connexion ?)."
              : "Aucune version plus récente n'est proposée ici."}{" "}
            Télécharge la dernière version et installe-la par-dessus celle-ci.
          </p>
          <Button size="lg" onClick={() => void commands.openLatestRelease()}>
            <ExternalLink />
            Télécharger la dernière version
          </Button>
        </div>
      )}
    </>
  );
}

function OpenError({ problem }: { problem: StartupProblem }) {
  return (
    <div className="flex flex-col gap-3">
      <h1 className="font-display text-[34px] leading-[1.1] font-semibold tracking-[-0.03em]">
        Releveo n'arrive pas à ouvrir tes comptes
      </h1>
      <p className="text-[15px] leading-relaxed text-muted-foreground">
        Le fichier de ton portefeuille n'a pas pu être lu. Il n'a pas été modifié. Ferme Releveo,
        vérifie que ce fichier est bien là, puis relance l'app.
      </p>
      <dl className="grid grid-cols-[auto_1fr] gap-x-4 gap-y-1.5 rounded-lg bg-foreground/[0.04] px-4 py-3 text-sm">
        <dt className="text-muted-foreground">Fichier</dt>
        <dd className="break-all">{problem.dbPath}</dd>
        <dt className="text-muted-foreground">Erreur</dt>
        <dd>{problem.message}</dd>
      </dl>
    </div>
  );
}
