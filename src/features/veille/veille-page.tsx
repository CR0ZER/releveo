import { useNavigate } from "@tanstack/react-router";
import {
  ArrowUpRight,
  ChartColumnIncreasing,
  CirclePause,
  Radar,
  ReceiptEuro,
  Repeat,
  TrendingUp,
} from "lucide-react";
import { useEffect, useRef, useState } from "react";
import { Amount } from "@/components/money/amount";
import { Button } from "@/components/ui/button";
import { ScheduleDialog, type ScheduleDraft } from "@/features/echeances/schedule-dialog";
import { Feedback, RowMenu } from "@/features/referentiels/shared";
import { requestOpen } from "@/features/releves/open-request";
import {
  type Signal,
  type Subscription,
  useDismissSubscription,
  useMarkSeen,
  useVeille,
} from "@/features/veille/queries";
import { formatLongDay, formatMoney, formatShortDay } from "@/lib/format";
import { monthName } from "@/lib/months";
import { cn } from "@/lib/utils";

const PERIODS: Record<string, { label: string; unit: ScheduleDraft["unit"]; every: number }> = {
  weekly: { label: "Toutes les semaines", unit: "week", every: 1 },
  biweekly: { label: "Toutes les 2 semaines", unit: "week", every: 2 },
  monthly: { label: "Tous les mois", unit: "month", every: 1 },
  bimonthly: { label: "Tous les 2 mois", unit: "month", every: 2 },
  quarterly: { label: "Tous les 3 mois", unit: "month", every: 3 },
  semiannual: { label: "Tous les 6 mois", unit: "month", every: 6 },
  annual: { label: "Tous les ans", unit: "year", every: 1 },
};

function rhythm(s: Subscription) {
  const label = PERIODS[s.period]?.label ?? "";
  if (s.period !== "monthly" || s.dayOfMonth === null) return label;
  return `${label}, le ${s.dayOfMonth === 1 ? "1er" : s.dayOfMonth}`;
}

const name = (s: Pick<Subscription, "payee" | "label">) => s.payee ?? s.label ?? "Sans tiers";
const pct = (x: number) => `${Math.round(x * 100)} %`;
const category = (c: string | null) => c?.replace(":", " / ");

/** Pourquoi cette confiance : ce qui la compose, en clair. */
function confidenceReason(s: Pick<Subscription, "occurrences" | "regularity">) {
  const regularity = s.regularity ?? 0;
  const dates =
    regularity >= 0.999 ? "dates régulières" : `${pct(regularity)} des dates régulières`;
  return `${s.occurrences} occurrences, ${dates}, montant fixe`;
}

function Confidence({ value, reason }: { value: number; reason: string }) {
  return (
    <span
      data-tip={reason}
      className={cn(
        "inline-flex items-center rounded-full px-2 py-0.5 text-[11.5px] font-medium whitespace-nowrap tabular",
        value >= 0.8
          ? "bg-primary/[0.08] text-primary dark:bg-dot-soft/15 dark:text-dot-soft"
          : "bg-foreground/[0.06] text-muted-foreground",
      )}
    >
      Confiance {pct(value)}
    </span>
  );
}

type Described = {
  icon: typeof Radar;
  title: string;
  detail: string;
  note?: string;
};

function describe(s: Signal, subs: Map<string, Subscription>): Described {
  const who = s.payee ?? s.category ?? "";
  const money = (c: number | null) => (c === null ? "" : formatMoney(c));
  switch (s.kind) {
    case "price_change": {
      const sub = s.subscriptionKey ? subs.get(s.subscriptionKey) : undefined;
      const before = s.typical ?? 0;
      const after = s.amount ?? 0;
      const up = after > before;
      const perYear =
        sub && sub.amount > 0 ? Math.round(((after - before) * sub.yearly) / sub.amount) : null;
      return {
        icon: TrendingUp,
        title: `${who} : ${up ? "hausse" : "baisse"} de prix`,
        detail: `${money(before)} → ${money(after)} (${up ? "+" : ""}${pct((after - before) / Math.max(before, 1))})${
          perYear !== null ? `, soit ${formatMoney(perYear, { signed: true })} par an` : ""
        }.`,
        note: `Depuis le ${formatShortDay(s.date)}`,
      };
    }
    case "unusual_op":
      return {
        icon: ReceiptEuro,
        title: `${who || "Une opération"} : montant inhabituel`,
        detail: `${money(s.amount)} le ${formatShortDay(s.date)}, au lieu de ${money(s.typical)} d'habitude.`,
        note:
          s.method === "fixed"
            ? "Comparé au montant fixe de l'abonnement"
            : `Comparé à la médiane de tes ${s.compared ?? 0} opérations chez ce tiers`,
      };
    case "category_spike": {
      const month = s.month ? monthName(s.month) : "";
      const when = s.toDay !== null ? `au ${s.toDay} ${month}` : `en ${month}`;
      const usual = s.toDay !== null ? "d'habitude à cette date" : "d'habitude";
      return {
        icon: ChartColumnIncreasing,
        title: `${category(s.category) ?? "Une catégorie"} : au-dessus de l'habitude`,
        detail: `${money(s.amount)} ${when}, contre ${money(s.typical)} ${usual}.`,
        note:
          s.method === "robust_z"
            ? `Comparé à ${s.compared ?? 0} mois (z-score modifié${s.z !== null ? ` : ${s.z.toFixed(1).replace(".", ",")}` : ""})`
            : `Comparé à ${s.compared ?? 0} mois (au-dessus du maximum et de 1,5 × la médiane)`,
      };
    }
    case "new_subscription":
      return {
        icon: Repeat,
        title: `Nouvel abonnement repéré : ${who}`,
        detail: `${money(s.amount)}, 3 prélèvements réguliers au même montant.`,
        note: `Depuis le ${formatShortDay(s.date)}`,
      };
    case "stopped":
      return {
        icon: CirclePause,
        title: `${who} n'est pas passé`,
        detail: `Attendu vers le ${formatShortDay(s.date)} (${money(s.amount)}). Résilié ?`,
      };
    default:
      return { icon: Radar, title: who, detail: "" };
  }
}

/**
 * Veille : les abonnements repérés dans les opérations et les signalements
 * récents (hausse de prix, montant inhabituel, catégorie au-dessus de
 * l'habitude). Tout est calculé sur le PC, rien ne change sans l'utilisateur.
 */
export function VeillePage() {
  const veille = useVeille();
  const markSeen = useMarkSeen();
  const dismiss = useDismissSubscription();
  const navigate = useNavigate();
  const [draft, setDraft] = useState<ScheduleDraft | null>(null);
  const [notice, setNotice] = useState<string | null>(null);

  // Les signalements pas encore vus à l'ouverture sont aussitôt marqués comme
  // vus, et gardent leur repère « nouveau » pendant la visite.
  const marked = useRef(false);
  const data = veille.data;
  useEffect(() => {
    if (!data || marked.current) return;
    marked.current = true;
    const unseen = data.signals.filter((s) => !s.seen).map((s) => s.key);
    if (unseen.length > 0) markSeen.mutate({ keys: data.signals.map((s) => s.key), unseen });
  }, [data, markSeen]);
  const fresh = new Set(markSeen.variables?.unseen ?? []);

  const open = (month: string, accountId: number | null, transactionId?: number) => {
    requestOpen({ month, accountId, transactionId });
    void navigate({ to: "/" });
  };

  const subscriptions = data?.subscriptions ?? [];
  const active = subscriptions.filter((s) => s.active);
  const stopped = subscriptions.filter((s) => !s.active);
  const signals = data?.signals ?? [];
  const byKey = new Map(subscriptions.map((s) => [s.key, s]));
  const today = new Date().toISOString().slice(0, 10);
  const stale =
    data?.referenceDate &&
    (new Date(today).getTime() - new Date(data.referenceDate).getTime()) / 86_400_000 > 7;

  const toDraft = (s: Subscription): ScheduleDraft => ({
    amount: -s.amount,
    accountId: s.accountId,
    payee: s.payee,
    categoryId: s.categoryId,
    payment: s.payment,
    nextDate: s.next,
    every: PERIODS[s.period]?.every ?? 1,
    unit: PERIODS[s.period]?.unit ?? "month",
  });

  const row = (s: Subscription) => (
    <li
      key={s.key}
      className={cn(
        "group grid min-h-14 grid-cols-[minmax(0,1fr)_minmax(0,13rem)_8.5rem_7.5rem_8rem_2rem] items-center gap-3 border-b border-border/50 px-4 py-2 text-[13.5px] last:border-0",
        !s.active && "text-muted-foreground",
      )}
    >
      <span className="flex min-w-0 flex-col">
        <span className="truncate font-medium">{name(s)}</span>
        <span className="truncate text-xs text-muted-foreground">
          {[category(s.category), s.accountName, s.tracked && "déjà en échéance"]
            .filter(Boolean)
            .join(" · ")}
        </span>
      </span>
      <span className="truncate text-muted-foreground">{rhythm(s)}</span>
      <span className="flex flex-col">
        <span className="tabular">{s.active ? formatShortDay(s.next) : "—"}</span>
        <span className="text-xs text-muted-foreground">
          {s.active ? "prochaine fois" : `dernière le ${formatShortDay(s.last)}`}
        </span>
      </span>
      <span className="flex flex-col items-end">
        <Amount cents={-s.amount} tone={s.active} className="font-medium" />
        {s.priceChange && (
          <span className="text-xs text-muted-foreground tabular">
            avant {formatMoney(s.priceChange.before)}
          </span>
        )}
      </span>
      <span className="flex justify-end">
        <Confidence value={s.confidence ?? 0} reason={confidenceReason(s)} />
      </span>
      <RowMenu
        label={name(s)}
        actions={[
          {
            label: "Voir la dernière opération",
            onSelect: () => open(s.last.slice(0, 7), s.accountId),
          },
          ...(s.tracked
            ? []
            : [{ label: "Créer une échéance…", onSelect: () => setDraft(toDraft(s)) }]),
          {
            label: "Ce n'est pas un abonnement",
            separated: true,
            onSelect: () =>
              dismiss.mutate(s.key, {
                onSuccess: () => setNotice(`« ${name(s)} » ne sera plus proposé.`),
              }),
          },
        ]}
      />
    </li>
  );

  return (
    <div className="mx-auto flex w-full max-w-5xl flex-col gap-10 px-8 pt-10 pb-12">
      <div className="flex flex-col gap-3">
        <h1 className="font-display text-[36px] leading-none font-semibold tracking-[-0.035em]">
          Veille
        </h1>
        <p className="max-w-[70ch] text-[15px] text-muted-foreground">
          Ce que Releveo repère dans tes opérations : tes abonnements, leurs hausses de prix et les
          dépenses inhabituelles. Tout est calculé sur ton PC, et rien ne change sans toi.
        </p>
        {stale && data?.referenceDate && (
          <p className="text-sm text-muted-foreground">
            Analyse au {formatLongDay(data.referenceDate).toLowerCase()}, date de ta dernière
            opération : importe tes relevés récents pour la mettre à jour.
          </p>
        )}
      </div>
      <Feedback error={veille.error ?? dismiss.error} notice={notice} />

      <section aria-labelledby="signalements" className="flex flex-col gap-4">
        <h2 id="signalements" className="text-lg font-semibold">
          Signalements
        </h2>
        {signals.length === 0 ? (
          <p className="rounded-xl border border-dashed border-border px-5 py-6 text-sm text-muted-foreground">
            Rien à signaler pour l'instant. Releveo te préviendra d'une hausse de prix, d'un montant
            inhabituel ou d'une catégorie au-dessus de l'habitude.
          </p>
        ) : (
          <ul className="flex flex-col gap-2">
            {signals.map((s) => {
              const d = describe(s, byKey);
              const Icon = d.icon;
              const isNew = fresh.has(s.key);
              return (
                <li
                  key={s.key}
                  className={cn(
                    "flex items-start gap-4 rounded-xl border bg-card px-5 py-4",
                    isNew && "border-primary/40 dark:border-dot-soft/40",
                  )}
                >
                  <Icon
                    className="mt-0.5 size-5 shrink-0 text-primary dark:text-dot-soft"
                    aria-hidden="true"
                  />
                  <div className="flex min-w-0 flex-1 flex-col gap-1">
                    <p className="flex flex-wrap items-center gap-2 font-medium">
                      {d.title}
                      {isNew && (
                        <span className="rounded-full bg-primary px-1.5 py-px text-[10.5px] font-semibold text-primary-foreground dark:bg-dot-soft dark:text-background">
                          nouveau
                        </span>
                      )}
                    </p>
                    <p className="text-sm">{d.detail}</p>
                    <p className="flex flex-wrap items-center gap-x-3 gap-y-1 text-xs text-muted-foreground">
                      {d.note && <span>{d.note}</span>}
                      {s.accountName && <span>{s.accountName}</span>}
                      {s.confidence !== null &&
                        s.subscriptionKey &&
                        byKey.get(s.subscriptionKey) && (
                          <Confidence
                            value={s.confidence}
                            reason={confidenceReason(byKey.get(s.subscriptionKey) as Subscription)}
                          />
                        )}
                    </p>
                  </div>
                  {s.transactionId !== null && s.accountId !== null ? (
                    <Button
                      size="sm"
                      variant="outline"
                      onClick={() =>
                        open(s.date.slice(0, 7), s.accountId, s.transactionId ?? undefined)
                      }
                    >
                      Voir l'opération
                      <ArrowUpRight />
                    </Button>
                  ) : s.kind === "category_spike" && s.month ? (
                    <Button size="sm" variant="outline" onClick={() => open(s.month ?? "", null)}>
                      Voir le mois
                      <ArrowUpRight />
                    </Button>
                  ) : null}
                </li>
              );
            })}
          </ul>
        )}
      </section>

      <section aria-labelledby="abonnements" className="flex flex-col gap-4">
        <div className="flex flex-wrap items-baseline justify-between gap-x-6 gap-y-1">
          <h2 id="abonnements" className="text-lg font-semibold">
            Abonnements
          </h2>
          {active.length > 0 && (
            <p className="text-[15px] text-muted-foreground">
              {active.length} actif{active.length > 1 ? "s" : ""} :{" "}
              <Amount cents={data?.monthlyTotal ?? 0} className="font-medium text-foreground" /> par
              mois, soit{" "}
              <Amount cents={data?.yearlyTotal ?? 0} className="font-medium text-foreground" /> par
              an
            </p>
          )}
        </div>
        {subscriptions.length === 0 && !veille.isPending ? (
          <p className="rounded-xl border border-dashed border-border px-5 py-6 text-sm text-muted-foreground">
            Aucun abonnement repéré pour l'instant. Releveo en reconnaît un après 3 prélèvements
            réguliers au même montant.
          </p>
        ) : (
          <>
            {active.length > 0 && (
              <ul className="overflow-hidden rounded-xl border border-border bg-card">
                <li className="grid grid-cols-[minmax(0,1fr)_minmax(0,13rem)_8.5rem_7.5rem_8rem_2rem] gap-3 border-b border-border px-4 py-2 text-xs text-muted-foreground">
                  <span>Abonnement</span>
                  <span>Rythme</span>
                  <span>Prochaine fois</span>
                  <span className="text-right">Montant</span>
                  <span className="text-right">Fiabilité</span>
                  <span />
                </li>
                {active.map(row)}
              </ul>
            )}
            {stopped.length > 0 && (
              <div className="flex flex-col gap-2">
                <h3 className="text-sm font-medium text-muted-foreground">
                  Plus vus récemment, peut-être résiliés
                </h3>
                <ul className="overflow-hidden rounded-xl border border-border bg-card">
                  {stopped.map(row)}
                </ul>
              </div>
            )}
          </>
        )}
      </section>

      {draft && <ScheduleDialog draft={draft} onClose={() => setDraft(null)} onSaved={setNotice} />}
    </div>
  );
}
