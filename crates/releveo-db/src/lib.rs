//! Stockage SQLite de Releveo.
//!
//! La base est un simple fichier. Les migrations sont versionnées dans
//! `migrations/` et appliquées automatiquement à l'ouverture : la version du
//! schéma est stockée dans `PRAGMA user_version`.

mod read;
mod write;

use std::path::{Path, PathBuf};
use std::sync::LazyLock;

use chrono::NaiveDate;
use releveo_core::model::{Id, YearMonth};
use rusqlite::Connection;
use rusqlite_migration::{M, Migrations};

pub use read::{
    AVERAGE_MONTHS, AccountSummary, CategoryOption, CategorySpendingRow, MonthDetail,
    MonthStateDto, MonthSummary, PayeeOption, Reconciliation, TransactionRow, WalletStats,
};
pub use write::{
    EditTransaction, NewAccount, NewCategory, NewCurrency, NewPayee, NewRule, NewSplit,
    NewTemplate, NewTransaction, Writer,
};

/// Liste ordonnée des migrations. Ne jamais modifier une migration publiée :
/// toujours en ajouter une nouvelle à la fin.
static MIGRATIONS: LazyLock<Migrations<'static>> = LazyLock::new(|| {
    Migrations::new(vec![
        M::up(include_str!("../migrations/0001_init.sql")),
        M::up(include_str!("../migrations/0002_schema.sql")),
    ])
});

#[derive(Debug, thiserror::Error)]
pub enum DbError {
    #[error("impossible de créer le dossier de la base « {path} » : {source}")]
    CreateDir {
        path: PathBuf,
        source: std::io::Error,
    },
    #[error("erreur SQLite : {0}")]
    Sqlite(#[from] rusqlite::Error),
    #[error("échec de la migration du schéma : {0}")]
    Migration(#[from] rusqlite_migration::Error),
    #[error("{0}")]
    Invalid(String),
}

pub type Result<T> = std::result::Result<T, DbError>;

/// Connexion à la base d'un portefeuille.
pub struct Database {
    conn: Connection,
    path: Option<PathBuf>,
}

impl Database {
    /// Ouvre (ou crée) la base au chemin donné et applique les migrations.
    pub fn open(path: impl AsRef<Path>) -> Result<Self> {
        let path = path.as_ref();
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir).map_err(|source| DbError::CreateDir {
                path: dir.to_path_buf(),
                source,
            })?;
        }
        let conn = Connection::open(path)?;
        Self::init(conn, Some(path.to_path_buf()))
    }

    /// Base en mémoire, pour les tests.
    pub fn open_in_memory() -> Result<Self> {
        Self::init(Connection::open_in_memory()?, None)
    }

    fn init(mut conn: Connection, path: Option<PathBuf>) -> Result<Self> {
        conn.pragma_update(None, "foreign_keys", "ON")?;
        // WAL : écritures plus sûres en cas de coupure, lectures non bloquées.
        if path.is_some() {
            conn.pragma_update(None, "journal_mode", "WAL")?;
        }
        MIGRATIONS.to_latest(&mut conn)?;
        Ok(Database { conn, path })
    }

    /// Chemin du fichier, `None` pour une base en mémoire.
    pub fn path(&self) -> Option<&Path> {
        self.path.as_deref()
    }

    /// Version actuelle du schéma (nombre de migrations appliquées).
    pub fn schema_version(&self) -> Result<u32> {
        Ok(self
            .conn
            .pragma_query_value(None, "user_version", |row| row.get(0))?)
    }

    /// Date de création de la base (ISO 8601, UTC).
    pub fn created_at(&self) -> Result<String> {
        Ok(self.conn.query_row(
            "SELECT value FROM meta WHERE key = 'created_at'",
            [],
            |row| row.get(0),
        )?)
    }

    /// Exécute des écritures dans une seule transaction : si `f` échoue, rien
    /// n'est écrit.
    pub fn write<T>(&mut self, f: impl FnOnce(&Writer<'_>) -> Result<T>) -> Result<T> {
        let tx = self.conn.transaction()?;
        let value = f(&Writer { tx: &tx })?;
        tx.commit()?;
        Ok(value)
    }

    /// Copie complète et cohérente de la base dans un nouveau fichier
    /// (`VACUUM INTO`), même pendant que l'app l'utilise.
    pub fn backup_to(&self, path: impl AsRef<Path>) -> Result<()> {
        let path = path.as_ref();
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir).map_err(|source| DbError::CreateDir {
                path: dir.to_path_buf(),
                source,
            })?;
        }
        if path.exists() {
            return Err(DbError::Invalid(format!(
                "la sauvegarde « {} » existe déjà",
                path.display()
            )));
        }
        self.conn
            .execute("VACUUM INTO ?1", [path.to_string_lossy().as_ref()])?;
        Ok(())
    }

    /// Vide le portefeuille (toutes les données, pas le schéma). À appeler
    /// après une sauvegarde : c'est irréversible.
    pub fn clear_wallet(&mut self) -> Result<()> {
        self.write(|w| {
            // Ordre compatible avec les clés étrangères.
            for table in [
                "transaction_tags",
                "template_tags",
                "assignment_rule_tags",
                "splits",
                "template_splits",
                "budgets",
                "statements",
                "transactions",
                "templates",
                "assignment_rules",
                "payees",
                "tags",
                "categories",
                "accounts",
                "currencies",
            ] {
                w.tx.execute(&format!("DELETE FROM {table}"), [])?;
            }
            w.tx.execute("DELETE FROM meta WHERE key NOT IN ('created_at')", [])?;
            Ok(())
        })
    }

    /// Vrai si le portefeuille ne contient encore aucun compte.
    pub fn is_empty(&self) -> Result<bool> {
        read::is_empty(&self.conn)
    }

    pub fn stats(&self) -> Result<WalletStats> {
        read::stats(&self.conn)
    }

    /// Les comptes et leurs 4 soldes à la date `today`.
    pub fn accounts(&self, today: NaiveDate) -> Result<Vec<AccountSummary>> {
        read::accounts(&self.conn, today)
    }

    /// Les mois qui contiennent des opérations, d'un compte ou de tous les
    /// comptes suivis (non clôturés, non exclus des rapports).
    pub fn months(&self, account: Option<Id>) -> Result<Vec<MonthSummary>> {
        read::months(&self.conn, account)
    }

    pub fn month_detail(&self, month: YearMonth, account: Option<Id>) -> Result<MonthDetail> {
        read::month_detail(&self.conn, month, account)
    }

    /// Tous les tiers, les plus utilisés d'abord.
    pub fn payee_options(&self) -> Result<Vec<PayeeOption>> {
        read::payee_options(&self.conn)
    }

    /// Toutes les catégories, triées par nom complet.
    pub fn category_options(&self) -> Result<Vec<CategoryOption>> {
        read::category_options(&self.conn)
    }

    /// Rapproche un mois d'un compte avec le solde de fin du relevé bancaire.
    /// Refusé s'il reste un écart entre ce solde et le solde pointé.
    pub fn reconcile_month(
        &mut self,
        account_id: Id,
        month: YearMonth,
        closing: releveo_core::Money,
    ) -> Result<usize> {
        let entries = read::entries(&self.conn, Some(account_id))?;
        let cleared = read::cleared_balance_at(&self.conn, account_id, month, &entries)?;
        let gap = closing.cents() - cleared;
        if gap != 0 {
            let amount = releveo_core::Money::from_cents(gap.abs())
                .to_string()
                .replace('.', ",");
            return Err(DbError::Invalid(format!(
                "écart de {amount} € entre le relevé et le solde pointé : rapprochement impossible"
            )));
        }
        self.write(|w| w.reconcile(account_id, month, closing))
    }
}

#[cfg(test)]
mod tests;
