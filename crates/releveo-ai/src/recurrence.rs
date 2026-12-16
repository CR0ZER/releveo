//! Récurrences et changements de prix : fiche technique 1
//! (`docs/fiches/01-recurrences.md`), sections 2.1 à 2.5.
//!
//! Méthode déterministe et explicable : regrouper par compte, sens et tiers
//! (à défaut, libellé normalisé), séparer les montants, trouver le rythme,
//! puis qualifier (montant fixe ou variable, active ou arrêtée, confiance).

use std::collections::HashMap;

use chrono::{Datelike, Days, Months, NaiveDate};
use releveo_core::bank::normalize_label;
use releveo_core::model::{Id, Payment};
use releveo_db::{HistoryOp, suggest_pattern};

use crate::History;

/// Occurrences minimum pour parler de récurrence.
pub const MIN_OCCURRENCES: usize = 3;
/// Part minimum d'écarts réguliers entre deux occurrences.
pub const MIN_REGULARITY: f64 = 0.75;
/// Écart relatif entre deux montants voisins (triés) qui sépare deux paquets.
pub const AMOUNT_SPLIT: f64 = 0.25;
/// Écart relatif sous lequel deux montants sont « le même ».
pub const SAME_AMOUNT: f64 = 0.01;
/// Changement de prix minimum, en centimes (en plus de `SAME_AMOUNT`).
pub const MIN_PRICE_CHANGE: i64 = 10;
/// Écart de montant toléré avec une échéance pour la considérer comme la même.
pub const SCHEDULE_TOLERANCE: f64 = 0.10;
/// Lettres utiles minimum d'un libellé normalisé pour servir de clé.
const MIN_LABEL_LETTERS: usize = 3;

/// Rythme d'une récurrence.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Period {
    Weekly,
    Biweekly,
    Monthly,
    Bimonthly,
    Quarterly,
    Semiannual,
    Annual,
}

impl Period {
    pub const ALL: [Period; 7] = [
        Period::Weekly,
        Period::Biweekly,
        Period::Monthly,
        Period::Bimonthly,
        Period::Quarterly,
        Period::Semiannual,
        Period::Annual,
    ];

    /// Durée moyenne, en jours.
    pub fn days(self) -> f64 {
        match self {
            Period::Weekly => 7.0,
            Period::Biweekly => 14.0,
            Period::Monthly => 30.44,
            Period::Bimonthly => 60.88,
            Period::Quarterly => 91.31,
            Period::Semiannual => 182.62,
            Period::Annual => 365.25,
        }
    }

    /// Tolérance sur une date, en jours : ±3 en hebdomadaire, ±4 en mensuel
    /// (week-ends et jours fériés), ±10 % au-delà.
    pub fn tolerance(self) -> f64 {
        match self {
            Period::Weekly | Period::Biweekly => 3.0,
            Period::Monthly => 4.0,
            other => other.days() * 0.10,
        }
    }

    /// Nombre de mois d'un rythme calendaire (`None` en semaines).
    pub fn months(self) -> Option<u32> {
        match self {
            Period::Weekly | Period::Biweekly => None,
            Period::Monthly => Some(1),
            Period::Bimonthly => Some(2),
            Period::Quarterly => Some(3),
            Period::Semiannual => Some(6),
            Period::Annual => Some(12),
        }
    }

    pub fn per_year(self) -> f64 {
        365.25 / self.days()
    }

    /// Le rythme correspondant à l'écart médian entre deux occurrences.
    fn from_median(median: f64) -> Option<Period> {
        if (26.0..=35.0).contains(&median) {
            return Some(Period::Monthly);
        }
        Period::ALL
            .into_iter()
            .filter(|p| *p != Period::Monthly)
            .find(|p| (median - p.days()).abs() <= p.tolerance())
    }
}

/// Le montant d'une récurrence, toujours positif (le sens est à part).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AmountProfile {
    /// Toujours le même, au centime près ou presque (`cents` : le montant actuel).
    Fixed { cents: i64 },
    /// Variable (une facture d'électricité…).
    Variable { median: i64, min: i64, max: i64 },
}

/// Un changement de prix d'une récurrence à montant fixe.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PriceChange {
    /// La première opération au nouveau prix.
    pub op_id: Id,
    pub date: NaiveDate,
    pub before: i64,
    pub after: i64,
}

/// Une échéance existante, pour ne pas proposer deux fois la même chose.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct KnownSchedule {
    pub account_id: Id,
    pub payee_id: Option<Id>,
    /// Montant signé, en centimes.
    pub cents: i64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Recurrence {
    /// Clé stable : l'identifiant de la première opération de la série.
    pub key: String,
    pub account_id: Id,
    pub payee_id: Option<Id>,
    /// Libellé normalisé, quand la série est reconnue sans tiers.
    pub label: Option<String>,
    pub income: bool,
    pub period: Period,
    /// Jour habituel du mois, pour un rythme mensuel.
    pub day_of_month: Option<u32>,
    pub amount: AmountProfile,
    pub price_change: Option<PriceChange>,
    /// Opérations de la série, par date.
    pub ops: Vec<Id>,
    /// Occurrences au montant inhabituel au milieu d'une série à montant fixe.
    pub outliers: Vec<Id>,
    pub first: NaiveDate,
    pub last: NaiveDate,
    /// Prochaine date attendue.
    pub next: NaiveDate,
    /// Pas en retard à la date de référence du compte.
    pub active: bool,
    /// Une échéance existe déjà pour elle.
    pub tracked: bool,
    /// Part des écarts réguliers, de 0 à 1.
    pub regularity: f64,
    /// De 0 à 1 : nombre d'occurrences × régularité × stabilité du montant.
    pub confidence: f64,
    /// La catégorie la plus fréquente de la série.
    pub category_id: Option<Id>,
    pub payment: Payment,
}

impl Recurrence {
    pub fn is_fixed(&self) -> bool {
        matches!(self.amount, AmountProfile::Fixed { .. })
    }

    /// Montant habituel, positif : le montant fixe actuel, sinon la médiane.
    pub fn typical(&self) -> i64 {
        match self.amount {
            AmountProfile::Fixed { cents } => cents,
            AmountProfile::Variable { median, .. } => median,
        }
    }

    pub fn yearly(&self) -> i64 {
        (self.typical() as f64 * self.period.per_year()).round() as i64
    }

    pub fn monthly(&self) -> i64 {
        (self.typical() as f64 * self.period.per_year() / 12.0).round() as i64
    }

    pub fn occurrences(&self) -> usize {
        self.ops.len()
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
enum GroupKey {
    Payee(Id),
    Label(String),
}

/// Clé de secours d'une opération sans tiers : son libellé (de la banque,
/// sinon la note) sans préfixes bancaires, chiffres ni ponctuation.
pub(crate) fn label_key(op: &HistoryOp) -> Option<String> {
    let text = op.raw_label.as_deref().or(op.memo.as_deref())?;
    let key = normalize_label(&suggest_pattern(text));
    let letters = key.chars().filter(|c| c.is_ascii_alphabetic()).count();
    (letters >= MIN_LABEL_LETTERS).then_some(key)
}

/// Toutes les récurrences de l'historique.
pub fn detect(history: &History, schedules: &[KnownSchedule], today: NaiveDate) -> Vec<Recurrence> {
    let refs = history.reference_dates(today);
    let mut groups: HashMap<(Id, bool, GroupKey), Vec<&HistoryOp>> = HashMap::new();
    for op in history
        .analysed()
        .filter(|o| o.cents != 0 && o.date <= today)
    {
        let key = match op.payee_id {
            Some(p) => GroupKey::Payee(p),
            None => match label_key(op) {
                Some(l) => GroupKey::Label(l),
                None => continue,
            },
        };
        groups
            .entry((op.account_id, op.cents > 0, key))
            .or_default()
            .push(op);
    }

    let mut out = Vec::new();
    for ((account_id, income, key), ops) in groups {
        let Some(&reference) = refs.get(&account_id) else {
            continue;
        };
        for cluster in split_amounts(ops.clone()) {
            if let Some(mut r) = analyse(&cluster, account_id, income, &key, reference, schedules) {
                r.outliers.extend(replaced_occurrences(&r, &ops));
                out.push(r);
            }
        }
    }
    out.sort_by(|a, b| a.first.cmp(&b.first).then_with(|| a.key.cmp(&b.key)));
    out
}

/// Les occurrences d'une récurrence mensuelle à montant fixe mises de côté
/// par la séparation des montants parce qu'elles s'en écartent trop (une
/// facture de 142 € au lieu de 89 €) : une opération du même groupe, à la date
/// attendue, un mois où la série n'a pas d'occurrence.
fn replaced_occurrences(r: &Recurrence, group: &[&HistoryOp]) -> Vec<Id> {
    let (AmountProfile::Fixed { cents }, Some(day)) = (r.amount, r.day_of_month) else {
        return Vec::new();
    };
    let tolerance = Period::Monthly.tolerance() as i64;
    let series: Vec<i32> = group
        .iter()
        .filter(|o| r.ops.contains(&o.id))
        .map(|o| nearest_nominal(o.date, day).0)
        .collect();
    let (Some(&first), Some(&last)) = (series.iter().min(), series.iter().max()) else {
        return Vec::new();
    };
    let mut out: Vec<(i32, Id)> = Vec::new();
    for o in group.iter().filter(|o| !r.ops.contains(&o.id)) {
        let (month, dist) = nearest_nominal(o.date, day);
        let different = (o.cents.abs() - cents).abs() as f64 > SAME_AMOUNT * cents as f64;
        if different
            && dist <= tolerance
            && (first..=last).contains(&month)
            && !series.contains(&month)
            && !out.iter().any(|(m, _)| *m == month)
        {
            out.push((month, o.id));
        }
    }
    out.into_iter().map(|(_, id)| id).collect()
}

/// Sépare les montants d'un groupe là où deux montants voisins (triés)
/// s'écartent de plus de `AMOUNT_SPLIT` : deux abonnements chez le même tiers.
fn split_amounts(mut ops: Vec<&HistoryOp>) -> Vec<Vec<&HistoryOp>> {
    ops.sort_by_key(|o| o.cents.abs());
    let mut clusters: Vec<Vec<&HistoryOp>> = Vec::new();
    for op in ops {
        let amount = op.cents.abs();
        match clusters.last_mut() {
            Some(c)
                if {
                    let prev = c.last().map_or(amount, |o| o.cents.abs());
                    (amount - prev) as f64 <= AMOUNT_SPLIT * prev as f64
                } =>
            {
                c.push(op)
            }
            _ => clusters.push(vec![op]),
        }
    }
    for c in &mut clusters {
        c.sort_by_key(|o| (o.date, o.id));
    }
    clusters
}

fn median_f(values: &mut [f64]) -> f64 {
    values.sort_by(|a, b| a.total_cmp(b));
    let n = values.len();
    if n % 2 == 1 {
        values[n / 2]
    } else {
        (values[n / 2 - 1] + values[n / 2]) / 2.0
    }
}

fn median_i(values: &[i64]) -> i64 {
    let mut v: Vec<f64> = values.iter().map(|&x| x as f64).collect();
    median_f(&mut v).round() as i64
}

fn month_index(d: NaiveDate) -> i32 {
    d.year() * 12 + d.month0() as i32
}

/// Le jour `day` du mois d'index `mi`, ramené au dernier jour si le mois est
/// plus court (le 31 → le 30 avril, le 28 février).
fn nominal(day: u32, mi: i32) -> NaiveDate {
    let (year, month) = (mi.div_euclid(12), mi.rem_euclid(12) as u32 + 1);
    let first = NaiveDate::from_ymd_opt(year, month, 1).unwrap_or_default();
    let last = first
        .checked_add_months(Months::new(1))
        .and_then(|d| d.pred_opt())
        .map_or(28, |d| d.day());
    NaiveDate::from_ymd_opt(year, month, day.min(last)).unwrap_or(first)
}

/// Le mois « nominal » le plus proche d'une date, pour un jour habituel donné,
/// et l'écart en jours : un prélèvement du 31 mars pour le 1er avril compte
/// pour avril.
fn nearest_nominal(d: NaiveDate, day: u32) -> (i32, i64) {
    let mi = month_index(d);
    (mi - 1..=mi + 1)
        .map(|m| (m, (d - nominal(day, m)).num_days().abs()))
        .min_by_key(|&(_, dist)| dist)
        .unwrap_or((mi, 0))
}

/// Série retenue, part d'écarts réguliers et jour habituel.
struct Rhythm<'a> {
    ops: Vec<&'a HistoryOp>,
    regularity: f64,
    day_of_month: Option<u32>,
}

/// Rythme mensuel, calé sur le calendrier : le jour habituel est celui qui
/// minimise la distance totale aux dates (médiane circulaire, robuste aux
/// fins de mois), puis une seule opération par mois, la plus proche.
fn monthly_rhythm<'a>(ops: &[&'a HistoryOp]) -> Rhythm<'a> {
    let tolerance = Period::Monthly.tolerance() as i64;
    let day = (1..=31u32)
        .min_by_key(|&d| {
            ops.iter()
                .map(|o| nearest_nominal(o.date, d).1)
                .sum::<i64>()
        })
        .unwrap_or(1);
    let mut by_month: HashMap<i32, (&HistoryOp, i64)> = HashMap::new();
    for &op in ops {
        let (m, dist) = nearest_nominal(op.date, day);
        match by_month.get(&m) {
            Some(&(_, best)) if best <= dist => {}
            _ => {
                by_month.insert(m, (op, dist));
            }
        }
    }
    let mut kept: Vec<(i32, &HistoryOp, i64)> =
        by_month.into_iter().map(|(m, (o, d))| (m, o, d)).collect();
    kept.sort_by_key(|&(m, ..)| m);

    let mut regular = 0;
    let mut missing_used = false;
    for w in kept.windows(2) {
        let (m0, _, d0) = w[0];
        let (m1, _, d1) = w[1];
        let step_ok = match m1 - m0 {
            1 => true,
            2 if !missing_used => {
                missing_used = true;
                true
            }
            _ => false,
        };
        if step_ok && d0 <= tolerance && d1 <= tolerance {
            regular += 1;
        }
    }
    let intervals = kept.len().saturating_sub(1);
    Rhythm {
        ops: kept.into_iter().map(|(_, o, _)| o).collect(),
        regularity: if intervals == 0 {
            0.0
        } else {
            regular as f64 / intervals as f64
        },
        day_of_month: Some(day),
    }
}

/// Autres rythmes : écarts entre dates consécutives, un écart double toléré
/// une fois (une occurrence manquante).
fn interval_rhythm<'a>(ops: &[&'a HistoryOp], period: Period) -> Rhythm<'a> {
    let mut regular = 0;
    let mut missing_used = false;
    for w in ops.windows(2) {
        let gap = (w[1].date - w[0].date).num_days() as f64;
        if (gap - period.days()).abs() <= period.tolerance() {
            regular += 1;
        } else if !missing_used && (gap - 2.0 * period.days()).abs() <= period.tolerance() {
            missing_used = true;
            regular += 1;
        }
    }
    let intervals = ops.len().saturating_sub(1);
    Rhythm {
        ops: ops.to_vec(),
        regularity: if intervals == 0 {
            0.0
        } else {
            regular as f64 / intervals as f64
        },
        day_of_month: None,
    }
}

/// Le profil du montant, en suivant les « paliers » successifs (montants
/// égaux à `SAME_AMOUNT` près) : un palier isolé au milieu est une anomalie,
/// le dernier changement de palier est un changement de prix. Montant fixe
/// si tous les paliers sauf le dernier comptent au moins 2 occurrences.
fn amount_profile(ops: &[&HistoryOp]) -> (AmountProfile, Option<PriceChange>, Vec<Id>) {
    let same = |a: i64, b: i64| (a - b).abs() as f64 <= SAME_AMOUNT * a.max(b) as f64;
    // Paliers : (montant, opérations).
    let mut runs: Vec<(i64, Vec<&HistoryOp>)> = Vec::new();
    for &op in ops {
        let amount = op.cents.abs();
        match runs.last_mut() {
            Some((value, members)) if same(*value, amount) => members.push(op),
            _ => runs.push((amount, vec![op])),
        }
    }
    // Paliers isolés au milieu : anomalies, puis fusion des paliers égaux.
    let last_index = runs.len() - 1;
    let mut outliers = Vec::new();
    let mut kept: Vec<(i64, Vec<&HistoryOp>)> = Vec::new();
    for (i, (value, members)) in runs.into_iter().enumerate() {
        if i != 0 && i != last_index && members.len() == 1 {
            outliers.push(members[0].id);
            continue;
        }
        match kept.last_mut() {
            Some((v, m)) if same(*v, value) => m.extend(members),
            _ => kept.push((value, members)),
        }
    }
    let amounts: Vec<i64> = ops.iter().map(|o| o.cents.abs()).collect();
    let variable = || AmountProfile::Variable {
        median: median_i(&amounts),
        min: amounts.iter().copied().min().unwrap_or(0),
        max: amounts.iter().copied().max().unwrap_or(0),
    };
    let too_many_outliers = outliers.len() > 1.max(ops.len() / 5);
    let fixed = !too_many_outliers
        && kept.len() <= 3
        && kept
            .iter()
            .take(kept.len().saturating_sub(1))
            .all(|(_, m)| m.len() >= 2);
    if !fixed {
        return (variable(), None, Vec::new());
    }
    let (current, last_members) = kept
        .last()
        .map(|(v, m)| (*v, m.clone()))
        .unwrap_or_default();
    let change = (kept.len() >= 2)
        .then(|| {
            let before = kept[kept.len() - 2].0;
            let first = last_members.first()?;
            ((current - before).abs() >= MIN_PRICE_CHANGE).then_some(PriceChange {
                op_id: first.id,
                date: first.date,
                before,
                after: current,
            })
        })
        .flatten();
    (AmountProfile::Fixed { cents: current }, change, outliers)
}

fn analyse(
    cluster: &[&HistoryOp],
    account_id: Id,
    income: bool,
    key: &GroupKey,
    reference: NaiveDate,
    schedules: &[KnownSchedule],
) -> Option<Recurrence> {
    if cluster.len() < MIN_OCCURRENCES {
        return None;
    }
    let mut gaps: Vec<f64> = cluster
        .windows(2)
        .map(|w| (w[1].date - w[0].date).num_days() as f64)
        .collect();
    let period = Period::from_median(median_f(&mut gaps))?;
    let rhythm = if period == Period::Monthly {
        monthly_rhythm(cluster)
    } else {
        interval_rhythm(cluster, period)
    };
    let ops = rhythm.ops;
    if ops.len() < MIN_OCCURRENCES || rhythm.regularity < MIN_REGULARITY {
        return None;
    }
    let (first, last) = (ops[0].date, ops[ops.len() - 1].date);
    if ((last - first).num_days() as f64) < 2.0 * period.days() - period.tolerance() {
        return None;
    }

    let (amount, price_change, outliers) = amount_profile(&ops);
    let next = match (period.months(), rhythm.day_of_month) {
        (Some(1), Some(day)) => nominal(day, nearest_nominal(last, day).0 + 1),
        (Some(m), _) => last.checked_add_months(Months::new(m)).unwrap_or(last),
        (None, _) => last
            .checked_add_days(Days::new(period.days() as u64))
            .unwrap_or(last),
    };
    let active = (reference - next).num_days() as f64 <= period.tolerance();

    let n_factor = match ops.len() {
        3 => 0.6,
        4 => 0.8,
        _ => 1.0,
    };
    let stability = match amount {
        AmountProfile::Fixed { .. } => 1.0,
        AmountProfile::Variable { .. } => {
            let values: Vec<f64> = ops.iter().map(|o| o.cents.abs() as f64).collect();
            let mean = values.iter().sum::<f64>() / values.len() as f64;
            let var = values.iter().map(|v| (v - mean).powi(2)).sum::<f64>() / values.len() as f64;
            let cv = if mean > 0.0 { var.sqrt() / mean } else { 1.0 };
            (1.0 - cv).max(0.5)
        }
    };
    let confidence = n_factor * rhythm.regularity * stability;

    let typical = match amount {
        AmountProfile::Fixed { cents } => cents,
        AmountProfile::Variable { median, .. } => median,
    };
    let payee_id = match key {
        GroupKey::Payee(p) => Some(*p),
        GroupKey::Label(_) => None,
    };
    let tracked = schedules.iter().any(|s| {
        s.account_id == account_id
            && s.payee_id.is_some()
            && s.payee_id == payee_id
            && (s.cents > 0) == income
            && (s.cents.abs() - typical).abs() as f64 <= SCHEDULE_TOLERANCE * typical as f64
    });
    let mut categories: HashMap<Id, usize> = HashMap::new();
    for c in ops.iter().filter_map(|o| o.category_id) {
        *categories.entry(c).or_default() += 1;
    }
    let category_id = categories
        .into_iter()
        .max_by_key(|&(id, n)| (n, std::cmp::Reverse(id)))
        .map(|(id, _)| id);

    Some(Recurrence {
        key: format!("r{}", ops[0].id),
        account_id,
        payee_id,
        label: match key {
            GroupKey::Label(l) => Some(l.clone()),
            GroupKey::Payee(_) => None,
        },
        income,
        period,
        day_of_month: rhythm.day_of_month,
        amount,
        price_change,
        ops: ops.iter().map(|o| o.id).collect(),
        outliers,
        first,
        last,
        next,
        active,
        tracked,
        regularity: rhythm.regularity,
        confidence,
        category_id,
        payment: ops[ops.len() - 1].payment,
    })
}
