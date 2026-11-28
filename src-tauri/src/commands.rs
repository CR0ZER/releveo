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

fn parse_month(month: &str) -> CommandResult<YearMonth> {
    month
        .parse()
        .map_err(|e: releveo_core::model::UnknownValue| CommandError::new(e.to_string()))
}

/// Toutes les catégories, pour les listes de choix.
#[tauri::command]
#[specta::specta]
pub fn categories(state: State<'_, AppState>) -> CommandResult<Vec<releveo_db::CategoryOption>> {
    Ok(db(&state)?.category_options()?)
}

/// Change le statut d'une ou plusieurs opérations (`none`, `cleared`,
/// `reconciled`, `remind`, `void`).
#[tauri::command]
#[specta::specta]
pub fn set_status(
    state: State<'_, AppState>,
    transaction_ids: Vec<u32>,
    status: String,
) -> CommandResult<u32> {
    let status: releveo_core::model::Status = status
        .parse()
        .map_err(|e: releveo_core::model::UnknownValue| CommandError::new(e.to_string()))?;
    let ids: Vec<Id> = transaction_ids.into_iter().map(Id::from).collect();
    let changed = db(&state)?.write(|w| w.set_status(&ids, status))?;
    Ok(changed as u32)
}

/// Choisit (ou retire) la catégorie d'une opération non ventilée.
#[tauri::command]
#[specta::specta]
pub fn set_category(
    state: State<'_, AppState>,
    transaction_id: u32,
    category_id: Option<u32>,
) -> CommandResult<()> {
    db(&state)?.write(|w| w.set_category(transaction_id.into(), category_id.map(Id::from)))?;
    Ok(())
}

/// Tous les tiers, les plus utilisés d'abord.
#[tauri::command]
#[specta::specta]
pub fn payees(state: State<'_, AppState>) -> CommandResult<Vec<releveo_db::PayeeOption>> {
    Ok(db(&state)?.payee_options()?)
}

/// Opération saisie dans le formulaire.
#[derive(Debug, serde::Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct TransactionInput {
    pub account_id: u32,
    /// `AAAA-MM-JJ`
    pub date: String,
    /// Montant signé, en centimes.
    pub amount: f64,
    pub payee: Option<String>,
    pub category_id: Option<u32>,
    pub memo: Option<String>,
    pub number: Option<String>,
    /// `none` ou `cleared`
    pub status: String,
    pub payment: String,
}

fn clean(text: Option<String>) -> Option<String> {
    text.map(|s| s.trim().to_owned()).filter(|s| !s.is_empty())
}

impl TryFrom<TransactionInput> for releveo_db::EditTransaction {
    type Error = CommandError;
    fn try_from(i: TransactionInput) -> Result<Self, Self::Error> {
        let bad = |what: &str| CommandError::new(format!("{what} invalide"));
        if i.amount.fract() != 0.0 || i.amount.abs() > 9e15 {
            return Err(bad("montant"));
        }
        Ok(releveo_db::EditTransaction {
            account_id: i.account_id.into(),
            date: i.date.parse().map_err(|_| bad("date"))?,
            amount: releveo_core::Money::from_cents(i.amount as i64),
            payee: clean(i.payee),
            category_id: i.category_id.map(Id::from),
            memo: clean(i.memo),
            number: clean(i.number),
            status: i.status.parse().map_err(|_| bad("statut"))?,
            payment: i.payment.parse().map_err(|_| bad("moyen de paiement"))?,
        })
    }
}

/// Ajoute une opération. Renvoie son identifiant.
#[tauri::command]
#[specta::specta]
pub fn create_transaction(
    state: State<'_, AppState>,
    input: TransactionInput,
) -> CommandResult<u32> {
    let edit = releveo_db::EditTransaction::try_from(input)?;
    let id = db(&state)?.write(|w| w.create_transaction(&edit))?;
    u32::try_from(id).map_err(|_| CommandError::new("identifiant hors limites"))
}

/// Modifie une opération simple (ni rapprochée, ni ventilée, ni virement).
#[tauri::command]
#[specta::specta]
pub fn update_transaction(
    state: State<'_, AppState>,
    transaction_id: u32,
    input: TransactionInput,
) -> CommandResult<()> {
    let edit = releveo_db::EditTransaction::try_from(input)?;
    db(&state)?.write(|w| w.update_transaction(transaction_id.into(), &edit))?;
    Ok(())
}

/// Supprime une opération non rapprochée (et l'autre moitié d'un virement).
#[tauri::command]
#[specta::specta]
pub fn delete_transaction(state: State<'_, AppState>, transaction_id: u32) -> CommandResult<()> {
    db(&state)?.write(|w| w.delete_transaction(transaction_id.into()))?;
    Ok(())
}

/// Rapproche un mois avec le solde de fin du relevé bancaire (en centimes).
/// Refusé s'il reste un écart. Renvoie le nombre d'opérations rapprochées.
#[tauri::command]
#[specta::specta]
pub fn reconcile_month(
    state: State<'_, AppState>,
    account_id: u32,
    month: String,
    closing_balance: f64,
) -> CommandResult<u32> {
    if closing_balance.fract() != 0.0 || closing_balance.abs() > 9e15 {
        return Err(CommandError::new("solde de fin invalide"));
    }
    let closing = releveo_core::Money::from_cents(closing_balance as i64);
    let n = db(&state)?.reconcile_month(account_id.into(), parse_month(&month)?, closing)?;
    Ok(n as u32)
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
    Ok(db(&state)?.month_detail(parse_month(&month)?, account_id.map(Id::from))?)
}
