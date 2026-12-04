//! Rapprochement par relevé : les soldes donnés par la banque, du début et de
//! la fin d'un relevé, face à ceux de Releveo ; et, s'ils ne correspondent
//! pas, les pistes pour trouver l'écart.

use chrono::{Days, NaiveDate};
use releveo_core::model::Id;
use rusqlite::{Connection, OptionalExtension, params};
use serde::Serialize;
use specta::Type;

use crate::write::Writer;
use crate::{DbError, Result};

/// Jours autour du relevé où chercher une opération datée trop tôt ou trop tard.
pub const NEAR_DAYS: u64 = 5;

/// Ce que l'utilisateur lit sur son relevé.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct StatementBalances {
    pub account_id: Id,
    /// Date de l'ancien solde, comme sur le relevé : le solde inclut les
    /// opérations de ce jour, et le relevé couvre les jours suivants.
    pub start_on: NaiveDate,
    pub start_balance: i64,
    /// Dernier jour du relevé : le solde inclut les opérations de ce jour.
    pub end_on: NaiveDate,
    pub end_balance: i64,
}

/// Le relevé vu par Releveo.
#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct StatementCheck {
    /// Solde de Releveo à la date de l'ancien solde.
    #[specta(type = specta_typescript::Number)]
    pub start_balance: i64,
    /// Solde de Releveo après les opérations du dernier jour.
    #[specta(type = specta_typescript::Number)]
    pub end_balance: i64,
    /// Total des entrées de la période.
    #[specta(type = specta_typescript::Number)]
    pub credits: i64,
    /// Total des sorties de la période, en positif.
    #[specta(type = specta_typescript::Number)]
    pub debits: i64,
    /// Opérations de la période.
    pub count: u32,
    /// Parmi elles, celles qui ne sont pas encore rapprochées.
    pub to_reconcile: u32,
    /// Banque − Releveo, au début.
    #[specta(type = specta_typescript::Number)]
    pub start_gap: i64,
    /// Banque − Releveo, à la fin.
    #[specta(type = specta_typescript::Number)]
    pub end_gap: i64,
    /// Écart né pendant la période : mouvement de la banque − mouvement de Releveo.
    #[specta(type = specta_typescript::Number)]
    pub period_gap: i64,
    /// Pistes pour l'écart de la période, les plus probables d'abord.
    pub hints: Vec<GapHint>,
}

impl StatementCheck {
    /// Les deux soldes correspondent : le relevé peut être rapproché.
    pub fn matches(&self) -> bool {
        self.start_gap == 0 && self.end_gap == 0
    }
}

/// Une piste pour expliquer l'écart.
#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct GapHint {
    pub kind: HintKind,
    /// Montant en cause : celui de l'opération qui manque, ou de celles listées.
    #[specta(type = specta_typescript::Number)]
    pub amount: i64,
    /// Les opérations suspectes (vide si l'opération manque dans Releveo).
    pub ops: Vec<SuspectOp>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Type)]
#[serde(rename_all = "snake_case")]
pub enum HintKind {
    /// Une opération de ce montant manque (oubliée, ou datée hors du relevé).
    Missing,
    /// Une opération de ce montant est en trop (en double, ou pas sur ce relevé).
    Extra,
    /// Une opération a été saisie dans le mauvais sens.
    WrongSign,
    /// Deux opérations le même jour, du même montant.
    Duplicate,
    /// Deux chiffres inversés dans un montant (écart multiple de 9).
    Digits,
}

/// Une opération à vérifier.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct SuspectOp {
    #[specta(type = specta_typescript::Number)]
    pub id: Id,
    pub date: String,
    #[specta(type = specta_typescript::Number)]
    pub amount: i64,
    pub payee: Option<String>,
    pub memo: Option<String>,
}

/// Où reprendre le prochain relevé d'un compte.
#[derive(Debug, Clone, Default, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct StatementStart {
    /// La date du nouveau solde du dernier relevé rapproché.
    pub start_on: Option<String>,
    /// Le solde de fin du dernier relevé rapproché dans Releveo.
    #[specta(type = Option<specta_typescript::Number>)]
    pub start_balance: Option<i64>,
}

fn meta_key(account: Id) -> String {
    format!("rapprochement.compte.{account}")
}

/// Opérations comptées dans les soldes.
const COUNTS: &str = "pending = 0 AND status NOT IN ('remind', 'void')";

fn balance(conn: &Connection, account: Id, op: &str, date: NaiveDate) -> Result<i64> {
    Ok(conn.query_row(
        &format!(
            "SELECT a.initial_balance + COALESCE((
                 SELECT SUM(amount) FROM transactions
                 WHERE account_id = a.id AND date {op} ?2 AND {COUNTS}), 0)
             FROM accounts a WHERE a.id = ?1"
        ),
        params![account, date.to_string()],
        |r| r.get(0),
    )?)
}

/// Les opérations comptées entre deux dates (incluses), avec leur statut.
fn ops_between(
    conn: &Connection,
    account: Id,
    from: NaiveDate,
    to: NaiveDate,
) -> Result<Vec<(SuspectOp, String)>> {
    let mut stmt = conn.prepare(&format!(
        "SELECT t.id, t.date, t.amount, p.name, t.memo, t.status
         FROM transactions t LEFT JOIN payees p ON p.id = t.payee_id
         WHERE t.account_id = ?1 AND t.date BETWEEN ?2 AND ?3 AND {COUNTS}
         ORDER BY t.date, t.id"
    ))?;
    let rows = stmt.query_map(params![account, from.to_string(), to.to_string()], |r| {
        Ok((
            SuspectOp {
                id: r.get(0)?,
                date: r.get(1)?,
                amount: r.get(2)?,
                payee: r.get(3)?,
                memo: r.get(4)?,
            },
            r.get(5)?,
        ))
    })?;
    Ok(rows.collect::<std::result::Result<_, _>>()?)
}

/// Premier jour couvert par le relevé : le lendemain de l'ancien solde.
fn first_day(s: &StatementBalances) -> NaiveDate {
    s.start_on + Days::new(1)
}

fn validate(s: &StatementBalances) -> Result<()> {
    if s.end_on < s.start_on {
        return Err(DbError::Invalid(
            "la date du nouveau solde est avant celle de l'ancien solde".into(),
        ));
    }
    Ok(())
}

pub(crate) fn check(conn: &Connection, s: &StatementBalances) -> Result<StatementCheck> {
    validate(s)?;
    let exists: bool = conn.query_row(
        "SELECT EXISTS (SELECT 1 FROM accounts WHERE id = ?1)",
        [s.account_id],
        |r| r.get(0),
    )?;
    if !exists {
        return Err(DbError::Invalid("compte introuvable".into()));
    }
    let start_balance = balance(conn, s.account_id, "<=", s.start_on)?;
    let end_balance = balance(conn, s.account_id, "<=", s.end_on)?;
    let ops = ops_between(conn, s.account_id, first_day(s), s.end_on)?;
    let credits = ops.iter().map(|(o, _)| o.amount).filter(|a| *a > 0).sum();
    let debits = -ops
        .iter()
        .map(|(o, _)| o.amount)
        .filter(|a| *a < 0)
        .sum::<i64>();
    let start_gap = s.start_balance - start_balance;
    let end_gap = s.end_balance - end_balance;
    let period_gap = end_gap - start_gap;
    let hints = if period_gap == 0 {
        Vec::new()
    } else {
        let near = ops_between(
            conn,
            s.account_id,
            first_day(s) - Days::new(NEAR_DAYS),
            s.end_on + Days::new(NEAR_DAYS),
        )?
        .into_iter()
        .map(|(o, _)| o)
        .filter(|o| o.date < first_day(s).to_string() || o.date > s.end_on.to_string())
        .collect::<Vec<_>>();
        let inside: Vec<SuspectOp> = ops.iter().map(|(o, _)| o.clone()).collect();
        hints(period_gap, &inside, &near)
    };
    Ok(StatementCheck {
        start_balance,
        end_balance,
        credits,
        debits,
        count: ops.len() as u32,
        to_reconcile: ops.iter().filter(|(_, st)| st != "reconciled").count() as u32,
        start_gap,
        end_gap,
        period_gap,
        hints,
    })
}

/// Les pistes pour un écart `gap` (mouvement de la banque − mouvement de
/// Releveo) entre les opérations du relevé (`inside`) et celles des jours
/// voisins (`near`).
fn hints(gap: i64, inside: &[SuspectOp], near: &[SuspectOp]) -> Vec<GapHint> {
    let mut out = Vec::new();
    let with = |amount: i64, list: &[SuspectOp]| -> Vec<SuspectOp> {
        list.iter()
            .filter(|o| o.amount == amount)
            .cloned()
            .collect()
    };

    // En trop : une opération de Releveo que la banque n'a pas.
    let extra = with(-gap, inside);
    if !extra.is_empty() {
        out.push(GapHint {
            kind: HintKind::Extra,
            amount: -gap,
            ops: extra,
        });
    }
    // Dans le mauvais sens : retourner l'opération change le mouvement de 2 fois son montant.
    if gap % 2 == 0 {
        let flipped = with(-gap / 2, inside);
        if !flipped.is_empty() {
            out.push(GapHint {
                kind: HintKind::WrongSign,
                amount: -gap / 2,
                ops: flipped,
            });
        }
    }
    // Chiffres inversés : l'écart est un multiple de 9.
    if gap % 9 == 0 {
        let swapped: Vec<SuspectOp> = inside
            .iter()
            .filter(|o| digit_swaps(o.amount).contains(&(o.amount + gap)))
            .cloned()
            .collect();
        out.push(GapHint {
            kind: HintKind::Digits,
            amount: gap,
            ops: swapped,
        });
    }
    // Manquante : oubliée, ou saisie à une date hors du relevé.
    out.push(GapHint {
        kind: HintKind::Missing,
        amount: gap,
        ops: with(gap, near),
    });
    // Doublons probables : même jour, même montant.
    let mut dupes: Vec<SuspectOp> = Vec::new();
    for (i, a) in inside.iter().enumerate() {
        let twin = inside
            .iter()
            .enumerate()
            .any(|(j, b)| i != j && a.date == b.date && a.amount == b.amount);
        if twin {
            dupes.push(a.clone());
        }
    }
    if !dupes.is_empty() {
        out.push(GapHint {
            kind: HintKind::Duplicate,
            amount: 0,
            ops: dupes,
        });
    }
    // Les pistes qui désignent une opération précise d'abord.
    out.sort_by_key(|h| h.ops.is_empty());
    out
}

/// Les montants obtenus en inversant deux chiffres voisins de `cents`.
fn digit_swaps(cents: i64) -> Vec<i64> {
    let sign = cents.signum();
    let digits: Vec<u8> = format!("{:03}", cents.unsigned_abs()).into_bytes();
    let mut out = Vec::new();
    for i in 0..digits.len().saturating_sub(1) {
        if digits[i] == digits[i + 1] {
            continue;
        }
        let mut d = digits.clone();
        d.swap(i, i + 1);
        let value: i64 = std::str::from_utf8(&d)
            .ok()
            .and_then(|s| s.parse().ok())
            .unwrap_or(0);
        out.push(sign * value);
    }
    out
}

pub(crate) fn start(conn: &Connection, account: Id) -> Result<StatementStart> {
    let saved: Option<String> = conn
        .query_row(
            "SELECT value FROM meta WHERE key = ?1",
            [meta_key(account)],
            |r| r.get(0),
        )
        .optional()?;
    let parsed = saved
        .as_deref()
        .and_then(|v| v.split_once(';'))
        .and_then(|(date, cents)| {
            Some((date.parse::<NaiveDate>().ok()?, cents.parse::<i64>().ok()?))
        });
    if let Some((date, cents)) = parsed {
        return Ok(StatementStart {
            start_on: Some(date.to_string()),
            start_balance: Some(cents),
        });
    }
    let last: Option<String> = conn
        .query_row(
            "SELECT last_reconciled_on FROM accounts WHERE id = ?1",
            [account],
            |r| r.get(0),
        )
        .optional()?
        .flatten();
    Ok(StatementStart {
        start_on: last
            .and_then(|d| d.parse::<NaiveDate>().ok())
            .map(|d| d.to_string()),
        start_balance: None,
    })
}

impl Writer<'_> {
    /// Rapproche toutes les opérations du relevé, si ses deux soldes
    /// correspondent à ceux de Releveo ; retient sa fin pour le relevé suivant.
    /// Renvoie le nombre d'opérations rapprochées.
    pub fn reconcile_statement(&self, s: &StatementBalances) -> Result<usize> {
        let c = check(self.tx, s)?;
        if !c.matches() {
            return Err(DbError::Invalid(
                "les soldes du relevé ne correspondent pas à ceux de Releveo".into(),
            ));
        }
        let ids: Vec<Id> = ops_between(self.tx, s.account_id, first_day(s), s.end_on)?
            .into_iter()
            .filter(|(_, st)| st != "reconciled")
            .map(|(o, _)| o.id)
            .collect();
        let n = self.reconcile_transactions(&ids)?;
        self.set_meta(
            &meta_key(s.account_id),
            &format!("{};{}", s.end_on, s.end_balance),
        )?;
        Ok(n)
    }
}

#[cfg(test)]
mod unit {
    use super::*;

    fn op(id: Id, day: &str, amount: i64) -> SuspectOp {
        SuspectOp {
            id,
            date: format!("2026-11-{day}"),
            amount,
            payee: None,
            memo: None,
        }
    }

    #[test]
    fn chiffres_voisins_inverses() {
        assert_eq!(digit_swaps(4510), vec![5410, 4150, 4501]);
        assert_eq!(digit_swaps(-120), vec![-210, -102]);
        assert_eq!(digit_swaps(5), vec![50]);
    }

    #[test]
    fn pistes_d_un_ecart() {
        let inside = [
            op(1, "13", -4_510),
            op(2, "14", -2_000),
            op(3, "14", -2_000),
        ];
        // Banque : -54,10 au lieu de -45,10 → mouvement de la banque plus bas de 9,00.
        let h = hints(-900, &inside, &[]);
        let digits = h.iter().find(|h| h.kind == HintKind::Digits).unwrap();
        assert_eq!(digits.ops.iter().map(|o| o.id).collect::<Vec<_>>(), vec![1]);
        assert!(
            h.iter()
                .any(|h| h.kind == HintKind::Duplicate && h.ops.len() == 2)
        );

        // 20,00 de trop dans Releveo : le doublon est en trop.
        let h = hints(2_000, &inside, &[op(9, "20", 2_000)]);
        assert_eq!(h[0].kind, HintKind::Extra);
        assert_eq!(h[0].ops.len(), 2);
        // Une opération datée hors du relevé, du montant manquant.
        let missing = h.iter().find(|h| h.kind == HintKind::Missing).unwrap();
        assert_eq!(missing.ops[0].id, 9);

        // Saisie dans le mauvais sens : -20 au lieu de +20 → écart de +40.
        let h = hints(4_000, &inside, &[]);
        assert_eq!(h[0].kind, HintKind::WrongSign);
    }
}
