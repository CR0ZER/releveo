import { LoaderCircle } from "lucide-react";
import { useState } from "react";
import { Amount } from "@/components/money/amount";
import { Button } from "@/components/ui/button";
import {
  Dialog,
  DialogClose,
  DialogContent,
  DialogDescription,
  DialogFooter,
  DialogHeader,
  DialogTitle,
} from "@/components/ui/dialog";
import { AccountDialog } from "@/features/comptes/account-dialog";
import { CsvMappingPanel } from "@/features/import-bancaire/csv-mapping";
import { PAYMENTS } from "@/features/releves/payments";
import { useAccounts, useBankImportPreview, useImportBankFile } from "@/features/wallet/queries";
import type {
  CsvMapping_Serialize as CsvMapping,
  ImportLine_Serialize as ImportLine,
  ImportOutcome,
  StatementPreview_Serialize as StatementPreview,
} from "@/lib/bindings";
import { errorMessage } from "@/lib/errors";
import { formatShortDay } from "@/lib/format";
import { cn } from "@/lib/utils";

const GUESS: Record<string, string> = {
  rule: "règle",
  history: "d'après l'historique",
  payee: "tiers reconnu",
  file: "catégorie du fichier",
};

const paymentLabel = (p: string) => PAYMENTS.find((m) => m.value === p)?.label;

/** `2026-11-01`, `2026-11-30` → « du 1er au 30 novembre 2026 ». */
function period(start: string | null, end: string | null) {
  if (!start || !end) return null;
  const f = (iso: string, withYear: boolean) =>
    new Intl.DateTimeFormat("fr-FR", {
      day: "numeric",
      month: "long",
      year: withYear ? "numeric" : undefined,
    })
      .format(new Date(`${iso}T12:00:00`))
      .replace(/^1 /, "1er ");
  return `du ${f(start, start.slice(0, 4) !== end.slice(0, 4))} au ${f(end, true)}`;
}

const NEW_ACCOUNT = "nouveau";

const plural = (n: number, one: string, many: string) => `${n} ${n > 1 ? many : one}`;

type Choices = {
  remember: boolean[];
  /** Créer les tiers et catégories du fichier qui manquent (oui par défaut). */
  createMissing: boolean[];
  /** Clé `relevé:ligne`. */
  skip: Set<string>;
  forceNew: Set<string>;
};

function LineRow({
  line,
  withYear,
  currency,
  included,
  forced,
  onToggle,
  onForce,
}: {
  line: ImportLine;
  /** Le fichier couvre plusieurs années : dates complètes. */
  withYear: boolean;
  currency: string;
  included: boolean;
  forced: boolean;
  onToggle: () => void;
  onForce: () => void;
}) {
  const duplicate = line.action === "duplicate";
  const matched = line.action === "matched" && !forced;
  return (
    <li
      className={cn(
        "grid grid-cols-[1.5rem_5.5rem_minmax(0,1fr)_minmax(0,16rem)_7rem] items-center gap-3 border-b border-border/50 px-3 py-2 text-[13px] last:border-0",
        (duplicate || !included) && "text-muted-foreground",
      )}
    >
      {duplicate ? (
        <span />
      ) : (
        <input
          type="checkbox"
          checked={included}
          onChange={onToggle}
          aria-label={`Importer « ${line.label} »`}
          className="size-4 accent-primary"
        />
      )}
      <span className="tabular">
        {withYear ? line.date.split("-").reverse().join("/") : formatShortDay(line.date)}
      </span>
      <span className="min-w-0">
        <span className={cn("block truncate", !included && "line-through")}>{line.label}</span>
        {paymentLabel(line.payment) && line.payment !== "none" && (
          <span className="block text-xs text-muted-foreground">{paymentLabel(line.payment)}</span>
        )}
      </span>
      <span className="min-w-0 text-xs">
        {duplicate ? (
          <span>Déjà importée</span>
        ) : matched && line.existing ? (
          <span className="flex flex-col">
            <span className="truncate">
              Déjà saisie le {formatShortDay(line.existing.date)}
              {(line.existing.payee ?? line.existing.memo) &&
                ` · ${line.existing.payee ?? line.existing.memo}`}
            </span>
            <Button
              type="button"
              size="sm"
              variant="outline"
              onClick={onForce}
              className="h-7 self-start px-2.5 text-[12.5px]"
            >
              C'est une autre opération
            </Button>
          </span>
        ) : forced ? (
          <span className="flex flex-col">
            <span>Sera importée à part</span>
            <Button
              type="button"
              size="sm"
              variant="outline"
              onClick={onForce}
              className="h-7 self-start px-2.5 text-[12.5px]"
            >
              Non, c'est la même
            </Button>
          </span>
        ) : (
          <span className="flex flex-col">
            <span className="truncate">
              {[
                line.payee,
                line.transferAccount
                  ? `Virement avec ${line.transferAccount}`
                  : line.splitCount > 0
                    ? `Ventilée en ${line.splitCount}`
                    : line.category?.replace(":", " / "),
              ]
                .filter(Boolean)
                .join(" · ") || <span className="text-muted-foreground">À catégoriser</span>}
            </span>
            {line.guess && <span className="text-muted-foreground">{GUESS[line.guess]}</span>}
            {line.expected && (
              <span className="text-muted-foreground">
                échéance « {line.expected.label} » du {formatShortDay(line.expected.date)}
              </span>
            )}
          </span>
        )}
      </span>
      <Amount
        cents={line.amount}
        currency={currency}
        signed
        tone={!duplicate && included}
        className="text-right font-medium"
      />
    </li>
  );
}

/** Le compte du fichier, tel qu'on peut le montrer. */
function bankAccountLabel(st: StatementPreview, format: string) {
  if (st.accountName) return `Compte « ${st.accountName} »`;
  if (st.accountHint) return `Compte bancaire •••• ${st.accountHint}`;
  return `Relevé ${format}`;
}

function rememberLabel(st: StatementPreview, format: string) {
  if (format === "CSV") return "Choisir ce compte d'office pour les prochains CSV de cette banque";
  if (st.accountName) return `Reconnaître le compte « ${st.accountName} » aux prochains imports`;
  return "Reconnaître ce compte bancaire aux prochains imports";
}

function StatementSection({
  st,
  si,
  format,
  choices,
  setChoices,
  onAccount,
}: {
  st: StatementPreview;
  si: number;
  format: string;
  choices: Choices;
  setChoices: (update: (c: Choices) => Choices) => void;
  onAccount: (id: number) => void;
}) {
  const [creating, setCreating] = useState(false);
  const accounts = useAccounts();
  const open = (accounts.data ?? []).filter((a) => !a.closed);
  const [showDuplicates, setShowDuplicates] = useState(false);
  const currency = open.find((a) => a.id === st.accountId)?.currency ?? st.currency ?? "EUR";
  const key = (l: ImportLine) => `${si}:${l.index}`;
  const toggle = (set: "skip" | "forceNew", k: string) =>
    setChoices((c) => {
      const next = new Set(c[set]);
      if (next.has(k)) next.delete(k);
      else next.add(k);
      return { ...c, [set]: next };
    });
  const visible = st.lines.filter((l) => showDuplicates || l.action !== "duplicate");
  const range = period(st.start, st.end);

  return (
    <section className="flex flex-col gap-3" aria-label={bankAccountLabel(st, format)}>
      <div className="flex flex-wrap items-end justify-between gap-3">
        <div className="flex flex-col gap-0.5">
          <p className="text-[14px] font-semibold">
            {bankAccountLabel(st, format)}
            {range && <span className="font-normal text-muted-foreground"> · {range}</span>}
          </p>
          {st.closingBalance !== null && st.closingOn && (
            <p className="text-xs text-muted-foreground">
              Solde indiqué par la banque au {formatShortDay(st.closingOn)} :{" "}
              <Amount cents={st.closingBalance} currency={currency} className="text-foreground" />
            </p>
          )}
          {st.openingBalance !== null && st.openingBalance !== 0 && (
            <p className="text-xs text-muted-foreground">
              Solde initial dans le fichier :{" "}
              <Amount cents={st.openingBalance} currency={currency} className="text-foreground" />
            </p>
          )}
        </div>
        <label className="flex items-center gap-2 text-sm">
          <span className="text-muted-foreground">Dans le compte</span>
          <select
            value={st.accountId ?? ""}
            onChange={(e) => {
              if (e.target.value === NEW_ACCOUNT) setCreating(true);
              else onAccount(Number(e.target.value));
            }}
            className={cn(
              "h-8 rounded-md border bg-transparent px-2 text-sm outline-none focus-visible:ring-2 focus-visible:ring-ring",
              st.accountId === null ? "border-expense/60" : "border-input",
            )}
          >
            <option value="" disabled>
              Choisis le compte
            </option>
            {open.map((a) => (
              <option key={a.id} value={a.id}>
                {a.name}
              </option>
            ))}
            <option value={NEW_ACCOUNT}>Nouveau compte…</option>
          </select>
        </label>
      </div>
      {creating && (
        <AccountDialog
          preset={{
            name: st.accountName ?? "",
            kind: /livret|épargne|epargne/i.test(st.accountName ?? "")
              ? "savings"
              : (st.kind ?? undefined),
            initialBalance: st.openingBalance,
          }}
          ownCategories={st.software}
          onClose={() => setCreating(false)}
          onSaved={onAccount}
        />
      )}

      {st.accountId !== null &&
        (st.accountKnown ? (
          <p className="-mt-1 text-xs text-muted-foreground">
            {format === "CSV"
              ? "Compte choisi d'office pour les CSV de cette banque."
              : "Compte reconnu : ce compte bancaire y est associé."}
          </p>
        ) : (
          <label className="-mt-1 flex items-center gap-2 text-xs text-muted-foreground">
            <input
              type="checkbox"
              checked={choices.remember[si] ?? true}
              onChange={(e) =>
                setChoices((c) => {
                  const remember = [...c.remember];
                  remember[si] = e.target.checked;
                  return { ...c, remember };
                })
              }
              className="size-3.5 accent-primary"
            />
            {rememberLabel(st, format)}
          </label>
        ))}

      {(st.newCategories.length > 0 || st.newPayees.length > 0) && (
        <label className="-mt-1 flex items-center gap-2 text-xs text-muted-foreground">
          <input
            type="checkbox"
            checked={choices.createMissing[si] ?? true}
            onChange={(e) =>
              setChoices((c) => {
                const createMissing = [...c.createMissing];
                createMissing[si] = e.target.checked;
                return { ...c, createMissing };
              })
            }
            className="size-3.5 accent-primary"
          />
          Créer dans Releveo ce qui manque :{" "}
          {[
            st.newCategories.length > 0 &&
              plural(st.newCategories.length, "catégorie", "catégories"),
            st.newPayees.length > 0 && `${st.newPayees.length} tiers`,
          ]
            .filter(Boolean)
            .join(" et ")}
        </label>
      )}

      <p className="flex flex-wrap gap-x-4 gap-y-1 text-[13px]">
        <span>
          <span className="font-semibold tabular">{st.newCount}</span> nouvelle
          {st.newCount > 1 ? "s" : ""}
        </span>
        <span>
          <span className="font-semibold tabular">{st.matchedCount}</span> déjà saisie
          {st.matchedCount > 1 ? "s" : ""}, à relier
        </span>
        {st.duplicateCount > 0 && (
          <Button
            type="button"
            size="sm"
            variant="outline"
            onClick={() => setShowDuplicates((v) => !v)}
            className="h-7 px-2.5 text-[12.5px]"
          >
            {st.duplicateCount} déjà importée{st.duplicateCount > 1 ? "s" : ""},{" "}
            {showDuplicates ? "masquer" : "afficher"}
          </Button>
        )}
      </p>

      <ul className="max-h-[46vh] overflow-y-auto rounded-xl border border-border bg-card">
        {visible.map((l) => (
          <LineRow
            key={l.index}
            line={l}
            withYear={st.start?.slice(0, 4) !== st.end?.slice(0, 4)}
            currency={currency}
            included={!choices.skip.has(key(l))}
            forced={choices.forceNew.has(key(l))}
            onToggle={() => toggle("skip", key(l))}
            onForce={() => toggle("forceNew", key(l))}
          />
        ))}
        {visible.length === 0 && (
          <li className="px-4 py-6 text-sm text-muted-foreground">
            Tout ce relevé est déjà dans Releveo.
          </li>
        )}
      </ul>
    </section>
  );
}

/**
 * Import d'un relevé bancaire : aperçu, choix du compte, puis import. Les
 * opérations arrivent « à pointer », comme avec HomeBank.
 */
export function BankImportDialog({
  path,
  onClose,
  onImported,
}: {
  path: string;
  onClose: () => void;
  onImported: (outcomes: ImportOutcome[]) => void;
}) {
  const [accounts, setAccounts] = useState<(number | null)[]>([]);
  const [csv, setCsv] = useState<CsvMapping | null>(null);
  const preview = useBankImportPreview(path, accounts, csv);
  const importer = useImportBankFile();
  const [choices, setChoices] = useState<Choices>({
    remember: [],
    createMissing: [],
    skip: new Set(),
    forceNew: new Set(),
  });
  const statements = preview.data?.statements ?? [];
  const format = preview.data?.format ?? "";
  const csvSetup = preview.data?.csv ?? null;

  const chooseCsv = (mapping: CsvMapping) => {
    setCsv(mapping);
    // Les lignes vont être relues : on repart des choix par défaut.
    setChoices((c) => ({ ...c, skip: new Set(), forceNew: new Set() }));
  };

  const chooseAccount = (si: number, id: number) => {
    setAccounts((a) => {
      const next = statements.map((s, i) => a[i] ?? s.accountId);
      next[si] = id;
      return next;
    });
    // Les lignes vont être reclassées : on repart des choix par défaut.
    setChoices((c) => ({
      ...c,
      skip: new Set([...c.skip].filter((k) => !k.startsWith(`${si}:`))),
      forceNew: new Set([...c.forceNew].filter((k) => !k.startsWith(`${si}:`))),
    }));
  };

  let created = 0;
  let linked = 0;
  statements.forEach((st, si) =>
    st.lines.forEach((l) => {
      const k = `${si}:${l.index}`;
      if (l.action === "duplicate" || choices.skip.has(k)) return;
      if (l.action === "matched" && !choices.forceNew.has(k)) linked += 1;
      else created += 1;
    }),
  );
  const ready = statements.length > 0 && statements.every((s) => s.accountId !== null);

  const submit = () => {
    const plans = statements.map((st, si) => {
      const indexes = (set: Set<string>) =>
        [...set].filter((k) => k.startsWith(`${si}:`)).map((k) => Number(k.split(":")[1]));
      return {
        statement: si,
        accountId: st.accountId ?? 0,
        remember: !st.accountKnown && (choices.remember[si] ?? true),
        createMissing: st.software && (choices.createMissing[si] ?? true),
        skip: indexes(choices.skip),
        forceNew: indexes(choices.forceNew),
      };
    });
    importer.mutate({ path, plans, csv: csvSetup?.mapping ?? null }, { onSuccess: onImported });
  };

  return (
    <Dialog open onOpenChange={(o) => !o && onClose()}>
      <DialogContent className="flex max-h-[92vh] flex-col sm:max-w-4xl">
        <DialogHeader>
          <DialogTitle>Importer un relevé</DialogTitle>
          <DialogDescription>
            {preview.data?.fileName ?? "Lecture du fichier…"} ·{" "}
            {statements.some((s) => s.software)
              ? "Export d'un logiciel de comptes : tiers, catégories et virements sont repris, et ce qui y était rapproché le reste."
              : "Les nouvelles opérations arrivent à pointer ; celles que tu avais déjà saisies sont reliées, sans doublon."}
          </DialogDescription>
        </DialogHeader>

        <div className="-mx-1 flex min-h-0 flex-col gap-8 overflow-y-auto px-1">
          {csvSetup && (
            <CsvMappingPanel setup={csvSetup} pending={preview.isFetching} onChange={chooseCsv} />
          )}
          {preview.isPending && (
            <p className="flex items-center gap-2 text-sm" role="status">
              <LoaderCircle className="size-4 animate-spin" aria-hidden="true" />
              Lecture du relevé…
            </p>
          )}
          {preview.error && (
            <p role="alert" className="text-sm text-expense">
              {errorMessage(preview.error)}
            </p>
          )}
          {statements.map((st, si) => (
            <StatementSection
              key={si}
              st={st}
              si={si}
              format={format}
              choices={choices}
              setChoices={setChoices}
              onAccount={(id) => chooseAccount(si, id)}
            />
          ))}
        </div>

        {importer.error && (
          <p role="alert" className="text-sm text-expense">
            {errorMessage(importer.error)} Rien n'a été importé.
          </p>
        )}
        <DialogFooter className="items-center gap-3 sm:justify-between">
          <p className="text-xs text-muted-foreground">
            {preview.data &&
              !ready &&
              (statements.length === 0
                ? csvSetup && "Indique les colonnes du fichier."
                : "Choisis le compte de chaque relevé.")}
          </p>
          <div className="flex gap-2">
            <DialogClose asChild>
              <Button variant="outline">Annuler</Button>
            </DialogClose>
            <Button
              disabled={
                !ready || importer.isPending || preview.isFetching || created + linked === 0
              }
              onClick={submit}
            >
              {created + linked === 0
                ? "Rien à importer"
                : [
                    created > 0 && `Importer ${created} opération${created > 1 ? "s" : ""}`,
                    linked > 0 && `${created > 0 ? "relier" : "Relier"} ${linked}`,
                  ]
                    .filter(Boolean)
                    .join(" et ")}
            </Button>
          </div>
        </DialogFooter>
      </DialogContent>
    </Dialog>
  );
}
