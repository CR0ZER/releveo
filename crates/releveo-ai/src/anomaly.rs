//! Montants inhabituels : fiche technique 1 (`docs/fiches/01-recurrences.md`),
//! sections 3 et 3.1. Seules les sorties sont examinées.

use std::collections::{BTreeMap, HashMap, HashSet};

use chrono::{Datelike, NaiveDate};
use releveo_core::model::{Id, YearMonth};

use crate::History;
use crate::recurrence::{AmountProfile, Recurrence};

/// Opérations minimum chez un tiers pour juger un montant inhabituel.
pub const MIN_PAYEE_OPS: usize = 6;
/// Seuil du z-score modifié (Iglewicz et Hoaglin).
pub const Z_THRESHOLD: f64 = 3.5;
/// Garde-fous d'une opération : écart d'au moins 30 % et 10 €.
pub const OP_MIN_RATIO: f64 = 0.30;
pub const OP_MIN_CENTS: i64 = 1_000;
/// Mois précédents minimum pour juger le total d'une catégorie, et à partir
/// de combien on passe de la règle robuste au z-score modifié.
pub const CATEGORY_MIN_MONTHS: usize = 4;
pub const CATEGORY_Z_MONTHS: usize = 8;
/// Règle robuste (4 à 7 mois) : au-dessus du maximum, de 1,5 × la médiane,
/// et de la médiane d'au moins 30 €.
pub const SMALL_SAMPLE_RATIO: f64 = 1.5;
/// Z-score (8 mois et plus) : écart d'au moins 30 % et 30 €.
pub const CATEGORY_MIN_RATIO: f64 = 0.30;
pub const CATEGORY_MIN_CENTS: i64 = 3_000;

/// Comment un montant a été jugé inhabituel.
#[derive(Debug, Clone, PartialEq)]
pub enum UnusualReason {
    /// Écart au montant fixe d'une récurrence.
    FixedRecurrence { recurrence: String },
    /// Écart à l'habitude chez ce tiers (z-score modifié).
    PayeeHistory { ops: usize, z: Option<f64> },
}

/// Une sortie au montant inhabituel. Montants positifs, en centimes.
#[derive(Debug, Clone, PartialEq)]
pub struct UnusualOp {
    pub op_id: Id,
    pub account_id: Id,
    pub payee_id: Option<Id>,
    pub date: NaiveDate,
    pub cents: i64,
    /// Le montant habituel : montant fixe, ou médiane chez le tiers.
    pub typical: i64,
    pub reason: UnusualReason,
}

/// Méthode employée pour un total de catégorie.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum SpikeMethod {
    /// 4 à 7 mois : au-dessus du maximum et de 1,5 × la médiane.
    SmallSample,
    /// 8 mois et plus : z-score modifié.
    RobustZ { z: f64 },
}

/// Un total mensuel de catégorie nettement au-dessus de l'habitude.
#[derive(Debug, Clone, PartialEq)]
pub struct CategorySpike {
    /// Catégorie principale (racine).
    pub category_id: Id,
    pub month: YearMonth,
    /// Jour du mois jusqu'auquel on a compté, si le mois est en cours.
    pub to_day: Option<u32>,
    pub total: i64,
    /// Médiane des mois précédents (au même jour si le mois est en cours).
    pub median: i64,
    pub previous_max: i64,
    pub months_compared: usize,
    pub method: SpikeMethod,
}

fn median(values: &[i64]) -> f64 {
    let mut v = values.to_vec();
    v.sort_unstable();
    let n = v.len();
    if n == 0 {
        0.0
    } else if n % 2 == 1 {
        v[n / 2] as f64
    } else {
        (v[n / 2 - 1] + v[n / 2]) as f64 / 2.0
    }
}

/// Z-score modifié : `0,6745 × (x − médiane) / MAD`. `None` si la MAD est
/// nulle (tous les montants identiques).
fn modified_z(x: i64, values: &[i64]) -> Option<f64> {
    let m = median(values);
    let deviations: Vec<i64> = values
        .iter()
        .map(|&v| (v as f64 - m).abs().round() as i64)
        .collect();
    let mad = median(&deviations);
    (mad > 0.0).then(|| 0.6745 * (x as f64 - m) / mad)
}

/// Les sorties inhabituelles récentes : depuis `since` (par compte).
pub fn unusual_ops(
    history: &History,
    recurrences: &[Recurrence],
    since: &HashMap<Id, NaiveDate>,
) -> Vec<UnusualOp> {
    let ops: HashMap<Id, _> = history.analysed().map(|o| (o.id, o)).collect();
    let recent = |id: &Id| {
        ops.get(id)
            .is_some_and(|o| since.get(&o.account_id).is_some_and(|s| o.date >= *s))
    };
    let mut out = Vec::new();

    // a. Écart au montant fixe d'une récurrence de sortie.
    let mut in_fixed: HashSet<Id> = HashSet::new();
    for r in recurrences.iter().filter(|r| !r.income) {
        if let AmountProfile::Fixed { cents } = r.amount {
            in_fixed.extend(r.ops.iter().chain(&r.outliers));
            for id in r.outliers.iter().filter(|id| recent(id)) {
                let o = ops[id];
                if o.cents.abs() > cents {
                    out.push(UnusualOp {
                        op_id: o.id,
                        account_id: o.account_id,
                        payee_id: o.payee_id,
                        date: o.date,
                        cents: o.cents.abs(),
                        typical: cents,
                        reason: UnusualReason::FixedRecurrence {
                            recurrence: r.key.clone(),
                        },
                    });
                }
            }
        }
    }

    // b. Écart à l'habitude chez un tiers, hors récurrences à montant fixe.
    let mut by_payee: HashMap<Id, Vec<&releveo_db::HistoryOp>> = HashMap::new();
    for o in ops
        .values()
        .filter(|o| o.cents < 0 && !in_fixed.contains(&o.id))
    {
        if let Some(p) = o.payee_id {
            by_payee.entry(p).or_default().push(o);
        }
    }
    for list in by_payee.values().filter(|l| l.len() >= MIN_PAYEE_OPS) {
        let amounts: Vec<i64> = list.iter().map(|o| o.cents.abs()).collect();
        let m = median(&amounts);
        for o in list.iter().filter(|o| recent(&o.id)) {
            let x = o.cents.abs();
            let gap = x as f64 - m;
            if gap < OP_MIN_RATIO * m || gap < OP_MIN_CENTS as f64 {
                continue;
            }
            let z = modified_z(x, &amounts);
            if z.is_some_and(|z| z <= Z_THRESHOLD) {
                continue;
            }
            out.push(UnusualOp {
                op_id: o.id,
                account_id: o.account_id,
                payee_id: o.payee_id,
                date: o.date,
                cents: x,
                typical: m.round() as i64,
                reason: UnusualReason::PayeeHistory { ops: list.len(), z },
            });
        }
    }
    out.sort_by(|a, b| b.date.cmp(&a.date).then(a.op_id.cmp(&b.op_id)));
    out
}

/// Les totaux de catégorie au-dessus de l'habitude, pour le mois de la date
/// de référence (en cours, compté jusqu'à ce jour-là) et le mois d'avant
/// (complet).
pub fn category_spikes(history: &History, reference: NaiveDate) -> Vec<CategorySpike> {
    let roots = history.roots();
    // Dépenses nettes par catégorie principale et par jour.
    let mut daily: HashMap<Id, BTreeMap<NaiveDate, i64>> = HashMap::new();
    for o in history.analysed().filter(|o| o.date <= reference) {
        for (category, cents) in o.category_amounts() {
            let Some(root) = category.and_then(|c| roots.get(&c)) else {
                continue;
            };
            if root.income {
                continue;
            }
            *daily.entry(root.id).or_default().entry(o.date).or_default() -= cents;
        }
    }

    let current = YearMonth::of(reference);
    let current_complete = reference == current.last_day();
    let mut out = Vec::new();
    for (&category, days) in &daily {
        // Total d'un mois, jusqu'au jour `day` inclus (tout le mois si `None`).
        let total = |m: YearMonth, day: Option<u32>| -> i64 {
            let end = match day {
                Some(d) => m
                    .first_day()
                    .with_day(d.min(m.last_day().day()))
                    .unwrap_or(m.last_day()),
                None => m.last_day(),
            };
            days.range(m.first_day()..=end)
                .map(|(_, v)| v)
                .sum::<i64>()
                .max(0)
        };
        let months_with_ops: Vec<YearMonth> = {
            let mut v: Vec<YearMonth> = days.keys().map(|d| YearMonth::of(*d)).collect();
            v.dedup();
            v
        };
        for (month, day) in [
            (current, (!current_complete).then(|| reference.day())),
            (current.prev(), None),
        ] {
            let previous: Vec<i64> = months_with_ops
                .iter()
                .filter(|m| **m < month)
                .map(|m| total(*m, day))
                .collect();
            if previous.len() < CATEGORY_MIN_MONTHS {
                continue;
            }
            let x = total(month, day);
            let med = median(&previous);
            let max = previous.iter().copied().max().unwrap_or(0);
            let gap = x as f64 - med;
            let method = if previous.len() < CATEGORY_Z_MONTHS {
                let spike = x > max
                    && x as f64 > SMALL_SAMPLE_RATIO * med
                    && gap >= CATEGORY_MIN_CENTS as f64;
                spike.then_some(SpikeMethod::SmallSample)
            } else {
                let z = modified_z(x, &previous);
                let spike = z.is_none_or(|z| z > Z_THRESHOLD)
                    && gap >= CATEGORY_MIN_RATIO * med
                    && gap >= CATEGORY_MIN_CENTS as f64;
                spike.then_some(SpikeMethod::RobustZ {
                    z: z.unwrap_or(f64::INFINITY),
                })
            };
            if let Some(method) = method {
                out.push(CategorySpike {
                    category_id: category,
                    month,
                    to_day: day,
                    total: x,
                    median: med.round() as i64,
                    previous_max: max,
                    months_compared: previous.len(),
                    method,
                });
            }
        }
    }
    out.sort_by(|a, b| {
        b.month
            .cmp(&a.month)
            .then((b.total - b.median).cmp(&(a.total - a.median)))
    });
    out
}
