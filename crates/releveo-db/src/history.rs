//! Historique des opérations, tel que le lisent les analyses automatiques
//! (crate `releveo-ai`) : une ligne par opération, avec ce qui sert à
//! reconnaître une habitude, un tiers ou une catégorie. Lecture seule.

use std::collections::HashMap;

use chrono::NaiveDate;
use releveo_core::model::{CategorySource, Id, Payment, Status};
use rusqlite::Connection;

use crate::Result;

/// Une ligne de ventilation.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HistorySplit {
    pub category_id: Option<Id>,
    /// Montant signé, en centimes.
    pub cents: i64,
}

/// Une opération de l'historique.
#[derive(Debug, Clone, PartialEq)]
pub struct HistoryOp {
    pub id: Id,
    pub account_id: Id,
    pub date: NaiveDate,
    /// Montant signé, en centimes.
    pub cents: i64,
    pub status: Status,
    pub pending: bool,
    pub payment: Payment,
    pub payee_id: Option<Id>,
    /// Catégorie de l'opération ; `None` pour une ventilation (voir `splits`).
    pub category_id: Option<Id>,
    pub category_source: Option<CategorySource>,
    /// Lignes de ventilation (vide si l'opération n'est pas ventilée).
    pub splits: Vec<HistorySplit>,
    pub is_transfer: bool,
    /// Libellé brut de la banque, quand l'opération vient d'un relevé.
    pub raw_label: Option<String>,
    pub memo: Option<String>,
}

impl HistoryOp {
    /// Classée : une catégorie, ou une ventilation.
    pub fn is_categorized(&self) -> bool {
        self.category_id.is_some() || !self.splits.is_empty()
    }

    /// Le montant par catégorie : les lignes de ventilation, sinon
    /// l'opération entière.
    pub fn category_amounts(&self) -> Vec<(Option<Id>, i64)> {
        if self.splits.is_empty() {
            vec![(self.category_id, self.cents)]
        } else {
            self.splits
                .iter()
                .map(|s| (s.category_id, s.cents))
                .collect()
        }
    }
}

/// Toutes les opérations, de tous les comptes (clos compris), par date.
pub(crate) fn history(conn: &Connection) -> Result<Vec<HistoryOp>> {
    let mut splits: HashMap<Id, Vec<HistorySplit>> = HashMap::new();
    {
        let mut stmt = conn.prepare(
            "SELECT transaction_id, category_id, amount FROM splits
             ORDER BY transaction_id, position",
        )?;
        let mut rows = stmt.query([])?;
        while let Some(r) = rows.next()? {
            splits.entry(r.get(0)?).or_default().push(HistorySplit {
                category_id: r.get(1)?,
                cents: r.get(2)?,
            });
        }
    }
    let mut stmt = conn.prepare(
        "SELECT t.id, t.account_id, t.date, t.amount, t.status, t.pending, t.payment,
                t.payee_id, t.category_id, t.category_source,
                t.transfer_id IS NOT NULL, t.raw_label, t.memo
         FROM transactions t ORDER BY t.date, t.id",
    )?;
    let rows = stmt.query_map([], |r| {
        Ok(HistoryOp {
            id: r.get(0)?,
            account_id: r.get(1)?,
            date: r.get::<_, String>(2)?.parse().unwrap_or(NaiveDate::MIN),
            cents: r.get(3)?,
            status: r.get::<_, String>(4)?.parse().unwrap_or(Status::None),
            pending: r.get(5)?,
            payment: r.get::<_, String>(6)?.parse().unwrap_or(Payment::None),
            payee_id: r.get(7)?,
            category_id: r.get(8)?,
            category_source: r.get::<_, Option<String>>(9)?.and_then(|s| s.parse().ok()),
            splits: Vec::new(),
            is_transfer: r.get(10)?,
            raw_label: r.get(11)?,
            memo: r.get(12)?,
        })
    })?;
    let mut ops: Vec<HistoryOp> = rows.collect::<std::result::Result<_, _>>()?;
    for op in &mut ops {
        if let Some(s) = splits.remove(&op.id) {
            op.splits = s;
        }
    }
    Ok(ops)
}
