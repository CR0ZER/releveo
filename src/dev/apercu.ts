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

  // Référentiels modifiables le temps de la session, pour essayer les écrans.
  type Cat = (typeof data.categoriesAdmin)[number];
  type Payee = Omit<(typeof data.payees)[number], "defaultCategoryId" | "defaultPayment"> & {
    defaultCategoryId: number | null;
    defaultPayment: string | null;
  };
  type Tag = (typeof data.tagsAdmin)[number];
  let cats: Cat[] = structuredClone(data.categoriesAdmin);
  let payees: Payee[] = structuredClone(data.payees);
  let tags: Tag[] = structuredClone(data.tagsAdmin);
  let nextId = 1000;
  const fullName = (c: Cat) => {
    const parent = cats.find((p) => p.id === c.parentId);
    return parent ? `${parent.name}:${c.name}` : c.name;
  };
  const refreshCats = () => {
    for (const c of cats) {
      c.fullName = fullName(c);
      c.children = cats.filter((k) => k.parentId === c.id).length;
    }
    cats.sort((a, b) => a.fullName.localeCompare(b.fullName, "fr"));
  };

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
    payees: () => payees,
    categories_admin: () => cats,
    create_category: (a) => {
      const parent = cats.find((c) => c.id === a?.parentId);
      cats.push({
        id: nextId++,
        parentId: parent?.id ?? null,
        name: String(a?.name).trim(),
        fullName: "",
        kind: parent?.kind ?? String(a?.kindName),
        hidden: false,
        usage: 0,
        otherUsage: 0,
        children: 0,
      });
      refreshCats();
      return nextId - 1;
    },
    update_category: (a) => {
      const c = cats.find((x) => x.id === a?.categoryId);
      if (c) Object.assign(c, { name: a?.name, hidden: a?.hidden, kind: a?.kindName });
      for (const k of cats.filter((x) => x.parentId === c?.id)) k.kind = String(a?.kindName);
      refreshCats();
      return null;
    },
    merge_categories: (a) => {
      const from = cats.find((x) => x.id === a?.from);
      const into = cats.find((x) => x.id === a?.into);
      if (from && into) into.usage += from.usage;
      for (const k of cats.filter((x) => x.parentId === a?.from)) k.parentId = Number(a?.into);
      cats = cats.filter((x) => x.id !== a?.from);
      refreshCats();
      return null;
    },
    delete_category: (a) => {
      cats = cats.filter((x) => x.id !== a?.categoryId);
      refreshCats();
      return null;
    },
    create_payee: (a) => {
      payees.push({
        id: nextId++,
        name: String(a?.name).trim(),
        defaultCategoryId: null,
        defaultPayment: null,
        hidden: false,
        usage: 0,
      });
      return nextId - 1;
    },
    update_payee: (a) => {
      const p = payees.find((x) => x.id === a?.payeeId);
      if (p) Object.assign(p, a?.input);
      return null;
    },
    merge_payees: (a) => {
      const from = payees.find((x) => x.id === a?.from);
      const into = payees.find((x) => x.id === a?.into);
      if (from && into) into.usage += from.usage;
      payees = payees.filter((x) => x.id !== a?.from);
      return null;
    },
    delete_unused_payees: (a) => {
      const ids = a?.payeeIds as number[];
      const before = payees.length;
      payees = payees.filter((x) => !ids.includes(x.id) || x.usage > 0);
      return before - payees.length;
    },
    tags_admin: () => tags,
    create_tag: (a) => {
      tags.push({ id: nextId++, name: String(a?.name).trim(), usage: 0 });
      return nextId - 1;
    },
    rename_tag: (a) => {
      const t = tags.find((x) => x.id === a?.tagId);
      if (t) t.name = String(a?.name);
      return null;
    },
    merge_tags: (a) => {
      tags = tags.filter((x) => x.id !== a?.from);
      return null;
    },
    delete_tag: (a) => {
      tags = tags.filter((x) => x.id !== a?.tagId);
      return null;
    },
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
