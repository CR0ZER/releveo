//! Totaux mensuels : entrées, sorties, dépenses par catégorie, état du relevé.

use std::collections::{BTreeMap, HashMap};

use serde::Serialize;

use crate::Money;
use crate::model::{Category, Entry, Id, Status, YearMonth};

/// Entrées et sorties d'un mois, hors virements internes.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize)]
pub struct MonthTotals {
    /// Somme des montants positifs.
    pub income: Money,
    /// Somme des montants négatifs, en valeur positive.
    pub expense: Money,
    pub count: u32,
}

impl MonthTotals {
    pub fn net(&self) -> Money {
        self.income - self.expense
    }
}

/// État du relevé d'un mois.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum MonthState {
    /// Toutes les opérations sont rapprochées.
    Reconciled,
    /// Il reste des opérations à pointer ou à rapprocher.
    InProgress,
    /// Aucune opération ce mois-ci.
    Empty,
}

/// Totaux de chaque mois. Les virements internes, rappels, annulées et
/// opérations en attente sont exclus.
pub fn monthly_totals<'a>(
    entries: impl IntoIterator<Item = &'a Entry>,
) -> BTreeMap<YearMonth, MonthTotals> {
    let mut months: BTreeMap<YearMonth, MonthTotals> = BTreeMap::new();
    for e in entries.into_iter().filter(|e| e.counts()) {
        let t = months.entry(YearMonth::of(e.date)).or_default();
        if e.is_transfer {
            continue;
        }
        t.count += 1;
        if e.amount.is_negative() {
            t.expense += e.amount.abs();
        } else {
            t.income += e.amount;
        }
    }
    months
}

/// État du relevé d'un mois d'après le statut de ses opérations.
pub fn month_state<'a>(entries: impl IntoIterator<Item = &'a Entry>) -> MonthState {
    let mut any = false;
    for e in entries.into_iter().filter(|e| e.counts()) {
        any = true;
        if e.status != Status::Reconciled {
            return MonthState::InProgress;
        }
    }
    if any {
        MonthState::Reconciled
    } else {
        MonthState::Empty
    }
}

/// Dépenses d'une catégorie principale sur un mois, et sa moyenne.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct CategorySpending {
    /// Catégorie principale ; `None` = opérations sans catégorie.
    pub category_id: Option<Id>,
    /// Dépenses nettes du mois (remboursements déduits), en valeur positive.
    pub spent: Money,
    /// Moyenne mensuelle des dépenses sur les mois de référence.
    pub average: Money,
}

/// Remonte une catégorie à sa catégorie principale.
fn top_level(categories: &HashMap<Id, &Category>, id: Option<Id>) -> Option<Id> {
    let cat = categories.get(&id?)?;
    Some(cat.parent_id.unwrap_or(cat.id))
}

/// Dépenses nettes par catégorie principale, par mois (positives ; un
/// remboursement les réduit). Les catégories de revenu sont ignorées ; `None`
/// regroupe les opérations sans catégorie.
pub fn expenses_by_top_category<'a>(
    entries: impl IntoIterator<Item = &'a Entry>,
    categories: &[Category],
) -> HashMap<(YearMonth, Option<Id>), Money> {
    let by_id: HashMap<Id, &Category> = categories.iter().map(|c| (c.id, c)).collect();
    spending_by_month(entries, &by_id)
}

/// Dépenses nettes par catégorie principale, par mois.
fn spending_by_month<'a>(
    entries: impl IntoIterator<Item = &'a Entry>,
    categories: &HashMap<Id, &Category>,
) -> HashMap<(YearMonth, Option<Id>), Money> {
    let mut out: HashMap<(YearMonth, Option<Id>), Money> = HashMap::new();
    for e in entries.into_iter().filter(|e| e.counts() && !e.is_transfer) {
        let month = YearMonth::of(e.date);
        for (cat, amount) in e.category_amounts() {
            let top = top_level(categories, cat);
            let is_income_category = top
                .and_then(|id| categories.get(&id))
                .is_some_and(|c| c.kind == crate::model::CategoryKind::Income);
            if is_income_category {
                continue;
            }
            // Une dépense compte en positif, un remboursement la réduit.
            *out.entry((month, top)).or_default() -= amount;
        }
    }
    out
}

/// Montants nets par catégorie (exacte, ventilations comprises) et par mois,
/// signés : négatifs pour les dépenses, positifs pour les recettes. Les
/// virements internes, rappels, annulées et opérations en attente sont exclus ;
/// `None` regroupe les opérations sans catégorie.
pub fn category_flows<'a>(
    entries: impl IntoIterator<Item = &'a Entry>,
) -> HashMap<(YearMonth, Option<Id>), Money> {
    let mut out: HashMap<(YearMonth, Option<Id>), Money> = HashMap::new();
    for e in entries.into_iter().filter(|e| e.counts() && !e.is_transfer) {
        let month = YearMonth::of(e.date);
        for (cat, amount) in e.category_amounts() {
            *out.entry((month, cat)).or_default() += amount;
        }
    }
    out
}

/// Dépenses du mois par catégorie principale, comparées à la moyenne des
/// `reference_months` mois précédents (mois vides compris). Triées de la plus
/// grosse dépense à la plus petite ; les catégories sans dépense ce mois-ci
/// ou en solde créditeur sont omises.
pub fn category_spending<'a>(
    entries: impl IntoIterator<Item = &'a Entry>,
    categories: &[Category],
    month: YearMonth,
    reference_months: u32,
) -> Vec<CategorySpending> {
    let by_id: HashMap<Id, &Category> = categories.iter().map(|c| (c.id, c)).collect();
    let spending = spending_by_month(entries, &by_id);

    let reference: Vec<YearMonth> = (1..=reference_months as i32)
        .map(|i| month.add_months(-i))
        .collect();

    let mut result: Vec<CategorySpending> = spending
        .iter()
        .filter(|((m, _), spent)| *m == month && spent.cents() > 0)
        .map(|((_, cat), spent)| {
            let total: i64 = reference
                .iter()
                .map(|m| spending.get(&(*m, *cat)).map_or(0, |v| v.cents()))
                .sum();
            let average = if reference.is_empty() {
                0
            } else {
                (total as f64 / reference.len() as f64).round() as i64
            };
            CategorySpending {
                category_id: *cat,
                spent: *spent,
                average: Money::from_cents(average.max(0)),
            }
        })
        .collect();
    result.sort_by(|a, b| {
        b.spent
            .cmp(&a.spent)
            .then(a.category_id.cmp(&b.category_id))
    });
    result
}

/// Dépenses par catégorie principale sur une année, comparées à celles de
/// l'année précédente : `average` porte alors le total de l'année d'avant.
pub fn year_category_spending<'a>(
    entries: impl IntoIterator<Item = &'a Entry>,
    categories: &[Category],
    year: i32,
) -> Vec<CategorySpending> {
    let by_id: HashMap<Id, &Category> = categories.iter().map(|c| (c.id, c)).collect();
    let mut totals: HashMap<(i32, Option<Id>), Money> = HashMap::new();
    for ((month, cat), spent) in spending_by_month(entries, &by_id) {
        *totals.entry((month.year(), cat)).or_default() += spent;
    }
    let mut result: Vec<CategorySpending> = totals
        .iter()
        .filter(|((y, _), spent)| *y == year && spent.cents() > 0)
        .map(|((_, cat), spent)| CategorySpending {
            category_id: *cat,
            spent: *spent,
            average: Money::from_cents(
                totals
                    .get(&(year - 1, *cat))
                    .map_or(0, |v| v.cents())
                    .max(0),
            ),
        })
        .collect();
    result.sort_by(|a, b| {
        b.spent
            .cmp(&a.spent)
            .then(a.category_id.cmp(&b.category_id))
    });
    result
}

#[cfg(test)]
mod tests {
    use chrono::NaiveDate;

    use super::*;
    use crate::model::{CategoryKind, Split};
    use crate::testing::entry;

    fn d(m: u32, day: u32) -> NaiveDate {
        NaiveDate::from_ymd_opt(2026, m, day).unwrap()
    }

    fn ym(m: u32) -> YearMonth {
        YearMonth::new(2026, m).unwrap()
    }

    fn cat(id: Id, parent: Option<Id>, kind: CategoryKind) -> Category {
        Category {
            id,
            parent_id: parent,
            name: format!("c{id}"),
            kind,
        }
    }

    #[test]
    fn totaux_mensuels_hors_virements() {
        let mut transfer = entry(3, d(11, 5), -20_000, Status::Cleared);
        transfer.is_transfer = true;
        let entries = [
            entry(1, d(11, 1), 245_000, Status::Reconciled),
            entry(2, d(11, 2), -78_000, Status::Reconciled),
            transfer,
            entry(4, d(11, 9), -500, Status::Void),
            entry(5, d(10, 30), -1_000, Status::Reconciled),
        ];
        let months = monthly_totals(&entries);
        let nov = months[&ym(11)];
        assert_eq!(nov.income.cents(), 245_000);
        assert_eq!(nov.expense.cents(), 78_000);
        assert_eq!(nov.net().cents(), 167_000);
        assert_eq!(nov.count, 2);
        assert_eq!(months[&ym(10)].expense.cents(), 1_000);
    }

    #[test]
    fn etat_du_mois() {
        let done = [entry(1, d(11, 1), -1, Status::Reconciled)];
        let doing = [
            entry(1, d(11, 1), -1, Status::Reconciled),
            entry(2, d(11, 2), -1, Status::Cleared),
        ];
        let ignored = [entry(1, d(11, 1), -1, Status::Void)];
        assert_eq!(month_state(&done), MonthState::Reconciled);
        assert_eq!(month_state(&doing), MonthState::InProgress);
        assert_eq!(month_state(&ignored), MonthState::Empty);
        assert_eq!(month_state(&[]), MonthState::Empty);
    }

    #[test]
    fn depenses_par_categorie_avec_moyenne_et_ventilations() {
        let categories = [
            cat(1, None, CategoryKind::Expense),    // Alimentation
            cat(2, Some(1), CategoryKind::Expense), // Alimentation:Courses
            cat(3, None, CategoryKind::Expense),    // Logement
            cat(9, None, CategoryKind::Income),     // Salaire
        ];
        let mut split = entry(10, d(11, 4), -10_000, Status::None);
        split.category_id = None;
        split.splits = vec![
            Split {
                category_id: Some(2),
                amount: Money::from_cents(-6_000),
                memo: None,
            },
            Split {
                category_id: Some(3),
                amount: Money::from_cents(-4_000),
                memo: None,
            },
        ];
        let mut e = vec![
            split,
            entry(11, d(11, 6), -2_000, Status::None),
            entry(12, d(11, 28), 245_000, Status::None),
            // Mois précédents : alimentation à 3 000 puis 9 000.
            entry(13, d(10, 4), -3_000, Status::Reconciled),
            entry(14, d(9, 4), -9_000, Status::Reconciled),
        ];
        e[1].category_id = Some(2);
        e[2].category_id = Some(9);
        e[3].category_id = Some(2);
        e[4].category_id = Some(1);

        let result = category_spending(&e, &categories, ym(11), 3);
        assert_eq!(result.len(), 2, "le salaire (revenu) n'apparaît pas");
        assert_eq!(result[0].category_id, Some(1));
        assert_eq!(result[0].spent.cents(), 8_000);
        // (3 000 + 9 000 + 0) / 3 mois
        assert_eq!(result[0].average.cents(), 4_000);
        assert_eq!(result[1].category_id, Some(3));
        assert_eq!(result[1].spent.cents(), 4_000);
        assert_eq!(result[1].average.cents(), 0);
    }

    #[test]
    fn flux_par_categorie_et_par_mois() {
        let mut split = entry(1, d(11, 4), -10_000, Status::None);
        split.splits = vec![
            Split {
                category_id: Some(2),
                amount: Money::from_cents(-6_000),
                memo: None,
            },
            Split {
                category_id: Some(3),
                amount: Money::from_cents(-4_000),
                memo: None,
            },
        ];
        let mut transfer = entry(2, d(11, 5), -20_000, Status::None);
        transfer.is_transfer = true;
        let mut salary = entry(3, d(11, 28), 245_000, Status::None);
        salary.category_id = Some(9);
        let mut refund = entry(4, d(10, 2), 1_500, Status::None);
        refund.category_id = Some(2);
        let e = [
            split,
            transfer,
            salary,
            refund,
            entry(5, d(11, 9), -700, Status::Void),
        ];
        let flows = category_flows(&e);
        assert_eq!(flows[&(ym(11), Some(2))].cents(), -6_000);
        assert_eq!(flows[&(ym(11), Some(3))].cents(), -4_000);
        assert_eq!(flows[&(ym(11), Some(9))].cents(), 245_000);
        assert_eq!(flows[&(ym(10), Some(2))].cents(), 1_500);
        assert_eq!(flows.len(), 4, "ni virement ni opération annulée");
    }

    #[test]
    fn un_remboursement_reduit_la_depense() {
        let categories = [cat(1, None, CategoryKind::Expense)];
        let mut e = vec![
            entry(1, d(11, 1), -5_000, Status::None),
            entry(2, d(11, 2), 1_500, Status::None),
        ];
        e[0].category_id = Some(1);
        e[1].category_id = Some(1);
        let result = category_spending(&e, &categories, ym(11), 12);
        assert_eq!(result[0].spent.cents(), 3_500);
    }
}
