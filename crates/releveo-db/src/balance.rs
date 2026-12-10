//! L'évolution du solde d'un compte (ou de tous les comptes suivis) jour par
//! jour : les jours passés sous le découvert, et la prévision des mois à venir
//! avec les opérations déjà saisies et les échéances.

use std::collections::BTreeMap;

use chrono::{Days, Months, NaiveDate};
use releveo_core::model::Id;
use rusqlite::{Connection, OptionalExtension};
use serde::Serialize;
use specta::Type;

use crate::{DbError, Result, read, schedules};

/// Au plus tant de mois de prévision.
pub const FORECAST_MONTHS_MAX: u32 = 24;

/// Ce qu'on veut voir.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BalanceQuery {
    /// Un compte, ou `None` pour tous les comptes suivis.
    pub account: Option<Id>,
    /// Premier jour ; `None` : depuis la première opération.
    pub from: Option<NaiveDate>,
    /// Dernier jour ; `None` : aujourd'hui. Le passé s'arrête à la dernière
    /// opération saisie (au plus tard aujourd'hui) : après, on ne sait rien.
    pub to: Option<NaiveDate>,
    /// Mois de prévision après aujourd'hui (0 : aucune). Seulement si la
    /// période va jusqu'à aujourd'hui.
    pub forecast_months: u32,
}

/// Le solde en fin de journée.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct BalancePoint {
    /// `AAAA-MM-JJ`
    pub date: String,
    #[specta(type = specta_typescript::Number)]
    pub balance: i64,
    /// Après aujourd'hui : opérations à venir et échéances.
    pub forecast: bool,
}

#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct BalanceHistory {
    /// Un point par jour où le solde change, plus le premier et le dernier
    /// jour de chaque partie (passé, prévision).
    pub points: Vec<BalancePoint>,
    /// Seuil de découvert du compte (négatif), s'il y en a un.
    #[specta(type = Option<specta_typescript::Number>)]
    pub overdraft: Option<i64>,
    /// Solde le plus bas sur la période passée.
    pub lowest: Option<BalancePoint>,
    /// Jours de la période passée terminés sous le découvert.
    pub days_below: u32,
    /// Solde le plus bas prévu.
    pub forecast_lowest: Option<BalancePoint>,
    /// Jours prévus sous le découvert.
    pub forecast_days_below: u32,
    pub today: String,
}

/// Ajoute `amount` au jour `date`.
fn add(changes: &mut BTreeMap<NaiveDate, i64>, date: NaiveDate, amount: i64) {
    *changes.entry(date).or_default() += amount;
}

/// Suivi d'une partie de la courbe.
struct Walk {
    points: Vec<BalancePoint>,
    lowest: Option<BalancePoint>,
    days_below: u32,
}

/// Parcourt les jours de `from` à `to` à partir du solde `balance` (celui de
/// la veille de `from`). Renvoie la partie et le solde final.
fn walk(
    changes: &BTreeMap<NaiveDate, i64>,
    from: NaiveDate,
    to: NaiveDate,
    mut balance: i64,
    overdraft: Option<i64>,
    forecast: bool,
) -> (Walk, i64) {
    let mut w = Walk {
        points: Vec::new(),
        lowest: None,
        days_below: 0,
    };
    let mut day = from;
    while day <= to {
        let change = changes.get(&day).copied().unwrap_or(0);
        balance += change;
        let point = || BalancePoint {
            date: day.to_string(),
            balance,
            forecast,
        };
        if change != 0 || day == from || day == to {
            w.points.push(point());
        }
        if w.lowest.as_ref().is_none_or(|l| balance < l.balance) {
            w.lowest = Some(point());
        }
        if overdraft.is_some_and(|limit| balance < limit) {
            w.days_below += 1;
        }
        let Some(next) = day.checked_add_days(Days::new(1)) else {
            break;
        };
        day = next;
    }
    (w, balance)
}

pub(crate) fn balance_history(
    conn: &Connection,
    q: &BalanceQuery,
    today: NaiveDate,
) -> Result<BalanceHistory> {
    // Comptes concernés, solde initial et découvert.
    let (accounts, initial, overdraft): (Vec<Id>, i64, Option<i64>) = match q.account {
        Some(id) => {
            let row: Option<(i64, Option<i64>)> = conn
                .query_row(
                    "SELECT initial_balance, overdraft_limit FROM accounts WHERE id = ?1",
                    [id],
                    |r| Ok((r.get(0)?, r.get(1)?)),
                )
                .optional()?;
            let Some((initial, limit)) = row else {
                return Err(DbError::Invalid("compte introuvable".into()));
            };
            (
                vec![id],
                initial,
                limit.filter(|l| *l != 0).map(|l| -l.abs()),
            )
        }
        None => {
            let mut stmt = conn.prepare(
                "SELECT id, initial_balance FROM accounts
                 WHERE closed = 0 AND exclude_reports = 0",
            )?;
            let rows: Vec<(Id, i64)> = stmt
                .query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?
                .collect::<std::result::Result<_, _>>()?;
            let initial = rows.iter().map(|(_, b)| b).sum();
            (rows.into_iter().map(|(id, _)| id).collect(), initial, None)
        }
    };

    let mut changes: BTreeMap<NaiveDate, i64> = BTreeMap::new();
    let mut first: Option<NaiveDate> = None;
    for e in read::entries(conn, q.account)?
        .iter()
        .filter(|e| e.counts())
    {
        first = Some(first.map_or(e.date, |f| f.min(e.date)));
        add(&mut changes, e.date, e.amount.cents());
    }

    // Le passé s'arrête à la dernière opération saisie : au-delà, le compte
    // n'est pas encore à jour et la courbe serait une ligne plate trompeuse.
    let last = changes.range(..=today).next_back().map(|(d, _)| *d);
    let real_end = [q.to, Some(today), last]
        .into_iter()
        .flatten()
        .min()
        .unwrap_or(today);
    let from = q.from.or(first).unwrap_or(real_end);
    let before: i64 = initial + changes.range(..from).map(|(_, a)| a).sum::<i64>();

    let mut history = BalanceHistory {
        points: Vec::new(),
        overdraft,
        lowest: None,
        days_below: 0,
        forecast_lowest: None,
        forecast_days_below: 0,
        today: today.to_string(),
    };

    let mut balance = before;
    if from <= real_end {
        let (w, end) = walk(&changes, from, real_end, before, overdraft, false);
        history.points = w.points;
        history.lowest = w.lowest;
        history.days_below = w.days_below;
        balance = end;
    }

    // Prévision : opérations déjà saisies après aujourd'hui, et échéances.
    let months = q.forecast_months.min(FORECAST_MONTHS_MAX);
    let reaches_today = q.to.is_none_or(|t| t >= today) && from <= today;
    if months > 0 && reaches_today {
        let horizon = today
            .checked_add_months(Months::new(months))
            .unwrap_or(today);
        let Some(tomorrow) = today.checked_add_days(Days::new(1)) else {
            return Ok(history);
        };
        let mut future: BTreeMap<NaiveDate, i64> = changes
            .range(tomorrow..=horizon)
            .map(|(d, a)| (*d, *a))
            .collect();
        for (account, date, amount) in schedules::forecast(conn, horizon)? {
            if accounts.contains(&account) {
                // Une échéance en retard est prévue pour demain.
                add(&mut future, date.max(tomorrow), amount);
            }
        }
        let (w, _) = walk(&future, tomorrow, horizon, balance, overdraft, true);
        history.points.extend(w.points);
        history.forecast_lowest = w.lowest;
        history.forecast_days_below = w.days_below;
    }
    Ok(history)
}
