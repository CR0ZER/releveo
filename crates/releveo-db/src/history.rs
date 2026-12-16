//! Historique des opérations, tel que le lisent les analyses automatiques
//! (crate `releveo-ai`) : une ligne par opération, avec ce qui sert à
//! reconnaître une habitude, un tiers ou une catégorie. Lecture seule.

use chrono::NaiveDate;
use releveo_core::model::{CategorySource, Id, Status};
use rusqlite::Connection;

use crate::Result;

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
    pub payee_id: Option<Id>,
    /// Catégorie de l'opération ; `None` pour une ventilation (voir `splits`).
    pub category_id: Option<Id>,
    pub category_source: Option<CategorySource>,
    /// Nombre de lignes de ventilation (0 si l'opération n'est pas ventilée).
    pub splits: u32,
    pub is_transfer: bool,
    /// Libellé brut de la banque, quand l'opération vient d'un relevé.
    pub raw_label: Option<String>,
    pub memo: Option<String>,
}

impl HistoryOp {
    /// Classée : une catégorie, ou une ventilation.
    pub fn is_categorized(&self) -> bool {
        self.category_id.is_some() || self.splits > 0
    }
}

/// Toutes les opérations, de tous les comptes (clos compris), par date.
pub(crate) fn history(conn: &Connection) -> Result<Vec<HistoryOp>> {
    let mut stmt = conn.prepare(
        "SELECT t.id, t.account_id, t.date, t.amount, t.status, t.pending, t.payee_id,
                t.category_id, t.category_source,
                (SELECT COUNT(*) FROM splits s WHERE s.transaction_id = t.id),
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
            payee_id: r.get(6)?,
            category_id: r.get(7)?,
            category_source: r.get::<_, Option<String>>(8)?.and_then(|s| s.parse().ok()),
            splits: r.get(9)?,
            is_transfer: r.get(10)?,
            raw_label: r.get(11)?,
            memo: r.get(12)?,
        })
    })?;
    Ok(rows.collect::<std::result::Result<_, _>>()?)
}
