import { FileUp, Plus } from "lucide-react";
import { AppIcon } from "@/components/brand/logo";
import { Button } from "@/components/ui/button";

export function AccueilPage() {
  return (
    <div className="mx-auto flex h-full max-w-2xl flex-col items-center justify-center gap-6 p-10 text-center">
      <AppIcon className="size-20" />
      <div className="flex flex-col gap-2">
        <h1 className="text-3xl font-semibold">Bienvenue dans Releveo</h1>
        <p className="text-balance text-muted-foreground">
          Pour commencer, reprends tout ton historique depuis HomeBank, ou crée ton premier compte.
        </p>
      </div>
      <div className="flex flex-wrap justify-center gap-3">
        <Button size="lg" disabled title="Arrive à l'étape 2">
          <FileUp />
          Importer depuis HomeBank
        </Button>
        <Button size="lg" variant="outline" disabled title="Arrive à l'étape 3">
          <Plus />
          Créer un compte
        </Button>
      </div>
      <p className="text-xs text-muted-foreground">
        Ces deux actions arrivent aux étapes 2 et 3 du plan.
      </p>
    </div>
  );
}
