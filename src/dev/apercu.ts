/**
 * Aperçu dans un navigateur, sans Tauri : remplace les commandes Rust par les
 * réponses enregistrées dans `apercu.json`, générées depuis le portefeuille
 * FICTIF des tests (`cargo run -p releveo-import --example apercu_json`).
 *
 * Actif uniquement en développement, hors de l'app Tauri, et seulement si
 * l'URL contient `?apercu` (`?apercu=vide` pour l'écran d'import). Le relevé
 * bancaire proposé à l'import est l'OFX, ou `&releve=csv` / `&releve=qif`.
 */
import data from "./apercu.json";

type Args = Record<string, unknown> | undefined;

export function installApercu() {
  const params = new URLSearchParams(window.location.search);
  const mode = params.get("apercu");
  if (mode === null) return;
  const bankFile =
    ({ csv: "banque-a.csv", qif: "money.qif" } as Record<string, keyof typeof data.bankImport>)[
      params.get("releve") ?? ""
    ] ?? "exemple.ofx";
  let empty = mode === "vide";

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
  type Account = (typeof data.accountsAdmin)[number];
  let accounts: Account[] = empty ? [] : structuredClone(data.accountsAdmin);
  const sortAccounts = () =>
    accounts.sort((a, b) => Number(a.closed) - Number(b.closed) || a.position - b.position);
  const backups = [
    {
      fileName: "auto_2026-11-29.db",
      kind: "auto",
      createdAt: "2026-11-29T08:12:40",
      size: 184320,
    },
    {
      fileName: "auto_2026-11-28.db",
      kind: "auto",
      createdAt: "2026-11-28T19:02:11",
      size: 180224,
    },
    {
      fileName: "avant-reinitialisation_2026-11-28_18h40m02s.db",
      kind: "avant-reinitialisation",
      createdAt: "2026-11-28T18:40:02",
      size: 176128,
    },
    {
      fileName: "auto_2026-11-27.db",
      kind: "auto",
      createdAt: "2026-11-27T09:30:55",
      size: 172032,
    },
  ];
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
      schemaVersion: 3,
      dbCreatedAt: "2026-11-28T18:00:00Z",
    }),
    wallet_stats: () => (empty ? { ...data.walletStats, accounts: 0 } : data.walletStats),
    accounts: () => data.accounts,
    months: (a) => (data.months as Record<string, unknown>)[String(a?.accountId ?? "null")] ?? [],
    month_detail: (a) => {
      const detail = (data.monthDetail as Record<string, object>)[
        `${a?.month}|${a?.accountId ?? "null"}`
      ];
      // Un relevé de la banque importé pour novembre, sur le compte courant.
      return a?.month === "2026-11" && a?.accountId === 1
        ? {
            ...detail,
            bankCheck: { date: "2026-11-30", bankBalance: 212_166, pointedBalance: 223_666 },
          }
        : detail;
    },
    "plugin:dialog|open": (a) =>
      JSON.stringify(a ?? {}).includes("ofx") ? bankFile : "exemple.xhb",
    bank_import_preview: (a) => {
      const sets = data.bankImport[a?.path as keyof typeof data.bankImport];
      const chosen = (a?.accounts as (number | null)[] | undefined)?.some((x) => x != null);
      const preview = structuredClone(chosen ? sets.courant : sets.auto) as {
        csv: { mapping: unknown } | null;
      };
      // La correspondance choisie est reprise telle quelle (l'aperçu ne relit pas le fichier).
      if (preview.csv && a?.csv) preview.csv.mapping = a.csv;
      return preview;
    },
    import_bank_file: (a) => {
      const plans = a?.plans as { statement: number; skip: number[]; forceNew: number[] }[];
      const sets = data.bankImport[a?.path as keyof typeof data.bankImport];
      return plans.map((plan) => {
        const lines = sets.courant.statements[plan.statement].lines.filter(
          (l) => !plan.skip.includes(l.index),
        );
        const linked = lines.filter(
          (l) => l.action === "matched" && !plan.forceNew.includes(l.index),
        ).length;
        const created = lines.filter((l) => l.action !== "duplicate").length - linked;
        return { accountId: 1, created, linked, duplicates: 0, skipped: 0, months: ["2026-11"] };
      });
    },
    import_homebank: () => data.importReport,
    reset_wallet: () => "(aperçu)",
    categories: () => data.categories,
    // Les modifications ne sont pas conservées dans l'aperçu.
    set_status: (a) => (a?.transactionIds as unknown[] | undefined)?.length ?? 0,
    set_category: () => null,
    reconcile_transactions: (a) => (a?.transactionIds as unknown[] | undefined)?.length ?? 0,
    payees: () => payees,
    categories_admin: () => cats,
    accounts_admin: () => accounts,
    create_account: (a) => {
      const input = a?.input as Partial<Account> & { overdraftLimit: number | null };
      accounts.push({
        ...input,
        id: nextId++,
        currency: "EUR",
        closed: false,
        usage: 0,
        position: accounts.length + 1,
      } as Account);
      sortAccounts();
      empty = false;
      return nextId - 1;
    },
    update_account: (a) => {
      const account = accounts.find((x) => x.id === a?.accountId);
      if (account) Object.assign(account, a?.input);
      return null;
    },
    set_account_closed: (a) => {
      const account = accounts.find((x) => x.id === a?.accountId);
      if (account) account.closed = Boolean(a?.closed);
      sortAccounts();
      return null;
    },
    reorder_accounts: (a) => {
      (a?.accountIds as number[]).forEach((id, i) => {
        const account = accounts.find((x) => x.id === id);
        if (account) account.position = i + 1;
      });
      sortAccounts();
      return null;
    },
    delete_account: (a) => {
      accounts = accounts.filter((x) => x.id !== a?.accountId);
      return null;
    },
    backups: () => ({
      dir: "C:\\Users\\(aperçu)\\AppData\\Roaming\\com.releveo.desktop\\sauvegardes",
      kept: 30,
      items: backups,
    }),
    backup_now: () => {
      const now = new Date();
      const pad = (n: number) => String(n).padStart(2, "0");
      const iso = `${now.getFullYear()}-${pad(now.getMonth() + 1)}-${pad(now.getDate())}T${pad(now.getHours())}:${pad(now.getMinutes())}:${pad(now.getSeconds())}`;
      const fileName = `manuelle_${iso.replace("T", "_")}.db`;
      backups.unshift({ fileName, kind: "manuelle", createdAt: iso, size: 184320 });
      return fileName;
    },
    restore_backup: () => "avant-restauration_(aperçu).db",
    open_backups_folder: () => null,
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
