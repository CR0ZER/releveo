import { useQuery } from "@tanstack/react-query";
import { useNavigate } from "@tanstack/react-router";
import { ChevronDown, Download, EyeOff, LoaderCircle, Printer } from "lucide-react";
import { useState } from "react";
import { Amount } from "@/components/money/amount";
import { Button } from "@/components/ui/button";
import {
  DropdownMenu,
  DropdownMenuContent,
  DropdownMenuItem,
  DropdownMenuSeparator,
  DropdownMenuTrigger,
} from "@/components/ui/dropdown-menu";
import { BalanceView } from "@/features/analyse/balance-view";
import { FavoritesMenu } from "@/features/analyse/favorites";
import { decimal, exportReport, printPage } from "@/features/analyse/report-export";
import { Breakdown } from "@/features/analyse/breakdown";
import { FilterBar } from "@/features/analyse/filter-bar";
import {
  type FilterState,
  rememberedFilter,
  periodRange,
  rememberFilter,
  toInput,
} from "@/features/analyse/filters";
import { requestOpen } from "@/features/releves/open-request";
import { useExportFiltered } from "@/features/sauvegardes/export";
import { commands } from "@/lib/bindings";
import { errorMessage } from "@/lib/errors";
import { parseIsoDate } from "@/lib/format";
import { monthTitle } from "@/lib/months";
import { cn } from "@/lib/utils";

const DAY = new Intl.DateTimeFormat("fr-FR", { day: "numeric", month: "short", year: "numeric" });

type Tab = "operations" | "balance";

type Result = Awaited<ReturnType<typeof commands.filterTransactions>>;
const HEADER = ["Entrées", "Sorties", "Bilan"];
const money = (b: { income: number; expense: number }) => [
  decimal(b.income),
  decimal(b.expense),
  decimal(b.income - b.expense),
];

/** Les totaux par catégorie : principales, puis leurs sous-catégories. */
function categoryRows(r: Result): string[][] {
  const names = new Map(r.categories.map((c) => [c.id, c.name ?? "Sans catégorie"]));
  return [
    ["Catégorie", ...HEADER, "Opérations"],
    ...r.categories.map((c) => [
      c.parentId !== null
        ? `${names.get(c.parentId) ?? ""} / ${c.name ?? ""}`
        : (c.name ?? "Sans catégorie"),
      ...money(c),
      String(c.count),
    ]),
  ];
}

function payeeRows(r: Result): string[][] {
  return [
    ["Tiers", ...HEADER, "Opérations"],
    ...r.payees.map((p) => [p.name ?? "Sans tiers", ...money(p), String(p.count)]),
  ];
}

function monthRows(r: Result): string[][] {
  return [["Mois", ...HEADER], ...r.months.map((m) => [monthTitle(m.month), ...money(m)])];
}
/** L'onglet est gardé quand on change de page. */
let rememberedTab: Tab = "operations";

/** Opérations (filtre et répartition) ou Solde (courbe et prévision). */
function TabSwitch({ value, onChange }: { value: Tab; onChange: (t: Tab) => void }) {
  return (
    <div
      role="radiogroup"
      aria-label="Ce qu'on analyse"
      className="flex h-9 rounded-lg border border-input bg-card p-0.5"
    >
      {[
        { value: "operations" as const, label: "Opérations" },
        { value: "balance" as const, label: "Solde" },
      ].map((o) => (
        <button
          key={o.value}
          type="button"
          role="radio"
          aria-checked={value === o.value}
          onClick={() => onChange(o.value)}
          className={cn(
            "rounded-md px-3.5 text-[14px] text-muted-foreground transition-colors hover:text-foreground focus-visible:ring-2 focus-visible:ring-ring focus-visible:outline-none",
            value === o.value && "bg-primary/[0.08] font-medium text-foreground",
          )}
        >
          {o.label}
        </button>
      ))}
    </div>
  );
}

/**
 * Analyse : choisir précisément des opérations (période, comptes, catégories,
 * tiers, sens, texte…) et voir leurs totaux. Un clic sur une opération ouvre
 * son mois dans les relevés.
 */
export function AnalysePage() {
  const navigate = useNavigate();
  const [tab, setTabState] = useState<Tab>(rememberedTab);
  const setTab = (t: Tab) => {
    rememberedTab = t;
    setTabState(t);
  };
  const [filter, setFilterState] = useState<FilterState>(rememberedFilter);
  const exporter = useExportFiltered();
  const [exported, setExported] = useState<string | null>(null);
  const setFilter = (f: FilterState) => {
    rememberFilter(f);
    setFilterState(f);
    setExported(null);
  };
  const input = toInput(filter);
  const result = useQuery({
    queryKey: ["wallet", "filter", input],
    queryFn: () => commands.filterTransactions(input),
    placeholderData: (previous) => previous,
    enabled: tab === "operations",
  });
  const r = result.data;
  // La liste des opérations est repliée par défaut : la page reste courte.
  const [showRows, setShowRows] = useState(false);
  const net = r ? r.income - r.expense : 0;
  const report = (name: string, rows: string[][]) => {
    setExported(null);
    exportReport(name, rows)
      .then((message) => message && setExported(message))
      .catch((e: unknown) => setExported(errorMessage(e)));
  };

  const title = (
    <div className="flex items-center gap-5">
      <h1 className="font-display text-[36px] leading-none font-semibold tracking-[-0.035em]">
        Analyse
      </h1>
      <TabSwitch value={tab} onChange={setTab} />
    </div>
  );

  if (tab === "balance") {
    return (
      <div className="mx-auto flex w-full max-w-[1240px] flex-col gap-6 px-8 pt-10 pb-12">
        {title}
        <BalanceView />
      </div>
    );
  }

  return (
    <div className="mx-auto flex w-full max-w-[1240px] flex-col gap-6 px-8 pt-10 pb-12">
      <div className="flex flex-wrap items-end justify-between gap-4">
        {title}
        <div data-print="hide" className="flex items-center gap-3">
          {exporter.error != null ? (
            <span role="alert" className="text-sm text-expense">
              {errorMessage(exporter.error)}
            </span>
          ) : (
            exported && (
              <span role="status" className="text-sm text-income">
                {exported}
              </span>
            )
          )}
          <FavoritesMenu current={filter} onApply={setFilter} onNotice={setExported} />
          <DropdownMenu>
            <DropdownMenuTrigger asChild>
              <Button size="sm" variant="outline" disabled={!r || r.count === 0}>
                <Download />
                Exporter
              </Button>
            </DropdownMenuTrigger>
            <DropdownMenuContent align="end" className="w-64">
              <DropdownMenuItem
                disabled={exporter.isPending}
                onSelect={() => {
                  setExported(null);
                  exporter.mutate(input, {
                    onSuccess: (message) => message && setExported(message),
                  });
                }}
              >
                Les opérations (CSV)
              </DropdownMenuItem>
              <DropdownMenuSeparator />
              <DropdownMenuItem
                onSelect={() => r && report("totaux par catégorie", categoryRows(r))}
              >
                Totaux par catégorie (CSV)
              </DropdownMenuItem>
              <DropdownMenuItem onSelect={() => r && report("totaux par tiers", payeeRows(r))}>
                Totaux par tiers (CSV)
              </DropdownMenuItem>
              <DropdownMenuItem onSelect={() => r && report("totaux par mois", monthRows(r))}>
                Totaux par mois (CSV)
              </DropdownMenuItem>
              <DropdownMenuSeparator />
              <DropdownMenuItem onSelect={() => printPage()}>
                <Printer />
                Imprimer ou enregistrer en PDF
              </DropdownMenuItem>
              <DropdownMenuItem onSelect={() => printPage({ hideAmounts: true })}>
                <EyeOff />
                Imprimer sans les montants
              </DropdownMenuItem>
            </DropdownMenuContent>
          </DropdownMenu>
        </div>
      </div>

      <div data-print="hide">
        <FilterBar value={filter} onChange={setFilter} />
      </div>

      {result.error ? (
        <p role="alert" className="text-sm text-expense">
          {errorMessage(result.error)}
        </p>
      ) : (
        r && (
          <p
            className="flex flex-wrap items-baseline gap-x-6 gap-y-1 text-[15px] text-muted-foreground"
            aria-live="polite"
          >
            <span>
              <span className="font-display text-[22px] font-semibold text-foreground tabular">
                {r.count}
              </span>{" "}
              opération{r.count > 1 ? "s" : ""}
            </span>
            {r.income > 0 && (
              <span>
                Entrées <Amount cents={r.income} className="font-medium text-foreground" />
              </span>
            )}
            {r.expense > 0 && (
              <span>
                Sorties <Amount cents={r.expense} className="font-medium text-foreground" />
              </span>
            )}
            {r.income > 0 && r.expense > 0 && (
              <span>
                Bilan <Amount cents={net} signed tone className="font-medium" />
              </span>
            )}
            {result.isFetching && (
              <LoaderCircle className="size-4 animate-spin self-center" aria-label="Mise à jour" />
            )}
          </p>
        )
      )}

      {r && r.count > 0 && (
        <Breakdown
          key={filter.kind}
          result={r}
          range={periodRange(filter)}
          defaultSide={filter.kind === "income" ? "income" : "expense"}
          onCategory={(id) =>
            setFilter(
              id === null
                ? { ...filter, categoryIds: [], uncategorized: true }
                : { ...filter, categoryIds: [id], uncategorized: false },
            )
          }
          onPayee={(id) => id !== null && setFilter({ ...filter, payeeIds: [id] })}
          onRange={(from, to) => setFilter({ ...filter, period: "custom", from, to })}
        />
      )}

      {r && r.rows.length > 0 && (
        <div className="overflow-hidden rounded-xl border border-border bg-card">
          <button
            type="button"
            onClick={() => setShowRows((v) => !v)}
            aria-expanded={showRows}
            className={cn(
              "flex w-full items-center justify-between gap-3 px-4 py-3 text-left hover:bg-foreground/[0.02] focus-visible:ring-2 focus-visible:ring-ring focus-visible:outline-none",
              showRows && "border-b border-border",
            )}
          >
            <span className="text-[15px] font-semibold">
              Opérations <span className="font-normal text-muted-foreground">({r.count})</span>
            </span>
            <span className="flex items-center gap-1.5 text-sm text-muted-foreground">
              {showRows ? "Masquer" : "Afficher"}
              <ChevronDown
                className={cn("size-4 transition-transform", showRows && "rotate-180")}
                aria-hidden="true"
              />
            </span>
          </button>
          {showRows && (
            <>
              <div className="grid grid-cols-[7rem_minmax(0,1fr)_minmax(0,14rem)_minmax(0,10rem)_7rem] gap-3 border-b border-border px-4 py-2 text-xs text-muted-foreground">
                <span>Date</span>
                <span>Opération</span>
                <span>Catégorie</span>
                <span>Compte</span>
                <span className="text-right">Montant</span>
              </div>
              <ul>
                {r.rows.map((t) => (
                  <li key={t.id}>
                    <button
                      type="button"
                      onClick={() => {
                        requestOpen({
                          month: t.date.slice(0, 7),
                          accountId: t.accountId,
                          transactionId: t.id,
                        });
                        void navigate({ to: "/" });
                      }}
                      className="grid w-full grid-cols-[7rem_minmax(0,1fr)_minmax(0,14rem)_minmax(0,10rem)_7rem] items-center gap-3 border-b border-border/50 px-4 py-2 text-left text-[13px] hover:bg-foreground/[0.03] focus-visible:bg-foreground/[0.03] focus-visible:outline-none"
                    >
                      <span className="text-muted-foreground tabular">
                        {DAY.format(parseIsoDate(t.date))}
                      </span>
                      <span className="min-w-0">
                        <span className="block truncate font-medium">
                          {t.payee ?? t.memo ?? "Sans tiers"}
                        </span>
                        {t.payee && t.memo && (
                          <span className="block truncate text-xs text-muted-foreground">
                            {t.memo}
                          </span>
                        )}
                      </span>
                      <span
                        className={cn(
                          "truncate text-xs",
                          t.category ? "text-muted-foreground" : "text-muted-foreground/60",
                        )}
                      >
                        {t.isTransfer
                          ? "Virement"
                          : t.splitCount > 0
                            ? `Ventilée en ${t.splitCount}`
                            : (t.category?.replace(":", " / ") ?? "Sans catégorie")}
                      </span>
                      <span className="truncate text-xs text-muted-foreground">
                        {t.accountName}
                      </span>
                      <Amount cents={t.amount} signed tone className="text-right font-medium" />
                    </button>
                  </li>
                ))}
              </ul>
              {r.count > r.rows.length && (
                <p className="px-4 py-3 text-xs text-muted-foreground">
                  Les {r.rows.length} plus récentes sont affichées ; les totaux portent sur les{" "}
                  {r.count}.
                </p>
              )}
            </>
          )}
        </div>
      )}
      {r && r.count === 0 && (
        <p className="text-sm text-muted-foreground">Aucune opération ne correspond.</p>
      )}
    </div>
  );
}
