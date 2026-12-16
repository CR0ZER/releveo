//! Stockage SQLite de Releveo.
//!
//! La base est un simple fichier. Les migrations sont versionnées dans
//! `migrations/` et appliquées automatiquement à l'ouverture : la version du
//! schéma est stockée dans `PRAGMA user_version`.

mod accounts;
mod admin;
mod backups;
mod balance;
mod bank_import;
mod budget;
mod checks;
mod filter;
mod history;
mod read;
mod rules;
mod schedules;
mod snapshot;
mod statement;
mod transfers;
mod write;

use std::path::{Path, PathBuf};
use std::sync::LazyLock;

use chrono::NaiveDate;
use releveo_core::model::{Id, YearMonth};
use rusqlite::Connection;
use rusqlite_migration::{M, Migrations};

pub use accounts::{AccountAdmin, AccountEdit};
pub use admin::{CategoryAdmin, PayeeEdit, TagAdmin};
pub use backups::{BackupInfo, backup_path, list_backups};
pub use balance::{BalanceHistory, BalancePoint, BalanceQuery, FORECAST_MONTHS_MAX};
pub use bank_import::{
    ExistingOp, ExpectedSchedule, GuessSource, ImportLine, ImportOutcome, ImportPlan, LineAction,
    MATCH_DAYS, StatementPreview,
};
pub use budget::{BudgetCategory, BudgetLine, BudgetView, UnbudgetedLine};
pub use checks::{AccountChecks, CheckOp, DUPLICATE_DAYS, DuplicatePair};
pub use filter::{
    Bucket, DayBucket, FILTER_LIMIT, FilterResult, FlowKind, MonthBucket, TransactionFilter,
};
pub use history::{HistoryOp, HistorySplit};
pub use read::{
    AVERAGE_MONTHS, AccountSummary, BankCheck, CategoryOption, CategorySpendingRow, MonthDetail,
    MonthStateDto, MonthSummary, PayeeOption, SEARCH_LIMIT, SearchResult, SplitLine,
    TransactionDetail, TransactionRow, WalletStats,
};
pub use rules::{
    RULE_PREVIEW_LINES, RuleAdmin, RuleDraft, RuleEdit, RuleMatch, RulePreview, suggest_pattern,
};
pub use schedules::{InsertedSchedules, MAX_CATCH_UP, ScheduleEdit, ScheduleRow, UPCOMING_DAYS};
pub use snapshot::{
    SnapAccount, SnapBudget, SnapCategory, SnapCurrency, SnapPayee, SnapRule, SnapSplit,
    SnapTemplate, SnapTransaction, WalletSnapshot,
};
pub use statement::{
    GapHint, HintKind, NEAR_DAYS, StatementBalances, StatementCheck, StatementStart, SuspectOp,
};
pub use transfers::{TransferIssue, TransferIssueKind, TransferOp};
pub use write::{
    BulkEdit, BulkOutcome, EditTransaction, NewAccount, NewCategory, NewCurrency, NewPayee,
    NewRule, NewSplit, NewTemplate, NewTransaction, Writer,
};

/// Liste ordonnée des migrations. Ne jamais modifier une migration publiée :
/// toujours en ajouter une nouvelle à la fin.
const MIGRATION_FILES: &[&str] = &[
    include_str!("../migrations/0001_init.sql"),
    include_str!("../migrations/0002_schema.sql"),
    include_str!("../migrations/0003_import_bancaire.sql"),
    include_str!("../migrations/0004_regle_virement.sql"),
];

/// Version du schéma que cette version de Releveo sait lire (et écrit).
pub const SCHEMA_VERSION: u32 = MIGRATION_FILES.len() as u32;

static MIGRATIONS: LazyLock<Migrations<'static>> =
    LazyLock::new(|| Migrations::new(MIGRATION_FILES.iter().map(|sql| M::up(sql)).collect()));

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
    /// La base a été mise à jour par une version plus récente de Releveo :
    /// cette version ne sait pas la lire, et n'y touche pas.
    #[error(
        "la base vient d'une version plus récente de Releveo (schéma {found}, cette version lit jusqu'au schéma {supported})"
    )]
    TooNew { found: u32, supported: u32 },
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
        // Base écrite par une version plus récente : on n'y touche pas.
        let found: u32 = conn.pragma_query_value(None, "user_version", |row| row.get(0))?;
        if found > SCHEMA_VERSION {
            return Err(DbError::TooNew {
                found,
                supported: SCHEMA_VERSION,
            });
        }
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

    /// Valeur enregistrée sous cette clé (réglages, formats CSV retenus…).
    pub fn meta(&self, key: &str) -> Result<Option<String>> {
        use rusqlite::OptionalExtension;
        Ok(self
            .conn
            .query_row("SELECT value FROM meta WHERE key = ?1", [key], |row| {
                row.get(0)
            })
            .optional()?)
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

    /// Toutes les opérations, pour les analyses automatiques (`releveo-ai`).
    pub fn history(&self) -> Result<Vec<HistoryOp>> {
        history::history(&self.conn)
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

    /// Le solde jour par jour d'un compte (ou des comptes suivis), avec la
    /// prévision des mois à venir.
    pub fn balance_history(
        &self,
        query: &BalanceQuery,
        today: NaiveDate,
    ) -> Result<BalanceHistory> {
        balance::balance_history(&self.conn, query, today)
    }

    /// Les années qui contiennent des opérations (`month` vaut `AAAA`).
    pub fn years(&self, account: Option<Id>) -> Result<Vec<MonthSummary>> {
        read::years(&self.conn, account)
    }

    /// Le détail d'une année, comme celui d'un mois.
    pub fn year_detail(&self, year: i32, account: Option<Id>) -> Result<MonthDetail> {
        read::year_detail(&self.conn, year, account)
    }

    /// Catégories avec leurs utilisations, pour l'écran de gestion.
    pub fn categories_admin(&self) -> Result<Vec<CategoryAdmin>> {
        admin::categories_admin(&self.conn)
    }

    /// Aperçu de l'import d'un relevé bancaire dans un compte (ou dans le
    /// compte reconnu si `account` est `None`).
    pub fn bank_import_preview(
        &self,
        statement: &releveo_core::bank::BankStatement,
        account: Option<Id>,
    ) -> Result<StatementPreview> {
        bank_import::preview(&self.conn, statement, account)
    }

    /// Tout ce qu'il faut pour modifier une opération.
    pub fn transaction_detail(&self, id: Id) -> Result<TransactionDetail> {
        read::transaction_detail(&self.conn, id)
    }

    /// Les opérations qui répondent au filtre, et leurs totaux.
    pub fn filter_transactions(&self, filter: &TransactionFilter) -> Result<FilterResult> {
        filter::filter_transactions(&self.conn, filter)
    }

    /// Toutes les opérations retenues par le filtre, sans limite.
    pub fn filtered_ids(&self, filter: &TransactionFilter) -> Result<Vec<Id>> {
        filter::filtered_ids(&self.conn, filter)
    }

    /// Cherche dans toutes les opérations.
    pub fn search(&self, query: &str) -> Result<SearchResult> {
        read::search(&self.conn, query)
    }

    /// Le budget d'un mois (`month`), ou de toute l'année.
    pub fn budget_view(
        &self,
        year: i32,
        month: Option<u32>,
        today: NaiveDate,
    ) -> Result<BudgetView> {
        budget::budget_view(&self.conn, year, month, today)
    }

    /// Photo complète du portefeuille, pour l'exporter.
    pub fn snapshot(&self) -> Result<WalletSnapshot> {
        snapshot::snapshot(&self.conn)
    }

    /// Les échéances, la plus proche d'abord.
    pub fn schedules(&self, today: NaiveDate) -> Result<Vec<ScheduleRow>> {
        schedules::schedules(&self.conn, today)
    }

    /// Règles d'affectation, dans leur ordre d'application.
    pub fn rules_admin(&self) -> Result<Vec<RuleAdmin>> {
        rules::rules_admin(&self.conn)
    }

    /// Les opérations qu'une règle concerne, et ce qu'elle y changerait.
    pub fn rule_preview(&self, edit: &RuleEdit) -> Result<RulePreview> {
        rules::preview_rule(&self.conn, edit)
    }

    /// Règle proposée à partir d'une opération.
    pub fn rule_draft(&self, transaction: Id) -> Result<RuleDraft> {
        rules::rule_draft(&self.conn, transaction)
    }

    /// Les soldes d'un relevé face à ceux de Releveo, et les pistes s'ils
    /// ne correspondent pas.
    pub fn statement_check(&self, balances: &StatementBalances) -> Result<StatementCheck> {
        statement::check(&self.conn, balances)
    }

    /// Où reprendre le prochain relevé d'un compte.
    pub fn statement_start(&self, account: Id) -> Result<StatementStart> {
        statement::start(&self.conn, account)
    }

    /// Doublons probables et catégories dans le mauvais sens d'un compte.
    pub fn account_checks(&self, account: Id) -> Result<AccountChecks> {
        checks::account_checks(&self.conn, account)
    }

    /// Les opérations de `account` qui peuvent être l'autre moitié d'un
    /// virement de `amount` à la date `date` (`AAAA-MM-JJ`).
    pub fn transfer_candidates(
        &self,
        account: Id,
        amount: i64,
        date: &str,
        exclude: Option<Id>,
    ) -> Result<Vec<TransferOp>> {
        transfers::candidates(&self.conn, account, amount, date, exclude)
    }

    /// Les virements à vérifier d'un compte (ou de tous).
    pub fn transfer_issues(&self, account: Option<Id>) -> Result<Vec<TransferIssue>> {
        transfers::issues(&self.conn, account)
    }

    /// Comptes avec tout ce qui se modifie, pour l'écran de gestion.
    pub fn accounts_admin(&self) -> Result<Vec<AccountAdmin>> {
        accounts::accounts_admin(&self.conn)
    }

    /// Tags avec leurs utilisations, pour l'écran de gestion.
    pub fn tags_admin(&self) -> Result<Vec<TagAdmin>> {
        admin::tags_admin(&self.conn)
    }

    /// Tous les tiers, les plus utilisés d'abord.
    pub fn payee_options(&self) -> Result<Vec<PayeeOption>> {
        read::payee_options(&self.conn)
    }

    /// Toutes les catégories, triées par nom complet.
    pub fn category_options(&self) -> Result<Vec<CategoryOption>> {
        read::category_options(&self.conn)
    }
}

#[cfg(test)]
mod tests;
