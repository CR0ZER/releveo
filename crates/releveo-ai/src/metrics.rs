//! Métriques du banc d'essai pour la Veille (fiche technique 1, section 5 b),
//! sur les vraies données, **sans étiquettes** et sans rien afficher d'autre
//! que des comptes, des proportions et des erreurs médianes.

use std::collections::HashMap;
use std::fmt;

use chrono::NaiveDate;
use releveo_core::model::{Id, YearMonth};
use releveo_db::HistoryOp;

use crate::History;
use crate::recurrence::{AmountProfile, Period, Recurrence, detect, label_key};
use crate::veille::{SignalKind, analyse};

#[derive(Debug, Clone, Default, PartialEq)]
pub struct VeilleMetrics {
    pub recurrences: usize,
    pub fixed: usize,
    pub variable: usize,
    pub income: usize,
    pub active: usize,
    pub by_period: Vec<(Period, usize)>,
    /// Confiance : < 0,6 ; 0,6 à 0,8 ; ≥ 0,8.
    pub by_confidence: [usize; 3],
    /// Part des sorties des mois complets expliquée par des récurrences, en
    /// nombre puis en montant.
    pub coverage_count: Option<f64>,
    pub coverage_amount: Option<f64>,
    /// Backtest : prédictions vérifiables, réalisées, erreur médiane sur la
    /// date (jours) et sur le montant (en part du montant).
    pub predictions: usize,
    pub realised: usize,
    pub date_error: Option<f64>,
    pub amount_error: Option<f64>,
    /// Signalements par mois, en moyenne, sur les mois rejoués.
    pub months_replayed: usize,
    pub alerts_per_month: Vec<(&'static str, f64)>,
}

/// Même groupe qu'une récurrence : compte, sens, tiers (ou libellé).
fn same_group(r: &Recurrence, o: &HistoryOp) -> bool {
    o.account_id == r.account_id
        && (o.cents > 0) == r.income
        && match r.payee_id {
            Some(p) => o.payee_id == Some(p),
            None => o.payee_id.is_none() && label_key(o) == r.label,
        }
}

fn truncated(history: &History, last_day: NaiveDate) -> History {
    History {
        accounts: history.accounts.clone(),
        categories: history.categories.clone(),
        ops: history
            .ops
            .iter()
            .filter(|o| o.date <= last_day)
            .cloned()
            .collect(),
    }
}

fn median(values: &mut [f64]) -> Option<f64> {
    if values.is_empty() {
        return None;
    }
    values.sort_by(|a, b| a.total_cmp(b));
    let n = values.len();
    Some(if n % 2 == 1 {
        values[n / 2]
    } else {
        (values[n / 2 - 1] + values[n / 2]) / 2.0
    })
}

impl VeilleMetrics {
    pub fn compute(history: &History, today: NaiveDate) -> Self {
        let mut m = VeilleMetrics::default();
        let all = detect(history, &[], today);
        m.recurrences = all.len();
        m.fixed = all.iter().filter(|r| r.is_fixed()).count();
        m.variable = m.recurrences - m.fixed;
        m.income = all.iter().filter(|r| r.income).count();
        m.active = all.iter().filter(|r| r.active).count();
        m.by_period = Period::ALL
            .iter()
            .map(|&p| (p, all.iter().filter(|r| r.period == p).count()))
            .filter(|(_, n)| *n > 0)
            .collect();
        for r in &all {
            let bucket = if r.confidence < 0.6 {
                0
            } else if r.confidence < 0.8 {
                1
            } else {
                2
            };
            m.by_confidence[bucket] += 1;
        }

        let Some(reference) = history.reference_date(today) else {
            return m;
        };
        let last_complete = if reference == YearMonth::of(reference).last_day() {
            YearMonth::of(reference)
        } else {
            YearMonth::of(reference).prev()
        };

        // Couverture : sorties des mois complets, dans une récurrence ou non.
        let in_recurrence: std::collections::HashSet<Id> =
            all.iter().flat_map(|r| r.ops.iter().copied()).collect();
        let debits: Vec<&HistoryOp> = history
            .analysed()
            .filter(|o| o.cents < 0 && YearMonth::of(o.date) <= last_complete)
            .collect();
        if !debits.is_empty() {
            let covered: Vec<&&HistoryOp> = debits
                .iter()
                .filter(|o| in_recurrence.contains(&o.id))
                .collect();
            let total: i64 = debits.iter().map(|o| -o.cents).sum();
            let part: i64 = covered.iter().map(|o| -o.cents).sum();
            m.coverage_count = Some(covered.len() as f64 / debits.len() as f64);
            m.coverage_amount = (total > 0).then(|| part as f64 / total as f64);
        }

        // Rejeu mois par mois : détection sur les données jusqu'à la fin de
        // M−1, puis vérification sur M (backtest) ; signalements de M.
        let first = history.analysed().map(|o| o.date).min();
        let Some(first) = first else {
            return m;
        };
        let mut date_errors = Vec::new();
        let mut amount_errors = Vec::new();
        let mut alerts: HashMap<&'static str, usize> = HashMap::new();
        let mut month = YearMonth::of(first).add_months(3);
        while month <= last_complete {
            let cutoff = month.prev().last_day();
            let before = truncated(history, cutoff);
            for r in detect(&before, &[], cutoff).iter().filter(|r| r.active) {
                if !month.contains(r.next) {
                    continue;
                }
                m.predictions += 1;
                let tolerance = r.period.tolerance().ceil() as i64;
                let hit = history
                    .analysed()
                    .filter(|o| same_group(r, o) && month.contains(o.date))
                    .min_by_key(|o| (o.date - r.next).num_days().abs());
                if let Some(o) = hit.filter(|o| (o.date - r.next).num_days().abs() <= tolerance) {
                    m.realised += 1;
                    date_errors.push((o.date - r.next).num_days().abs() as f64);
                    let expected = match r.amount {
                        AmountProfile::Fixed { cents } => cents,
                        AmountProfile::Variable { median, .. } => median,
                    } as f64;
                    if expected > 0.0 {
                        amount_errors.push(((o.cents.abs() as f64) - expected).abs() / expected);
                    }
                }
            }
            let at_end = truncated(history, month.last_day());
            for s in analyse(&at_end, &[], month.last_day(), &[])
                .signals
                .iter()
                .filter(|s| month.contains(s.date))
            {
                let kind = match s.kind {
                    SignalKind::PriceChange { .. } => "changements de prix",
                    SignalKind::UnusualOp(_) => "montants inhabituels (tiers)",
                    SignalKind::CategorySpike(_) => "catégories au-dessus de l'habitude",
                    SignalKind::NewSubscription { .. } => "nouveaux abonnements",
                    SignalKind::Stopped { .. } => "abonnements arrêtés",
                };
                *alerts.entry(kind).or_default() += 1;
            }
            m.months_replayed += 1;
            month = month.next();
        }
        m.date_error = median(&mut date_errors);
        m.amount_error = median(&mut amount_errors);
        if m.months_replayed > 0 {
            let mut list: Vec<(&'static str, f64)> = alerts
                .into_iter()
                .map(|(k, n)| (k, n as f64 / m.months_replayed as f64))
                .collect();
            list.sort_by(|a, b| a.0.cmp(b.0));
            m.alerts_per_month = list;
        }
        m
    }
}

fn period_label(p: Period) -> &'static str {
    match p {
        Period::Weekly => "hebdomadaires",
        Period::Biweekly => "toutes les 2 semaines",
        Period::Monthly => "mensuelles",
        Period::Bimonthly => "tous les 2 mois",
        Period::Quarterly => "trimestrielles",
        Period::Semiannual => "semestrielles",
        Period::Annual => "annuelles",
    }
}

fn pct(x: Option<f64>) -> String {
    x.map_or("—".to_owned(), |v| format!("{:.0} %", v * 100.0))
}

impl fmt::Display for VeilleMetrics {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let line = |f: &mut fmt::Formatter<'_>, label: &str, value: String| {
            writeln!(f, "  {label:<38} {value}")
        };
        writeln!(f, "Veille : récurrences (fiche 1)")?;
        line(
            f,
            "Récurrences repérées",
            format!(
                "{} ({} à montant fixe, {} variables, {} de rentrée)",
                self.recurrences, self.fixed, self.variable, self.income
            ),
        )?;
        line(f, "  actives", self.active.to_string())?;
        for (p, n) in &self.by_period {
            line(f, &format!("  {}", period_label(*p)), n.to_string())?;
        }
        line(
            f,
            "Confiance < 60 % / 60-80 % / ≥ 80 %",
            format!(
                "{} / {} / {}",
                self.by_confidence[0], self.by_confidence[1], self.by_confidence[2]
            ),
        )?;
        line(
            f,
            "Sorties expliquées (nombre / montant)",
            format!(
                "{} / {}",
                pct(self.coverage_count),
                pct(self.coverage_amount)
            ),
        )?;

        writeln!(f)?;
        writeln!(
            f,
            "Backtest : prochaine occurrence prévue le mois suivant ({} mois rejoués)",
            self.months_replayed
        )?;
        line(f, "Prédictions vérifiables", self.predictions.to_string())?;
        line(
            f,
            "Réalisées",
            format!(
                "{} ({})",
                self.realised,
                pct((self.predictions > 0).then(|| self.realised as f64 / self.predictions as f64))
            ),
        )?;
        line(
            f,
            "Erreur médiane sur la date",
            self.date_error
                .map_or("—".to_owned(), |d| format!("{d:.1} jour(s)")),
        )?;
        line(f, "Erreur médiane sur le montant", pct(self.amount_error))?;

        writeln!(f)?;
        writeln!(f, "Signalements par mois (moyenne sur les mois rejoués)")?;
        if self.alerts_per_month.is_empty() {
            line(f, "Aucun", String::new())?;
        }
        for (kind, rate) in &self.alerts_per_month {
            line(f, kind, format!("{rate:.1}"))?;
        }
        let total: f64 = self.alerts_per_month.iter().map(|(_, r)| r).sum();
        line(f, "Total", format!("{total:.1}"))
    }
}
