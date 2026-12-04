//! Lectures pour l'interface. Les calculs (soldes, totaux, moyennes) sont faits
//! par `releveo-core` ; ce module charge les données et met en forme.
//!
//! Les montants sont exposés en centimes (`i64`), les dates en texte ISO.
//!
//! Côté TypeScript, les `i64` sont exportés en `number` (`specta_typescript::Number`) :
//! des centimes et des identifiants restent très loin de la limite de précision
//! d'un `number` JavaScript (2^53, soit 90 000 milliards d'euros).

use std::collections::HashMap;

use chrono::{Datelike, NaiveDate};
use releveo_core::model::{Category, CategoryKind, Entry, Id, Split, Status, YearMonth};
use releveo_core::months::{self, MonthState};
use releveo_core::{Money, balances};
use rusqlite::{Connection, OptionalExtension, Row, params};
use serde::Serialize;
use specta::Type;

use crate::{DbError, Result};

/// Un compte et ses 4 soldes.
#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct AccountSummary {
    #[specta(type = specta_typescript::Number)]
    pub id: Id,
    pub name: String,
    pub kind: String,
    pub group_name: Option<String>,
    pub currency: String,
    pub closed: bool,
    #[specta(type = specta_typescript::Number)]
    pub position: i64,
    #[specta(type = specta_typescript::Number)]
    pub balance_reconciled: i64,
    #[specta(type = specta_typescript::Number)]
    pub balance_cleared: i64,
    #[specta(type = specta_typescript::Number)]
    pub balance_today: i64,
    #[specta(type = specta_typescript::Number)]
    pub balance_future: i64,
    #[specta(type = Option<specta_typescript::Number>)]
    pub overdraft_limit: Option<i64>,
    pub last_reconciled_on: Option<String>,
}

/// Résumé d'un mois pour la frise.
#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct MonthSummary {
    /// `AAAA-MM`
    pub month: String,
    #[specta(type = specta_typescript::Number)]
    pub income: i64,
    #[specta(type = specta_typescript::Number)]
    pub expense: i64,
    #[specta(type = specta_typescript::Number)]
    pub net: i64,
    pub count: u32,
    pub state: MonthStateDto,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Type)]
#[serde(rename_all = "snake_case")]
pub enum MonthStateDto {
    Reconciled,
    InProgress,
    Empty,
}

impl From<MonthState> for MonthStateDto {
    fn from(s: MonthState) -> Self {
        match s {
            MonthState::Reconciled => MonthStateDto::Reconciled,
            MonthState::InProgress => MonthStateDto::InProgress,
            MonthState::Empty => MonthStateDto::Empty,
        }
    }
}

/// Une ligne du registre.
#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct TransactionRow {
    #[specta(type = specta_typescript::Number)]
    pub id: Id,
    #[specta(type = specta_typescript::Number)]
    pub account_id: Id,
    pub account_name: String,
    pub date: String,
    #[specta(type = specta_typescript::Number)]
    pub amount: i64,
    pub status: String,
    pub pending: bool,
    pub payment: String,
    pub number: Option<String>,
    pub payee: Option<String>,
    /// « Catégorie » ou « Catégorie:Sous-catégorie » ; `None` si ventilée ou sans catégorie.
    pub category: Option<String>,
    pub memo: Option<String>,
    pub flag: Option<String>,
    pub is_transfer: bool,
    /// Nombre de lignes de ventilation (0 = pas ventilée).
    pub split_count: u32,
    /// Solde du compte après cette opération (dans l'ordre du registre).
    #[specta(type = specta_typescript::Number)]
    pub running_balance: i64,
}

/// Dépenses d'une catégorie principale sur un mois, et sa moyenne.
#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct CategorySpendingRow {
    #[specta(type = Option<specta_typescript::Number>)]
    pub category_id: Option<Id>,
    /// Nom de la catégorie principale ; `None` = sans catégorie.
    pub name: Option<String>,
    #[specta(type = specta_typescript::Number)]
    pub spent: i64,
    #[specta(type = specta_typescript::Number)]
    pub average: i64,
}

/// Le détail d'un mois.
#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct MonthDetail {
    pub summary: MonthSummary,
    pub transactions: Vec<TransactionRow>,
    pub categories: Vec<CategorySpendingRow>,
    pub to_categorize: u32,
    pub to_check: u32,
    /// Solde donné par la banque pour ce mois (relevé importé), comparé au
    /// solde pointé à la même date. Seulement pour un compte.
    pub bank_check: Option<BankCheck>,
}

/// Le solde de la banque face au solde pointé de Releveo, à la même date.
#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct BankCheck {
    pub date: String,
    #[specta(type = specta_typescript::Number)]
    pub bank_balance: i64,
    /// Solde initial + opérations pointées ou rapprochées jusqu'à cette date.
    #[specta(type = specta_typescript::Number)]
    pub pointed_balance: i64,
}

/// Un tiers, pour la saisie (avec ses valeurs par défaut).
#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct PayeeOption {
    #[specta(type = specta_typescript::Number)]
    pub id: Id,
    pub name: String,
    #[specta(type = Option<specta_typescript::Number>)]
    pub default_category_id: Option<Id>,
    pub default_payment: Option<String>,
    pub hidden: bool,
    /// Nombre d'opérations : les tiers les plus utilisés sont proposés d'abord.
    pub usage: u32,
}

/// Une catégorie, pour les listes de choix.
#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct CategoryOption {
    #[specta(type = specta_typescript::Number)]
    pub id: Id,
    #[specta(type = Option<specta_typescript::Number>)]
    pub parent_id: Option<Id>,
    pub name: String,
    /// « Catégorie » ou « Catégorie:Sous-catégorie ».
    pub full_name: String,
    pub kind: String,
    pub hidden: bool,
}

/// Nombre d'éléments par type, pour le rapport d'import et les réglages.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct WalletStats {
    pub accounts: u32,
    pub transactions: u32,
    pub categories: u32,
    pub payees: u32,
    pub tags: u32,
    pub templates: u32,
    pub rules: u32,
    pub first_date: Option<String>,
    pub last_date: Option<String>,
}

/// Nombre de mois de référence pour les moyennes par catégorie.
pub const AVERAGE_MONTHS: u32 = 12;

fn parse_date(s: &str) -> NaiveDate {
    s.parse().unwrap_or(NaiveDate::MIN)
}

fn parse_status(s: &str) -> Status {
    s.parse().unwrap_or(Status::None)
}

/// Filtre SQL sur les comptes pris en compte dans les totaux.
const REPORTED_ACCOUNTS: &str =
    "account_id IN (SELECT id FROM accounts WHERE closed = 0 AND exclude_reports = 0)";

pub(crate) fn is_empty(conn: &Connection) -> Result<bool> {
    let n: i64 = conn.query_row("SELECT COUNT(*) FROM accounts", [], |r| r.get(0))?;
    Ok(n == 0)
}

pub(crate) fn stats(conn: &Connection) -> Result<WalletStats> {
    let count = |table: &str| -> Result<u32> {
        Ok(conn.query_row(&format!("SELECT COUNT(*) FROM {table}"), [], |r| r.get(0))?)
    };
    let (first_date, last_date) =
        conn.query_row("SELECT MIN(date), MAX(date) FROM transactions", [], |r| {
            Ok((r.get(0)?, r.get(1)?))
        })?;
    Ok(WalletStats {
        accounts: count("accounts")?,
        transactions: count("transactions")?,
        categories: count("categories")?,
        payees: count("payees")?,
        tags: count("tags")?,
        templates: count("templates")?,
        rules: count("assignment_rules")?,
        first_date,
        last_date,
    })
}

pub(crate) fn categories(conn: &Connection) -> Result<Vec<Category>> {
    let mut stmt = conn.prepare("SELECT id, parent_id, name, kind FROM categories")?;
    let rows = stmt.query_map([], |r| {
        Ok(Category {
            id: r.get(0)?,
            parent_id: r.get(1)?,
            name: r.get(2)?,
            kind: r
                .get::<_, String>(3)?
                .parse()
                .unwrap_or(CategoryKind::Expense),
        })
    })?;
    Ok(rows.collect::<std::result::Result<_, _>>()?)
}

/// Charge les opérations (avec leurs ventilations) d'un compte, ou de tous les
/// comptes pris en compte dans les totaux.
pub(crate) fn entries(conn: &Connection, account: Option<Id>) -> Result<Vec<Entry>> {
    let filter = match account {
        Some(_) => "account_id = ?1".to_owned(),
        None => format!("{REPORTED_ACCOUNTS} AND ?1 IS NULL"),
    };
    let mut splits: HashMap<Id, Vec<Split>> = HashMap::new();
    {
        let sql = format!(
            "SELECT s.transaction_id, s.category_id, s.amount, s.memo FROM splits s
             JOIN transactions t ON t.id = s.transaction_id
             WHERE t.{filter} ORDER BY s.transaction_id, s.position"
        );
        let mut stmt = conn.prepare(&sql)?;
        let mut rows = stmt.query(params![account])?;
        while let Some(r) = rows.next()? {
            splits.entry(r.get(0)?).or_default().push(Split {
                category_id: r.get(1)?,
                amount: Money::from_cents(r.get(2)?),
                memo: r.get(3)?,
            });
        }
    }
    let sql = format!(
        "SELECT id, account_id, date, amount, status, pending, category_id, transfer_id
         FROM transactions WHERE {filter} ORDER BY date, id"
    );
    let mut stmt = conn.prepare(&sql)?;
    let rows = stmt.query_map(params![account], |r| {
        let id: Id = r.get(0)?;
        Ok(Entry {
            id,
            account_id: r.get(1)?,
            date: parse_date(&r.get::<_, String>(2)?),
            amount: Money::from_cents(r.get(3)?),
            status: parse_status(&r.get::<_, String>(4)?),
            pending: r.get(5)?,
            category_id: r.get(6)?,
            is_transfer: r.get::<_, Option<Id>>(7)?.is_some(),
            splits: Vec::new(),
        })
    })?;
    let mut out: Vec<Entry> = rows.collect::<std::result::Result<_, _>>()?;
    for e in &mut out {
        if let Some(s) = splits.remove(&e.id) {
            e.splits = s;
        }
    }
    Ok(out)
}

pub(crate) fn accounts(conn: &Connection, today: NaiveDate) -> Result<Vec<AccountSummary>> {
    let mut stmt = conn.prepare(
        "SELECT a.id, a.name, a.kind, a.group_name, c.iso_code, a.closed, a.position,
                a.initial_balance, a.overdraft_limit, a.last_reconciled_on
         FROM accounts a JOIN currencies c ON c.id = a.currency_id
         ORDER BY a.closed, a.position, a.name",
    )?;
    let base = stmt
        .query_map([], |r| {
            Ok((
                r.get::<_, Id>(0)?,
                r.get::<_, String>(1)?,
                r.get::<_, String>(2)?,
                r.get::<_, Option<String>>(3)?,
                r.get::<_, String>(4)?,
                r.get::<_, bool>(5)?,
                r.get::<_, i64>(6)?,
                r.get::<_, i64>(7)?,
                r.get::<_, Option<i64>>(8)?,
                r.get::<_, Option<String>>(9)?,
            ))
        })?
        .collect::<std::result::Result<Vec<_>, _>>()?;

    let mut out = Vec::with_capacity(base.len());
    for (id, name, kind, group_name, currency, closed, position, initial, overdraft, last_rec) in
        base
    {
        let e = entries(conn, Some(id))?;
        let b = balances(Money::from_cents(initial), &e, today);
        out.push(AccountSummary {
            id,
            name,
            kind,
            group_name,
            currency,
            closed,
            position,
            balance_reconciled: b.reconciled.cents(),
            balance_cleared: b.cleared.cents(),
            balance_today: b.today.cents(),
            balance_future: b.future.cents(),
            overdraft_limit: overdraft,
            last_reconciled_on: last_rec,
        });
    }
    Ok(out)
}

fn summary(month: YearMonth, entries: &[Entry]) -> MonthSummary {
    let in_month: Vec<&Entry> = entries.iter().filter(|e| month.contains(e.date)).collect();
    let totals = months::monthly_totals(in_month.iter().copied())
        .remove(&month)
        .unwrap_or_default();
    MonthSummary {
        month: month.to_string(),
        income: totals.income.cents(),
        expense: totals.expense.cents(),
        net: totals.net().cents(),
        count: totals.count,
        state: months::month_state(in_month.iter().copied()).into(),
    }
}

/// Tous les mois qui contiennent des opérations, du plus ancien au plus récent.
pub(crate) fn months(conn: &Connection, account: Option<Id>) -> Result<Vec<MonthSummary>> {
    let e = entries(conn, account)?;
    let mut list: Vec<YearMonth> = e.iter().map(|x| YearMonth::of(x.date)).collect();
    list.dedup();
    Ok(list.into_iter().map(|m| summary(m, &e)).collect())
}

pub(crate) fn category_names(conn: &Connection) -> Result<HashMap<Id, String>> {
    let mut stmt = conn.prepare(
        "SELECT c.id, CASE WHEN p.id IS NULL THEN c.name ELSE p.name || ':' || c.name END
         FROM categories c LEFT JOIN categories p ON p.id = c.parent_id",
    )?;
    let rows = stmt.query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?;
    Ok(rows.collect::<std::result::Result<_, _>>()?)
}

pub(crate) fn transaction_row(
    r: &Row<'_>,
    names: &HashMap<Id, String>,
) -> rusqlite::Result<TransactionRow> {
    let category_id: Option<Id> = r.get(10)?;
    Ok(TransactionRow {
        id: r.get(0)?,
        account_id: r.get(1)?,
        account_name: r.get(2)?,
        date: r.get(3)?,
        amount: r.get(4)?,
        status: r.get(5)?,
        pending: r.get(6)?,
        payment: r.get(7)?,
        number: r.get(8)?,
        payee: r.get(9)?,
        category: category_id.and_then(|id| names.get(&id).cloned()),
        memo: r.get(11)?,
        flag: r.get(12)?,
        is_transfer: r.get::<_, Option<Id>>(13)?.is_some(),
        split_count: r.get(14)?,
        running_balance: 0,
    })
}

/// Une ligne de ventilation.
#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct SplitLine {
    #[specta(type = Option<specta_typescript::Number>)]
    pub category_id: Option<Id>,
    pub category: Option<String>,
    #[specta(type = specta_typescript::Number)]
    pub amount: i64,
    pub memo: Option<String>,
}

/// Tout ce qu'il faut pour modifier une opération.
#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct TransactionDetail {
    #[specta(type = specta_typescript::Number)]
    pub id: Id,
    #[specta(type = specta_typescript::Number)]
    pub account_id: Id,
    pub date: String,
    #[specta(type = specta_typescript::Number)]
    pub amount: i64,
    pub payee: Option<String>,
    #[specta(type = Option<specta_typescript::Number>)]
    pub category_id: Option<Id>,
    pub memo: Option<String>,
    pub number: Option<String>,
    pub status: String,
    pub payment: String,
    pub splits: Vec<SplitLine>,
    /// Compte de l'autre moitié, pour un virement.
    #[specta(type = Option<specta_typescript::Number>)]
    pub transfer_account_id: Option<Id>,
    /// L'autre moitié du virement est rapprochée : le virement ne se modifie plus.
    pub transfer_reconciled: bool,
}

pub(crate) fn transaction_detail(conn: &Connection, id: Id) -> Result<TransactionDetail> {
    let names = category_names(conn)?;
    let detail = conn
        .query_row(
            "SELECT t.id, t.account_id, t.date, t.amount, p.name, t.category_id, t.memo, t.number,
                    t.status, t.payment, o.account_id, COALESCE(o.status = 'reconciled', 0)
             FROM transactions t
             LEFT JOIN payees p ON p.id = t.payee_id
             LEFT JOIN transactions o ON o.id = t.transfer_id
             WHERE t.id = ?1",
            [id],
            |r| {
                Ok(TransactionDetail {
                    id: r.get(0)?,
                    account_id: r.get(1)?,
                    date: r.get(2)?,
                    amount: r.get(3)?,
                    payee: r.get(4)?,
                    category_id: r.get(5)?,
                    memo: r.get(6)?,
                    number: r.get(7)?,
                    status: r.get(8)?,
                    payment: r.get(9)?,
                    splits: Vec::new(),
                    transfer_account_id: r.get(10)?,
                    transfer_reconciled: r.get(11)?,
                })
            },
        )
        .optional()?;
    let Some(mut detail) = detail else {
        return Err(crate::DbError::Invalid("opération introuvable".into()));
    };
    let mut stmt = conn.prepare(
        "SELECT category_id, amount, memo FROM splits WHERE transaction_id = ?1 ORDER BY position",
    )?;
    detail.splits = stmt
        .query_map([id], |r| {
            let category_id: Option<Id> = r.get(0)?;
            Ok(SplitLine {
                category_id,
                category: category_id.and_then(|c| names.get(&c).cloned()),
                amount: r.get(1)?,
                memo: r.get(2)?,
            })
        })?
        .collect::<std::result::Result<_, _>>()?;
    Ok(detail)
}

/// Nombre maximal de résultats d'une recherche.
pub const SEARCH_LIMIT: usize = 300;

/// Résultat d'une recherche.
#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct SearchResult {
    /// Les plus récentes d'abord, au plus `SEARCH_LIMIT`.
    pub rows: Vec<TransactionRow>,
    /// Nombre total d'opérations trouvées.
    pub total: u32,
}

/// Cherche dans toutes les opérations, tous comptes et tous mois : chaque mot
/// doit se trouver dans le tiers, la catégorie, la description, le libellé
/// de la banque, le numéro, le compte ou les lignes de ventilation (sans
/// tenir compte des majuscules ni des accents). Un mot qui est un montant
/// (`39,99`) trouve aussi les opérations de ce montant, au signe près.
pub(crate) fn search(conn: &Connection, query: &str) -> Result<SearchResult> {
    let words: Vec<String> = query.split_whitespace().map(fold).collect();
    if words.is_empty() {
        return Ok(SearchResult {
            rows: Vec::new(),
            total: 0,
        });
    }
    let amounts: Vec<Option<i64>> = query
        .split_whitespace()
        .map(|w| {
            w.parse::<releveo_core::Money>()
                .ok()
                .filter(|_| w.chars().any(|c| c.is_ascii_digit()))
                .map(|m| m.cents().abs())
        })
        .collect();
    let names = category_names(conn)?;
    let mut stmt = conn.prepare(
        "SELECT t.id, t.account_id, a.name, t.date, t.amount, t.status, t.pending, t.payment,
                t.number, p.name, t.category_id, t.memo, t.flag, t.transfer_id,
                (SELECT COUNT(*) FROM splits s WHERE s.transaction_id = t.id),
                COALESCE(t.raw_label, ''),
                COALESCE((SELECT GROUP_CONCAT(COALESCE(s.memo, '') || ' ' || COALESCE(s.category_id, ''), ' ')
                          FROM splits s WHERE s.transaction_id = t.id), '')
         FROM transactions t
         JOIN accounts a ON a.id = t.account_id
         LEFT JOIN payees p ON p.id = t.payee_id
         ORDER BY t.date DESC, t.id DESC",
    )?;
    let mut rows = Vec::new();
    let mut total = 0u32;
    let found = stmt.query_map([], |r| {
        let row = transaction_row(r, &names)?;
        let raw: String = r.get(15)?;
        let split_text: String = r.get(16)?;
        Ok((row, raw, split_text))
    })?;
    for item in found {
        let (row, raw, split_text) = item?;
        // Les lignes de ventilation donnent leurs catégories par identifiant.
        let split_categories: String = split_text
            .split_whitespace()
            .map(|w| {
                w.parse::<Id>()
                    .ok()
                    .and_then(|id| names.get(&id).cloned())
                    .unwrap_or_else(|| w.to_owned())
            })
            .collect::<Vec<_>>()
            .join(" ");
        let haystack = fold(&format!(
            "{} {} {} {} {} {} {}",
            row.payee.as_deref().unwrap_or_default(),
            row.category.as_deref().unwrap_or_default(),
            row.memo.as_deref().unwrap_or_default(),
            raw,
            row.number.as_deref().unwrap_or_default(),
            row.account_name,
            split_categories,
        ));
        let all = words.iter().zip(&amounts).all(|(w, amount)| {
            haystack.contains(w.as_str()) || amount.is_some_and(|a| a == row.amount.abs())
        });
        if all {
            total += 1;
            if rows.len() < SEARCH_LIMIT {
                rows.push(row);
            }
        }
    }
    Ok(SearchResult { rows, total })
}

/// Minuscules sans accents, pour comparer des textes.
pub(crate) fn fold(text: &str) -> String {
    text.chars()
        .map(|c| match c {
            'à' | 'â' | 'ä' | 'á' | 'À' | 'Â' | 'Ä' | 'Á' => 'a',
            'é' | 'è' | 'ê' | 'ë' | 'É' | 'È' | 'Ê' | 'Ë' => 'e',
            'î' | 'ï' | 'í' | 'Î' | 'Ï' | 'Í' => 'i',
            'ô' | 'ö' | 'ó' | 'Ô' | 'Ö' | 'Ó' => 'o',
            'ù' | 'û' | 'ü' | 'ú' | 'Ù' | 'Û' | 'Ü' | 'Ú' => 'u',
            'ç' | 'Ç' => 'c',
            'ÿ' | 'Ÿ' => 'y',
            other => other,
        })
        .flat_map(char::to_lowercase)
        .collect()
}

/// Le détail d'un mois : résumé, registre (du plus récent au plus ancien) et
/// dépenses par catégorie comparées à la moyenne des 12 mois précédents.
pub(crate) fn month_detail(
    conn: &Connection,
    month: YearMonth,
    account: Option<Id>,
) -> Result<MonthDetail> {
    let e = entries(conn, account)?;
    let categories = categories(conn)?;
    let spending = months::category_spending(&e, &categories, month, AVERAGE_MONTHS);
    let bank_check = match account {
        Some(id) => bank_check(conn, id, month)?,
        None => None,
    };
    let period = Period {
        first: month.first_day(),
        last: month.last_day(),
        summary: summary(month, &e),
    };
    period_detail(conn, account, &e, &categories, period, spending, bank_check)
}

/// Le détail d'une année : comme un mois, mais les dépenses par catégorie
/// sont comparées à celles de l'année précédente.
pub(crate) fn year_detail(
    conn: &Connection,
    year: i32,
    account: Option<Id>,
) -> Result<MonthDetail> {
    let (Some(first), Some(last)) = (
        NaiveDate::from_ymd_opt(year, 1, 1),
        NaiveDate::from_ymd_opt(year, 12, 31),
    ) else {
        return Err(DbError::Invalid(format!("année invalide : {year}")));
    };
    let e = entries(conn, account)?;
    let categories = categories(conn)?;
    let spending = months::year_category_spending(&e, &categories, year);
    let period = Period {
        first,
        last,
        summary: year_summary(year, &e),
    };
    period_detail(conn, account, &e, &categories, period, spending, None)
}

/// Résumé d'une année pour la frise : `month` vaut `AAAA`.
fn year_summary(year: i32, entries: &[Entry]) -> MonthSummary {
    let in_year: Vec<&Entry> = entries.iter().filter(|e| e.date.year() == year).collect();
    let totals = months::monthly_totals(in_year.iter().copied())
        .into_values()
        .fold(months::MonthTotals::default(), |mut a, t| {
            a.income += t.income;
            a.expense += t.expense;
            a.count += t.count;
            a
        });
    MonthSummary {
        month: year.to_string(),
        income: totals.income.cents(),
        expense: totals.expense.cents(),
        net: totals.net().cents(),
        count: totals.count,
        state: months::month_state(in_year.iter().copied()).into(),
    }
}

/// Toutes les années qui contiennent des opérations, de la plus ancienne à la
/// plus récente.
pub(crate) fn years(conn: &Connection, account: Option<Id>) -> Result<Vec<MonthSummary>> {
    let e = entries(conn, account)?;
    let mut list: Vec<i32> = e.iter().map(|x| x.date.year()).collect();
    list.sort_unstable();
    list.dedup();
    Ok(list.into_iter().map(|y| year_summary(y, &e)).collect())
}

/// Une période affichée (un mois ou une année) et son résumé.
struct Period {
    first: NaiveDate,
    last: NaiveDate,
    summary: MonthSummary,
}

fn period_detail(
    conn: &Connection,
    account: Option<Id>,
    e: &[Entry],
    categories: &[Category],
    period: Period,
    spending: Vec<months::CategorySpending>,
    bank_check: Option<BankCheck>,
) -> Result<MonthDetail> {
    let names = category_names(conn)?;
    let filter = match account {
        Some(_) => "t.account_id = ?3".to_owned(),
        None => format!("t.{REPORTED_ACCOUNTS} AND ?3 IS NULL"),
    };
    let sql = format!(
        "SELECT t.id, t.account_id, a.name, t.date, t.amount, t.status, t.pending, t.payment,
                t.number, p.name, t.category_id, t.memo, t.flag, t.transfer_id,
                (SELECT COUNT(*) FROM splits s WHERE s.transaction_id = t.id)
         FROM transactions t
         JOIN accounts a ON a.id = t.account_id
         LEFT JOIN payees p ON p.id = t.payee_id
         WHERE t.date BETWEEN ?1 AND ?2 AND {filter}
         ORDER BY t.date DESC, t.id DESC"
    );
    let mut stmt = conn.prepare(&sql)?;
    let mut transactions: Vec<TransactionRow> = stmt
        .query_map(
            params![period.first.to_string(), period.last.to_string(), account],
            |r| transaction_row(r, &names),
        )?
        .collect::<std::result::Result<_, _>>()?;

    // Solde courant : solde initial + toutes les opérations jusqu'à chaque ligne.
    if let Some(account_id) = account {
        let initial: i64 = conn
            .query_row(
                "SELECT initial_balance FROM accounts WHERE id = ?1",
                [account_id],
                |r| r.get(0),
            )
            .optional()?
            .unwrap_or(0);
        let mut running: HashMap<Id, i64> = HashMap::new();
        let mut balance = initial;
        for x in e.iter().filter(|x| x.counts()) {
            balance += x.amount.cents();
            running.insert(x.id, balance);
        }
        let mut last = initial;
        // Le registre est trié du plus récent au plus ancien : on remonte.
        for row in transactions.iter_mut().rev() {
            if let Some(b) = running.get(&row.id) {
                last = *b;
            }
            row.running_balance = last;
        }
    }

    let top_names: HashMap<Id, String> =
        categories.iter().map(|c| (c.id, c.name.clone())).collect();
    let spending = spending
        .into_iter()
        .map(|c| CategorySpendingRow {
            category_id: c.category_id,
            name: c.category_id.and_then(|id| top_names.get(&id).cloned()),
            spent: c.spent.cents(),
            average: c.average.cents(),
        })
        .collect();

    // Les opérations annulées et les rappels ne demandent aucun traitement.
    let active = || {
        transactions
            .iter()
            .filter(|t| parse_status(&t.status).counts() && !t.pending)
    };
    let to_categorize = active()
        .filter(|t| t.category.is_none() && t.split_count == 0 && !t.is_transfer)
        .count() as u32;
    let to_check = active().filter(|t| t.status == "none").count() as u32;

    Ok(MonthDetail {
        summary: period.summary,
        transactions,
        categories: spending,
        to_categorize,
        to_check,
        bank_check,
    })
}

pub(crate) fn category_options(conn: &Connection) -> Result<Vec<CategoryOption>> {
    let mut stmt = conn.prepare(
        "SELECT c.id, c.parent_id, c.name,
                CASE WHEN p.id IS NULL THEN c.name ELSE p.name || ':' || c.name END AS full_name,
                c.kind, c.hidden
         FROM categories c LEFT JOIN categories p ON p.id = c.parent_id
         ORDER BY full_name COLLATE NOCASE",
    )?;
    let rows = stmt.query_map([], |r| {
        Ok(CategoryOption {
            id: r.get(0)?,
            parent_id: r.get(1)?,
            name: r.get(2)?,
            full_name: r.get(3)?,
            kind: r.get(4)?,
            hidden: r.get(5)?,
        })
    })?;
    Ok(rows.collect::<std::result::Result<_, _>>()?)
}

pub(crate) fn payee_options(conn: &Connection) -> Result<Vec<PayeeOption>> {
    let mut stmt = conn.prepare(
        "SELECT p.id, p.name, p.default_category_id, p.default_payment, p.hidden,
                (SELECT COUNT(*) FROM transactions t WHERE t.payee_id = p.id) AS usage
         FROM payees p
         ORDER BY usage DESC, p.name COLLATE NOCASE",
    )?;
    let rows = stmt.query_map([], |r| {
        Ok(PayeeOption {
            id: r.get(0)?,
            name: r.get(1)?,
            default_category_id: r.get(2)?,
            default_payment: r.get(3)?,
            hidden: r.get(4)?,
            usage: r.get(5)?,
        })
    })?;
    Ok(rows.collect::<std::result::Result<_, _>>()?)
}

fn bank_check(conn: &Connection, account: Id, month: YearMonth) -> Result<Option<BankCheck>> {
    let row: Option<(i64, String)> = conn
        .query_row(
            "SELECT closing_balance, closing_on FROM statements
             WHERE account_id = ?1 AND month = ?2
               AND closing_balance IS NOT NULL AND closing_on IS NOT NULL",
            params![account, month.to_string()],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .optional()?;
    let Some((bank_balance, date)) = row else {
        return Ok(None);
    };
    let pointed_balance: i64 = conn.query_row(
        "SELECT a.initial_balance + COALESCE((
             SELECT SUM(t.amount) FROM transactions t
             WHERE t.account_id = a.id AND t.date <= ?2 AND t.pending = 0
               AND t.status IN ('cleared', 'reconciled')), 0)
         FROM accounts a WHERE a.id = ?1",
        params![account, date],
        |r| r.get(0),
    )?;
    Ok(Some(BankCheck {
        date,
        bank_balance,
        pointed_balance,
    }))
}
