//! Vérifier un compte : les doublons probables et les catégories dans le
//! mauvais sens (une sortie rangée dans une catégorie de revenu, ou l'inverse).
//! Ce que l'utilisateur a écarté (« ce n'est pas un doublon », « c'est
//! normal ») est retenu et n'est plus proposé.

use std::collections::{HashMap, HashSet};

use chrono::NaiveDate;
use releveo_core::model::Id;
use rusqlite::{Connection, OptionalExtension};
use serde::Serialize;
use specta::Type;

use crate::Result;
use crate::write::Writer;

/// Deux opérations du même montant à au plus tant de jours d'écart sont
/// peut-être un doublon.
pub const DUPLICATE_DAYS: i64 = 3;

const IGNORED_DUPLICATES: &str = "verification.doublons-ecartes";
const IGNORED_SIGNS: &str = "verification.sens-ecartes";

/// Une opération à vérifier.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct CheckOp {
    #[specta(type = specta_typescript::Number)]
    pub id: Id,
    pub date: String,
    #[specta(type = specta_typescript::Number)]
    pub amount: i64,
    pub payee: Option<String>,
    pub memo: Option<String>,
    /// « Catégorie » ou « Catégorie:Sous-catégorie ».
    pub category: Option<String>,
    pub status: String,
    pub pending: bool,
}

/// Deux opérations qui se ressemblent : même montant, dates proches.
#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct DuplicatePair {
    pub first: CheckOp,
    pub second: CheckOp,
    pub days_apart: u32,
}

/// Ce que la vérification a trouvé sur un compte.
#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct AccountChecks {
    /// Les plus récentes d'abord.
    pub duplicates: Vec<DuplicatePair>,
    /// Sorties dans une catégorie de revenu, ou entrées dans une catégorie
    /// de dépense ; les plus récentes d'abord.
    pub wrong_sign: Vec<CheckOp>,
}

fn meta_list(conn: &Connection, key: &str) -> Result<HashSet<String>> {
    let value: Option<String> = conn
        .query_row("SELECT value FROM meta WHERE key = ?1", [key], |r| r.get(0))
        .optional()?;
    Ok(value
        .unwrap_or_default()
        .split(',')
        .filter(|s| !s.is_empty())
        .map(str::to_owned)
        .collect())
}

fn pair_key(a: Id, b: Id) -> String {
    format!("{}-{}", a.min(b), a.max(b))
}

struct Loaded {
    op: CheckOp,
    date: NaiveDate,
    bank_ref: Option<String>,
    category_kind: Option<String>,
    split: bool,
    transfer: bool,
}

pub(crate) fn account_checks(conn: &Connection, account: Id) -> Result<AccountChecks> {
    let mut stmt = conn.prepare(
        "SELECT t.id, t.date, t.amount, p.name, t.memo,
                CASE WHEN pc.id IS NULL THEN c.name ELSE pc.name || ':' || c.name END,
                t.status, t.pending, t.bank_ref, c.kind,
                EXISTS (SELECT 1 FROM splits s WHERE s.transaction_id = t.id),
                t.transfer_id IS NOT NULL
         FROM transactions t
         LEFT JOIN payees p ON p.id = t.payee_id
         LEFT JOIN categories c ON c.id = t.category_id
         LEFT JOIN categories pc ON pc.id = c.parent_id
         WHERE t.account_id = ?1 AND t.status <> 'void'
         ORDER BY t.date DESC, t.id DESC",
    )?;
    let ops: Vec<Loaded> = stmt
        .query_map([account], |r| {
            let date: String = r.get(1)?;
            Ok(Loaded {
                date: date.parse().unwrap_or(NaiveDate::MIN),
                op: CheckOp {
                    id: r.get(0)?,
                    date,
                    amount: r.get(2)?,
                    payee: r.get(3)?,
                    memo: r.get(4)?,
                    category: r.get(5)?,
                    status: r.get(6)?,
                    pending: r.get(7)?,
                },
                bank_ref: r.get(8)?,
                category_kind: r.get(9)?,
                split: r.get(10)?,
                transfer: r.get(11)?,
            })
        })?
        .collect::<std::result::Result<_, _>>()?;

    // Doublons : même montant, dates proches. Deux opérations importées avec
    // des références de banque différentes sont deux opérations distinctes.
    let ignored = meta_list(conn, IGNORED_DUPLICATES)?;
    let mut by_amount: HashMap<i64, Vec<&Loaded>> = HashMap::new();
    for o in &ops {
        by_amount.entry(o.op.amount).or_default().push(o);
    }
    let mut duplicates = Vec::new();
    for list in by_amount.values() {
        for (i, a) in list.iter().enumerate() {
            for b in &list[i + 1..] {
                let days = (a.date - b.date).num_days().abs();
                if days > DUPLICATE_DAYS {
                    // Triées par date décroissante : les suivantes sont plus loin.
                    break;
                }
                let distinct_refs = matches!(
                    (&a.bank_ref, &b.bank_ref),
                    (Some(x), Some(y)) if x != y
                );
                if distinct_refs || ignored.contains(&pair_key(a.op.id, b.op.id)) {
                    continue;
                }
                duplicates.push(DuplicatePair {
                    first: a.op.clone(),
                    second: b.op.clone(),
                    days_apart: days as u32,
                });
            }
        }
    }
    duplicates.sort_by(|x, y| {
        y.first
            .date
            .cmp(&x.first.date)
            .then(y.first.id.cmp(&x.first.id))
    });

    let ignored = meta_list(conn, IGNORED_SIGNS)?;
    let wrong_sign = ops
        .iter()
        .filter(|o| !o.split && !o.transfer && !ignored.contains(&o.op.id.to_string()))
        .filter(|o| match o.category_kind.as_deref() {
            Some("income") => o.op.amount < 0,
            Some("expense") => o.op.amount > 0,
            _ => false,
        })
        .map(|o| o.op.clone())
        .collect();

    Ok(AccountChecks {
        duplicates,
        wrong_sign,
    })
}

impl Writer<'_> {
    fn add_to_meta_list(&self, key: &str, item: String) -> Result<()> {
        let mut list: Vec<String> = meta_list(self.tx, key)?.into_iter().collect();
        if !list.contains(&item) {
            list.push(item);
        }
        list.sort();
        self.set_meta(key, &list.join(","))
    }

    /// Ces deux opérations ne sont pas un doublon : ne plus les proposer.
    pub fn ignore_duplicate(&self, a: Id, b: Id) -> Result<()> {
        self.add_to_meta_list(IGNORED_DUPLICATES, pair_key(a, b))
    }

    /// Cette opération est bien dans cette catégorie (un remboursement…) :
    /// ne plus la proposer.
    pub fn ignore_wrong_sign(&self, id: Id) -> Result<()> {
        self.add_to_meta_list(IGNORED_SIGNS, id.to_string())
    }
}

#[cfg(test)]
mod unit {
    use super::*;

    #[test]
    fn cle_d_une_paire() {
        assert_eq!(pair_key(34, 12), "12-34");
        assert_eq!(pair_key(12, 34), "12-34");
    }
}
