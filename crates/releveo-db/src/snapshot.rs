//! Photo complète du portefeuille, pour l'exporter (XHB, QIF, CSV).

use std::collections::HashMap;

use chrono::NaiveDate;
use releveo_core::Money;
use releveo_core::model::{
    AccountKind, AssignMode, CategoryKind, Id, Payment, RecurrenceUnit, RuleField, Status,
    WeekendRule,
};
use rusqlite::Connection;

use crate::Result;

#[derive(Debug, Clone)]
pub struct SnapCurrency {
    pub id: Id,
    pub iso: String,
    pub name: String,
    pub symbol: String,
    pub symbol_prefix: bool,
    pub decimal_char: String,
    pub group_char: String,
    pub frac_digits: u8,
    pub rate: f64,
    pub rate_updated_on: Option<NaiveDate>,
    pub is_base: bool,
}

#[derive(Debug, Clone)]
pub struct SnapAccount {
    pub id: Id,
    pub name: String,
    pub kind: AccountKind,
    pub group_name: Option<String>,
    pub institution: Option<String>,
    pub number: Option<String>,
    pub currency_id: Id,
    pub initial_balance: Money,
    pub overdraft_limit: Option<Money>,
    pub max_balance: Option<Money>,
    pub closed: bool,
    pub exclude_summary: bool,
    pub exclude_budget: bool,
    pub exclude_reports: bool,
    pub last_reconciled_on: Option<NaiveDate>,
    pub notes: Option<String>,
    pub position: i64,
}

#[derive(Debug, Clone)]
pub struct SnapCategory {
    pub id: Id,
    pub parent_id: Option<Id>,
    pub name: String,
    pub kind: CategoryKind,
    pub hidden: bool,
    pub budget_forced: bool,
}

#[derive(Debug, Clone)]
pub struct SnapPayee {
    pub id: Id,
    pub name: String,
    pub default_category_id: Option<Id>,
    pub default_payment: Option<Payment>,
}

#[derive(Debug, Clone)]
pub struct SnapRule {
    pub id: Id,
    pub position: i64,
    pub pattern: String,
    pub field: RuleField,
    pub is_regex: bool,
    pub case_sensitive: bool,
    pub amount: Option<Money>,
    pub payee_id: Option<Id>,
    pub payee_mode: AssignMode,
    pub category_id: Option<Id>,
    pub category_mode: AssignMode,
    pub payment: Option<Payment>,
    pub payment_mode: AssignMode,
    pub tags: Vec<String>,
}

#[derive(Debug, Clone)]
pub struct SnapSplit {
    pub category_id: Option<Id>,
    pub amount: Money,
    pub memo: Option<String>,
}

#[derive(Debug, Clone)]
pub struct SnapTemplate {
    pub id: Id,
    pub account_id: Option<Id>,
    pub transfer_account_id: Option<Id>,
    pub amount: Money,
    pub status: Status,
    pub payment: Payment,
    pub payee_id: Option<Id>,
    pub category_id: Option<Id>,
    pub memo: Option<String>,
    pub scheduled: bool,
    pub next_date: Option<NaiveDate>,
    pub every: u32,
    pub unit: RecurrenceUnit,
    pub weekend: WeekendRule,
    pub remaining: Option<u32>,
    pub splits: Vec<SnapSplit>,
    pub tags: Vec<String>,
}

#[derive(Debug, Clone)]
pub struct SnapTransaction {
    pub id: Id,
    pub account_id: Id,
    pub date: NaiveDate,
    pub amount: Money,
    pub status: Status,
    pub payment: Payment,
    pub number: Option<String>,
    pub payee_id: Option<Id>,
    pub category_id: Option<Id>,
    pub memo: Option<String>,
    pub transfer_id: Option<Id>,
    pub splits: Vec<SnapSplit>,
    pub tags: Vec<String>,
}

#[derive(Debug, Clone)]
pub struct SnapBudget {
    pub category_id: Id,
    pub year: i32,
    pub month: u32,
    pub amount: Money,
}

/// Tout le portefeuille.
#[derive(Debug, Clone, Default)]
pub struct WalletSnapshot {
    pub title: Option<String>,
    pub currencies: Vec<SnapCurrency>,
    pub accounts: Vec<SnapAccount>,
    pub categories: Vec<SnapCategory>,
    pub payees: Vec<SnapPayee>,
    pub tags: Vec<(Id, String)>,
    pub rules: Vec<SnapRule>,
    pub templates: Vec<SnapTemplate>,
    /// Du plus ancien au plus récent.
    pub transactions: Vec<SnapTransaction>,
    pub budgets: Vec<SnapBudget>,
}

impl WalletSnapshot {
    pub fn account(&self, id: Id) -> Option<&SnapAccount> {
        self.accounts.iter().find(|a| a.id == id)
    }

    pub fn payee_name(&self, id: Option<Id>) -> Option<&str> {
        let id = id?;
        self.payees
            .iter()
            .find(|p| p.id == id)
            .map(|p| p.name.as_str())
    }

    /// « Catégorie » ou « Catégorie:Sous-catégorie ».
    pub fn category_path(&self, id: Option<Id>) -> Option<String> {
        let c = self.categories.iter().find(|c| Some(c.id) == id)?;
        Some(
            match c
                .parent_id
                .and_then(|p| self.categories.iter().find(|x| x.id == p))
            {
                Some(parent) => format!("{}:{}", parent.name, c.name),
                None => c.name.clone(),
            },
        )
    }
}

fn parse<T: std::str::FromStr>(s: String, default: T) -> T {
    s.parse().unwrap_or(default)
}

fn date(s: Option<String>) -> Option<NaiveDate> {
    s.and_then(|d| d.parse().ok())
}

fn tags_of(conn: &Connection, table: &str, key: &str) -> Result<HashMap<Id, Vec<String>>> {
    let mut out: HashMap<Id, Vec<String>> = HashMap::new();
    let mut stmt = conn.prepare(&format!(
        "SELECT x.{key}, t.name FROM {table} x JOIN tags t ON t.id = x.tag_id ORDER BY t.name"
    ))?;
    for row in stmt.query_map([], |r| Ok((r.get::<_, Id>(0)?, r.get::<_, String>(1)?)))? {
        let (id, name) = row?;
        out.entry(id).or_default().push(name);
    }
    Ok(out)
}

fn splits_of(conn: &Connection, table: &str, key: &str) -> Result<HashMap<Id, Vec<SnapSplit>>> {
    let mut out: HashMap<Id, Vec<SnapSplit>> = HashMap::new();
    let mut stmt = conn.prepare(&format!(
        "SELECT {key}, category_id, amount, memo FROM {table} ORDER BY {key}, position"
    ))?;
    let rows = stmt.query_map([], |r| {
        Ok((
            r.get::<_, Id>(0)?,
            SnapSplit {
                category_id: r.get(1)?,
                amount: Money::from_cents(r.get(2)?),
                memo: r.get(3)?,
            },
        ))
    })?;
    for row in rows {
        let (id, s) = row?;
        out.entry(id).or_default().push(s);
    }
    Ok(out)
}

pub(crate) fn snapshot(conn: &Connection) -> Result<WalletSnapshot> {
    let mut s = WalletSnapshot {
        title: conn
            .query_row("SELECT value FROM meta WHERE key = 'title'", [], |r| {
                r.get(0)
            })
            .ok(),
        ..WalletSnapshot::default()
    };

    let mut stmt = conn.prepare(
        "SELECT id, iso_code, name, symbol, symbol_prefix, decimal_char, group_char,
                frac_digits, rate, rate_updated_on, is_base FROM currencies ORDER BY id",
    )?;
    s.currencies = stmt
        .query_map([], |r| {
            Ok(SnapCurrency {
                id: r.get(0)?,
                iso: r.get(1)?,
                name: r.get(2)?,
                symbol: r.get(3)?,
                symbol_prefix: r.get(4)?,
                decimal_char: r.get(5)?,
                group_char: r.get(6)?,
                frac_digits: r.get(7)?,
                rate: r.get(8)?,
                rate_updated_on: date(r.get(9)?),
                is_base: r.get(10)?,
            })
        })?
        .collect::<std::result::Result<_, _>>()?;

    let mut stmt = conn.prepare(
        "SELECT id, name, kind, group_name, institution, number, currency_id, initial_balance,
                overdraft_limit, max_balance, closed, exclude_summary, exclude_budget,
                exclude_reports, last_reconciled_on, notes, position
         FROM accounts ORDER BY position, id",
    )?;
    s.accounts = stmt
        .query_map([], |r| {
            Ok(SnapAccount {
                id: r.get(0)?,
                name: r.get(1)?,
                kind: parse(r.get(2)?, AccountKind::Bank),
                group_name: r.get(3)?,
                institution: r.get(4)?,
                number: r.get(5)?,
                currency_id: r.get(6)?,
                initial_balance: Money::from_cents(r.get(7)?),
                overdraft_limit: r.get::<_, Option<i64>>(8)?.map(Money::from_cents),
                max_balance: r.get::<_, Option<i64>>(9)?.map(Money::from_cents),
                closed: r.get(10)?,
                exclude_summary: r.get(11)?,
                exclude_budget: r.get(12)?,
                exclude_reports: r.get(13)?,
                last_reconciled_on: date(r.get(14)?),
                notes: r.get(15)?,
                position: r.get(16)?,
            })
        })?
        .collect::<std::result::Result<_, _>>()?;

    let mut stmt = conn.prepare(
        "SELECT id, parent_id, name, kind, hidden, budget_forced FROM categories
         ORDER BY parent_id IS NOT NULL, id",
    )?;
    s.categories = stmt
        .query_map([], |r| {
            Ok(SnapCategory {
                id: r.get(0)?,
                parent_id: r.get(1)?,
                name: r.get(2)?,
                kind: parse(r.get(3)?, CategoryKind::Expense),
                hidden: r.get(4)?,
                budget_forced: r.get(5)?,
            })
        })?
        .collect::<std::result::Result<_, _>>()?;

    let mut stmt = conn
        .prepare("SELECT id, name, default_category_id, default_payment FROM payees ORDER BY id")?;
    s.payees = stmt
        .query_map([], |r| {
            Ok(SnapPayee {
                id: r.get(0)?,
                name: r.get(1)?,
                default_category_id: r.get(2)?,
                default_payment: r.get::<_, Option<String>>(3)?.and_then(|p| p.parse().ok()),
            })
        })?
        .collect::<std::result::Result<_, _>>()?;

    let mut stmt = conn.prepare("SELECT id, name FROM tags ORDER BY id")?;
    s.tags = stmt
        .query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?
        .collect::<std::result::Result<_, _>>()?;

    let rule_tags = tags_of(conn, "assignment_rule_tags", "rule_id")?;
    let mut stmt = conn.prepare(
        "SELECT id, position, pattern, field, is_regex, case_sensitive, amount, payee_id,
                payee_mode, category_id, category_mode, payment, payment_mode
         FROM assignment_rules ORDER BY position, id",
    )?;
    s.rules = stmt
        .query_map([], |r| {
            let id: Id = r.get(0)?;
            Ok(SnapRule {
                id,
                position: r.get(1)?,
                pattern: r.get(2)?,
                field: parse(r.get(3)?, RuleField::Memo),
                is_regex: r.get(4)?,
                case_sensitive: r.get(5)?,
                amount: r.get::<_, Option<i64>>(6)?.map(Money::from_cents),
                payee_id: r.get(7)?,
                payee_mode: parse(r.get(8)?, AssignMode::Off),
                category_id: r.get(9)?,
                category_mode: parse(r.get(10)?, AssignMode::Off),
                payment: r.get::<_, Option<String>>(11)?.and_then(|p| p.parse().ok()),
                payment_mode: parse(r.get(12)?, AssignMode::Off),
                tags: rule_tags.get(&id).cloned().unwrap_or_default(),
            })
        })?
        .collect::<std::result::Result<_, _>>()?;

    let template_splits = splits_of(conn, "template_splits", "template_id")?;
    let template_tags = tags_of(conn, "template_tags", "template_id")?;
    let mut stmt = conn.prepare(
        "SELECT id, account_id, transfer_account_id, amount, status, payment, payee_id,
                category_id, memo, scheduled, next_date, every, unit, weekend, remaining
         FROM templates ORDER BY id",
    )?;
    s.templates = stmt
        .query_map([], |r| {
            let id: Id = r.get(0)?;
            Ok(SnapTemplate {
                id,
                account_id: r.get(1)?,
                transfer_account_id: r.get(2)?,
                amount: Money::from_cents(r.get(3)?),
                status: parse(r.get(4)?, Status::None),
                payment: parse(r.get(5)?, Payment::None),
                payee_id: r.get(6)?,
                category_id: r.get(7)?,
                memo: r.get(8)?,
                scheduled: r.get(9)?,
                next_date: date(r.get(10)?),
                every: r.get(11)?,
                unit: parse(r.get(12)?, RecurrenceUnit::Month),
                weekend: parse(r.get(13)?, WeekendRule::Possible),
                remaining: r.get(14)?,
                splits: template_splits.get(&id).cloned().unwrap_or_default(),
                tags: template_tags.get(&id).cloned().unwrap_or_default(),
            })
        })?
        .collect::<std::result::Result<_, _>>()?;

    let txn_splits = splits_of(conn, "splits", "transaction_id")?;
    let txn_tags = tags_of(conn, "transaction_tags", "transaction_id")?;
    let mut stmt = conn.prepare(
        "SELECT id, account_id, date, amount, status, payment, number, payee_id, category_id,
                memo, transfer_id
         FROM transactions ORDER BY date, id",
    )?;
    s.transactions = stmt
        .query_map([], |r| {
            let id: Id = r.get(0)?;
            Ok(SnapTransaction {
                id,
                account_id: r.get(1)?,
                date: r.get::<_, String>(2)?.parse().unwrap_or(NaiveDate::MIN),
                amount: Money::from_cents(r.get(3)?),
                status: parse(r.get(4)?, Status::None),
                payment: parse(r.get(5)?, Payment::None),
                number: r.get(6)?,
                payee_id: r.get(7)?,
                category_id: r.get(8)?,
                memo: r.get(9)?,
                transfer_id: r.get(10)?,
                splits: txn_splits.get(&id).cloned().unwrap_or_default(),
                tags: txn_tags.get(&id).cloned().unwrap_or_default(),
            })
        })?
        .collect::<std::result::Result<_, _>>()?;

    let mut stmt = conn.prepare(
        "SELECT category_id, year, month, amount FROM budgets ORDER BY category_id, year, month",
    )?;
    s.budgets = stmt
        .query_map([], |r| {
            Ok(SnapBudget {
                category_id: r.get(0)?,
                year: r.get(1)?,
                month: r.get(2)?,
                amount: Money::from_cents(r.get(3)?),
            })
        })?
        .collect::<std::result::Result<_, _>>()?;
    Ok(s)
}
