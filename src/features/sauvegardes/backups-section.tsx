import { FolderOpen, Save } from "lucide-react";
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
import { useBackups, useRestoreBackup, useWalletMutation } from "@/features/wallet/queries";
import { type BackupInfo, commands } from "@/lib/bindings";
import { errorMessage } from "@/lib/errors";
import { cn } from "@/lib/utils";

const KINDS: Record<string, string> = {
  auto: "Automatique",
  manuelle: "Manuelle",
  "avant-restauration": "Avant une restauration",
  "avant-reinitialisation": "Avant une réinitialisation",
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
  const items = backups.data?.items ?? [];

  return (
    <section className="flex flex-col gap-5" aria-label="Sauvegardes">
      <ManagerHeader
        title="Sauvegardes"
        description={`Releveo copie ton portefeuille chaque jour, à l'ouverture, et garde les ${backups.data?.kept ?? 30} dernières copies automatiques. Les copies manuelles ne sont jamais effacées.`}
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
      <Feedback error={now.error ?? folder.error ?? backups.error} notice={notice} />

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
            Aucune sauvegarde pour l'instant. La première sera faite à la prochaine ouverture, ou
            maintenant avec le bouton ci-dessus.
          </li>
        )}
      </ul>

      {backups.data && (
        <p className="text-xs text-muted-foreground">
          Dossier : <span className="font-mono break-all select-text">{backups.data.dir}</span>
        </p>
      )}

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
