import { Download, FolderOpen, Save, TriangleAlert } from "lucide-react";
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
} from "@/components/ui/dialog";
import { Feedback, ManagerHeader } from "@/features/referentiels/shared";
import { chooseFolder, type ExportFormat, useExport } from "@/features/sauvegardes/export";
import { useBackups, useRestoreBackup, useWalletMutation } from "@/features/wallet/queries";
import { type BackupInfo, commands } from "@/lib/bindings";
import { errorMessage } from "@/lib/errors";
import { cn } from "@/lib/utils";

const KINDS: Record<string, string> = {
  auto: "Automatique",
  manuelle: "Manuelle",
  "avant-restauration": "Avant une restauration",
  "avant-reinitialisation": "Avant une réinitialisation",
  "avant-mise-a-jour": "Avant une mise à jour",
  autre: "Autre",
};

const WHEN = new Intl.DateTimeFormat("fr-FR", {
  weekday: "long",
  day: "numeric",
  month: "long",
  year: "numeric",
  hour: "2-digit",
  minute: "2-digit",
});

/** `2026-11-29T14:03:12` (heure locale) → « dimanche 29 novembre 2026 à 14:03 ». */
function when(iso: string) {
  return WHEN.format(new Date(iso));
}

function size(bytes: number) {
  if (bytes < 1024 * 1024) return `${Math.max(1, Math.round(bytes / 1024))} Ko`;
  return `${(bytes / (1024 * 1024)).toLocaleString("fr-FR", { maximumFractionDigits: 1 })} Mo`;
}

/** Sauvegardes : automatiques chaque jour, manuelles, et restauration. */
export function BackupsSection() {
  const backups = useBackups();
  const [notice, setNotice] = useState<string | null>(null);
  const [restoring, setRestoring] = useState<BackupInfo | null>(null);

  const now = useWalletMutation(() => commands.backupNow());
  const folder = useWalletMutation(() => commands.openBackupsFolder());
  const restore = useRestoreBackup();
  const choose = useWalletMutation(async () => {
    const dir = await chooseFolder("Dossier des sauvegardes");
    return dir ? commands.setBackupsDir(dir) : undefined;
  });
  const reset = useWalletMutation(() => commands.setBackupsDir(null));
  const items = backups.data?.items ?? [];
  const data = backups.data;

  return (
    <section className="flex flex-col gap-5" aria-label="Sauvegardes">
      <ManagerHeader
        title="Sauvegardes"
        description={`Releveo copie ton portefeuille à chaque fermeture : une copie par jour d'utilisation, mise à jour jusqu'à la dernière fermeture. Il garde les ${backups.data?.kept ?? 10} derniers jours ; les copies manuelles ne sont jamais effacées.`}
      >
        <Button size="sm" variant="outline" onClick={() => folder.mutate(undefined)}>
          <FolderOpen />
          Ouvrir le dossier
        </Button>
        <Button
          size="sm"
          disabled={now.isPending}
          onClick={() => now.mutate(undefined, { onSuccess: () => setNotice("Sauvegarde faite.") })}
        >
          <Save />
          Sauvegarder maintenant
        </Button>
      </ManagerHeader>
      <Feedback
        error={now.error ?? folder.error ?? choose.error ?? reset.error ?? backups.error}
        notice={notice}
      />

      <ul className="overflow-hidden rounded-xl border border-border bg-card">
        {items.map((b, i) => (
          <li
            key={b.fileName}
            className="group flex min-h-12 items-center gap-4 border-b border-border/50 px-4 py-2 last:border-0"
          >
            <div className="flex min-w-0 flex-1 flex-col">
              <span className="truncate text-[13.5px] font-medium first-letter:uppercase">
                {when(b.createdAt)}
              </span>
              <span className="truncate text-xs text-muted-foreground">
                {KINDS[b.kind] ?? b.kind}
                {i === 0 && " · la plus récente"}
              </span>
            </div>
            <span className="text-xs text-muted-foreground tabular">{size(b.size)}</span>
            <Button
              size="sm"
              variant="ghost"
              onClick={() => setRestoring(b)}
              className="opacity-0 group-hover:opacity-100 focus-visible:opacity-100"
            >
              Restaurer…
            </Button>
          </li>
        ))}
        {items.length === 0 && (
          <li className="px-4 py-8 text-sm text-muted-foreground">
            Aucune sauvegarde pour l'instant. La première sera faite à la fermeture de Releveo, ou
            maintenant avec le bouton ci-dessus.
          </li>
        )}
      </ul>

      {data && (
        <div className="flex flex-col gap-2">
          {data.chosenMissing && (
            <p role="alert" className="flex items-start gap-2 text-sm text-expense">
              <TriangleAlert className="mt-0.5 size-4 shrink-0" aria-hidden="true" />
              <span>
                Le dossier choisi est introuvable (clé débranchée ?) :{" "}
                <span className="font-mono text-xs break-all">{data.chosen}</span>. En attendant,
                les sauvegardes vont dans le dossier par défaut.
              </span>
            </p>
          )}
          <div className="flex flex-wrap items-center gap-x-3 gap-y-1 text-xs text-muted-foreground">
            <span>
              Dossier : <span className="font-mono break-all select-text">{data.dir}</span>
            </span>
            <Button
              size="sm"
              variant="link"
              className="h-auto p-0 text-xs"
              disabled={choose.isPending}
              onClick={() =>
                choose.mutate(undefined, {
                  onSuccess: (file) =>
                    file &&
                    setNotice(
                      "Les sauvegardes iront désormais dans ce dossier. Une première copie y est faite.",
                    ),
                })
              }
            >
              Changer de dossier…
            </Button>
            {data.chosen && (
              <Button
                size="sm"
                variant="link"
                className="h-auto p-0 text-xs"
                disabled={reset.isPending}
                onClick={() =>
                  reset.mutate(undefined, {
                    onSuccess: () =>
                      setNotice("Les sauvegardes vont de nouveau dans le dossier par défaut."),
                  })
                }
              >
                Revenir au dossier par défaut
              </Button>
            )}
          </div>
          <p className="text-xs text-muted-foreground">
            Un dossier OneDrive ou une clé USB garde une copie hors de ce PC. Les sauvegardes déjà
            faites restent dans l'ancien dossier.
          </p>
        </div>
      )}

      <ExportBlock />

      {restoring && (
        <Dialog open onOpenChange={(open) => !open && setRestoring(null)}>
          <DialogContent className="sm:max-w-md">
            <DialogHeader>
              <DialogTitle>Restaurer cette sauvegarde ?</DialogTitle>
              <DialogDescription>
                Ton portefeuille sera remplacé par la copie du{" "}
                <span className="font-medium text-foreground">{when(restoring.createdAt)}</span>.
                Tout ce que tu as fait depuis disparaîtra. Releveo sauvegarde d'abord l'état actuel
                : tu pourras revenir en arrière.
              </DialogDescription>
            </DialogHeader>
            {restore.error != null && (
              <p role="alert" className="text-sm text-expense">
                {errorMessage(restore.error)}
              </p>
            )}
            <DialogFooter>
              <DialogClose asChild>
                <Button variant="outline">Annuler</Button>
              </DialogClose>
              <Button
                id="confirmer-restauration"
                disabled={restore.isPending}
                className={cn(restore.isPending && "cursor-wait")}
                onClick={() =>
                  restore.mutate(restoring.fileName, {
                    onSuccess: () => {
                      setNotice(
                        `Sauvegarde du ${when(restoring.createdAt)} restaurée. L'état d'avant est gardé dans « Avant une restauration ».`,
                      );
                      setRestoring(null);
                    },
                  })
                }
              >
                Sauvegarder puis restaurer
              </Button>
            </DialogFooter>
          </DialogContent>
        </Dialog>
      )}
    </section>
  );
}

const EXPORTS: { format: ExportFormat; title: string; description: string }[] = [
  {
    format: "xhb",
    title: "HomeBank",
    description: "Tout le portefeuille, pour le rouvrir dans HomeBank.",
  },
  {
    format: "qif",
    title: "QIF",
    description: "Tous les comptes, pour Microsoft Money, Quicken ou GnuCash.",
  },
  {
    format: "csv",
    title: "CSV pour Excel",
    description:
      "Toutes les opérations, une ligne chacune. Pour une partie seulement, exporte depuis la page Analyse.",
  },
];

/** Export du portefeuille vers d'autres logiciels. */
function ExportBlock() {
  const run = useExport();
  const [notice, setNotice] = useState<string | null>(null);

  return (
    <section className="mt-4 flex flex-col gap-4" aria-labelledby="exporter">
      <div className="flex flex-col gap-1">
        <h2 id="exporter" className="text-lg font-semibold">
          Exporter
        </h2>
        <p className="max-w-[60ch] text-sm text-muted-foreground">
          Une copie de tes comptes dans un format que d'autres logiciels savent lire.
        </p>
      </div>
      <Feedback error={run.error} notice={notice} />
      <ul className="overflow-hidden rounded-xl border border-border bg-card">
        {EXPORTS.map((e) => (
          <li
            key={e.format}
            className="flex min-h-14 items-center gap-4 border-b border-border/50 px-4 py-2.5 last:border-0"
          >
            <div className="flex min-w-0 flex-1 flex-col">
              <span className="text-[13.5px] font-medium">
                {e.title} <span className="font-normal text-muted-foreground">(.{e.format})</span>
              </span>
              <span className="text-xs text-muted-foreground">{e.description}</span>
            </div>
            <Button
              size="sm"
              variant="outline"
              disabled={run.isPending}
              onClick={() => {
                setNotice(null);
                run.mutate(e.format, { onSuccess: (message) => message && setNotice(message) });
              }}
            >
              <Download />
              Exporter…
            </Button>
          </li>
        ))}
      </ul>
    </section>
  );
}
