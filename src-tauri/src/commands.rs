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

/// Importe un portefeuille HomeBank (`.xhb`) dans le portefeuille, qui doit
/// être vide. Renvoie le rapport : éléments importés, soldes, écarts.
#[tauri::command]
#[specta::specta]
pub fn import_homebank(
    state: State<'_, AppState>,
    path: String,
) -> CommandResult<releveo_import::ImportReport> {
    let xml = std::fs::read_to_string(&path)
        .map_err(|e| CommandError::new(format!("impossible de lire le fichier : {e}")))?;
    let mut db = db(&state)?;
    releveo_import::import_homebank(&mut db, &xml, today())
        .map_err(|e| CommandError::new(e.to_string()))
}

/// Vide le portefeuille après en avoir fait une sauvegarde complète.
/// Renvoie le chemin de la sauvegarde.
#[tauri::command]
#[specta::specta]
pub fn reset_wallet(state: State<'_, AppState>, app: tauri::AppHandle) -> CommandResult<String> {
    use tauri::Manager;
    let dir = app
        .path()
        .app_data_dir()
        .map_err(|e| CommandError::new(e.to_string()))?
        .join("sauvegardes");
    let stamp = chrono::Local::now().format("%Y-%m-%d_%Hh%Mm%Ss");
    let backup = dir.join(format!("avant-reinitialisation_{stamp}.db"));
    let mut db = db(&state)?;
    db.backup_to(&backup)?;
    db.clear_wallet()?;
    Ok(backup.display().to_string())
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
