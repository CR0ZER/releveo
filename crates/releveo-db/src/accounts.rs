//! Gestion des comptes : créer, modifier, clôturer, réordonner, supprimer.

use releveo_core::Money;
use releveo_core::model::{AccountKind, Id};
use rusqlite::{Connection, OptionalExtension, params};
use serde::Serialize;
use specta::Type;

use crate::write::{NewAccount, NewCurrency, Writer};
use crate::{DbError, Result};

fn invalid<T>(message: impl Into<String>) -> Result<T> {
    Err(DbError::Invalid(message.into()))
}

/// Un compte dans l'écran de gestion : tout ce qui se modifie.
#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct AccountAdmin {
    #[specta(type = specta_typescript::Number)]
    pub id: Id,
    pub name: String,
    pub kind: String,
    pub group_name: Option<String>,
    pub institution: Option<String>,
    pub number: Option<String>,
    pub currency: String,
    #[specta(type = specta_typescript::Number)]
    pub initial_balance: i64,
    #[specta(type = Option<specta_typescript::Number>)]
    pub overdraft_limit: Option<i64>,
    pub closed: bool,
    /// Exclu des relevés « Tous les comptes » et des analyses.
    pub exclude_reports: bool,
    pub notes: Option<String>,
    #[specta(type = specta_typescript::Number)]
    pub position: i64,
    /// Opérations et modèles du compte : s'il y en a, on le clôture au lieu
    /// de le supprimer.
    pub usage: u32,
}

/// Saisie d'un compte (création ou modification).
#[derive(Debug, Clone)]
pub struct AccountEdit {
    pub name: String,
    pub kind: AccountKind,
    pub group_name: Option<String>,
    pub institution: Option<String>,
    pub number: Option<String>,
    pub initial_balance: Money,
    pub overdraft_limit: Option<Money>,
    pub exclude_reports: bool,
    pub notes: Option<String>,
}

pub(crate) fn accounts_admin(conn: &Connection) -> Result<Vec<AccountAdmin>> {
    let mut stmt = conn.prepare(
        "SELECT a.id, a.name, a.kind, a.group_name, a.institution, a.number, c.iso_code,
                a.initial_balance, a.overdraft_limit, a.closed, a.exclude_reports, a.notes,
                a.position,
                (SELECT COUNT(*) FROM transactions t WHERE t.account_id = a.id)
                  + (SELECT COUNT(*) FROM templates m WHERE m.account_id = a.id)
         FROM accounts a JOIN currencies c ON c.id = a.currency_id
         ORDER BY a.closed, a.position, a.name",
    )?;
    let rows = stmt.query_map([], |r| {
        Ok(AccountAdmin {
            id: r.get(0)?,
            name: r.get(1)?,
            kind: r.get(2)?,
            group_name: r.get(3)?,
            institution: r.get(4)?,
            number: r.get(5)?,
            currency: r.get(6)?,
            initial_balance: r.get(7)?,
            overdraft_limit: r.get(8)?,
            closed: r.get(9)?,
            exclude_reports: r.get(10)?,
            notes: r.get(11)?,
            position: r.get(12)?,
            usage: r.get(13)?,
        })
    })?;
    Ok(rows.collect::<std::result::Result<_, _>>()?)
}

impl Writer<'_> {
    fn check_account_name(&self, name: &str, except: Option<Id>) -> Result<String> {
        let name = name.trim();
        if name.is_empty() {
            return invalid("le nom du compte ne peut pas être vide");
        }
        let taken: Option<Id> = self
            .tx
            .query_row(
                "SELECT id FROM accounts WHERE name = ?1 COLLATE NOCASE AND id IS NOT ?2",
                params![name, except],
                |r| r.get(0),
            )
            .optional()?;
        if taken.is_some() {
            return invalid(format!("un compte « {name} » existe déjà"));
        }
        Ok(name.to_owned())
    }

    fn account_exists(&self, id: Id) -> Result<()> {
        let found: Option<Id> = self
            .tx
            .query_row("SELECT id FROM accounts WHERE id = ?1", [id], |r| r.get(0))
            .optional()?;
        match found {
            Some(_) => Ok(()),
            None => invalid("ce compte n'existe plus"),
        }
    }

    /// Devise de base du portefeuille ; l'euro si le portefeuille est vide.
    fn base_currency(&self) -> Result<Id> {
        let base: Option<Id> = self
            .tx
            .query_row(
                "SELECT id FROM currencies ORDER BY is_base DESC, id LIMIT 1",
                [],
                |r| r.get(0),
            )
            .optional()?;
        match base {
            Some(id) => Ok(id),
            None => self.insert_currency(&NewCurrency {
                iso_code: "EUR".into(),
                name: "Euro".into(),
                symbol: "€".into(),
                symbol_prefix: false,
                decimal_char: ",".into(),
                group_char: "\u{202f}".into(),
                frac_digits: 2,
                rate: 1.0,
                rate_updated_on: None,
                is_base: true,
                external_id: None,
            }),
        }
    }

    /// Crée un compte, placé après les autres, dans la devise de base.
    pub fn create_account(&self, e: &AccountEdit) -> Result<Id> {
        let name = self.check_account_name(&e.name, None)?;
        let currency_id = self.base_currency()?;
        let position: i64 = self.tx.query_row(
            "SELECT COALESCE(MAX(position), 0) + 1 FROM accounts",
            [],
            |r| r.get(0),
        )?;
        self.insert_account(&NewAccount {
            name,
            kind: e.kind,
            group_name: e.group_name.clone(),
            institution: e.institution.clone(),
            number: e.number.clone(),
            currency_id,
            initial_balance: e.initial_balance,
            overdraft_limit: e.overdraft_limit,
            max_balance: None,
            closed: false,
            exclude_summary: false,
            exclude_budget: false,
            exclude_reports: e.exclude_reports,
            last_reconciled_on: None,
            website: None,
            notes: e.notes.clone(),
            position,
            external_id: None,
        })
    }

    pub fn update_account(&self, id: Id, e: &AccountEdit) -> Result<()> {
        self.account_exists(id)?;
        let name = self.check_account_name(&e.name, Some(id))?;
        self.tx.execute(
            "UPDATE accounts SET name = ?2, kind = ?3, group_name = ?4, institution = ?5,
                                 number = ?6, initial_balance = ?7, overdraft_limit = ?8,
                                 exclude_reports = ?9, notes = ?10
             WHERE id = ?1",
            params![
                id,
                name,
                e.kind.as_str(),
                e.group_name,
                e.institution,
                e.number,
                e.initial_balance.cents(),
                e.overdraft_limit.map(Money::cents),
                e.exclude_reports,
                e.notes
            ],
        )?;
        Ok(())
    }

    /// Clôture ou rouvre un compte. Un compte clôturé garde son historique
    /// mais disparaît des relevés.
    pub fn set_account_closed(&self, id: Id, closed: bool) -> Result<()> {
        self.account_exists(id)?;
        self.tx.execute(
            "UPDATE accounts SET closed = ?2 WHERE id = ?1",
            params![id, closed],
        )?;
        Ok(())
    }

    /// Range les comptes dans l'ordre donné (tous les comptes, une fois chacun).
    pub fn reorder_accounts(&self, ids: &[Id]) -> Result<()> {
        let count: i64 = self
            .tx
            .query_row("SELECT COUNT(*) FROM accounts", [], |r| r.get(0))?;
        let mut unique = ids.to_vec();
        unique.sort_unstable();
        unique.dedup();
        if unique.len() != ids.len() || i64::try_from(ids.len()) != Ok(count) {
            return invalid("l'ordre doit contenir chaque compte une fois");
        }
        for (i, id) in ids.iter().enumerate() {
            self.account_exists(*id)?;
            self.tx.execute(
                "UPDATE accounts SET position = ?2 WHERE id = ?1",
                params![id, i as i64 + 1],
            )?;
        }
        Ok(())
    }

    /// Supprime un compte sans opération ni modèle. Sinon : le clôturer.
    pub fn delete_account(&self, id: Id) -> Result<()> {
        self.account_exists(id)?;
        let used: u32 = self.tx.query_row(
            "SELECT (SELECT COUNT(*) FROM transactions WHERE account_id = ?1)
                  + (SELECT COUNT(*) FROM templates WHERE account_id = ?1)",
            [id],
            |r| r.get(0),
        )?;
        if used > 0 {
            return invalid(
                "ce compte a des opérations : clôture-le plutôt, son historique sera conservé",
            );
        }
        self.tx
            .execute("DELETE FROM accounts WHERE id = ?1", [id])?;
        Ok(())
    }
}
