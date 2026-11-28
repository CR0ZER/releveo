//! Commandes appelables depuis l'interface.
//!
//! Les montants sont transmis en centimes (`number` côté TypeScript), les dates
//! et les mois en texte ISO (`2026-11-28`, `2026-11`). Les identifiants reçus en
//! paramètre sont des `u32` (un `number` sûr en JavaScript).

use std::sync::MutexGuard;

use releveo_core::model::{Id, YearMonth};
use releveo_db::{AccountSummary, Database, MonthDetail, MonthSummary, WalletStats};
use serde::Serialize;
use specta::Type;
use tauri::State;

use crate::AppState;

/// Erreur renvoyée à l'interface : un message lisible.
#[derive(Debug, Serialize, Type, thiserror::Error)]
#[error("{message}")]
pub struct CommandError {
    pub message: String,
}

impl CommandError {
    fn new(message: impl Into<String>) -> Self {
        CommandError {
            message: message.into(),
        }
    }
}

impl From<releveo_db::DbError> for CommandError {
    fn from(err: releveo_db::DbError) -> Self {
        CommandError::new(err.to_string())
    }
}

type CommandResult<T> = Result<T, CommandError>;

fn db<'a>(state: &'a State<'_, AppState>) -> CommandResult<MutexGuard<'a, Database>> {
    state
        .db
        .lock()
        .map_err(|_| CommandError::new("base de données indisponible"))
}

fn today() -> chrono::NaiveDate {
    chrono::Local::now().date_naive()
}

/// Informations générales sur l'application et sa base de données.
#[derive(Debug, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct AppInfo {
    pub version: String,
    pub db_path: Option<String>,
    pub schema_version: u32,
    pub db_created_at: String,
}

#[tauri::command]
#[specta::specta]
pub fn app_info(state: State<'_, AppState>) -> CommandResult<AppInfo> {
    let db = db(&state)?;
    Ok(AppInfo {
        version: env!("CARGO_PKG_VERSION").to_owned(),
        db_path: db.path().map(|p| p.display().to_string()),
        schema_version: db.schema_version()?,
        db_created_at: db.created_at()?,
    })
}

/// Nombre d'éléments du portefeuille (vide = rien d'importé encore).
#[tauri::command]
#[specta::specta]
pub fn wallet_stats(state: State<'_, AppState>) -> CommandResult<WalletStats> {
    Ok(db(&state)?.stats()?)
}

/// Les comptes et leurs 4 soldes à la date du jour.
#[tauri::command]
#[specta::specta]
pub fn accounts(state: State<'_, AppState>) -> CommandResult<Vec<AccountSummary>> {
    Ok(db(&state)?.accounts(today())?)
}

/// Les mois qui contiennent des opérations, du plus ancien au plus récent.
/// `account_id` absent : tous les comptes suivis.
#[tauri::command]
#[specta::specta]
pub fn months(
    state: State<'_, AppState>,
    account_id: Option<u32>,
) -> CommandResult<Vec<MonthSummary>> {
    Ok(db(&state)?.months(account_id.map(Id::from))?)
}

/// Le détail d'un mois (`AAAA-MM`) : résumé, registre, dépenses par catégorie.
#[tauri::command]
#[specta::specta]
pub fn month_detail(
    state: State<'_, AppState>,
    month: String,
    account_id: Option<u32>,
) -> CommandResult<MonthDetail> {
    let month: YearMonth = month
        .parse()
        .map_err(|e: releveo_core::model::UnknownValue| CommandError::new(e.to_string()))?;
    Ok(db(&state)?.month_detail(month, account_id.map(Id::from))?)
}
