/**
 * Aperçu dans un navigateur, sans Tauri : remplace les commandes Rust par les
 * réponses enregistrées dans `apercu.json`, générées depuis le portefeuille
 * FICTIF des tests (`cargo run -p releveo-import --example apercu_json`).
 *
 * Actif uniquement en développement, hors de l'app Tauri, et seulement si
 * l'URL contient `?apercu` (`?apercu=vide` pour l'écran d'import).
 */
import data from "./apercu.json";

type Args = Record<string, unknown> | undefined;

export function installApercu() {
  const mode = new URLSearchParams(window.location.search).get("apercu");
  if (mode === null) return;
  const empty = mode === "vide";

  const handlers: Record<string, (args: Args) => unknown> = {
    app_info: () => ({
      version: "0.1.0",
      dbPath: "(aperçu)",
      schemaVersion: 2,
      dbCreatedAt: "2026-11-28T18:00:00Z",
    }),
    wallet_stats: () => (empty ? { ...data.walletStats, accounts: 0 } : data.walletStats),
    accounts: () => data.accounts,
    months: (a) => (data.months as Record<string, unknown>)[String(a?.accountId ?? "null")] ?? [],
    month_detail: (a) =>
      (data.monthDetail as Record<string, unknown>)[`${a?.month}|${a?.accountId ?? "null"}`],
    "plugin:dialog|open": () => "exemple.xhb",
    import_homebank: () => data.importReport,
    reset_wallet: () => "(aperçu)",
    categories: () => data.categories,
    // Les modifications ne sont pas conservées dans l'aperçu.
    set_status: (a) => (a?.transactionIds as unknown[] | undefined)?.length ?? 0,
    set_category: () => null,
    reconcile_transactions: (a) => (a?.transactionIds as unknown[] | undefined)?.length ?? 0,
    payees: () => data.payees,
    create_transaction: () => 999,
    update_transaction: () => null,
    delete_transactions: (a) => (a?.transactionIds as unknown[] | undefined)?.length ?? 0,
  };

  (window as unknown as { __TAURI_INTERNALS__: unknown }).__TAURI_INTERNALS__ = {
    invoke: async (cmd: string, args: Args) => {
      const handler = handlers[cmd];
      if (!handler) throw { message: `commande « ${cmd} » absente de l'aperçu` };
      return handler(args);
    },
    transformCallback: () => 0,
  };
}
