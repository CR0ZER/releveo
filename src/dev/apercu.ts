/**
 * Aperçu dans un navigateur, sans Tauri : remplace les commandes Rust par les
 * réponses enregistrées dans `apercu.json`, générées depuis le portefeuille
 * FICTIF des tests (`cargo run -p releveo-import --example apercu_json`).
 *
 * Actif uniquement en développement, hors de l'app Tauri, et seulement si
 * l'URL contient `?apercu` (`?apercu=vide` pour l'écran d'import). Le relevé
 * bancaire proposé à l'import est l'OFX, ou `&releve=csv` / `&releve=qif`.
 *
 * `?apercu=vitrine` : le portefeuille inventé des captures du README
 * (`vitrine.json`, quinze mois sur trois comptes), au lieu de celui des tests.
 */
import type { VeilleView_Serialize as VeilleView } from "@/lib/bindings";
import apercuData from "./apercu.json";
// En texte : TypeScript n'a pas à typer ce gros fichier, qui a la même forme.
import vitrineJson from "./vitrine.json?raw";

type Args = Record<string, unknown> | undefined;

export function installApercu() {
  const params = new URLSearchParams(window.location.search);
  const mode = params.get("apercu");
  if (mode === null) return;
  const vitrine = mode === "vitrine";
  const data: typeof apercuData = vitrine ? JSON.parse(vitrineJson) : apercuData;
  const today = (data as { today?: string }).today ?? "2026-11-30";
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
  let backupsDir: string | null = null;
  let veilleSeen = new Set<string>();
  const veilleDismissed = new Set<string>();
  let savedFilters = "[]";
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
  // Règles : modifiables le temps de la session ; l'aperçu d'une règle est
  // calculé sur les opérations de « Tous les comptes ».
  type RuleRow = (typeof data.rules)[number];
  let rules: RuleRow[] = structuredClone(data.rules) as RuleRow[];
  type Txn = {
    id: number;
    date: string;
    amount: number;
    memo: string | null;
    payee: string | null;
    category: string | null;
    accountName: string;
    accountId: number;
    status: string;
    pending: boolean;
  };
  const allTxns = () => {
    const byId = new Map<number, Txn>();
    for (const [key, detail] of Object.entries(data.monthDetail)) {
      if (!key.endsWith("|null")) continue;
      for (const t of (detail as { transactions: Txn[] }).transactions) byId.set(t.id, t);
    }
    return [...byId.values()].sort((a, b) => b.date.localeCompare(a.date));
  };
  type StatementIn = {
    accountId: number;
    startOn: string;
    startBalance: number;
    endOn: string;
    endBalance: number;
  };
  const statementCheck = (st: StatementIn) => {
    const counted = allTxns().filter(
      (t) => t.accountId === st.accountId && !t.pending && !["void", "remind"].includes(t.status),
    );
    const initial = data.accountsAdmin.find((x) => x.id === st.accountId)?.initialBalance ?? 0;
    const sum = (list: Txn[]) => list.reduce((n, t) => n + t.amount, 0);
    const startBalance = initial + sum(counted.filter((t) => t.date <= st.startOn));
    const endBalance = initial + sum(counted.filter((t) => t.date <= st.endOn));
    const inside = counted
      .filter((t) => t.date > st.startOn && t.date <= st.endOn)
      .sort((x, y) => x.date.localeCompare(y.date));
    const startGap = st.startBalance - startBalance;
    const endGap = st.endBalance - endBalance;
    const gap = endGap - startGap;
    const op = (t: Txn) => ({
      id: t.id,
      date: t.date,
      amount: t.amount,
      payee: t.payee,
      memo: t.memo,
    });
    const hints = [];
    if (gap !== 0) {
      const extra = inside.filter((t) => t.amount === -gap);
      if (extra.length) hints.push({ kind: "extra", amount: -gap, ops: extra.map(op) });
      const flipped = gap % 2 === 0 ? inside.filter((t) => t.amount === -gap / 2) : [];
      if (flipped.length)
        hints.push({ kind: "wrong_sign", amount: -gap / 2, ops: flipped.map(op) });
      if (gap % 9 === 0) hints.push({ kind: "digits", amount: gap, ops: [] });
      hints.push({ kind: "missing", amount: gap, ops: [] });
      const dupes = inside.filter((t) =>
        inside.some((u) => u.id !== t.id && u.date === t.date && u.amount === t.amount),
      );
      if (dupes.length) hints.push({ kind: "duplicate", amount: 0, ops: dupes.map(op) });
      hints.sort((x, y) => Number(x.ops.length === 0) - Number(y.ops.length === 0));
    }
    return {
      startBalance,
      endBalance,
      credits: sum(inside.filter((t) => t.amount > 0)),
      debits: -sum(inside.filter((t) => t.amount < 0)),
      count: inside.length,
      toReconcile: inside.filter((t) => t.status !== "reconciled").length,
      startGap,
      endGap,
      periodGap: gap,
      hints,
    };
  };
  const ruleFields = (input: Record<string, unknown>) => {
    const name = (id: unknown) => data.categories.find((c) => c.id === id)?.fullName ?? null;
    const payeeName = (id: unknown) => payees.find((p) => p.id === id)?.name ?? null;
    return {
      pattern: String(input.pattern),
      field: String(input.field),
      isRegex: Boolean(input.isRegex),
      caseSensitive: Boolean(input.caseSensitive),
      amount: (input.amount as number | null) ?? null,
      payeeId: (input.payeeId as number | null) ?? null,
      payee: payeeName(input.payeeId),
      payeeMode: String(input.payeeMode),
      categoryId: (input.categoryId as number | null) ?? null,
      category: name(input.categoryId),
      categoryMode: String(input.categoryMode),
      payment: (input.payment as string | null) ?? null,
      paymentMode: String(input.paymentMode),
      transferAccountId: (input.transferAccountId as number | null) ?? null,
      transferAccount: accounts.find((x) => x.id === input.transferAccountId)?.name ?? null,
      notes: (input.notes as string | null) || null,
      valid: true,
    };
  };
  // Échéances d'exemple, modifiables le temps de la session.
  type Schedule = {
    id: number;
    accountId: number | null;
    accountName: string | null;
    transferAccountName: string | null;
    amount: number;
    payee: string | null;
    categoryId: number | null;
    category: string | null;
    memo: string | null;
    payment: string;
    every: number;
    unit: string;
    ordinal: number | null;
    weekday: number | null;
    weekend: string;
    nextDate: string | null;
    nextEffective: string | null;
    remaining: number | null;
    splitCount: number;
    upcomingCount: number;
  };
  const schedule = (s: Partial<Schedule> & { id: number; amount: number; nextDate: string }) => ({
    accountId: 1,
    accountName: "Compte courant",
    transferAccountName: null,
    payee: null,
    categoryId: null,
    category: null,
    memo: null,
    payment: "direct_debit",
    every: 1,
    unit: "month",
    ordinal: null,
    weekday: null,
    weekend: "possible",
    nextEffective: s.nextDate,
    remaining: null,
    splitCount: 0,
    upcomingCount: 1,
    ...s,
  });
  let schedules: Schedule[] = vitrine
    ? [
        schedule({
          id: 1,
          amount: 253_140,
          payee: "Atelier Lumen",
          category: "Revenus:Salaire",
          memo: "Salaire",
          payment: "bank_transfer",
          nextDate: "2026-12-02",
        }),
        schedule({
          id: 2,
          amount: -78_000,
          payee: "Résidence Les Tilleuls",
          category: "Logement:Loyer",
          memo: "Loyer",
          nextDate: "2026-12-05",
        }),
        schedule({
          id: 3,
          amount: -1_740,
          payee: "Assurances du Lac",
          category: "Logement:Assurance habitation",
          nextDate: "2026-12-12",
        }),
        schedule({
          id: 4,
          amount: -1_349,
          payee: "StreamFlix",
          category: "Loisirs:Abonnements",
          nextDate: "2026-12-15",
        }),
      ]
    : [
        schedule({
          id: 1,
          amount: -65_000,
          payee: "Agence du Centre",
          category: "Logement",
          memo: "Loyer",
          nextDate: "2026-12-05",
          nextEffective: "2026-12-07",
          weekend: "after",
        }),
        schedule({
          id: 2,
          amount: -3_999,
          payee: "Orange",
          category: "Logement",
          memo: "Box internet",
          nextDate: "2026-12-08",
        }),
        schedule({
          id: 3,
          amount: 245_000,
          payee: "Employeur",
          category: "Salaire",
          payment: "bank_transfer",
          nextDate: "2026-12-25",
          ordinal: -1,
          weekday: 5,
        }),
        schedule({
          id: 4,
          amount: -12_000,
          memo: "Assurance auto",
          every: 3,
          nextDate: "2027-01-15",
          upcomingCount: 0,
          remaining: 4,
        }),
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
      const raw = (data.monthDetail as Record<string, { transactions?: Txn[] }>)[
        `${a?.month}|${a?.accountId ?? "null"}`
      ];
      // Pour l'aperçu : un drapeau sur les courses, une opération en attente.
      const detail = raw && {
        ...raw,
        transactions: vitrine
          ? raw.transactions
          : raw.transactions?.map((t) =>
              t.id === 7 ? { ...t, flag: "orange" } : t.id === 13 ? { ...t, pending: true } : t,
            ),
      };
      // Un relevé de la banque importé pour novembre, sur le compte courant.
      return a?.month === "2026-11" && a?.accountId === 1
        ? {
            ...detail,
            bankCheck: (data as { bankCheck?: unknown }).bankCheck ?? {
              date: "2026-11-30",
              bankBalance: 212_166,
              pointedBalance: 223_666,
            },
          }
        : detail;
    },
    // Veille : la vue calculée par le Rust, avec les choix de la session.
    veille: () => {
      const view = (data as unknown as { veille: VeilleView }).veille;
      const subscriptions = view.subscriptions.filter((s) => !veilleDismissed.has(s.key));
      const signals = view.signals
        .filter((s) => !s.subscriptionKey || !veilleDismissed.has(s.subscriptionKey))
        .map((s) => ({ ...s, seen: veilleSeen.has(s.key) }));
      const active = subscriptions.filter((s) => s.active);
      return {
        ...view,
        subscriptions,
        signals,
        monthlyTotal: active.reduce((n, s) => n + s.monthly, 0),
        yearlyTotal: active.reduce((n, s) => n + s.yearly, 0),
        unseen: signals.filter((s) => !s.seen).length,
      };
    },
    set_veille_seen: (a) => {
      veilleSeen = new Set(a?.keys as string[]);
      return null;
    },
    dismiss_subscription: (a) => {
      veilleDismissed.add(a?.key as string);
      return null;
    },
    "plugin:dialog|open": (a) => {
      const options = JSON.stringify(a ?? {});
      if (options.includes('"directory":true')) return "D:\\OneDrive\\Releveo";
      return options.includes("ofx") ? bankFile : "exemple.xhb";
    },
    // Une version plus récente, pour voir le bandeau.
    startup_problem: () =>
      mode === "base-recente" || mode === "base-illisible"
        ? {
            newerDatabase: mode === "base-recente",
            message:
              mode === "base-recente"
                ? "la base vient d'une version plus récente de Releveo (schéma 5, cette version lit jusqu'au schéma 4)"
                : "erreur SQLite : file is not a database",
            appVersion: "0.3.1",
            dbPath: "%APPDATA%/com.releveo.desktop/releveo.db",
          }
        : null,
    open_latest_release: () => null,
    "plugin:updater|check": () => ({
      rid: 1,
      currentVersion: "0.1.0",
      version: "0.2.0",
      date: "2026-12-15T10:00:00Z",
      body: "Rapports",
      rawJson: {},
    }),
    backup_before_update: () => "avant-mise-a-jour_(aperçu).db",
    "plugin:dialog|save": () => "C:\\Users\\(aperçu)\\Documents\\export",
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
    rules: () => rules,
    schedules: () => schedules,
    filter_transactions: (a) => {
      // Aperçu : période, sens, texte et comptes seulement.
      const f = a?.filter as {
        from: string | null;
        to: string | null;
        kind: string;
        text: string;
        accountIds: number[];
      };
      const words = f.text.toLowerCase().split(/\s+/).filter(Boolean);
      const rows = allTxns().filter((t) => {
        const tt = t as Txn & { accountId: number; isTransfer: boolean; status: string };
        if (tt.isTransfer || tt.status === "void") return false;
        if (f.from && t.date < f.from) return false;
        if (f.to && t.date > f.to) return false;
        if (f.kind === "expense" && t.amount >= 0) return false;
        if (f.kind === "income" && t.amount <= 0) return false;
        if (f.accountIds.length && !f.accountIds.includes(tt.accountId)) return false;
        const text = [t.payee, t.memo, t.category].join(" ").toLowerCase();
        return words.every((w) => text.includes(w));
      });
      const sum = (list: Txn[], side: "income" | "expense") =>
        list.reduce(
          (n, t) => n + (side === "income" ? Math.max(t.amount, 0) : Math.max(-t.amount, 0)),
          0,
        );
      const group = (key: (t: Txn) => string | null) => {
        const map = new Map<string | null, Txn[]>();
        for (const t of rows) map.set(key(t), [...(map.get(key(t)) ?? []), t]);
        return [...map.entries()].map(([name, list], i) => ({
          id: name === null ? null : 900 + i,
          parentId: null,
          name,
          income: sum(list, "income"),
          expense: sum(list, "expense"),
          count: list.length,
        }));
      };
      const byMonth = new Map<string, Txn[]>();
      for (const t of rows)
        byMonth.set(t.date.slice(0, 7), [...(byMonth.get(t.date.slice(0, 7)) ?? []), t]);
      const byDay = new Map<string, Txn[]>();
      for (const t of rows) byDay.set(t.date, [...(byDay.get(t.date) ?? []), t]);
      return {
        categories: group((t) => t.category?.split(":")[0] ?? null).sort(
          (x, y) => y.expense + y.income - x.expense - x.income,
        ),
        payees: group((t) => t.payee).sort((x, y) => y.expense + y.income - x.expense - x.income),
        months: [...byMonth.entries()]
          .sort(([x], [y]) => x.localeCompare(y))
          .map(([month, list]) => ({
            month,
            income: sum(list, "income"),
            expense: sum(list, "expense"),
          })),
        days: [...byDay.entries()]
          .sort(([x], [y]) => x.localeCompare(y))
          .map(([date, list]) => ({
            date,
            income: sum(list, "income"),
            expense: sum(list, "expense"),
          })),
        rows: rows.slice(0, 500),
        count: rows.length,
        income: rows.filter((t) => t.amount > 0).reduce((n, t) => n + t.amount, 0),
        expense: -rows.filter((t) => t.amount < 0).reduce((n, t) => n + t.amount, 0),
      };
    },
    budget_view: (a) => {
      const view = a?.month == null ? data.budget.year : data.budget.month;
      return { ...view, year: a?.year, month: a?.month ?? null };
    },
    set_budget: () => null,
    remove_budget: () => null,
    // Courbe du solde : calculée sur les opérations de l'aperçu, avec une
    // échéance fictive de loyer chaque mois pour la prévision.
    balance_history: (a) => {
      const accountId = a?.accountId as number | null;
      // Tous les comptes en euros, ouverts (le portefeuille des tests en a un en dollars).
      const ids =
        accountId === null
          ? data.accountsAdmin.filter((x) => !x.closed && x.currency === "EUR").map((x) => x.id)
          : [accountId];
      const acc = data.accountsAdmin.filter((x) => ids.includes(x.id));
      const initial = acc.reduce((n, x) => n + x.initialBalance, 0);
      const overdraft = accountId === null ? null : (acc[0]?.overdraftLimit ?? null);
      const changes = new Map<string, number>();
      for (const t of allTxns())
        if (ids.includes(t.accountId) && !t.pending && !["void", "remind"].includes(t.status))
          changes.set(t.date, (changes.get(t.date) ?? 0) + t.amount);
      const dates = [...changes.keys()].sort();
      const iso = (d: Date) =>
        `${d.getFullYear()}-${String(d.getMonth() + 1).padStart(2, "0")}-${String(d.getDate()).padStart(2, "0")}`;
      const parse = (s: string) => {
        const [y, m, d] = s.split("-").map(Number);
        return new Date(y, m - 1, d);
      };
      // Comme le Rust : le passé s'arrête à la dernière opération saisie.
      const lastOp = dates.filter((d) => d <= today).at(-1) ?? today;
      const to = [a?.to as string | null, today, lastOp].filter(Boolean).sort()[0] as string;
      const from = (a?.from as string | null) ?? dates[0] ?? today;
      let balance =
        initial + dates.filter((d) => d < from).reduce((n, d) => n + changes.get(d)!, 0);
      const points: { date: string; balance: number; forecast: boolean }[] = [];
      let lowest = null as null | { date: string; balance: number; forecast: boolean };
      let daysBelow = 0;
      const walk = (start: string, end: string, extra: Map<string, number>, forecast: boolean) => {
        let low = null as null | { date: string; balance: number; forecast: boolean };
        let below = 0;
        for (
          let d = parse(start);
          iso(d) <= end;
          d = new Date(d.getFullYear(), d.getMonth(), d.getDate() + 1)
        ) {
          const day = iso(d);
          const change = (forecast ? 0 : (changes.get(day) ?? 0)) + (extra.get(day) ?? 0);
          balance += change;
          const p = { date: day, balance, forecast };
          if (change !== 0 || day === start || day === end) points.push(p);
          if (!low || balance < low.balance) low = p;
          if (overdraft !== null && balance < overdraft) below += 1;
        }
        return [low, below] as const;
      };
      if (from <= to) [lowest, daysBelow] = walk(from, to, new Map(), false);
      const months = Number(a?.forecastMonths ?? 0);
      let forecastLowest = null;
      let forecastDaysBelow = 0;
      if (months > 0 && to === today) {
        const rent = new Map<string, number>();
        for (let m = 1; m <= months; m++)
          if (ids.includes(1)) rent.set(iso(new Date(2026, 10 + m, 5)), -78_000);
        [forecastLowest, forecastDaysBelow] = walk(
          "2026-12-01",
          iso(new Date(2026, 10 + months, 30)),
          rent,
          true,
        );
      }
      return { points, overdraft, lowest, daysBelow, forecastLowest, forecastDaysBelow, today };
    },
    years: (a) => (data.years as Record<string, unknown>)[String(a?.accountId ?? "null")] ?? [],
    year_detail: (a) => {
      const detail = (data.yearDetail as Record<string, unknown>)[
        `${a?.year}|${a?.accountId ?? "null"}`
      ];
      if (!detail) throw { message: "année absente de l'aperçu" };
      return detail;
    },
    insert_due_schedules: () => ({ count: 0, labels: [] }),
    save_schedule: (a) => {
      const i = a?.input as Record<string, unknown>;
      const fields = {
        accountId: Number(i.accountId),
        accountName: accounts.find((x) => x.id === i.accountId)?.name ?? null,
        amount: Number(i.amount),
        payee: (i.payee as string) || null,
        categoryId: (i.categoryId as number | null) ?? null,
        category: data.categories.find((c) => c.id === i.categoryId)?.fullName ?? null,
        memo: (i.memo as string) || null,
        payment: String(i.payment),
        every: Number(i.every),
        unit: String(i.unit),
        ordinal: (i.ordinal as number | null) ?? null,
        weekday: (i.weekday as number | null) ?? null,
        weekend: String(i.weekend),
        nextDate: String(i.nextDate),
        nextEffective: String(i.nextDate),
        remaining: (i.remaining as number | null) ?? null,
      };
      if (a?.scheduleId != null) {
        const s = schedules.find((x) => x.id === a.scheduleId);
        if (s) Object.assign(s, fields);
      } else {
        schedules.push(schedule({ id: nextId++, ...fields }));
      }
      schedules.sort((x, y) => String(x.nextDate).localeCompare(String(y.nextDate)));
      return null;
    },
    delete_schedule: (a) => {
      schedules = schedules.filter((s) => s.id !== a?.scheduleId);
      return null;
    },
    skip_schedule: () => null,
    insert_schedule_now: () => null,
    rule_preview: (a) => {
      const r = ruleFields(a?.input as Record<string, unknown>);
      if (r.isRegex) {
        try {
          new RegExp(r.pattern);
        } catch {
          throw { message: "expression régulière invalide" };
        }
      }
      const test = (text: string) =>
        r.isRegex
          ? new RegExp(r.pattern, r.caseSensitive ? "" : "i").test(text)
          : r.caseSensitive
            ? text.includes(r.pattern)
            : text.toLowerCase().includes(r.pattern.toLowerCase());
      const lines = allTxns()
        .filter((t) => test((r.field === "payee" ? t.payee : t.memo) ?? ""))
        .filter((t) => r.amount === null || t.amount === r.amount)
        .map((t) => {
          const pick = (mode: string, value: string | null, current: string | null) =>
            mode === "overwrite" || (mode === "if_empty" && current === null) ? value : current;
          const newTransfer =
            r.transferAccountId !== null && r.transferAccount !== t.accountName
              ? r.transferAccount
              : null;
          const newCategory = newTransfer ? null : pick(r.categoryMode, r.category, t.category);
          const newPayee = pick(r.payeeMode, r.payee, t.payee);
          return {
            id: t.id,
            date: t.date,
            accountName: t.accountName,
            amount: t.amount,
            label: t.memo ?? "",
            payee: t.payee,
            category: t.category,
            newPayee,
            newCategory,
            newTransfer,
            changes: newTransfer !== null || newCategory !== t.category || newPayee !== t.payee,
          };
        })
        .sort((x, y) => Number(y.changes) - Number(x.changes));
      return {
        matched: lines.length,
        changed: lines.filter((l) => l.changes).length,
        lines: lines.slice(0, 100),
      };
    },
    rule_draft: (a) => {
      const t = allTxns().find((x) => x.id === a?.transactionId);
      const label = t?.memo ?? t?.payee ?? "";
      const words = label
        .split(/[\s/*]+/)
        .filter((w) => w && !/\d/.test(w) && !["CB", "PRLV", "SEPA", "VIR"].includes(w));
      return {
        label,
        pattern: words.slice(0, 2).join(" ") || label,
        payeeId: payees.find((p) => p.name === t?.payee)?.id ?? null,
        categoryId: data.categories.find((c) => c.fullName === t?.category)?.id ?? null,
        payment: null,
        transferAccountId: null,
      };
    },
    save_rule: (a) => {
      const fields = ruleFields(a?.input as Record<string, unknown>);
      if (a?.ruleId != null) {
        const r = rules.find((x) => x.id === a.ruleId);
        if (r) Object.assign(r, fields);
      } else {
        rules.unshift({ id: nextId++, ...fields } as RuleRow);
      }
      return 0;
    },
    delete_rule: (a) => {
      rules = rules.filter((r) => r.id !== a?.ruleId);
      return null;
    },
    reorder_rules: (a) => {
      const ids = a?.ruleIds as number[];
      rules = ids.map((id) => rules.find((r) => r.id === id)).filter((r): r is RuleRow => !!r);
      return null;
    },
    apply_rules: (a) => (a?.transactionIds as unknown[] | undefined)?.length ?? 0,
    transaction_detail: (a) => {
      const t = allTxns().find((x) => x.id === a?.transactionId) as
        | (Txn & {
            status: string;
            payment: string;
            number: string | null;
            accountId: number;
            isTransfer: boolean;
            splitCount: number;
          })
        | undefined;
      if (!t) throw { message: "opération introuvable" };
      const category = data.categories.find((c) => c.fullName === t.category);
      return {
        id: t.id,
        accountId: t.accountId,
        date: t.date,
        amount: t.amount,
        payee: t.payee,
        categoryId: category?.id ?? null,
        memo: t.memo,
        number: t.number,
        status: t.status,
        payment: t.payment,
        splits:
          t.splitCount > 0
            ? [
                {
                  categoryId: 2,
                  category: "Alimentation:Courses",
                  amount: Math.round(t.amount * 0.6),
                  memo: "nourriture",
                },
                {
                  categoryId: 3,
                  category: "Logement",
                  amount: t.amount - Math.round(t.amount * 0.6),
                  memo: null,
                },
              ]
            : [],
        transferAccountId: t.isTransfer ? (t.accountId === 1 ? 2 : 1) : null,
        transferReconciled: false,
      };
    },
    search_transactions: (a) => {
      const words = String(a?.query ?? "")
        .toLowerCase()
        .normalize("NFD")
        .replace(/[\u0300-\u036f]/g, "")
        .split(/\s+/)
        .filter(Boolean);
      const rows = allTxns().filter((t) => {
        const text = [t.payee, t.memo, t.category, t.accountName]
          .join(" ")
          .toLowerCase()
          .normalize("NFD")
          .replace(/[\u0300-\u036f]/g, "");
        return words.every((w) => text.includes(w));
      });
      return { rows: rows.slice(0, 300), total: rows.length };
    },
    edit_transactions: (a) => ({
      changed: (a?.transactionIds as unknown[] | undefined)?.length ?? 0,
      keptCategory: 0,
    }),
    // Les modifications ne sont pas conservées dans l'aperçu.
    set_status: (a) => (a?.transactionIds as unknown[] | undefined)?.length ?? 0,
    set_category: () => null,
    reconcile_transactions: (a) => (a?.transactionIds as unknown[] | undefined)?.length ?? 0,
    set_flag: (a) => (a?.transactionIds as unknown[] | undefined)?.length ?? 0,
    approve_pending: (a) => (a?.transactionIds as unknown[] | undefined)?.length ?? 0,
    ignore_duplicate: () => null,
    link_as_transfer: () => null,
    saved_filters: () => savedFilters,
    set_saved_filters: (a) => {
      savedFilters = String(a?.json ?? "[]");
      return null;
    },
    export_list_csv: () => 12,
    import_list_csv: () => ({
      added: 3,
      existing: 9,
      skipped: ["ligne 7 : catégorie « Vacances » inconnue"],
    }),
    export_report_csv: (a) => Math.max(0, ((a?.rows as unknown[] | undefined)?.length ?? 1) - 1),
    unlink_transfer: () => null,
    align_transfer_amount: () => null,
    // Contrepartie déjà présente : un versement du livret, pour un virement de 150 €.
    transfer_candidates: (a) =>
      a?.accountId === 2 && a?.amount === -15_000
        ? [
            {
              id: 9101,
              accountId: 2,
              accountName: "Livret",
              date: a.date,
              amount: 15_000,
              payee: null,
              memo: "VIR RECU",
              status: "cleared",
            },
          ]
        : [],
    // Virements à vérifier : une moitié seule et un écart de montant, pour l'aperçu.
    transfer_issues: (a) => {
      if (a?.accountId !== 1) return [];
      const op = (id: number, accountId: number, date: string, amount: number, memo: string) => ({
        id,
        accountId,
        accountName: accountId === 1 ? "Compte courant" : "Livret",
        date,
        amount,
        payee: null,
        memo,
        status: "none",
      });
      return [
        {
          kind: "orphan",
          op: op(9201, 1, "2026-11-18", -5_000, "VIR EPARGNE"),
          pair: null,
          candidate: op(9202, 2, "2026-11-19", 5_000, "VIR RECU"),
        },
        {
          kind: "amount",
          op: op(9203, 1, "2026-10-12", -20_000, "Épargne"),
          pair: op(9204, 2, "2026-10-12", 19_000, "Épargne"),
          candidate: null,
        },
      ];
    },
    ignore_wrong_sign: () => null,
    // Vérification : doublons (même montant, 3 jours) et sens des catégories,
    // calculés sur les opérations de l'aperçu, plus un doublon fictif.
    account_checks: (a) => {
      const ops = allTxns().filter((t) => t.accountId === a?.accountId && t.status !== "void");
      const op = (t: Txn) => ({
        id: t.id,
        date: t.date,
        amount: t.amount,
        payee: t.payee,
        memo: t.memo,
        category: t.category,
        status: t.status,
        pending: t.pending,
      });
      const duplicates = [];
      for (const [i, x] of ops.entries())
        for (const y of ops.slice(i + 1))
          if (
            x.amount === y.amount &&
            Math.abs(Date.parse(x.date) - Date.parse(y.date)) <= 3 * 86_400_000
          )
            duplicates.push({ first: op(x), second: op(y), daysApart: 0 });
      const courses = ops.find((t) => t.id === 7);
      if (courses)
        duplicates.push({
          first: { ...op(courses), id: 9001, date: "2026-11-04" },
          second: op(courses),
          daysApart: 2,
        });
      const kind = (name: string | null) => data.categories.find((c) => c.fullName === name)?.kind;
      const wrongSign = ops
        .filter(
          (t) =>
            (kind(t.category) === "income" && t.amount < 0) ||
            (kind(t.category) === "expense" && t.amount > 0),
        )
        .map(op);
      // Un remboursement rangé en Loisirs (catégorie de dépense), pour l'aperçu.
      wrongSign.push({
        id: 9002,
        date: "2026-11-08",
        amount: 1_500,
        payee: "Cinéma",
        memo: "Remboursement place",
        category: "Loisirs",
        status: "none",
        pending: false,
      });
      return { duplicates, wrongSign };
    },
    // Rapprochement par relevé : calculé sur les opérations de l'aperçu (sans
    // les pistes « chiffres inversés » et « hors du relevé »).
    statement_start: () => ({ startOn: "2026-10-11", startBalance: null }),
    statement_check: (a) => statementCheck(a?.statement as StatementIn),
    reconcile_statement: (a) => statementCheck(a?.statement as StatementIn).toReconcile,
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
      dir: backupsDir ?? "C:\\Users\\(aperçu)\\AppData\\Roaming\\com.releveo.desktop\\sauvegardes",
      chosen: backupsDir,
      chosenMissing: false,
      kept: 10,
      items: backups,
    }),
    set_backups_dir: (a) => {
      backupsDir = (a?.path as string | null) ?? null;
      return backupsDir ? "manuelle_(aperçu).db" : null;
    },
    export_xhb: () => data.walletStats.transactions,
    export_qif: () => data.walletStats.transactions,
    export_csv: (a) => (a?.filter ? 42 : data.walletStats.transactions),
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
