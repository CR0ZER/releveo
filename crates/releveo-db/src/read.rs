//! Lectures pour l'interface. Les calculs (soldes, totaux, moyennes) sont faits
//! par `releveo-core` ; ce module charge les données et met en forme.
//!
//! Les montants sont exposés en centimes (`i64`), les dates en texte ISO.
//!
//! Côté TypeScript, les `i64` sont exportés en `number` (`specta_typescript::Number`) :
//! des centimes et des identifiants restent très loin de la limite de précision
//! d'un `number` JavaScript (2^53, soit 90 000 milliards d'euros).

use std::collections::HashMap;

use chrono::NaiveDate;
use releveo_core::model::{Category, CategoryKind, Entry, Id, Split, Status, YearMonth};
use releveo_core::months::{self, MonthState};
use releveo_core::{Money, balances};
use rusqlite::{Connection, OptionalExtension, Row, params};
use serde::Serialize;
use specta::Type;

use crate::Result;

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
    /// Rapprochement du mois ; seulement quand un compte est choisi.
    pub reconciliation: Option<Reconciliation>,
}

/// État du rapprochement d'un compte pour un mois.
#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct Reconciliation {
    #[specta(type = specta_typescript::Number)]
    pub account_id: Id,
    /// Solde pointé à la fin du mois : solde initial + opérations pointées ou
    /// rapprochées datées jusqu'au dernier jour du mois.
    #[specta(type = specta_typescript::Number)]
    pub cleared_balance_at_end: i64,
    /// Solde de fin indiqué par la banque, s'il a déjà été saisi.
    #[specta(type = Option<specta_typescript::Number>)]
    pub statement_closing: Option<i64>,
    /// Date du rapprochement de ce mois (ISO), s'il est fait.
    pub reconciled_at: Option<String>,
    /// Opérations pointées du mois qui deviendront rapprochées.
    pub cleared_count: u32,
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

fn category_names(conn: &Connection) -> Result<HashMap<Id, String>> {
    let mut stmt = conn.prepare(
        "SELECT c.id, CASE WHEN p.id IS NULL THEN c.name ELSE p.name || ':' || c.name END
         FROM categories c LEFT JOIN categories p ON p.id = c.parent_id",
    )?;
    let rows = stmt.query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?;
    Ok(rows.collect::<std::result::Result<_, _>>()?)
}

fn transaction_row(r: &Row<'_>, names: &HashMap<Id, String>) -> rusqlite::Result<TransactionRow> {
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

/// Le détail d'un mois : résumé, registre (du plus récent au plus ancien) et
/// dépenses par catégorie comparées à la moyenne des 12 mois précédents.
pub(crate) fn month_detail(
    conn: &Connection,
    month: YearMonth,
    account: Option<Id>,
) -> Result<MonthDetail> {
    let e = entries(conn, account)?;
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
            params![
                month.first_day().to_string(),
                month.last_day().to_string(),
                account
            ],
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

    let categories = categories(conn)?;
    let top_names: HashMap<Id, String> =
        categories.iter().map(|c| (c.id, c.name.clone())).collect();
    let spending = months::category_spending(&e, &categories, month, AVERAGE_MONTHS)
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

    let reconciliation = match account {
        Some(account_id) => Some(reconciliation(conn, account_id, month, &e)?),
        None => None,
    };

    Ok(MonthDetail {
        summary: summary(month, &e),
        transactions,
        categories: spending,
        to_categorize,
        to_check,
        reconciliation,
    })
}

/// Solde pointé d'un compte au dernier jour d'un mois.
pub(crate) fn cleared_balance_at(
    conn: &Connection,
    account_id: Id,
    month: YearMonth,
    entries: &[Entry],
) -> Result<i64> {
    let initial: i64 = conn.query_row(
        "SELECT initial_balance FROM accounts WHERE id = ?1",
        [account_id],
        |r| r.get(0),
    )?;
    let end = month.last_day();
    let up_to_end = entries.iter().filter(|e| e.date <= end);
    Ok(balances(Money::from_cents(initial), up_to_end, end)
        .cleared
        .cents())
}

fn reconciliation(
    conn: &Connection,
    account_id: Id,
    month: YearMonth,
    entries: &[Entry],
) -> Result<Reconciliation> {
    let (statement_closing, reconciled_at) = conn
        .query_row(
            "SELECT closing_balance, reconciled_at FROM statements
             WHERE account_id = ?1 AND month = ?2",
            params![account_id, month.to_string()],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .optional()?
        .unwrap_or((None, None));
    let cleared_count = entries
        .iter()
        .filter(|e| month.contains(e.date) && e.counts() && e.status == Status::Cleared)
        .count() as u32;
    Ok(Reconciliation {
        account_id,
        cleared_balance_at_end: cleared_balance_at(conn, account_id, month, entries)?,
        statement_closing,
        reconciled_at,
        cleared_count,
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
