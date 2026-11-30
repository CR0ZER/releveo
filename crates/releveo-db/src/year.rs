//! Vue annuelle : les 12 mois d'une année côte à côte, pour un compte ou pour
//! tous, et les catégories mois par mois.

use std::collections::{BTreeSet, HashMap};

use chrono::{Datelike, NaiveDate};
use releveo_core::model::{Category, CategoryKind, Entry, Id, YearMonth};
use releveo_core::months;
use rusqlite::{Connection, OptionalExtension};
use serde::Serialize;
use specta::Type;

use crate::Result;
use crate::read::{MonthStateDto, categories, entries};

/// Un mois de l'année.
#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct YearMonthRow {
    /// `AAAA-MM`
    pub month: String,
    #[specta(type = specta_typescript::Number)]
    pub income: i64,
    #[specta(type = specta_typescript::Number)]
    pub expense: i64,
    /// Entrées moins sorties (hors virements internes) : ce qui a été épargné.
    #[specta(type = specta_typescript::Number)]
    pub net: i64,
    pub count: u32,
    /// Solde à la fin du mois (virements internes compris).
    #[specta(type = specta_typescript::Number)]
    pub closing_balance: i64,
    /// Le mois n'a pas encore commencé.
    pub future: bool,
    pub state: MonthStateDto,
}

/// Entrées, sorties et épargne d'une année.
#[derive(Debug, Clone, Copy, Default, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct YearTotals {
    #[specta(type = specta_typescript::Number)]
    pub income: i64,
    #[specta(type = specta_typescript::Number)]
    pub expense: i64,
    #[specta(type = specta_typescript::Number)]
    pub net: i64,
}

/// Une catégorie mois par mois.
#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct YearCategoryRow {
    /// `None` : opérations sans catégorie.
    #[specta(type = Option<specta_typescript::Number>)]
    pub category_id: Option<Id>,
    /// Catégorie principale d'une sous-catégorie.
    #[specta(type = Option<specta_typescript::Number>)]
    pub parent_id: Option<Id>,
    pub name: String,
    /// `expense`, `income`, ou `none` pour « sans catégorie ».
    pub kind: String,
    /// Les 12 mois, montants signés (une sous-catégorie est comprise dans sa
    /// catégorie principale).
    #[specta(type = Vec<specta_typescript::Number>)]
    pub months: Vec<i64>,
    #[specta(type = specta_typescript::Number)]
    pub total: i64,
    /// Total de l'année précédente, pour comparer.
    #[specta(type = specta_typescript::Number)]
    pub previous_total: i64,
}

/// La vue d'une année.
#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct YearView {
    pub year: i32,
    /// Années qui contiennent des opérations, de la plus ancienne à la plus récente.
    pub years: Vec<i32>,
    /// Solde au 1er janvier.
    #[specta(type = specta_typescript::Number)]
    pub opening_balance: i64,
    /// Solde au 31 décembre (ou à la fin du dernier mois écoulé).
    #[specta(type = specta_typescript::Number)]
    pub closing_balance: i64,
    pub months: Vec<YearMonthRow>,
    pub totals: YearTotals,
    /// L'année précédente, si elle contient des opérations.
    pub previous: Option<YearTotals>,
    /// Mois écoulés (12 pour une année passée), pour les moyennes.
    pub months_elapsed: u32,
    /// Recettes, puis dépenses, puis « sans catégorie » ; chaque catégorie
    /// principale suivie de ses sous-catégories.
    pub categories: Vec<YearCategoryRow>,
}

fn initial_balance(conn: &Connection, account: Option<Id>) -> Result<i64> {
    Ok(match account {
        Some(id) => conn
            .query_row(
                "SELECT initial_balance FROM accounts WHERE id = ?1",
                [id],
                |r| r.get(0),
            )
            .optional()?
            .unwrap_or(0),
        None => conn.query_row(
            "SELECT COALESCE(SUM(initial_balance), 0) FROM accounts
             WHERE closed = 0 AND exclude_reports = 0",
            [],
            |r| r.get(0),
        )?,
    })
}

fn totals_of(entries: &[&Entry]) -> YearTotals {
    let mut t = YearTotals::default();
    for m in months::monthly_totals(entries.iter().copied()).values() {
        t.income += m.income.cents();
        t.expense += m.expense.cents();
    }
    t.net = t.income - t.expense;
    t
}

fn month_of(year: i32, month: u32) -> YearMonth {
    YearMonth::new(year, month).unwrap_or_else(|| YearMonth::of(NaiveDate::MIN))
}

pub(crate) fn year_view(
    conn: &Connection,
    year: i32,
    account: Option<Id>,
    today: NaiveDate,
) -> Result<YearView> {
    let e = entries(conn, account)?;
    let years: Vec<i32> = e
        .iter()
        .map(|x| x.date.year())
        .collect::<BTreeSet<_>>()
        .into_iter()
        .collect();
    let in_year = |y: i32| -> Vec<&Entry> { e.iter().filter(|x| x.date.year() == y).collect() };
    let this_year = in_year(year);
    let last_year = in_year(year - 1);

    // Soldes : solde initial et toutes les opérations comptées jusqu'à la date.
    let first_day = NaiveDate::from_ymd_opt(year, 1, 1).unwrap_or(NaiveDate::MIN);
    let mut balance = initial_balance(conn, account)?
        + e.iter()
            .filter(|x| x.counts() && x.date < first_day)
            .map(|x| x.amount.cents())
            .sum::<i64>();
    let opening_balance = balance;

    let totals_by_month = months::monthly_totals(this_year.iter().copied());
    let current = YearMonth::of(today);
    let mut rows = Vec::with_capacity(12);
    let mut closing_balance = opening_balance;
    for m in 1..=12 {
        let month = month_of(year, m);
        let of_month: Vec<&Entry> = this_year
            .iter()
            .copied()
            .filter(|x| month.contains(x.date))
            .collect();
        balance += of_month
            .iter()
            .filter(|x| x.counts())
            .map(|x| x.amount.cents())
            .sum::<i64>();
        let future = month > current;
        if !future {
            closing_balance = balance;
        }
        let t = totals_by_month.get(&month).copied().unwrap_or_default();
        rows.push(YearMonthRow {
            month: month.to_string(),
            income: t.income.cents(),
            expense: t.expense.cents(),
            net: t.net().cents(),
            count: t.count,
            closing_balance: balance,
            future,
            state: months::month_state(of_month.iter().copied()).into(),
        });
    }

    let months_elapsed = match year.cmp(&today.year()) {
        std::cmp::Ordering::Less => 12,
        std::cmp::Ordering::Equal => today.month(),
        std::cmp::Ordering::Greater => 0,
    };

    Ok(YearView {
        year,
        years,
        opening_balance,
        closing_balance,
        months: rows,
        totals: totals_of(&this_year),
        previous: (!last_year.is_empty()).then(|| totals_of(&last_year)),
        months_elapsed,
        categories: category_rows(&categories(conn)?, &this_year, &last_year, year),
    })
}

fn category_rows(
    cats: &[Category],
    this_year: &[&Entry],
    last_year: &[&Entry],
    year: i32,
) -> Vec<YearCategoryRow> {
    let by_id: HashMap<Id, &Category> = cats.iter().map(|c| (c.id, c)).collect();
    let flows = months::category_flows(this_year.iter().copied());
    let previous = months::category_flows(last_year.iter().copied());

    // Montants par catégorie exacte, puis ajoutés à la catégorie principale.
    let mut amounts: HashMap<Option<Id>, [i64; 12]> = HashMap::new();
    let mut previous_totals: HashMap<Option<Id>, i64> = HashMap::new();
    let parent_of = |id: Option<Id>| id.and_then(|i| by_id.get(&i)).and_then(|c| c.parent_id);
    for ((month, cat), amount) in &flows {
        if month.year() != year {
            continue;
        }
        let i = (month.month() - 1) as usize;
        amounts.entry(*cat).or_insert([0; 12])[i] += amount.cents();
        if let Some(parent) = parent_of(*cat) {
            amounts.entry(Some(parent)).or_insert([0; 12])[i] += amount.cents();
        }
    }
    for ((_, cat), amount) in &previous {
        *previous_totals.entry(*cat).or_default() += amount.cents();
        if let Some(parent) = parent_of(*cat) {
            *previous_totals.entry(Some(parent)).or_default() += amount.cents();
        }
    }

    let row = |cat: Option<Id>, months: [i64; 12]| {
        let c = cat.and_then(|id| by_id.get(&id));
        let top_kind = c
            .map(|c| c.parent_id.and_then(|p| by_id.get(&p)).unwrap_or(c).kind)
            .map(|k| match k {
                CategoryKind::Income => "income",
                CategoryKind::Expense => "expense",
            })
            .unwrap_or("none");
        YearCategoryRow {
            category_id: cat,
            parent_id: c.and_then(|c| c.parent_id),
            name: c.map_or_else(|| "Sans catégorie".to_owned(), |c| c.name.clone()),
            kind: top_kind.to_owned(),
            total: months.iter().sum(),
            months: months.to_vec(),
            previous_total: previous_totals.get(&cat).copied().unwrap_or(0),
        }
    };

    let mut tops: Vec<YearCategoryRow> = amounts
        .iter()
        .filter(|(cat, _)| parent_of(**cat).is_none())
        .map(|(cat, m)| row(*cat, *m))
        .collect();
    let rank = |r: &YearCategoryRow| match r.kind.as_str() {
        "income" => 0,
        "expense" => 1,
        _ => 2,
    };
    tops.sort_by(|a, b| {
        rank(a)
            .cmp(&rank(b))
            .then(b.total.abs().cmp(&a.total.abs()))
            .then(a.name.cmp(&b.name))
    });

    let mut out = Vec::new();
    for top in tops {
        let id = top.category_id;
        out.push(top);
        let Some(id) = id else { continue };
        let mut children: Vec<YearCategoryRow> = amounts
            .iter()
            .filter(|(cat, _)| parent_of(**cat) == Some(id))
            .map(|(cat, m)| row(*cat, *m))
            .collect();
        children.sort_by(|a, b| b.total.abs().cmp(&a.total.abs()).then(a.name.cmp(&b.name)));
        out.extend(children);
    }
    out
}
