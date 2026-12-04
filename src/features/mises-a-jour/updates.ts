import { relaunch } from "@tauri-apps/plugin-process";
import { check, type Update } from "@tauri-apps/plugin-updater";
import { useMutation, useQuery } from "@tanstack/react-query";
import { useState } from "react";
import { commands } from "@/lib/bindings";

const AUTO_KEY = "releveo.mises-a-jour.auto";

/** Vérifier au lancement s'il existe une version plus récente (oui par défaut). */
export function useAutoCheck() {
  const [on, setOn] = useState(() => localStorage.getItem(AUTO_KEY) !== "non");
  const set = (value: boolean) => {
    localStorage.setItem(AUTO_KEY, value ? "oui" : "non");
    setOn(value);
  };
  return [on, set] as const;
}

/**
 * La version plus récente publiée sur GitHub, ou `null`. Seule la version de
 * l'app est envoyée ; la mise à jour est vérifiée (signature) avant d'être
 * installée.
 */
export function useUpdate(enabled: boolean) {
  return useQuery({
    queryKey: ["mise-a-jour"],
    queryFn: async () => (await check()) ?? null,
    enabled,
    staleTime: Infinity,
    retry: false,
    // Une instance de classe : à garder telle quelle.
    structuralSharing: false,
  });
}

/**
 * Sauvegarde, téléchargement, installation, redémarrage. Sans sauvegarde
 * (`backup: false`) quand la base n'a pas pu être ouverte.
 */
export function useInstallUpdate({ backup = true }: { backup?: boolean } = {}) {
  return useMutation({
    mutationFn: async (update: Update) => {
      if (backup) await commands.backupBeforeUpdate();
      await update.downloadAndInstall();
      await relaunch();
    },
  });
}
