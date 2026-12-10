//! Les virements entre ses comptes : retrouver la contrepartie déjà présente
//! dans l'autre compte, et vérifier que chaque virement est cohérent.

use releveo_core::model::{Id, Payment};
use rusqlite::{Connection, OptionalExtension, params};
use serde::Serialize;
use specta::Type;

use crate::Result;
use crate::bank_import::MATCH_DAYS;
use crate::write::Writer;

/// Au plus tant de contreparties proposées.
const CANDIDATES: usize = 5;

/// Une moitié de virement (ou une opération qui pourrait l'être).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct TransferOp {
    #[specta(type = specta_typescript::Number)]
    pub id: Id,
    #[specta(type = specta_typescript::Number)]
    pub account_id: Id,
    pub account_name: String,
    pub date: String,
    #[specta(type = specta_typescript::Number)]
    pub amount: i64,
    pub payee: Option<String>,
    pub memo: Option<String>,
    pub status: String,
}

const OP_COLUMNS: &str = "t.id, t.account_id, a.name, t.date, t.amount, p.name, t.memo, t.status";
const OP_JOINS: &str = "FROM transactions t JOIN accounts a ON a.id = t.account_id LEFT JOIN payees p ON p.id = t.payee_id";

fn op_of(r: &rusqlite::Row<'_>) -> rusqlite::Result<TransferOp> {
    Ok(TransferOp {
        id: r.get(0)?,
        account_id: r.get(1)?,
        account_name: r.get(2)?,
        date: r.get(3)?,
        amount: r.get(4)?,
        payee: r.get(5)?,
        memo: r.get(6)?,
        status: r.get(7)?,
    })
}

/// Les opérations de `account` qui peuvent être l'autre moitié d'un virement
/// de `amount` (montant de l'opération saisie, dans son propre compte) à la
/// date `date` : montant opposé, à `MATCH_DAYS` jours près, pas encore un
/// virement, ni ventilée ni annulée. Les plus proches en date d'abord.
pub(crate) fn candidates(
    conn: &Connection,
    account: Id,
    amount: i64,
    date: &str,
    exclude: Option<Id>,
) -> Result<Vec<TransferOp>> {
    let mut stmt = conn.prepare(&format!(
        "SELECT {OP_COLUMNS} {OP_JOINS}
         WHERE t.account_id = ?1 AND t.amount = ?2 AND t.transfer_id IS NULL
           AND t.status <> 'void' AND (?5 IS NULL OR t.id <> ?5)
           AND NOT EXISTS (SELECT 1 FROM splits s WHERE s.transaction_id = t.id)
           AND abs(julianday(t.date) - julianday(?3)) <= ?4
         ORDER BY abs(julianday(t.date) - julianday(?3)), t.id
         LIMIT {CANDIDATES}"
    ))?;
    let rows = stmt.query_map(params![account, -amount, date, MATCH_DAYS, exclude], op_of)?;
    Ok(rows.collect::<std::result::Result<_, _>>()?)
}

/// Ce qui cloche dans un virement.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Type)]
#[serde(rename_all = "snake_case")]
pub enum TransferIssueKind {
    /// Marquée « virement » mais sans autre moitié.
    Orphan,
    /// Les deux moitiés n'ont pas des montants opposés.
    Amount,
    /// Le lien est faux : l'autre moitié ne pointe pas vers celle-ci, ou est
    /// dans le même compte.
    Broken,
}

#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct TransferIssue {
    pub kind: TransferIssueKind,
    pub op: TransferOp,
    /// L'autre moitié, quand il y en a une.
    pub pair: Option<TransferOp>,
    /// Pour une moitié seule : l'opération d'un autre compte qui pourrait
    /// être sa contrepartie.
    pub candidate: Option<TransferOp>,
}

/// Les virements à vérifier, d'un compte (ou de tous), les plus récents d'abord.
pub(crate) fn issues(conn: &Connection, account: Option<Id>) -> Result<Vec<TransferIssue>> {
    let involves = |op: &TransferOp, pair: Option<&TransferOp>| {
        account.is_none_or(|a| op.account_id == a || pair.is_some_and(|p| p.account_id == a))
    };
    let mut out = Vec::new();

    // Moitiés seules.
    let mut stmt = conn.prepare(&format!(
        "SELECT {OP_COLUMNS} {OP_JOINS}
         WHERE t.payment = ?1 AND t.transfer_id IS NULL AND t.status <> 'void'
         ORDER BY t.date DESC, t.id DESC"
    ))?;
    let orphans: Vec<TransferOp> = stmt
        .query_map([Payment::InternalTransfer.as_str()], op_of)?
        .collect::<std::result::Result<_, _>>()?;
    for op in orphans {
        if !involves(&op, None) {
            continue;
        }
        let candidate: Option<TransferOp> = conn
            .query_row(
                &format!(
                    "SELECT {OP_COLUMNS} {OP_JOINS}
                     WHERE t.account_id <> ?1 AND t.amount = ?2 AND t.transfer_id IS NULL
                       AND t.status <> 'void'
                       AND NOT EXISTS (SELECT 1 FROM splits s WHERE s.transaction_id = t.id)
                       AND abs(julianday(t.date) - julianday(?3)) <= ?4
                     ORDER BY abs(julianday(t.date) - julianday(?3)), t.id LIMIT 1"
                ),
                params![op.account_id, -op.amount, op.date, MATCH_DAYS],
                op_of,
            )
            .optional()?;
        out.push(TransferIssue {
            kind: TransferIssueKind::Orphan,
            op,
            pair: None,
            candidate,
        });
    }

    // Virements reliés : montants et liens.
    let mut stmt = conn.prepare(&format!(
        "SELECT {OP_COLUMNS}, t.transfer_id {OP_JOINS}
         WHERE t.transfer_id IS NOT NULL ORDER BY t.date DESC, t.id DESC"
    ))?;
    let linked: Vec<(TransferOp, Id)> = stmt
        .query_map([], |r| Ok((op_of(r)?, r.get(8)?)))?
        .collect::<std::result::Result<_, _>>()?;
    let mut back: std::collections::HashMap<Id, Id> = std::collections::HashMap::new();
    for (op, pair) in &linked {
        back.insert(op.id, *pair);
    }
    let by_id: std::collections::HashMap<Id, &TransferOp> =
        linked.iter().map(|(o, _)| (o.id, o)).collect();
    for (op, pair_id) in &linked {
        let pair = by_id.get(pair_id).copied();
        if !involves(op, pair) {
            continue;
        }
        let symmetric = back.get(pair_id) == Some(&op.id);
        let same_account = pair.is_some_and(|p| p.account_id == op.account_id);
        if !symmetric || same_account {
            out.push(TransferIssue {
                kind: TransferIssueKind::Broken,
                op: op.clone(),
                pair: pair.cloned(),
                candidate: None,
            });
        } else if let Some(p) = pair
            && op.id < p.id
            && op.amount != -p.amount
        {
            out.push(TransferIssue {
                kind: TransferIssueKind::Amount,
                op: op.clone(),
                pair: Some(p.clone()),
                candidate: None,
            });
        }
    }
    out.sort_by(|a, b| b.op.date.cmp(&a.op.date).then(b.op.id.cmp(&a.op.id)));
    Ok(out)
}

impl Writer<'_> {
    /// Relie deux opérations en un virement (une moitié seule et sa
    /// contrepartie trouvée, par exemple).
    pub fn link_as_transfer(&self, a: Id, b: Id) -> Result<()> {
        self.link_existing(a, b, None)
    }

    /// Fait d'une moitié de virement une opération normale : le lien est
    /// défait des deux côtés, et le paiement « virement » retiré de celle-ci.
    pub fn unlink_transfer(&self, id: Id) -> Result<()> {
        let pair: Option<Id> = self
            .tx
            .query_row(
                "SELECT transfer_id FROM transactions WHERE id = ?1",
                [id],
                |r| r.get(0),
            )
            .optional()?
            .flatten();
        self.tx.execute(
            "UPDATE transactions SET transfer_id = NULL,
                 payment = CASE WHEN payment = ?2 THEN 'none' ELSE payment END
             WHERE id = ?1",
            params![id, Payment::InternalTransfer.as_str()],
        )?;
        if let Some(pair) = pair {
            self.tx.execute(
                "UPDATE transactions SET transfer_id = NULL WHERE id = ?1 AND transfer_id = ?2",
                params![pair, id],
            )?;
        }
        Ok(())
    }

    /// Donne à l'autre moitié du virement le montant opposé de celle-ci.
    /// Refusé si l'autre moitié est rapprochée.
    pub fn align_transfer_amount(&self, keep: Id) -> Result<()> {
        let row: Option<(i64, Option<Id>)> = self
            .tx
            .query_row(
                "SELECT amount, transfer_id FROM transactions WHERE id = ?1",
                [keep],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .optional()?;
        let Some((amount, Some(pair))) = row else {
            return Err(crate::DbError::Invalid(
                "cette opération n'est pas un virement".into(),
            ));
        };
        let changed = self.tx.execute(
            "UPDATE transactions SET amount = ?2 WHERE id = ?1 AND status <> 'reconciled'",
            params![pair, -amount],
        )?;
        if changed == 0 {
            return Err(crate::DbError::Invalid(
                "l'autre moitié est rapprochée : son montant ne se modifie pas".into(),
            ));
        }
        let months = self.account_months(&[pair])?;
        for (account, month) in months {
            self.refresh_statement(account, month)?;
        }
        Ok(())
    }
}
