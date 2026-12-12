import { open } from "@tauri-apps/plugin-dialog";
import { FileUp, LoaderCircle } from "lucide-react";
import { useState } from "react";
import { AppIcon } from "@/components/brand/logo";
import { Button } from "@/components/ui/button";
import { AccountDialog } from "@/features/comptes/account-dialog";
import { type ImportReport, useImportHomebank } from "@/features/wallet/queries";
import { errorMessage } from "@/lib/errors";

/**
 * Premier lancement : le portefeuille est vide. On propose de reprendre tout
 * l'historique depuis HomeBank.
 */
export function HomebankImport({ onImported }: { onImported: (report: ImportReport) => void }) {
  const importer = useImportHomebank();
  const [creating, setCreating] = useState(false);

  const choose = async () => {
    const path = await open({
      title: "Choisir le portefeuille HomeBank",
      multiple: false,
      directory: false,
      filters: [{ name: "Portefeuille HomeBank", extensions: ["xhb"] }],
    });
    if (typeof path !== "string") return;
    importer.mutate(path, { onSuccess: onImported });
  };

  return (
    <div className="mx-auto flex min-h-full max-w-xl flex-col items-start justify-center gap-8 px-8 py-16">
      <AppIcon className="size-16" />
      <div className="flex flex-col gap-3">
        <h1 className="font-display text-[40px] leading-[1.05] font-semibold tracking-[-0.035em]">
          Reprends ton historique HomeBank
        </h1>
        <p className="text-[15px] leading-relaxed text-muted-foreground">
          Choisis ton fichier <span className="font-medium text-foreground">.xhb</span>. Releveo en
          importe les comptes, les opérations, les catégories, les tiers, les règles et les
          échéances. Ton fichier HomeBank n'est pas modifié, et tout reste sur ton PC.
        </p>
      </div>

      {importer.isPending ? (
        <p className="flex items-center gap-2.5 text-[15px] font-medium" role="status">
          <LoaderCircle className="size-4 animate-spin" aria-hidden="true" />
          Import en cours…
        </p>
      ) : (
        <div className="flex flex-wrap items-center gap-x-5 gap-y-3">
          <Button size="lg" onClick={choose} className="h-11 rounded-lg px-5 text-[15px]">
            <FileUp />
            Choisir le fichier HomeBank
          </Button>
          <Button
            size="lg"
            variant="outline"
            onClick={() => setCreating(true)}
            className="h-11 rounded-lg px-5 text-[15px]"
          >
            Ou partir de zéro : créer un compte
          </Button>
        </div>
      )}
      {creating && <AccountDialog onClose={() => setCreating(false)} />}

      {importer.error && (
        <div
          role="alert"
          className="flex flex-col gap-1 rounded-lg border border-expense/40 bg-expense/[0.05] px-4 py-3"
        >
          <p className="font-medium text-expense">L'import n'a pas abouti.</p>
          <p className="text-sm text-muted-foreground">
            {errorMessage(importer.error)} Rien n'a été écrit : tu peux réessayer.
          </p>
        </div>
      )}
    </div>
  );
}
