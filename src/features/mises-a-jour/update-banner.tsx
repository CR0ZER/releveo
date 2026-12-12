import { ArrowDownToLine, LoaderCircle, X } from "lucide-react";
import { useState } from "react";
import { Button } from "@/components/ui/button";
import { useAutoCheck, useInstallUpdate, useUpdate } from "@/features/mises-a-jour/updates";
import { errorMessage } from "@/lib/errors";

/** Bandeau discret sous la barre du haut quand une nouvelle version existe. */
export function UpdateBanner() {
  const [auto] = useAutoCheck();
  const update = useUpdate(auto).data;
  const install = useInstallUpdate();
  const [dismissed, setDismissed] = useState(false);
  if (!update || dismissed) return null;

  return (
    <div
      data-print="hide"
      role="status"
      className="flex items-center gap-3 border-b border-border bg-primary/[0.06] px-5 py-2 text-[13px]"
    >
      <ArrowDownToLine className="size-4 shrink-0 text-primary" aria-hidden="true" />
      <span className="min-w-0 flex-1 truncate">
        {install.isPending ? (
          "Sauvegarde puis installation… Releveo va redémarrer."
        ) : install.error != null ? (
          <span className="text-expense">
            La mise à jour n'a pas abouti : {errorMessage(install.error)}
          </span>
        ) : (
          <>
            <span className="font-medium">Releveo {update.version}</span> est disponible. Releveo
            sauvegarde ton portefeuille avant de l'installer.
          </>
        )}
      </span>
      {install.isPending ? (
        <LoaderCircle className="size-4 animate-spin" aria-label="Installation" />
      ) : (
        <>
          <Button size="sm" onClick={() => install.mutate(update)}>
            Installer
          </Button>
          <Button
            size="icon"
            variant="ghost"
            className="size-7"
            aria-label="Plus tard"
            data-tip="Plus tard"
            onClick={() => setDismissed(true)}
          >
            <X />
          </Button>
        </>
      )}
    </div>
  );
}
