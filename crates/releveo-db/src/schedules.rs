//! Échéances : les modèles d'opération qui reviennent (loyer, abonnements,
//! salaire). Celles dont la date est arrivée sont insérées dans le registre,
//! « à pointer » ; le relevé de la banque viendra ensuite s'y relier.

use chrono::NaiveDate;
use releveo_core::Money;
use releveo_core::model::{Id, Payment, RecurrenceUnit, Status, WeekendRule, YearMonth};
use releveo_core::schedule::Recurrence;
use rusqlite::{Connection, OptionalExtension, params};
use serde::Serialize;
use specta::Type;

use crate::write::{NewSplit, NewTransaction, Writer};
use crate::{DbError, Result};

fn invalid<T>(message: impl Into<String>) -> Result<T> {
    Err(DbError::Invalid(message.into()))
}

/// Nombre maximal d'opérations insérées d'un coup pour une échéance (une
/// échéance quotidienne oubliée pendant des années ne remplit pas le registre).
pub const MAX_CATCH_UP: usize = 400;

/// Jours regardés pour « à venir ».
pub const UPCOMING_DAYS: u64 = 30;

/// Une échéance dans la page Échéances.
#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct ScheduleRow {
    #[specta(type = specta_typescript::Number)]
    pub id: Id,
    #[specta(type = Option<specta_typescript::Number>)]
    pub account_id: Option<Id>,
    pub account_name: Option<String>,
    /// Virement vers ce compte.
    pub transfer_account_name: Option<String>,
    #[specta(type = specta_typescript::Number)]
    pub amount: i64,
    pub payee: Option<String>,
    #[specta(type = Option<specta_typescript::Number>)]
    pub category_id: Option<Id>,
    pub category: Option<String>,
    pub memo: Option<String>,
    pub payment: String,
    pub every: u32,
    /// `day`, `week`, `month` ou `year`.
    pub unit: String,
    pub ordinal: Option<i8>,
    pub weekday: Option<u8>,
    /// `possible`, `before` ou `after`.
    pub weekend: String,
    /// Date prévue (avant report du week-end).
    pub next_date: Option<String>,
    /// Date à laquelle l'opération sera insérée.
    pub next_effective: Option<String>,
    /// Insertions restantes ; `None` : sans limite.
    pub remaining: Option<u32>,
    pub split_count: u32,
    /// Nombre de fois qu'elle tombe dans les 30 prochains jours.
    pub upcoming_count: u32,
}

/// Saisie d'une échéance.
#[derive(Debug, Clone)]
pub struct ScheduleEdit {
    pub account_id: Id,
    pub amount: Money,
    /// Nom du tiers : retrouvé, ou créé s'il n'existe pas.
    pub payee: Option<String>,
    pub category_id: Option<Id>,
    pub memo: Option<String>,
    pub payment: Payment,
    /// Première date prévue.
    pub next_date: NaiveDate,
    pub every: u32,
    pub unit: RecurrenceUnit,
    pub ordinal: Option<i8>,
    pub weekday: Option<u8>,
    pub weekend: WeekendRule,
    pub remaining: Option<u32>,
}

impl ScheduleEdit {
    fn recurrence(&self) -> Recurrence {
        Recurrence {
            every: self.every,
            unit: self.unit,
            ordinal: self.ordinal,
            weekday: self.weekday,
            weekend: self.weekend,
        }
    }

    fn check(&self) -> Result<()> {
        if self.amount == Money::ZERO {
            return invalid("indique le montant de l'échéance");
        }
        if !(1..=366).contains(&self.every) {
            return invalid("la fréquence doit être comprise entre 1 et 366");
        }
        match (self.ordinal, self.weekday) {
            (None, None) => {}
            (Some(o), Some(w))
                if self.unit == RecurrenceUnit::Month
                    && matches!(o, -1 | 1..=4)
                    && (1..=7).contains(&w) => {}
            _ => return invalid("« le 2e mardi du mois » ne vaut que pour une échéance mensuelle"),
        }
        if self.remaining == Some(0) {
            return invalid("le nombre de fois doit être d'au moins 1");
        }
        Ok(())
    }
}

/// Une échéance telle qu'on l'insère.
struct Template {
    id: Id,
    account_id: Id,
    transfer_account_id: Option<Id>,
    amount: Money,
    status: Status,
    payment: Payment,
    payee_id: Option<Id>,
    category_id: Option<Id>,
    memo: Option<String>,
    next_date: NaiveDate,
    remaining: Option<u32>,
    recurrence: Recurrence,
}

const TEMPLATE_COLUMNS: &str = "id, account_id, transfer_account_id, amount, status, payment,
     payee_id, category_id, memo, next_date, remaining, every, unit, ordinal, weekday, weekend";

fn template_of(r: &rusqlite::Row<'_>) -> rusqlite::Result<Option<Template>> {
    let account_id: Option<Id> = r.get(1)?;
    let next: Option<String> = r.get(9)?;
    let (Some(account_id), Some(next_date)) = (account_id, next.and_then(|d| d.parse().ok()))
    else {
        return Ok(None);
    };
    let text = |i: usize| -> rusqlite::Result<String> { r.get(i) };
    Ok(Some(Template {
        id: r.get(0)?,
        account_id,
        transfer_account_id: r.get(2)?,
        amount: Money::from_cents(r.get(3)?),
        status: text(4)?.parse().unwrap_or(Status::None),
        payment: text(5)?.parse().unwrap_or(Payment::None),
        payee_id: r.get(6)?,
        category_id: r.get(7)?,
        memo: r.get(8)?,
        next_date,
        remaining: r.get(10)?,
        recurrence: Recurrence {
            every: r.get(11)?,
            unit: text(12)?.parse().unwrap_or(RecurrenceUnit::Month),
            ordinal: r.get(13)?,
            weekday: r.get(14)?,
            weekend: text(15)?.parse().unwrap_or(WeekendRule::Possible),
        },
    }))
}

fn scheduled_templates(conn: &Connection, only: Option<Id>) -> Result<Vec<Template>> {
    let mut stmt = conn.prepare(&format!(
        "SELECT {TEMPLATE_COLUMNS} FROM templates
         WHERE scheduled = 1 AND (?1 IS NULL OR id = ?1) ORDER BY next_date, id"
    ))?;
    let rows = stmt.query_map([only], template_of)?;
    let mut out = Vec::new();
    for t in rows {
        out.extend(t?);
    }
    Ok(out)
}

pub(crate) fn schedules(conn: &Connection, today: NaiveDate) -> Result<Vec<ScheduleRow>> {
    let mut stmt = conn.prepare(
        "SELECT t.id, t.account_id, a.name, ta.name, t.amount, p.name, t.category_id,
                CASE WHEN pc.id IS NULL THEN c.name ELSE pc.name || ':' || c.name END,
                t.memo, t.payment, t.every, t.unit, t.ordinal, t.weekday, t.weekend,
                t.next_date, t.remaining,
                (SELECT COUNT(*) FROM template_splits s WHERE s.template_id = t.id)
         FROM templates t
         LEFT JOIN accounts a ON a.id = t.account_id
         LEFT JOIN accounts ta ON ta.id = t.transfer_account_id
         LEFT JOIN payees p ON p.id = t.payee_id
         LEFT JOIN categories c ON c.id = t.category_id
         LEFT JOIN categories pc ON pc.id = c.parent_id
         WHERE t.scheduled = 1
         ORDER BY t.next_date IS NULL, t.next_date, t.id",
    )?;
    let rows = stmt.query_map([], |r| {
        Ok(ScheduleRow {
            id: r.get(0)?,
            account_id: r.get(1)?,
            account_name: r.get(2)?,
            transfer_account_name: r.get(3)?,
            amount: r.get(4)?,
            payee: r.get(5)?,
            category_id: r.get(6)?,
            category: r.get(7)?,
            memo: r.get(8)?,
            payment: r.get(9)?,
            every: r.get(10)?,
            unit: r.get(11)?,
            ordinal: r.get(12)?,
            weekday: r.get(13)?,
            weekend: r.get(14)?,
            next_date: r.get(15)?,
            next_effective: None,
            remaining: r.get(16)?,
            split_count: r.get(17)?,
            upcoming_count: 0,
        })
    })?;
    let horizon = today
        .checked_add_days(chrono::Days::new(UPCOMING_DAYS))
        .unwrap_or(today);
    let mut out = Vec::new();
    for row in rows {
        let mut row = row?;
        let recurrence = Recurrence {
            every: row.every,
            unit: row.unit.parse().unwrap_or(RecurrenceUnit::Month),
            ordinal: row.ordinal,
            weekday: row.weekday,
            weekend: row.weekend.parse().unwrap_or(WeekendRule::Possible),
        };
        if let Some(next) = row.next_date.as_deref().and_then(|d| d.parse().ok()) {
            row.next_effective = Some(recurrence.effective(next).to_string());
            let due = recurrence.due(next, horizon, row.remaining, 400);
            row.upcoming_count = u32::try_from(due.len()).unwrap_or(u32::MAX);
        }
        out.push(row);
    }
    Ok(out)
}

/// Les montants que les échéances vont ajouter aux comptes jusqu'à `until`
/// (dates effectives) : `(compte, date, centimes)`. Un virement compte des
/// deux côtés. Les échéances annulées ou « rappel » ne comptent pas.
pub(crate) fn forecast(conn: &Connection, until: NaiveDate) -> Result<Vec<(Id, NaiveDate, i64)>> {
    let mut out = Vec::new();
    for t in scheduled_templates(conn, None)? {
        if !t.status.counts() {
            continue;
        }
        for date in t
            .recurrence
            .due(t.next_date, until, t.remaining, MAX_CATCH_UP)
        {
            let date = t.recurrence.effective(date);
            out.push((t.account_id, date, t.amount.cents()));
            if let Some(other) = t.transfer_account_id {
                out.push((other, date, -t.amount.cents()));
            }
        }
    }
    Ok(out)
}

/// Échéance attendue sur un compte : même montant, date effective proche.
pub(crate) struct Expected {
    pub id: Id,
    pub date: NaiveDate,
    pub label: String,
}

/// Échéances non encore insérées de ce compte, avec leur prochaine date
/// effective (pour l'import d'un relevé).
pub(crate) fn expected(conn: &Connection, account: Id) -> Result<Vec<(Expected, Money)>> {
    let mut out = Vec::new();
    for t in scheduled_templates(conn, None)? {
        if t.account_id != account {
            continue;
        }
        let label: Option<String> = conn
            .query_row(
                "SELECT COALESCE(p.name, t.memo) FROM templates t
                 LEFT JOIN payees p ON p.id = t.payee_id WHERE t.id = ?1",
                [t.id],
                |r| r.get(0),
            )
            .optional()?
            .flatten();
        out.push((
            Expected {
                id: t.id,
                date: t.recurrence.effective(t.next_date),
                label: label.unwrap_or_else(|| "Échéance".into()),
            },
            t.amount,
        ));
    }
    Ok(out)
}

/// Opérations insérées par les échéances.
#[derive(Debug, Clone, Default, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct InsertedSchedules {
    pub count: u32,
    /// Libellés des échéances concernées (tiers ou description).
    pub labels: Vec<String>,
}

impl Writer<'_> {
    fn check_open_account(&self, id: Id) -> Result<()> {
        let closed: Option<bool> = self
            .tx
            .query_row("SELECT closed FROM accounts WHERE id = ?1", [id], |r| {
                r.get(0)
            })
            .optional()?;
        match closed {
            None => invalid("ce compte n'existe plus"),
            Some(true) => invalid("ce compte est clôturé"),
            Some(false) => Ok(()),
        }
    }

    fn schedule_values(&self, e: &ScheduleEdit) -> Result<(Option<Id>, NaiveDate)> {
        e.check()?;
        self.check_open_account(e.account_id)?;
        let payee_id = match e.payee.as_deref().map(str::trim) {
            Some(name) if !name.is_empty() => Some(self.payee_by_name(name)?),
            _ => None,
        };
        Ok((payee_id, e.recurrence().first_from(e.next_date)))
    }

    /// Crée une échéance. Renvoie son identifiant.
    pub fn create_schedule(&self, e: &ScheduleEdit) -> Result<Id> {
        let (payee_id, next) = self.schedule_values(e)?;
        self.tx.execute(
            "INSERT INTO templates (account_id, amount, payment, payee_id, category_id, memo,
                                    scheduled, next_date, every, unit, ordinal, weekday, weekend,
                                    remaining)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, 1, ?7, ?8, ?9, ?10, ?11, ?12, ?13)",
            params![
                e.account_id,
                e.amount.cents(),
                e.payment.as_str(),
                payee_id,
                e.category_id,
                e.memo.as_deref().map(str::trim).filter(|m| !m.is_empty()),
                next.to_string(),
                e.every,
                e.unit.as_str(),
                e.ordinal,
                e.weekday,
                e.weekend.as_str(),
                e.remaining,
            ],
        )?;
        Ok(self.tx.last_insert_rowid())
    }

    /// Modifie une échéance. Une échéance ventilée garde ses lignes : son
    /// montant total ne peut pas changer ici.
    pub fn update_schedule(&self, id: Id, e: &ScheduleEdit) -> Result<()> {
        let (payee_id, next) = self.schedule_values(e)?;
        let current: Option<(i64, i64)> = self
            .tx
            .query_row(
                "SELECT amount, (SELECT COUNT(*) FROM template_splits WHERE template_id = ?1)
                 FROM templates WHERE id = ?1 AND scheduled = 1",
                [id],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .optional()?;
        let Some((amount, splits)) = current else {
            return invalid("cette échéance n'existe plus");
        };
        if splits > 0 && amount != e.amount.cents() {
            return invalid("cette échéance est ventilée : son montant ne se change pas ici");
        }
        self.tx.execute(
            "UPDATE templates SET account_id = ?2, amount = ?3, payment = ?4, payee_id = ?5,
                 category_id = CASE WHEN ?14 > 0 THEN NULL ELSE ?6 END, memo = ?7,
                 next_date = ?8, every = ?9, unit = ?10, ordinal = ?11, weekday = ?12,
                 weekend = ?13, remaining = ?15
             WHERE id = ?1",
            params![
                id,
                e.account_id,
                e.amount.cents(),
                e.payment.as_str(),
                payee_id,
                e.category_id,
                e.memo.as_deref().map(str::trim).filter(|m| !m.is_empty()),
                next.to_string(),
                e.every,
                e.unit.as_str(),
                e.ordinal,
                e.weekday,
                e.weekend.as_str(),
                splits,
                e.remaining,
            ],
        )?;
        Ok(())
    }

    pub fn delete_schedule(&self, id: Id) -> Result<()> {
        self.tx.execute(
            "DELETE FROM templates WHERE id = ?1 AND scheduled = 1",
            [id],
        )?;
        Ok(())
    }

    /// Passe à la date suivante d'une échéance, après `count` occurrences
    /// (insérées, reconnues dans un relevé, ou passées). La dernière autorisée
    /// arrête l'échéance.
    fn advance(&self, t: &Template, last: NaiveDate, count: u32) -> Result<()> {
        let remaining = t.remaining.map(|r| r.saturating_sub(count));
        if remaining == Some(0) {
            self.tx.execute(
                "UPDATE templates SET scheduled = 0, next_date = NULL, remaining = 0 WHERE id = ?1",
                [t.id],
            )?;
        } else {
            self.tx.execute(
                "UPDATE templates SET next_date = ?2, remaining = ?3 WHERE id = ?1",
                params![t.id, t.recurrence.next(last).to_string(), remaining],
            )?;
        }
        Ok(())
    }

    /// Ne pas insérer la prochaine occurrence (« pas ce mois-ci »).
    pub fn skip_schedule(&self, id: Id) -> Result<()> {
        let Some(t) = scheduled_templates(self.tx, Some(id))?.pop() else {
            return invalid("cette échéance n'a pas de prochaine date");
        };
        self.advance(&t, t.next_date, 1)
    }

    /// L'échéance attendue `id` est arrivée par un relevé : on passe à la
    /// suivante sans rien insérer.
    pub(crate) fn consume_schedule(&self, id: Id) -> Result<()> {
        self.skip_schedule(id)
    }

    fn insert_occurrence(&self, t: &Template, date: NaiveDate) -> Result<()> {
        let splits = {
            let mut stmt = self.tx.prepare(
                "SELECT category_id, amount, memo FROM template_splits
                 WHERE template_id = ?1 ORDER BY position",
            )?;
            stmt.query_map([t.id], |r| {
                Ok(NewSplit {
                    category_id: r.get(0)?,
                    amount: Money::from_cents(r.get(1)?),
                    memo: r.get(2)?,
                })
            })?
            .collect::<std::result::Result<Vec<_>, _>>()?
        };
        let tag_ids = {
            let mut stmt = self
                .tx
                .prepare("SELECT tag_id FROM template_tags WHERE template_id = ?1")?;
            stmt.query_map([t.id], |r| r.get::<_, Id>(0))?
                .collect::<std::result::Result<Vec<_>, _>>()?
        };
        // Une échéance n'est jamais insérée déjà pointée : la banque doit la confirmer.
        let status = match t.status {
            Status::Remind => Status::Remind,
            _ => Status::None,
        };
        let new = |account_id, amount: Money, splits: Vec<NewSplit>| NewTransaction {
            account_id,
            date,
            amount,
            status,
            pending: false,
            payment: t.payment,
            number: None,
            payee_id: t.payee_id,
            category_id: if splits.is_empty() {
                t.category_id
            } else {
                None
            },
            memo: t.memo.clone(),
            raw_label: None,
            flag: None,
            bank_ref: None,
            external_id: None,
            splits,
            tag_ids: tag_ids.clone(),
        };
        let id = self.insert_transaction(&new(t.account_id, t.amount, splits))?;
        self.refresh_statement(t.account_id, YearMonth::of(date))?;
        if let Some(other) = t.transfer_account_id {
            let pair = self.insert_transaction(&new(
                other,
                Money::from_cents(-t.amount.cents()),
                Vec::new(),
            ))?;
            self.link_transfer(id, pair)?;
            self.refresh_statement(other, YearMonth::of(date))?;
        }
        Ok(())
    }

    /// Insère les occurrences arrivées à échéance (date effective jusqu'à
    /// `today` incluse) et avance chaque échéance.
    pub fn insert_due_schedules(&self, today: NaiveDate) -> Result<InsertedSchedules> {
        let mut out = InsertedSchedules::default();
        for t in scheduled_templates(self.tx, None)? {
            let dates = t
                .recurrence
                .due(t.next_date, today, t.remaining, MAX_CATCH_UP);
            let Some(&last) = dates.last() else { continue };
            for &date in &dates {
                self.insert_occurrence(&t, t.recurrence.effective(date))?;
            }
            let n = u32::try_from(dates.len()).unwrap_or(u32::MAX);
            self.advance(&t, last, n)?;
            out.count += n;
            let label: Option<String> = self.tx.query_row(
                "SELECT COALESCE(p.name, t.memo) FROM templates t
                 LEFT JOIN payees p ON p.id = t.payee_id WHERE t.id = ?1",
                [t.id],
                |r| r.get(0),
            )?;
            out.labels.push(label.unwrap_or_else(|| "Échéance".into()));
        }
        Ok(out)
    }

    /// Insère tout de suite la prochaine occurrence (à sa date), sans attendre.
    pub fn insert_schedule_now(&self, id: Id) -> Result<()> {
        let Some(t) = scheduled_templates(self.tx, Some(id))?.pop() else {
            return invalid("cette échéance n'a pas de prochaine date");
        };
        self.check_open_account(t.account_id)?;
        self.insert_occurrence(&t, t.recurrence.effective(t.next_date))?;
        self.advance(&t, t.next_date, 1)
    }
}
