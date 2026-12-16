import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import {
  commands,
  type SignalDto_Serialize as Signal,
  type SubscriptionDto_Serialize as Subscription,
  type VeilleView_Serialize as VeilleView,
} from "@/lib/bindings";

export type { Signal, Subscription, VeilleView };

/** Sous le préfixe du portefeuille : un import ou une saisie la recalcule. */
const KEY = ["wallet", "veille"] as const;

export function useVeille(enabled = true) {
  return useQuery({ queryKey: KEY, queryFn: () => commands.veille(), enabled });
}

/** Les signalements affichés sont vus (la pastille de l'onglet se vide).
 * `unseen` : ceux qui ne l'étaient pas encore, pour les repérer à l'écran. */
export function useMarkSeen() {
  const client = useQueryClient();
  return useMutation({
    mutationFn: ({ keys }: { keys: string[]; unseen: string[] }) => commands.setVeilleSeen(keys),
    onSuccess: () => client.invalidateQueries({ queryKey: KEY }),
  });
}

/** « Ce n'est pas un abonnement. » */
export function useDismissSubscription() {
  const client = useQueryClient();
  return useMutation({
    mutationFn: (key: string) => commands.dismissSubscription(key),
    onSuccess: () => client.invalidateQueries({ queryKey: KEY }),
  });
}
