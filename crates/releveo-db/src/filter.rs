//! Filtre avancé des opérations : période, comptes, catégories, tiers, sens,
//! statut, montant et texte. Sert à la page Analyse (et plus tard à l'export).

use std::collections::{BTreeMap, HashMap, HashSet};

use chrono::NaiveDate;
use releveo_core::Money;
use releveo_core::model::{Id, Status};
use rusqlite::Connection;
use serde::Serialize;
use specta::Type;

use crate::Result;
use crate::read::{TransactionRow, category_names, fold, transaction_row};

/// Nombre maximal d'opérations renvoyées (les totaux portent sur toutes).
pub const FILTER_LIMIT: usize = 500;

/// Sens des opérations retenues.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum FlowKind {
    #[default]
    All,
    Expense,
    Income,
}

/// Ce qu'on cherche. Une liste vide ne filtre pas.
#[derive(Debug, Clone, Default)]
pub struct TransactionFilter {
    pub from: Option<NaiveDate>,
    pub to: Option<NaiveDate>,
    /// Vide : les comptes suivis (ouverts, non exclus des analyses).
    pub accounts: Vec<Id>,
    /// Une catégorie principale comprend ses sous-catégories.
    pub categories: Vec<Id>,
    /// Retenir aussi les opérations sans catégorie (avec `categories`), ou
    /// seulement elles (sans).
    pub uncategorized: bool,
    pub payees: Vec<Id>,
    pub kind: FlowKind,
    pub statuses: Vec<Status>,
    /// Montant absolu minimal et maximal.
    pub min_amount: Option<Money>,
    pub max_amount: Option<Money>,
    /// Chaque mot doit se trouver dans le tiers, la catégorie, la
    /// description, le libellé de la banque ou le numéro.
    pub text: String,
    pub include_transfers: bool,
    /// Seulement les opérations avec un drapeau.
    pub flagged: bool,
}

/// Les opérations retenues et leurs totaux.
#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct FilterResult {
    /// Les plus récentes d'abord, au plus `FILTER_LIMIT`.
    pub rows: Vec<TransactionRow>,
    pub count: u32,
    /// Somme des montants positifs retenus.
    #[specta(type = specta_typescript::Number)]
    pub income: i64,
    /// Somme des montants négatifs retenus, en positif.
    #[specta(type = specta_typescript::Number)]
    pub expense: i64,
    /// Par catégorie principale (sous-catégories comprises), puis ses
    /// sous-catégories ; les virements n'y sont pas.
    pub categories: Vec<Bucket>,
    /// Par tiers.
    pub payees: Vec<Bucket>,
    /// Par mois, du plus ancien au plus récent.
    pub months: Vec<MonthBucket>,
    /// Par jour, du plus ancien au plus récent (pour les semaines, trimestres…).
    pub days: Vec<DayBucket>,
}

/// Les montants retenus d'une catégorie ou d'un tiers.
#[derive(Debug, Clone, Default, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct Bucket {
    /// Catégorie ou tiers ; `None` : sans catégorie, ou sans tiers.
    #[specta(type = Option<specta_typescript::Number>)]
    pub id: Option<Id>,
    /// Catégorie principale d'une sous-catégorie.
    #[specta(type = Option<specta_typescript::Number>)]
    pub parent_id: Option<Id>,
    pub name: Option<String>,
    #[specta(type = specta_typescript::Number)]
    pub income: i64,
    #[specta(type = specta_typescript::Number)]
    pub expense: i64,
    pub count: u32,
}

/// Les montants retenus d'un mois.
#[derive(Debug, Clone, Default, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct MonthBucket {
    /// `AAAA-MM`
    pub month: String,
    #[specta(type = specta_typescript::Number)]
    pub income: i64,
    #[specta(type = specta_typescript::Number)]
    pub expense: i64,
}

/// Les montants retenus d'un jour.
#[derive(Debug, Clone, Default, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct DayBucket {
    /// `AAAA-MM-JJ`
    pub date: String,
    #[specta(type = specta_typescript::Number)]
    pub income: i64,
    #[specta(type = specta_typescript::Number)]
    pub expense: i64,
}

impl Bucket {
    fn add(&mut self, amount: i64) {
        if amount >= 0 {
            self.income += amount;
        } else {
            self.expense -= amount;
        }
    }
}

struct Line {
    category_id: Option<Id>,
    amount: i64,
    memo: Option<String>,
}

pub(crate) fn filter_transactions(
    conn: &Connection,
    f: &TransactionFilter,
) -> Result<FilterResult> {
    run(conn, f, FILTER_LIMIT)
}

/// Toutes les opérations retenues, sans limite (pour l'export).
pub(crate) fn filtered_ids(conn: &Connection, f: &TransactionFilter) -> Result<Vec<Id>> {
    Ok(run(conn, f, usize::MAX)?
        .rows
        .into_iter()
        .map(|r| r.id)
        .collect())
}

fn run(conn: &Connection, f: &TransactionFilter, limit: usize) -> Result<FilterResult> {
    let names = category_names(conn)?;

    // Catégories retenues : celles choisies et leurs sous-catégories.
    let mut wanted: HashSet<Id> = f.categories.iter().copied().collect();
    if !wanted.is_empty() {
        let mut stmt = conn.prepare("SELECT id, parent_id FROM categories")?;
        let rows = stmt.query_map([], |r| Ok((r.get::<_, Id>(0)?, r.get::<_, Option<Id>>(1)?)))?;
        for row in rows {
            let (id, parent) = row?;
            if parent.is_some_and(|p| f.categories.contains(&p)) {
                wanted.insert(id);
            }
        }
    }
    let by_category = !wanted.is_empty() || f.uncategorized;
    let category_ok = |c: Option<Id>| match c {
        Some(id) => wanted.contains(&id),
        None => f.uncategorized,
    };

    // Lignes de ventilation.
    let mut splits: HashMap<Id, Vec<Line>> = HashMap::new();
    {
        let mut stmt = conn.prepare(
            "SELECT transaction_id, category_id, amount, memo FROM splits ORDER BY transaction_id, position",
        )?;
        let rows = stmt.query_map([], |r| {
            Ok((
                r.get::<_, Id>(0)?,
                Line {
                    category_id: r.get(1)?,
                    amount: r.get(2)?,
                    memo: r.get(3)?,
                },
            ))
        })?;
        for row in rows {
            let (id, line) = row?;
            splits.entry(id).or_default().push(line);
        }
    }

    let words: Vec<String> = f.text.split_whitespace().map(fold).collect();
    let account_filter = if f.accounts.is_empty() {
        "a.closed = 0 AND a.exclude_reports = 0".to_owned()
    } else {
        format!(
            "t.account_id IN ({})",
            f.accounts
                .iter()
                .map(ToString::to_string)
                .collect::<Vec<_>>()
                .join(",")
        )
    };
    let mut stmt = conn.prepare(&format!(
        "SELECT t.id, t.account_id, a.name, t.date, t.amount, t.status, t.pending, t.payment,
                t.number, p.name, t.category_id, t.memo, t.flag, t.transfer_id,
                (SELECT COUNT(*) FROM splits s WHERE s.transaction_id = t.id),
                COALESCE(t.raw_label, ''), t.payee_id
         FROM transactions t
         JOIN accounts a ON a.id = t.account_id
         LEFT JOIN payees p ON p.id = t.payee_id
         WHERE {account_filter}
           AND t.status NOT IN ('void', 'remind') AND t.pending = 0
           AND (?1 IS NULL OR t.date >= ?1) AND (?2 IS NULL OR t.date <= ?2)
         ORDER BY t.date DESC, t.id DESC"
    ))?;
    let found = stmt.query_map(
        [f.from.map(|d| d.to_string()), f.to.map(|d| d.to_string())],
        |r| {
            let row = transaction_row(r, &names)?;
            let category_id: Option<Id> = r.get(10)?;
            let raw: String = r.get(15)?;
            let payee_id: Option<Id> = r.get(16)?;
            Ok((row, category_id, raw, payee_id))
        },
    )?;

    // Catégories : parent et nom court, pour la répartition.
    let mut category_info: HashMap<Id, (Option<Id>, String)> = HashMap::new();
    {
        let mut stmt = conn.prepare("SELECT id, parent_id, name FROM categories")?;
        let rows = stmt.query_map([], |r| {
            Ok((
                r.get::<_, Id>(0)?,
                r.get::<_, Option<Id>>(1)?,
                r.get::<_, String>(2)?,
            ))
        })?;
        for row in rows {
            let (id, parent, name) = row?;
            category_info.insert(id, (parent, name));
        }
    }
    let mut by_cat: HashMap<Option<Id>, Bucket> = HashMap::new();
    let mut by_payee: HashMap<Option<Id>, Bucket> = HashMap::new();
    let mut by_month: BTreeMap<String, MonthBucket> = BTreeMap::new();
    let mut by_day: BTreeMap<String, DayBucket> = BTreeMap::new();

    let mut out = FilterResult {
        rows: Vec::new(),
        count: 0,
        income: 0,
        expense: 0,
        categories: Vec::new(),
        payees: Vec::new(),
        months: Vec::new(),
        days: Vec::new(),
    };
    for item in found {
        let (row, category_id, raw, payee_id) = item?;
        if row.is_transfer && !f.include_transfers {
            continue;
        }
        if !f.payees.is_empty() && !payee_id.is_some_and(|p| f.payees.contains(&p)) {
            continue;
        }
        if f.flagged && row.flag.is_none() {
            continue;
        }
        if !f.statuses.is_empty() && !f.statuses.iter().any(|s| s.as_str() == row.status.as_str()) {
            continue;
        }
        // Montant retenu : celui des lignes de la bonne catégorie, pour une
        // opération ventilée.
        let lines = splits.get(&row.id);
        let amount = match (by_category, lines) {
            (false, _) => row.amount,
            (true, Some(lines)) => {
                let matched: Vec<&Line> = lines
                    .iter()
                    .filter(|l| category_ok(l.category_id))
                    .collect();
                if matched.is_empty() {
                    continue;
                }
                matched.iter().map(|l| l.amount).sum()
            }
            (true, None) => {
                if row.is_transfer || !category_ok(category_id) {
                    continue;
                }
                row.amount
            }
        };
        match f.kind {
            FlowKind::Expense if amount >= 0 => continue,
            FlowKind::Income if amount <= 0 => continue,
            _ => {}
        }
        let abs = amount.abs();
        if f.min_amount.is_some_and(|m| abs < m.cents().abs())
            || f.max_amount.is_some_and(|m| abs > m.cents().abs())
        {
            continue;
        }
        if !words.is_empty() {
            let split_text: String = lines
                .map(|ls| {
                    ls.iter()
                        .map(|l| {
                            format!(
                                "{} {}",
                                l.memo.as_deref().unwrap_or_default(),
                                l.category_id
                                    .and_then(|c| names.get(&c).cloned())
                                    .unwrap_or_default()
                            )
                        })
                        .collect::<Vec<_>>()
                        .join(" ")
                })
                .unwrap_or_default();
            let haystack = fold(&format!(
                "{} {} {} {} {} {}",
                row.payee.as_deref().unwrap_or_default(),
                row.category.as_deref().unwrap_or_default(),
                row.memo.as_deref().unwrap_or_default(),
                raw,
                row.number.as_deref().unwrap_or_default(),
                split_text,
            ));
            if !words.iter().all(|w| haystack.contains(w.as_str())) {
                continue;
            }
        }

        out.count += 1;
        if amount >= 0 {
            out.income += amount;
        } else {
            out.expense -= amount;
        }

        // Répartition : chaque ligne retenue dans sa catégorie (et sa
        // catégorie principale).
        if !row.is_transfer {
            let pieces: Vec<(Option<Id>, i64)> = match lines {
                Some(ls) => ls
                    .iter()
                    .filter(|l| !by_category || category_ok(l.category_id))
                    .map(|l| (l.category_id, l.amount))
                    .collect(),
                None => vec![(category_id, row.amount)],
            };
            let mut touched: HashSet<Option<Id>> = HashSet::new();
            for (cat, piece) in pieces {
                let parent = cat.and_then(|c| category_info.get(&c)).and_then(|i| i.0);
                for key in std::iter::once(cat).chain(parent.map(Some)) {
                    let info = key.and_then(|k| category_info.get(&k));
                    let b = by_cat.entry(key).or_insert_with(|| Bucket {
                        id: key,
                        parent_id: info.and_then(|i| i.0),
                        name: info.map(|i| i.1.clone()),
                        ..Bucket::default()
                    });
                    b.add(piece);
                    if touched.insert(key) {
                        b.count += 1;
                    }
                }
            }
        }
        let p = by_payee.entry(payee_id).or_insert_with(|| Bucket {
            id: payee_id,
            name: row.payee.clone(),
            ..Bucket::default()
        });
        p.add(amount);
        p.count += 1;
        let m = by_month
            .entry(row.date.get(..7).unwrap_or_default().to_owned())
            .or_insert_with_key(|k| MonthBucket {
                month: k.clone(),
                ..MonthBucket::default()
            });
        let day = by_day
            .entry(row.date.clone())
            .or_insert_with_key(|k| DayBucket {
                date: k.clone(),
                ..DayBucket::default()
            });
        if amount >= 0 {
            m.income += amount;
            day.income += amount;
        } else {
            m.expense -= amount;
            day.expense -= amount;
        }

        if out.rows.len() < limit {
            out.rows.push(row);
        }
    }

    // Catégories principales par montant, chacune suivie de ses sous-catégories.
    let size = |b: &Bucket| b.income + b.expense;
    let mut tops: Vec<Bucket> = by_cat
        .values()
        .filter(|b| b.parent_id.is_none())
        .cloned()
        .collect();
    tops.sort_by(|a, b| size(b).cmp(&size(a)).then(a.name.cmp(&b.name)));
    for top in tops {
        let id = top.id;
        out.categories.push(top);
        if let Some(id) = id {
            let mut children: Vec<Bucket> = by_cat
                .values()
                .filter(|b| b.parent_id == Some(id))
                .cloned()
                .collect();
            children.sort_by(|a, b| size(b).cmp(&size(a)).then(a.name.cmp(&b.name)));
            out.categories.extend(children);
        }
    }
    out.payees = by_payee.into_values().collect();
    out.payees
        .sort_by(|a, b| size(b).cmp(&size(a)).then(a.name.cmp(&b.name)));
    out.months = by_month.into_values().collect();
    out.days = by_day.into_values().collect();
    Ok(out)
}
