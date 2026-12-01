//! Budget : un montant par catégorie principale de dépense et par mois,
//! comparé à ce qui a été dépensé. Un budget annuel est réparti sur les 12
//! mois.

use std::collections::{HashMap, HashSet};

use chrono::{Datelike, NaiveDate};
use releveo_core::Money;
use releveo_core::model::{CategoryKind, Id, YearMonth};
use releveo_core::months;
use rusqlite::{Connection, OptionalExtension, params};
use serde::Serialize;
use specta::Type;

use crate::read::{categories, entries};
use crate::write::Writer;
use crate::{DbError, Result};

fn invalid<T>(message: impl Into<String>) -> Result<T> {
    Err(DbError::Invalid(message.into()))
}

/// Une catégorie budgétée.
#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct BudgetLine {
    #[specta(type = specta_typescript::Number)]
    pub category_id: Id,
    pub name: String,
    /// Budget de la période, en positif.
    #[specta(type = specta_typescript::Number)]
    pub budget: i64,
    /// Dépensé sur la période (remboursements déduits), en positif.
    #[specta(type = specta_typescript::Number)]
    pub spent: i64,
    /// Budget des mois déjà commencés (vue de l'année) : où on devrait en être.
    #[specta(type = specta_typescript::Number)]
    pub budget_to_date: i64,
    /// Le même budget chaque mois de l'année (sinon, il varie selon les mois).
    pub same_every_month: bool,
}

/// Une catégorie dépensée sans budget.
#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct UnbudgetedLine {
    /// `None` : opérations sans catégorie.
    #[specta(type = Option<specta_typescript::Number>)]
    pub category_id: Option<Id>,
    pub name: Option<String>,
    #[specta(type = specta_typescript::Number)]
    pub spent: i64,
    /// Moyenne mensuelle des 12 mois précédents, pour proposer un budget.
    #[specta(type = specta_typescript::Number)]
    pub monthly_average: i64,
}

/// Le budget d'un mois, ou d'une année.
#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct BudgetView {
    pub year: i32,
    /// `None` : toute l'année.
    pub month: Option<u32>,
    pub lines: Vec<BudgetLine>,
    pub unbudgeted: Vec<UnbudgetedLine>,
    #[specta(type = specta_typescript::Number)]
    pub total_budget: i64,
    #[specta(type = specta_typescript::Number)]
    pub total_spent: i64,
    #[specta(type = specta_typescript::Number)]
    pub unbudgeted_spent: i64,
    /// Catégories principales de dépense, pour en ajouter au budget.
    pub categories: Vec<BudgetCategory>,
}

/// Une catégorie principale de dépense.
#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct BudgetCategory {
    #[specta(type = specta_typescript::Number)]
    pub id: Id,
    pub name: String,
    pub budgeted: bool,
    #[specta(type = specta_typescript::Number)]
    pub monthly_average: i64,
}

pub(crate) fn budget_view(
    conn: &Connection,
    year: i32,
    month: Option<u32>,
    today: NaiveDate,
) -> Result<BudgetView> {
    let cats = categories(conn)?;
    let excluded: HashSet<Id> = {
        let mut stmt = conn.prepare("SELECT id FROM accounts WHERE exclude_budget = 1")?;
        stmt.query_map([], |r| r.get::<_, Id>(0))?
            .collect::<std::result::Result<_, _>>()?
    };
    let e: Vec<_> = entries(conn, None)?
        .into_iter()
        .filter(|x| !excluded.contains(&x.account_id))
        .collect();
    let spending = months::expenses_by_top_category(&e, &cats);

    let months_of: Vec<u32> = match month {
        Some(m) => vec![m],
        None => (1..=12).collect(),
    };
    let ym = |m: u32| YearMonth::new(year, m);
    let spent_in = |cat: Option<Id>| -> i64 {
        months_of
            .iter()
            .filter_map(|m| ym(*m))
            .map(|m| spending.get(&(m, cat)).map_or(0, |v| v.cents()))
            .sum()
    };
    // Moyenne des 12 mois avant la période (avant le mois, ou avant janvier).
    let reference = ym(month.unwrap_or(1)).unwrap_or_else(|| YearMonth::of(today));
    let average = |cat: Option<Id>| -> i64 {
        let total: i64 = (1..=12)
            .map(|i| reference.add_months(-i))
            .map(|m| spending.get(&(m, cat)).map_or(0, |v| v.cents()))
            .sum();
        (total as f64 / 12.0).round().max(0.0) as i64
    };

    // Budgets enregistrés : catégorie → montant de chaque mois de l'année.
    let mut budgets: HashMap<Id, [i64; 12]> = HashMap::new();
    {
        let mut stmt =
            conn.prepare("SELECT category_id, month, amount FROM budgets WHERE year = ?1")?;
        let rows = stmt.query_map([year], |r| {
            Ok((r.get::<_, Id>(0)?, r.get::<_, u32>(1)?, r.get::<_, i64>(2)?))
        })?;
        for row in rows {
            let (cat, m, amount) = row?;
            if (1..=12).contains(&m) {
                budgets.entry(cat).or_insert([0; 12])[(m - 1) as usize] = -amount;
            }
        }
    }
    let elapsed = match year.cmp(&today.year()) {
        std::cmp::Ordering::Less => 12,
        std::cmp::Ordering::Equal => today.month(),
        std::cmp::Ordering::Greater => 0,
    } as usize;

    let tops: Vec<_> = cats
        .iter()
        .filter(|c| c.parent_id.is_none() && c.kind == CategoryKind::Expense)
        .collect();
    let mut lines = Vec::new();
    for c in &tops {
        let Some(per_month) = budgets.get(&c.id) else {
            continue;
        };
        let budget: i64 = months_of.iter().map(|m| per_month[(*m - 1) as usize]).sum();
        if budget == 0 {
            continue;
        }
        lines.push(BudgetLine {
            category_id: c.id,
            name: c.name.clone(),
            budget,
            spent: spent_in(Some(c.id)).max(0),
            budget_to_date: match month {
                Some(_) => budget,
                None => per_month[..elapsed].iter().sum(),
            },
            same_every_month: per_month.iter().all(|v| *v == per_month[0]),
        });
    }
    lines.sort_by(|a, b| b.budget.cmp(&a.budget).then(a.name.cmp(&b.name)));

    let budgeted: HashSet<Id> = lines.iter().map(|l| l.category_id).collect();
    let mut unbudgeted: Vec<UnbudgetedLine> = tops
        .iter()
        .filter(|c| !budgeted.contains(&c.id))
        .map(|c| (Some(c.id), Some(c.name.clone())))
        .chain(std::iter::once((None, None)))
        .map(|(id, name)| UnbudgetedLine {
            category_id: id,
            name,
            spent: spent_in(id).max(0),
            monthly_average: average(id),
        })
        .filter(|l| l.spent > 0)
        .collect();
    unbudgeted.sort_by_key(|l| std::cmp::Reverse(l.spent));

    let categories = tops
        .iter()
        .map(|c| BudgetCategory {
            id: c.id,
            name: c.name.clone(),
            budgeted: budgeted.contains(&c.id),
            monthly_average: average(Some(c.id)),
        })
        .collect();

    Ok(BudgetView {
        year,
        month,
        total_budget: lines.iter().map(|l| l.budget).sum(),
        total_spent: lines.iter().map(|l| l.spent).sum(),
        unbudgeted_spent: unbudgeted.iter().map(|l| l.spent).sum(),
        lines,
        unbudgeted,
        categories,
    })
}

impl Writer<'_> {
    fn check_budget_category(&self, id: Id) -> Result<()> {
        let row: Option<(Option<Id>, String)> = self
            .tx
            .query_row(
                "SELECT parent_id, kind FROM categories WHERE id = ?1",
                [id],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .optional()?;
        match row {
            None => invalid("cette catégorie n'existe plus"),
            Some((Some(_), _)) => invalid("le budget se fixe sur une catégorie principale"),
            Some((None, kind)) if kind != "expense" => {
                invalid("le budget se fixe sur une catégorie de dépense")
            }
            Some(_) => Ok(()),
        }
    }

    /// Fixe le budget d'une catégorie : `per_month` chaque mois (`month` :
    /// ce mois seulement, sinon toute l'année), en positif. Zéro le retire.
    pub fn set_category_budget(
        &self,
        category: Id,
        year: i32,
        month: Option<u32>,
        per_month: Money,
    ) -> Result<()> {
        self.check_budget_category(category)?;
        if per_month.cents() < 0 {
            return invalid("le budget est un montant positif");
        }
        let months: Vec<u32> = match month {
            Some(m) if (1..=12).contains(&m) => vec![m],
            Some(_) => return invalid("mois invalide"),
            None => (1..=12).collect(),
        };
        for m in months {
            if per_month.cents() == 0 {
                self.tx.execute(
                    "DELETE FROM budgets WHERE category_id = ?1 AND year = ?2 AND month = ?3",
                    params![category, year, m],
                )?;
            } else {
                self.set_budget(category, year, m, Money::from_cents(-per_month.cents()))?;
            }
        }
        Ok(())
    }

    /// Fixe un budget annuel, réparti sur les 12 mois (les centimes qui
    /// restent vont en décembre).
    pub fn set_yearly_budget(&self, category: Id, year: i32, yearly: Money) -> Result<()> {
        self.check_budget_category(category)?;
        if yearly.cents() <= 0 {
            return invalid("le budget annuel est un montant positif");
        }
        let base = yearly.cents() / 12;
        for m in 1..=12u32 {
            let amount = if m == 12 {
                yearly.cents() - base * 11
            } else {
                base
            };
            self.set_budget(category, year, m, Money::from_cents(-amount))?;
        }
        Ok(())
    }

    /// Retire le budget d'une catégorie pour toute l'année.
    pub fn remove_category_budget(&self, category: Id, year: i32) -> Result<()> {
        self.tx.execute(
            "DELETE FROM budgets WHERE category_id = ?1 AND year = ?2",
            params![category, year],
        )?;
        Ok(())
    }
}
