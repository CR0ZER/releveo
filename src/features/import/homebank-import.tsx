import { open } from "@tauri-apps/plugin-dialog";
import { FileUp, LoaderCircle } from "lucide-react";
import { useState } from "react";
import { AppIcon } from "@/components/brand/logo";
import { Button } from "@/components/ui/button";
import { AccountDialog } from "@/features/comptes/account-dialog";
import { chooseMoneyFile } from "@/features/import-bancaire/request";
import { type ImportReport, useImportHomebank } from "@/features/wallet/queries";
import { errorMessage } from "@/lib/errors";

/**
 * Premier lancement : le portefeuille est vide. On propose de reprendre
 * l'historique de HomeBank ou de Microsoft Money, ou de partir de zéro.
 */
export function HomebankImport({
  onImported,
  onMoney,
}: {
  onImported: (report: ImportReport) => void;
  /** Export QIF choisi : la page ouvre la fenêtre d'import. */
  onMoney: (path: string) => void;
}) {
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

  const chooseMoney = async () => {
    const path = await chooseMoneyFile();
    if (path) onMoney(path);
  };

  return (
    <div className="mx-auto flex min-h-full max-w-xl flex-col items-start justify-center gap-8 px-8 py-16">
      <AppIcon className="size-16" />
      <div className="flex flex-col gap-3">
        <h1 className="font-display text-[40px] leading-[1.05] font-semibold tracking-[-0.035em]">
          Reprends ton historique
        </h1>
        <p className="text-[15px] leading-relaxed text-muted-foreground">
          <span className="font-medium text-foreground">Depuis HomeBank</span>, choisis ton fichier
          .xhb : comptes, opérations, catégories, tiers, règles et échéances sont repris.
        </p>
        <p className="text-[15px] leading-relaxed text-muted-foreground">
          <span className="font-medium text-foreground">Depuis Microsoft Money</span>, exporte
          chaque compte en QIF (Fichier, puis Exporter), et importe-les l'un après l'autre :
          opérations, catégories, tiers et virements sont repris.
        </p>
        <p className="text-[15px] leading-relaxed text-muted-foreground">
          <span className="font-medium text-foreground">De zéro</span>, Releveo te prépare des
          catégories courantes. Dans tous les cas, tes fichiers ne sont pas modifiés et tout reste
          sur ton PC.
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
            onClick={() => void chooseMoney()}
            className="h-11 rounded-lg px-5 text-[15px]"
          >
            <FileUp />
            Choisir un export Money
          </Button>
          <Button
            size="lg"
            variant="outline"
            onClick={() => setCreating(true)}
            className="h-11 rounded-lg px-5 text-[15px]"
          >
            Partir de zéro : créer un compte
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
