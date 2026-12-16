import { useNavigate } from "@tanstack/react-router";
import { Radar, X } from "lucide-react";
import { Button } from "@/components/ui/button";
import {
  setVeilleEnabled,
  setVeillePresented,
  useVeilleEnabled,
  useVeillePresented,
} from "@/features/reglages/preferences";
import { useWalletStats } from "@/features/wallet/queries";

/**
 * Carte affichée une seule fois, sous la barre du haut : présente l'onglet
 * Veille (actif par défaut) et permet de le couper tout de suite.
 */
export function VeilleIntro() {
  const enabled = useVeilleEnabled();
  const presented = useVeillePresented();
  const stats = useWalletStats();
  const navigate = useNavigate();
  if (!enabled || presented || !stats.data || stats.data.accounts === 0) return null;

  return (
    <div
      data-print="hide"
      role="status"
      className="flex items-center gap-3 border-b border-border bg-primary/[0.06] px-5 py-2 text-[13px]"
    >
      <Radar className="size-4 shrink-0 text-primary" aria-hidden="true" />
      <span className="min-w-0 flex-1">
        <span className="font-medium">Nouveau : l'onglet Veille</span> repère tes abonnements, leurs
        hausses de prix et les dépenses inhabituelles. Tout est calculé sur ton PC, et rien ne
        change dans tes opérations sans toi.
      </span>
      <Button
        size="sm"
        onClick={() => {
          setVeillePresented();
          void navigate({ to: "/veille" });
        }}
      >
        Découvrir
      </Button>
      <Button
        size="sm"
        variant="outline"
        onClick={() => {
          setVeilleEnabled(false);
          setVeillePresented();
        }}
      >
        Désactiver
      </Button>
      <Button
        size="icon"
        variant="ghost"
        className="size-7"
        aria-label="Fermer"
        data-tip="Fermer"
        onClick={setVeillePresented}
      >
        <X />
      </Button>
    </div>
  );
}
