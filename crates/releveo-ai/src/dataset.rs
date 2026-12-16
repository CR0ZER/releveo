//! Portrait statistique d'un historique, pour préparer les analyses (quelle
//! profondeur d'historique, combien de tiers réguliers, quelle part déjà
//! classée…) et pour le banc d'essai.
//!
//! **Uniquement des comptes et des proportions** : aucun nom, aucun libellé,
//! aucun montant. Le banc d'essai s'exécute sur les vraies données de
//! l'utilisateur, et ce qu'il affiche peut être partagé tel quel.

use std::collections::{HashMap, HashSet};
use std::fmt;

use releveo_core::model::{CategorySource, Id, Status, YearMonth};
use releveo_db::HistoryOp;

use crate::History;

/// Seuils du nombre d'opérations par tiers : un tiers vu au moins 3 fois peut
/// révéler une récurrence, 6 et 12 fois une habitude installée.
pub const PAYEE_THRESHOLDS: [usize; 3] = [3, 6, 12];

/// Étendue de l'historique d'un compte.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AccountSpan {
    /// Rang du compte dans l'ordre d'affichage, à partir de 1 (pas son nom).
    pub rank: usize,
    pub closed: bool,
    pub ops: usize,
    pub first: Option<YearMonth>,
    pub last: Option<YearMonth>,
}

impl AccountSpan {
    /// Nombre de mois du premier au dernier, bornes comprises.
    pub fn months(&self) -> u32 {
        span(self.first, self.last)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct DatasetStats {
    // Toutes les opérations.
    pub accounts: usize,
    pub closed_accounts: usize,
    pub ops: usize,
    pub by_status: Vec<(Status, usize)>,
    pub pending: usize,
    pub transfers: usize,
    pub per_account: Vec<AccountSpan>,

    // La base des analyses (voir `History::analysed`).
    pub analysed: usize,
    pub first: Option<YearMonth>,
    pub last: Option<YearMonth>,
    pub months_with_ops: u32,
    /// Opérations par mois : médiane et maximum, sur les mois qui en ont.
    pub ops_per_month: Option<(usize, usize)>,
    pub debits: usize,
    pub credits: usize,
    pub categorized: usize,
    pub split: usize,
    /// Origine de la catégorie des opérations classées (`None` : inconnue,
    /// par exemple une opération reprise de HomeBank).
    pub by_source: Vec<(Option<CategorySource>, usize)>,
    pub categories_used: usize,
    pub with_payee: usize,
    pub payees_used: usize,
    /// Nombre de tiers ayant au moins N opérations, pour chaque seuil.
    pub payees_at_least: Vec<(usize, usize)>,
    /// Part des opérations à tiers couverte par les 10 tiers les plus fréquents.
    pub top10_payee_share: Option<f64>,
    pub with_raw_label: usize,
    pub distinct_raw_labels: usize,
    /// Longueur des libellés bruts, en caractères : médiane et 90e centile.
    pub raw_label_length: Option<(usize, usize)>,
    pub with_memo: usize,
}

impl DatasetStats {
    pub fn compute(history: &History) -> Self {
        let ops = &history.ops;
        let by_status = Status::ALL
            .iter()
            .map(|&s| (s, ops.iter().filter(|o| o.status == s).count()))
            .collect();
        let per_account = history
            .accounts
            .iter()
            .enumerate()
            .map(|(i, a)| {
                let mine: Vec<&HistoryOp> = ops.iter().filter(|o| o.account_id == a.id).collect();
                AccountSpan {
                    rank: i + 1,
                    closed: a.closed,
                    ops: mine.len(),
                    first: mine.first().map(|o| YearMonth::of(o.date)),
                    last: mine.last().map(|o| YearMonth::of(o.date)),
                }
            })
            .collect();

        let base: Vec<&HistoryOp> = history.analysed().collect();
        let mut per_month: HashMap<YearMonth, usize> = HashMap::new();
        for o in &base {
            *per_month.entry(YearMonth::of(o.date)).or_default() += 1;
        }
        let mut monthly: Vec<usize> = per_month.values().copied().collect();
        monthly.sort_unstable();

        let mut by_source: Vec<(Option<CategorySource>, usize)> = std::iter::once(None)
            .chain(CategorySource::ALL.iter().copied().map(Some))
            .map(|s| {
                let n = base
                    .iter()
                    .filter(|o| o.is_categorized() && o.category_source == s)
                    .count();
                (s, n)
            })
            .collect();
        by_source.retain(|(_, n)| *n > 0);

        let mut per_payee: HashMap<Id, usize> = HashMap::new();
        for p in base.iter().filter_map(|o| o.payee_id) {
            *per_payee.entry(p).or_default() += 1;
        }
        let mut payee_counts: Vec<usize> = per_payee.values().copied().collect();
        payee_counts.sort_unstable_by(|a, b| b.cmp(a));
        let with_payee: usize = payee_counts.iter().sum();
        let top10: usize = payee_counts.iter().take(10).sum();

        let raw: Vec<&str> = base.iter().filter_map(|o| o.raw_label.as_deref()).collect();
        let mut lengths: Vec<usize> = raw.iter().map(|l| l.chars().count()).collect();
        lengths.sort_unstable();

        DatasetStats {
            accounts: history.accounts.len(),
            closed_accounts: history.accounts.iter().filter(|a| a.closed).count(),
            ops: ops.len(),
            by_status,
            pending: ops.iter().filter(|o| o.pending).count(),
            transfers: ops.iter().filter(|o| o.is_transfer).count(),
            per_account,

            analysed: base.len(),
            first: base.first().map(|o| YearMonth::of(o.date)),
            last: base.last().map(|o| YearMonth::of(o.date)),
            months_with_ops: per_month.len() as u32,
            ops_per_month: (!monthly.is_empty())
                .then(|| (percentile(&monthly, 50), *monthly.last().unwrap_or(&0))),
            debits: base.iter().filter(|o| o.cents < 0).count(),
            credits: base.iter().filter(|o| o.cents > 0).count(),
            categorized: base.iter().filter(|o| o.is_categorized()).count(),
            split: base.iter().filter(|o| !o.splits.is_empty()).count(),
            by_source,
            categories_used: base
                .iter()
                .filter_map(|o| o.category_id)
                .collect::<HashSet<_>>()
                .len(),
            with_payee,
            payees_used: per_payee.len(),
            payees_at_least: PAYEE_THRESHOLDS
                .iter()
                .map(|&t| (t, payee_counts.iter().filter(|&&n| n >= t).count()))
                .collect(),
            top10_payee_share: (with_payee > 0).then(|| top10 as f64 / with_payee as f64),
            with_raw_label: raw.len(),
            distinct_raw_labels: raw.iter().collect::<HashSet<_>>().len(),
            raw_label_length: (!lengths.is_empty())
                .then(|| (percentile(&lengths, 50), percentile(&lengths, 90))),
            with_memo: base
                .iter()
                .filter(|o| o.memo.as_deref().is_some_and(|m| !m.trim().is_empty()))
                .count(),
        }
    }

    /// Nombre de mois de la base des analyses, du premier au dernier.
    pub fn months(&self) -> u32 {
        span(self.first, self.last)
    }
}

/// Mois du premier au dernier, bornes comprises (0 sans opération).
fn span(first: Option<YearMonth>, last: Option<YearMonth>) -> u32 {
    match (first, last) {
        (Some(a), Some(b)) => {
            ((b.year() - a.year()) * 12 + b.month() as i32 - a.month() as i32 + 1).max(0) as u32
        }
        _ => 0,
    }
}

/// Centile par la méthode du rang le plus proche, sur une liste triée non vide.
fn percentile(sorted: &[usize], p: usize) -> usize {
    let rank = (p * sorted.len()).div_ceil(100).max(1);
    sorted[rank - 1]
}

fn pct(part: usize, whole: usize) -> String {
    if whole == 0 {
        "—".to_owned()
    } else {
        format!("{:.0} %", part as f64 * 100.0 / whole as f64)
    }
}

fn status_label(s: Status) -> &'static str {
    match s {
        Status::None => "à pointer",
        Status::Cleared => "pointées",
        Status::Reconciled => "rapprochées",
        Status::Remind => "rappels",
        Status::Void => "annulées",
    }
}

fn source_label(s: Option<CategorySource>) -> &'static str {
    match s {
        None => "origine inconnue",
        Some(CategorySource::Manual) => "à la main",
        Some(CategorySource::Rule) => "par une règle",
        Some(CategorySource::Import) => "par le fichier importé",
        Some(CategorySource::Ai) => "par l'analyse automatique",
    }
}

fn period(first: Option<YearMonth>, last: Option<YearMonth>) -> String {
    match (first, last) {
        (Some(a), Some(b)) => format!("{a} → {b} ({} mois)", span(first, last)),
        _ => "—".to_owned(),
    }
}

/// Le rapport du banc d'essai, en français.
impl fmt::Display for DatasetStats {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let line = |f: &mut fmt::Formatter<'_>, label: &str, value: String| {
            writeln!(f, "  {label:<38} {value}")
        };

        writeln!(f, "Toutes les opérations")?;
        line(
            f,
            "Comptes",
            format!("{} (dont {} clos)", self.accounts, self.closed_accounts),
        )?;
        line(f, "Opérations", self.ops.to_string())?;
        for (s, n) in &self.by_status {
            line(
                f,
                &format!("  {}", status_label(*s)),
                format!("{n} ({})", pct(*n, self.ops)),
            )?;
        }
        line(
            f,
            "En attente",
            format!("{} ({})", self.pending, pct(self.pending, self.ops)),
        )?;
        line(
            f,
            "Virements entre comptes",
            format!("{} ({})", self.transfers, pct(self.transfers, self.ops)),
        )?;
        for a in &self.per_account {
            line(
                f,
                &format!(
                    "Compte n° {}{}",
                    a.rank,
                    if a.closed { " (clos)" } else { "" }
                ),
                format!("{} opérations, {}", a.ops, period(a.first, a.last)),
            )?;
        }

        writeln!(f)?;
        writeln!(
            f,
            "Base des analyses (hors annulées, rappels, en attente, virements, comptes exclus)"
        )?;
        line(
            f,
            "Opérations",
            format!(
                "{} ({} des opérations)",
                self.analysed,
                pct(self.analysed, self.ops)
            ),
        )?;
        line(f, "Période", period(self.first, self.last))?;
        line(
            f,
            "Mois avec des opérations",
            self.months_with_ops.to_string(),
        )?;
        if let Some((median, max)) = self.ops_per_month {
            line(
                f,
                "Opérations par mois",
                format!("médiane {median}, maximum {max}"),
            )?;
        }
        line(
            f,
            "Sorties / entrées",
            format!("{} / {}", self.debits, self.credits),
        )?;

        writeln!(f)?;
        writeln!(f, "Catégories")?;
        line(
            f,
            "Opérations classées",
            format!(
                "{} ({})",
                self.categorized,
                pct(self.categorized, self.analysed)
            ),
        )?;
        line(f, "  dont ventilées", self.split.to_string())?;
        for (s, n) in &self.by_source {
            line(
                f,
                &format!("  {}", source_label(*s)),
                format!("{n} ({} des classées)", pct(*n, self.categorized)),
            )?;
        }
        line(f, "Catégories utilisées", self.categories_used.to_string())?;

        writeln!(f)?;
        writeln!(f, "Tiers")?;
        line(
            f,
            "Opérations avec un tiers",
            format!(
                "{} ({})",
                self.with_payee,
                pct(self.with_payee, self.analysed)
            ),
        )?;
        line(f, "Tiers utilisés", self.payees_used.to_string())?;
        for (t, n) in &self.payees_at_least {
            line(f, &format!("  vus au moins {t} fois"), n.to_string())?;
        }
        if let Some(share) = self.top10_payee_share {
            line(
                f,
                "Part des 10 tiers les plus fréquents",
                format!("{:.0} %", share * 100.0),
            )?;
        }

        writeln!(f)?;
        writeln!(f, "Libellés")?;
        line(
            f,
            "Avec un libellé de la banque",
            format!(
                "{} ({})",
                self.with_raw_label,
                pct(self.with_raw_label, self.analysed)
            ),
        )?;
        line(
            f,
            "  libellés différents",
            self.distinct_raw_labels.to_string(),
        )?;
        if let Some((median, p90)) = self.raw_label_length {
            line(
                f,
                "  longueur (caractères)",
                format!("médiane {median}, 90e centile {p90}"),
            )?;
        }
        line(
            f,
            "Avec une note",
            format!(
                "{} ({})",
                self.with_memo,
                pct(self.with_memo, self.analysed)
            ),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use releveo_db::Database;

    fn example() -> (Database, History) {
        let today = chrono::NaiveDate::from_ymd_opt(2026, 11, 30).unwrap();
        let mut db = Database::open_in_memory().unwrap();
        releveo_import::import_homebank(
            &mut db,
            include_str!("../../releveo-import/tests/fixtures/exemple.xhb"),
            today,
        )
        .unwrap();
        let history = History::load(&db).unwrap();
        (db, history)
    }

    #[test]
    fn portrait_du_portefeuille_d_exemple() {
        let (db, history) = example();
        let stats = DatasetStats::compute(&history);
        assert_eq!(stats.ops, db.stats().unwrap().transactions as usize);
        assert_eq!(stats.accounts, history.accounts.len());
        assert_eq!(
            stats.by_status.iter().map(|(_, n)| n).sum::<usize>(),
            stats.ops
        );
        assert!(stats.analysed <= stats.ops);
        assert!(stats.categorized <= stats.analysed);
        assert!(stats.months_with_ops <= stats.months());
        assert_eq!(
            stats.by_source.iter().map(|(_, n)| n).sum::<usize>(),
            stats.categorized
        );
        // La base des analyses écarte les virements, les annulées et les rappels.
        assert!(
            history
                .analysed()
                .all(|o| !o.is_transfer && o.status.counts() && !o.pending)
        );
    }

    #[test]
    fn le_rapport_ne_montre_aucun_nom_ni_libelle() {
        let (db, history) = example();
        let today = chrono::NaiveDate::from_ymd_opt(2026, 11, 30).unwrap();
        let report = format!(
            "{}{}",
            DatasetStats::compute(&history),
            crate::VeilleMetrics::compute(&history, today)
        );
        let mut secrets: Vec<String> = db
            .payee_options()
            .unwrap()
            .into_iter()
            .map(|p| p.name)
            .collect();
        secrets.extend(db.accounts_admin().unwrap().into_iter().map(|a| a.name));
        secrets.extend(history.ops.iter().filter_map(|o| o.memo.clone()));
        secrets.extend(history.ops.iter().filter_map(|o| o.raw_label.clone()));
        secrets.retain(|s| s.chars().count() >= 4);
        assert!(!secrets.is_empty());
        for s in secrets {
            assert!(!report.contains(&s), "le rapport contient « {s} »");
        }
    }

    #[test]
    fn centiles_et_etendue() {
        assert_eq!(percentile(&[1, 2, 3, 4, 5, 6, 7, 8, 9, 10], 50), 5);
        assert_eq!(percentile(&[1, 2, 3, 4, 5, 6, 7, 8, 9, 10], 90), 9);
        assert_eq!(percentile(&[7], 90), 7);
        let ym = |y, m| YearMonth::new(y, m);
        assert_eq!(span(ym(2025, 9), ym(2026, 11)), 15);
        assert_eq!(span(ym(2026, 7), ym(2026, 7)), 1);
        assert_eq!(span(None, None), 0);
    }
}
