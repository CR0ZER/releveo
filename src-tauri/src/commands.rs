//! Commandes appelables depuis l'interface.
//!
//! Les montants sont transmis en centimes (`number` côté TypeScript), les dates
//! et les mois en texte ISO (`2026-11-28`, `2026-11`). Les identifiants reçus en
//! paramètre sont des `u32` (un `number` sûr en JavaScript).

use std::sync::MutexGuard;

use releveo_ai::view::VeilleView;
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

/// Le problème rencontré à l'ouverture de la base, s'il y en a un : l'interface
/// l'affiche à la place des pages.
#[tauri::command]
#[specta::specta]
pub fn startup_problem(state: State<'_, crate::Startup>) -> Option<crate::StartupProblem> {
    state.0.clone()
}

/// Ouvre la page de la dernière version de Releveo dans le navigateur.
#[tauri::command]
#[specta::specta]
pub fn open_latest_release(app: tauri::AppHandle) -> CommandResult<()> {
    use tauri_plugin_opener::OpenerExt;
    app.opener()
        .open_url(
            "https://github.com/CR0ZER/releveo/releases/latest",
            None::<&str>,
        )
        .map_err(|e| CommandError::new(e.to_string()))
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
    /// Lignes de ventilation ; vide : opération simple.
    pub splits: Vec<SplitInput>,
    /// Virement vers (ou depuis) ce compte.
    pub transfer_account_id: Option<u32>,
    /// Nouveau virement : relier cette opération de l'autre compte au lieu
    /// de créer la contrepartie.
    #[serde(default)]
    pub link_to: Option<u32>,
}

/// Ligne de ventilation saisie.
#[derive(Debug, serde::Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct SplitInput {
    pub category_id: Option<u32>,
    /// Montant signé, en centimes.
    pub amount: f64,
    pub memo: Option<String>,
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
            splits: i
                .splits
                .into_iter()
                .map(|s| {
                    Ok(releveo_db::NewSplit {
                        category_id: s.category_id.map(Id::from),
                        amount: cents(s.amount, "montant d'une ligne")?,
                        memo: clean(s.memo),
                    })
                })
                .collect::<Result<_, CommandError>>()?,
            transfer_account_id: i.transfer_account_id.map(Id::from),
            link_to: i.link_to.map(Id::from),
        })
    }
}

/// Tout ce qu'il faut pour modifier une opération (lignes de ventilation,
/// compte de l'autre moitié d'un virement).
#[tauri::command]
#[specta::specta]
pub fn transaction_detail(
    state: State<'_, AppState>,
    transaction_id: u32,
) -> CommandResult<releveo_db::TransactionDetail> {
    Ok(db(&state)?.transaction_detail(transaction_id.into())?)
}

/// Cherche dans toutes les opérations, tous comptes et tous mois.
#[tauri::command]
#[specta::specta]
pub fn search_transactions(
    state: State<'_, AppState>,
    query: String,
) -> CommandResult<releveo_db::SearchResult> {
    Ok(db(&state)?.search(&query)?)
}

/// Modification de plusieurs opérations : seuls les champs marqués changent.
#[derive(Debug, serde::Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct BulkEditInput {
    pub set_payee: bool,
    /// Nom du tiers ; vide : retirer le tiers.
    pub payee: Option<String>,
    pub set_category: bool,
    /// `None` : retirer la catégorie.
    pub category_id: Option<u32>,
    /// Moyen de paiement ; `None` : inchangé.
    pub payment: Option<String>,
    pub set_memo: bool,
    pub memo: Option<String>,
}

/// Change plusieurs opérations d'un coup.
#[tauri::command]
#[specta::specta]
pub fn edit_transactions(
    state: State<'_, AppState>,
    transaction_ids: Vec<u32>,
    input: BulkEditInput,
) -> CommandResult<releveo_db::BulkOutcome> {
    let edit = releveo_db::BulkEdit {
        payee: input.set_payee.then(|| clean(input.payee)),
        category_id: input.set_category.then(|| input.category_id.map(Id::from)),
        payment: input
            .payment
            .map(|p| p.parse())
            .transpose()
            .map_err(|_| CommandError::new("moyen de paiement invalide"))?,
        memo: input.set_memo.then(|| clean(input.memo)),
    };
    let ids: Vec<Id> = transaction_ids.into_iter().map(Id::from).collect();
    Ok(db(&state)?.write(|w| w.edit_transactions(&ids, &edit))?)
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

/// Modifie une opération non rapprochée (ventilation et virement compris).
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

/// Supprime des opérations (et l'autre moitié des virements). Refusé, sans
/// rien supprimer, si l'une d'elles est rapprochée.
#[tauri::command]
#[specta::specta]
pub fn delete_transactions(
    state: State<'_, AppState>,
    transaction_ids: Vec<u32>,
) -> CommandResult<u32> {
    let ids: Vec<Id> = transaction_ids.into_iter().map(Id::from).collect();
    let n = db(&state)?.write(|w| w.delete_transactions(&ids))?;
    Ok(n as u32)
}

/// Rapproche des opérations vérifiées sur le relevé : elles deviennent
/// rapprochées et verrouillées. Renvoie le nombre d'opérations rapprochées.
#[tauri::command]
#[specta::specta]
pub fn reconcile_transactions(
    state: State<'_, AppState>,
    transaction_ids: Vec<u32>,
) -> CommandResult<u32> {
    let ids: Vec<Id> = transaction_ids.into_iter().map(Id::from).collect();
    let n = db(&state)?.write(|w| w.reconcile_transactions(&ids))?;
    Ok(n as u32)
}

/// Un relevé lu par l'utilisateur : ses dates et ses soldes.
#[derive(Debug, Clone, serde::Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct StatementInput {
    pub account_id: u32,
    /// Premier jour : le solde est celui d'avant les opérations de ce jour.
    pub start_on: String,
    #[specta(type = specta_typescript::Number)]
    pub start_balance: i64,
    /// Dernier jour : le solde inclut les opérations de ce jour.
    pub end_on: String,
    #[specta(type = specta_typescript::Number)]
    pub end_balance: i64,
}

impl TryFrom<StatementInput> for releveo_db::StatementBalances {
    type Error = CommandError;
    fn try_from(i: StatementInput) -> Result<Self, Self::Error> {
        let date = |d: &str| {
            d.trim()
                .parse()
                .map_err(|_| CommandError::new(format!("date invalide : « {d} »")))
        };
        Ok(releveo_db::StatementBalances {
            account_id: Id::from(i.account_id),
            start_on: date(&i.start_on)?,
            start_balance: i.start_balance,
            end_on: date(&i.end_on)?,
            end_balance: i.end_balance,
        })
    }
}

/// Compare les soldes d'un relevé à ceux de Releveo, avec les pistes pour un écart.
#[tauri::command]
#[specta::specta]
pub fn statement_check(
    state: State<'_, AppState>,
    statement: StatementInput,
) -> CommandResult<releveo_db::StatementCheck> {
    let s = statement.try_into()?;
    Ok(db(&state)?.statement_check(&s)?)
}

/// Rapproche toutes les opérations d'un relevé dont les soldes correspondent.
/// Renvoie le nombre d'opérations rapprochées.
#[tauri::command]
#[specta::specta]
pub fn reconcile_statement(
    state: State<'_, AppState>,
    statement: StatementInput,
) -> CommandResult<u32> {
    let s = statement.try_into()?;
    let n = db(&state)?.write(|w| w.reconcile_statement(&s))?;
    Ok(n as u32)
}

/// Où reprendre le prochain relevé d'un compte : date et solde de début.
#[tauri::command]
#[specta::specta]
pub fn statement_start(
    state: State<'_, AppState>,
    account_id: u32,
) -> CommandResult<releveo_db::StatementStart> {
    Ok(db(&state)?.statement_start(Id::from(account_id))?)
}

/// Pose un drapeau (`red`, `orange`, `yellow`, `green`, `blue`, `purple`)
/// sur des opérations, ou le retire (`None`). Renvoie le nombre modifié.
#[tauri::command]
#[specta::specta]
pub fn set_flag(
    state: State<'_, AppState>,
    transaction_ids: Vec<u32>,
    flag: Option<String>,
) -> CommandResult<u32> {
    let flag: Option<releveo_core::model::Flag> = clean(flag)
        .map(|f| {
            f.parse()
                .map_err(|e: releveo_core::model::UnknownValue| CommandError::new(e.to_string()))
        })
        .transpose()?;
    let ids: Vec<Id> = transaction_ids.into_iter().map(Id::from).collect();
    Ok(db(&state)?.write(|w| w.set_flag(&ids, flag))? as u32)
}

/// Approuve des opérations en attente : elles comptent dans les soldes.
#[tauri::command]
#[specta::specta]
pub fn approve_pending(
    state: State<'_, AppState>,
    transaction_ids: Vec<u32>,
) -> CommandResult<u32> {
    let ids: Vec<Id> = transaction_ids.into_iter().map(Id::from).collect();
    Ok(db(&state)?.write(|w| w.approve_pending(&ids))? as u32)
}

/// Doublons probables et catégories dans le mauvais sens d'un compte.
#[tauri::command]
#[specta::specta]
pub fn account_checks(
    state: State<'_, AppState>,
    account_id: u32,
) -> CommandResult<releveo_db::AccountChecks> {
    Ok(db(&state)?.account_checks(Id::from(account_id))?)
}

/// Les opérations du compte `account_id` qui peuvent être l'autre moitié d'un
/// virement de `amount` centimes (montant saisi, signé) au `date`.
#[tauri::command]
#[specta::specta]
pub fn transfer_candidates(
    state: State<'_, AppState>,
    account_id: u32,
    amount: f64,
    date: String,
    exclude: Option<u32>,
) -> CommandResult<Vec<releveo_db::TransferOp>> {
    if amount.fract() != 0.0 || amount.abs() > 9e15 {
        return Err(CommandError::new("montant invalide"));
    }
    Ok(db(&state)?.transfer_candidates(
        Id::from(account_id),
        amount as i64,
        date.trim(),
        exclude.map(Id::from),
    )?)
}

/// Les virements à vérifier d'un compte (`None` : tous les comptes).
#[tauri::command]
#[specta::specta]
pub fn transfer_issues(
    state: State<'_, AppState>,
    account_id: Option<u32>,
) -> CommandResult<Vec<releveo_db::TransferIssue>> {
    Ok(db(&state)?.transfer_issues(account_id.map(Id::from))?)
}

/// Relie deux opérations en un virement.
#[tauri::command]
#[specta::specta]
pub fn link_as_transfer(state: State<'_, AppState>, first: u32, second: u32) -> CommandResult<()> {
    Ok(db(&state)?.write(|w| w.link_as_transfer(Id::from(first), Id::from(second)))?)
}

/// Fait d'une moitié de virement une opération normale.
#[tauri::command]
#[specta::specta]
pub fn unlink_transfer(state: State<'_, AppState>, transaction_id: u32) -> CommandResult<()> {
    Ok(db(&state)?.write(|w| w.unlink_transfer(Id::from(transaction_id)))?)
}

/// Donne à l'autre moitié du virement le montant opposé de celle-ci.
#[tauri::command]
#[specta::specta]
pub fn align_transfer_amount(state: State<'_, AppState>, transaction_id: u32) -> CommandResult<()> {
    Ok(db(&state)?.write(|w| w.align_transfer_amount(Id::from(transaction_id)))?)
}

/// Ces deux opérations ne sont pas un doublon.
#[tauri::command]
#[specta::specta]
pub fn ignore_duplicate(state: State<'_, AppState>, first: u32, second: u32) -> CommandResult<()> {
    Ok(db(&state)?.write(|w| w.ignore_duplicate(Id::from(first), Id::from(second)))?)
}

/// Cette opération est bien dans cette catégorie (un remboursement…).
#[tauri::command]
#[specta::specta]
pub fn ignore_wrong_sign(state: State<'_, AppState>, transaction_id: u32) -> CommandResult<()> {
    Ok(db(&state)?.write(|w| w.ignore_wrong_sign(Id::from(transaction_id)))?)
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
    let backup = stamped(&backups_dir(&app)?, "avant-reinitialisation");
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

/// Le solde jour par jour d'un compte (`None` : tous les comptes suivis) sur
/// une période (`AAAA-MM-JJ`, `None` : sans limite), avec `forecast_months`
/// mois de prévision.
#[tauri::command]
#[specta::specta]
pub fn balance_history(
    state: State<'_, AppState>,
    account_id: Option<u32>,
    from: Option<String>,
    to: Option<String>,
    forecast_months: u32,
) -> CommandResult<releveo_db::BalanceHistory> {
    let date = |d: Option<String>| -> CommandResult<Option<chrono::NaiveDate>> {
        clean(d)
            .map(|d| {
                d.parse()
                    .map_err(|_| CommandError::new(format!("date invalide : « {d} »")))
            })
            .transpose()
    };
    let query = releveo_db::BalanceQuery {
        account: account_id.map(Id::from),
        from: date(from)?,
        to: date(to)?,
        forecast_months,
    };
    Ok(db(&state)?.balance_history(&query, today())?)
}

/// Les années qui contiennent des opérations (`month` vaut `AAAA`), de la plus
/// ancienne à la plus récente.
#[tauri::command]
#[specta::specta]
pub fn years(
    state: State<'_, AppState>,
    account_id: Option<u32>,
) -> CommandResult<Vec<MonthSummary>> {
    Ok(db(&state)?.years(account_id.map(Id::from))?)
}

/// Le détail d'une année : résumé, registre, dépenses par catégorie comparées
/// à l'année précédente.
#[tauri::command]
#[specta::specta]
pub fn year_detail(
    state: State<'_, AppState>,
    year: i32,
    account_id: Option<u32>,
) -> CommandResult<MonthDetail> {
    Ok(db(&state)?.year_detail(year, account_id.map(Id::from))?)
}

// --- Référentiels : catégories, tiers, tags --------------------------------

fn kind(kind: &str) -> CommandResult<releveo_core::model::CategoryKind> {
    kind.parse()
        .map_err(|e: releveo_core::model::UnknownValue| CommandError::new(e.to_string()))
}

/// Catégories avec leurs utilisations, pour l'écran de gestion.
#[tauri::command]
#[specta::specta]
pub fn categories_admin(
    state: State<'_, AppState>,
) -> CommandResult<Vec<releveo_db::CategoryAdmin>> {
    Ok(db(&state)?.categories_admin()?)
}

/// Crée une catégorie (`kind` : `expense` ou `income`), ou une sous-catégorie.
#[tauri::command]
#[specta::specta]
pub fn create_category(
    state: State<'_, AppState>,
    name: String,
    parent_id: Option<u32>,
    kind_name: String,
) -> CommandResult<()> {
    let k = kind(&kind_name)?;
    db(&state)?.write(|w| w.create_category(&name, parent_id.map(Id::from), k))?;
    Ok(())
}

/// Renomme une catégorie, la masque ou l'affiche, change son sens.
#[tauri::command]
#[specta::specta]
pub fn update_category(
    state: State<'_, AppState>,
    category_id: u32,
    name: String,
    hidden: bool,
    kind_name: String,
) -> CommandResult<()> {
    let k = kind(&kind_name)?;
    db(&state)?.write(|w| w.update_category(category_id.into(), &name, hidden, k))?;
    Ok(())
}

/// Fusionne une catégorie dans une autre.
#[tauri::command]
#[specta::specta]
pub fn merge_categories(state: State<'_, AppState>, from: u32, into: u32) -> CommandResult<()> {
    db(&state)?.write(|w| w.merge_categories(from.into(), into.into()))?;
    Ok(())
}

/// Supprime une catégorie inutilisée.
#[tauri::command]
#[specta::specta]
pub fn delete_category(state: State<'_, AppState>, category_id: u32) -> CommandResult<()> {
    db(&state)?.write(|w| w.delete_category(category_id.into()))?;
    Ok(())
}

/// Crée un tiers.
#[tauri::command]
#[specta::specta]
pub fn create_payee(state: State<'_, AppState>, name: String) -> CommandResult<()> {
    db(&state)?.write(|w| w.create_payee(&name))?;
    Ok(())
}

/// Tiers modifié dans l'écran de gestion.
#[derive(Debug, serde::Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct PayeeInput {
    pub name: String,
    pub hidden: bool,
    pub default_category_id: Option<u32>,
    pub default_payment: Option<String>,
}

/// Renomme un tiers, le masque, change sa catégorie et son paiement par défaut.
#[tauri::command]
#[specta::specta]
pub fn update_payee(
    state: State<'_, AppState>,
    payee_id: u32,
    input: PayeeInput,
) -> CommandResult<()> {
    let default_payment = match input.default_payment.as_deref() {
        None | Some("") => None,
        Some(p) => Some(
            p.parse()
                .map_err(|e: releveo_core::model::UnknownValue| CommandError::new(e.to_string()))?,
        ),
    };
    let edit = releveo_db::PayeeEdit {
        name: input.name,
        hidden: input.hidden,
        default_category_id: input.default_category_id.map(Id::from),
        default_payment,
    };
    db(&state)?.write(|w| w.update_payee(payee_id.into(), &edit))?;
    Ok(())
}

/// Fusionne un tiers dans un autre.
#[tauri::command]
#[specta::specta]
pub fn merge_payees(state: State<'_, AppState>, from: u32, into: u32) -> CommandResult<()> {
    db(&state)?.write(|w| w.merge_payees(from.into(), into.into()))?;
    Ok(())
}

/// Supprime les tiers inutilisés parmi ceux donnés. Renvoie le nombre supprimé.
#[tauri::command]
#[specta::specta]
pub fn delete_unused_payees(state: State<'_, AppState>, payee_ids: Vec<u32>) -> CommandResult<u32> {
    let ids: Vec<Id> = payee_ids.into_iter().map(Id::from).collect();
    let n = db(&state)?.write(|w| w.delete_unused_payees(&ids))?;
    Ok(n as u32)
}

/// Tags avec leurs utilisations.
#[tauri::command]
#[specta::specta]
pub fn tags_admin(state: State<'_, AppState>) -> CommandResult<Vec<releveo_db::TagAdmin>> {
    Ok(db(&state)?.tags_admin()?)
}

#[tauri::command]
#[specta::specta]
pub fn create_tag(state: State<'_, AppState>, name: String) -> CommandResult<()> {
    db(&state)?.write(|w| w.create_tag(&name))?;
    Ok(())
}

#[tauri::command]
#[specta::specta]
pub fn rename_tag(state: State<'_, AppState>, tag_id: u32, name: String) -> CommandResult<()> {
    db(&state)?.write(|w| w.rename_tag(tag_id.into(), &name))?;
    Ok(())
}

#[tauri::command]
#[specta::specta]
pub fn merge_tags(state: State<'_, AppState>, from: u32, into: u32) -> CommandResult<()> {
    db(&state)?.write(|w| w.merge_tags(from.into(), into.into()))?;
    Ok(())
}

#[tauri::command]
#[specta::specta]
pub fn delete_tag(state: State<'_, AppState>, tag_id: u32) -> CommandResult<()> {
    db(&state)?.write(|w| w.delete_tag(tag_id.into()))?;
    Ok(())
}

// --- Règles d'affectation --------------------------------------------------------

/// Règle saisie dans l'écran des règles.
#[derive(Debug, Clone, serde::Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct RuleInput {
    pub pattern: String,
    /// `memo` (libellé) ou `payee` (tiers).
    pub field: String,
    pub is_regex: bool,
    pub case_sensitive: bool,
    /// Montant exact exigé, en centimes.
    pub amount: Option<f64>,
    pub payee_id: Option<u32>,
    /// `off`, `if_empty` ou `overwrite`.
    pub payee_mode: String,
    pub category_id: Option<u32>,
    pub category_mode: String,
    pub payment: Option<String>,
    pub payment_mode: String,
    /// Virement avec ce compte (la catégorie est alors ignorée).
    pub transfer_account_id: Option<u32>,
    pub notes: Option<String>,
}

impl TryFrom<RuleInput> for releveo_db::RuleEdit {
    type Error = CommandError;
    fn try_from(i: RuleInput) -> Result<Self, Self::Error> {
        let bad = |what: &str| CommandError::new(format!("{what} invalide"));
        let mode = |m: &str| m.parse().map_err(|_| bad("mode d'affectation"));
        Ok(releveo_db::RuleEdit {
            pattern: i.pattern,
            field: i.field.parse().map_err(|_| bad("champ"))?,
            is_regex: i.is_regex,
            case_sensitive: i.case_sensitive,
            amount: i.amount.map(|a| cents(a, "montant")).transpose()?,
            payee_id: i.payee_id.map(Id::from),
            payee_mode: mode(&i.payee_mode)?,
            category_id: i.category_id.map(Id::from),
            category_mode: mode(&i.category_mode)?,
            payment: clean(i.payment)
                .map(|p| p.parse().map_err(|_| bad("moyen de paiement")))
                .transpose()?,
            payment_mode: mode(&i.payment_mode)?,
            transfer_account_id: i.transfer_account_id.map(Id::from),
            notes: clean(i.notes),
        })
    }
}

/// Les règles, dans leur ordre d'application.
#[tauri::command]
#[specta::specta]
pub fn rules(state: State<'_, AppState>) -> CommandResult<Vec<releveo_db::RuleAdmin>> {
    Ok(db(&state)?.rules_admin()?)
}

/// Les opérations qu'une règle concerne, et ce qu'elle y changerait.
#[tauri::command]
#[specta::specta]
pub fn rule_preview(
    state: State<'_, AppState>,
    input: RuleInput,
) -> CommandResult<releveo_db::RulePreview> {
    let edit = releveo_db::RuleEdit::try_from(input)?;
    Ok(db(&state)?.rule_preview(&edit)?)
}

/// Règle proposée à partir d'une opération.
#[tauri::command]
#[specta::specta]
pub fn rule_draft(
    state: State<'_, AppState>,
    transaction_id: u32,
) -> CommandResult<releveo_db::RuleDraft> {
    Ok(db(&state)?.rule_draft(transaction_id.into())?)
}

/// Crée une règle (en tête de liste) ou modifie `rule_id` ; avec `apply`,
/// l'applique aussi aux opérations existantes. Renvoie le nombre
/// d'opérations modifiées.
#[tauri::command]
#[specta::specta]
pub fn save_rule(
    state: State<'_, AppState>,
    rule_id: Option<u32>,
    input: RuleInput,
    apply: bool,
) -> CommandResult<u32> {
    let edit = releveo_db::RuleEdit::try_from(input)?;
    Ok(db(&state)?.write(|w| {
        match rule_id {
            Some(id) => w.update_rule(id.into(), &edit)?,
            None => {
                w.create_rule(&edit)?;
            }
        }
        if apply { w.apply_rule(&edit) } else { Ok(0) }
    })?)
}

#[tauri::command]
#[specta::specta]
pub fn delete_rule(state: State<'_, AppState>, rule_id: u32) -> CommandResult<()> {
    db(&state)?.write(|w| w.delete_rule(rule_id.into()))?;
    Ok(())
}

/// Range les règles dans cet ordre (la première s'applique d'abord).
#[tauri::command]
#[specta::specta]
pub fn reorder_rules(state: State<'_, AppState>, rule_ids: Vec<u32>) -> CommandResult<()> {
    let ids: Vec<Id> = rule_ids.into_iter().map(Id::from).collect();
    db(&state)?.write(|w| w.reorder_rules(&ids))?;
    Ok(())
}

/// Applique les règles à ces opérations. Renvoie le nombre d'opérations
/// modifiées.
#[tauri::command]
#[specta::specta]
pub fn apply_rules(state: State<'_, AppState>, transaction_ids: Vec<u32>) -> CommandResult<u32> {
    let ids: Vec<Id> = transaction_ids.into_iter().map(Id::from).collect();
    Ok(db(&state)?.write(|w| w.apply_rules_to(&ids))?)
}

// --- Filtre avancé ------------------------------------------------------------------

/// Filtre saisi dans la page Analyse. Une liste vide ne filtre pas.
#[derive(Debug, serde::Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct TransactionFilterInput {
    /// `AAAA-MM-JJ`
    pub from: Option<String>,
    pub to: Option<String>,
    pub account_ids: Vec<u32>,
    pub category_ids: Vec<u32>,
    /// Retenir les opérations sans catégorie.
    pub uncategorized: bool,
    pub payee_ids: Vec<u32>,
    /// `all`, `expense` ou `income`.
    pub kind: String,
    /// `none`, `cleared`, `reconciled`.
    pub statuses: Vec<String>,
    /// Montants absolus, en centimes.
    pub min_amount: Option<f64>,
    pub max_amount: Option<f64>,
    pub text: String,
    pub include_transfers: bool,
    /// Seulement les opérations avec un drapeau.
    #[serde(default)]
    pub flagged: bool,
}

/// Les opérations qui répondent au filtre, et leurs totaux.
#[tauri::command]
#[specta::specta]
pub fn filter_transactions(
    state: State<'_, AppState>,
    filter: TransactionFilterInput,
) -> CommandResult<releveo_db::FilterResult> {
    let f = to_filter(filter)?;
    Ok(db(&state)?.filter_transactions(&f)?)
}

fn to_filter(filter: TransactionFilterInput) -> CommandResult<releveo_db::TransactionFilter> {
    let bad = |what: &str| CommandError::new(format!("{what} invalide"));
    let date = |d: Option<String>| -> CommandResult<Option<chrono::NaiveDate>> {
        clean(d)
            .map(|d| d.parse().map_err(|_| bad("date")))
            .transpose()
    };
    Ok(releveo_db::TransactionFilter {
        from: date(filter.from)?,
        to: date(filter.to)?,
        accounts: filter.account_ids.into_iter().map(Id::from).collect(),
        categories: filter.category_ids.into_iter().map(Id::from).collect(),
        uncategorized: filter.uncategorized,
        payees: filter.payee_ids.into_iter().map(Id::from).collect(),
        kind: match filter.kind.as_str() {
            "expense" => releveo_db::FlowKind::Expense,
            "income" => releveo_db::FlowKind::Income,
            _ => releveo_db::FlowKind::All,
        },
        statuses: filter
            .statuses
            .iter()
            .map(|s| s.parse().map_err(|_| bad("statut")))
            .collect::<Result<_, _>>()?,
        min_amount: filter
            .min_amount
            .map(|a| cents(a, "montant minimal"))
            .transpose()?,
        max_amount: filter
            .max_amount
            .map(|a| cents(a, "montant maximal"))
            .transpose()?,
        text: filter.text,
        include_transfers: filter.include_transfers,
        flagged: filter.flagged,
    })
}

// --- Budget ------------------------------------------------------------------------

/// Le budget d'un mois (`month`, 1 à 12), ou de toute l'année.
#[tauri::command]
#[specta::specta]
pub fn budget_view(
    state: State<'_, AppState>,
    year: i32,
    month: Option<u32>,
) -> CommandResult<releveo_db::BudgetView> {
    Ok(db(&state)?.budget_view(year, month, today())?)
}

/// Fixe le budget d'une catégorie, en centimes positifs : par mois (`month` :
/// ce mois seulement, sinon chaque mois de l'année), ou pour l'année
/// (`yearly`, réparti sur les 12 mois).
#[tauri::command]
#[specta::specta]
pub fn set_budget(
    state: State<'_, AppState>,
    category_id: u32,
    year: i32,
    month: Option<u32>,
    amount: f64,
    yearly: bool,
) -> CommandResult<()> {
    let amount = cents(amount, "montant")?;
    db(&state)?.write(|w| {
        if yearly {
            w.set_yearly_budget(category_id.into(), year, amount)
        } else {
            w.set_category_budget(category_id.into(), year, month, amount)
        }
    })?;
    Ok(())
}

/// Retire le budget d'une catégorie pour l'année.
#[tauri::command]
#[specta::specta]
pub fn remove_budget(state: State<'_, AppState>, category_id: u32, year: i32) -> CommandResult<()> {
    db(&state)?.write(|w| w.remove_category_budget(category_id.into(), year))?;
    Ok(())
}

// --- Échéances --------------------------------------------------------------------

/// Échéance saisie dans la page Échéances.
#[derive(Debug, Clone, serde::Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct ScheduleInput {
    pub account_id: u32,
    /// Montant signé, en centimes (négatif : dépense).
    pub amount: f64,
    /// Nom du tiers : retrouvé, ou créé.
    pub payee: Option<String>,
    pub category_id: Option<u32>,
    pub memo: Option<String>,
    pub payment: String,
    /// Première date prévue (`AAAA-MM-JJ`).
    pub next_date: String,
    pub every: u32,
    /// `day`, `week`, `month` ou `year`.
    pub unit: String,
    /// « Le 2e mardi » : 1 à 4, ou -1 pour « le dernier ».
    pub ordinal: Option<i8>,
    /// 1 = lundi … 7 = dimanche.
    pub weekday: Option<u8>,
    /// `possible`, `before` ou `after`.
    pub weekend: String,
    /// Nombre de fois ; `None` : sans limite.
    pub remaining: Option<u32>,
}

impl TryFrom<ScheduleInput> for releveo_db::ScheduleEdit {
    type Error = CommandError;
    fn try_from(i: ScheduleInput) -> Result<Self, Self::Error> {
        let bad = |what: &str| CommandError::new(format!("{what} invalide"));
        Ok(releveo_db::ScheduleEdit {
            account_id: i.account_id.into(),
            amount: cents(i.amount, "montant")?,
            payee: clean(i.payee),
            category_id: i.category_id.map(Id::from),
            memo: clean(i.memo),
            payment: i.payment.parse().map_err(|_| bad("moyen de paiement"))?,
            next_date: i.next_date.parse().map_err(|_| bad("date"))?,
            every: i.every,
            unit: i.unit.parse().map_err(|_| bad("unité"))?,
            ordinal: i.ordinal,
            weekday: i.weekday,
            weekend: i.weekend.parse().map_err(|_| bad("règle de week-end"))?,
            remaining: i.remaining,
        })
    }
}

/// Les échéances, la plus proche d'abord.
#[tauri::command]
#[specta::specta]
pub fn schedules(state: State<'_, AppState>) -> CommandResult<Vec<releveo_db::ScheduleRow>> {
    Ok(db(&state)?.schedules(today())?)
}

/// Crée (`schedule_id` absent) ou modifie une échéance.
#[tauri::command]
#[specta::specta]
pub fn save_schedule(
    state: State<'_, AppState>,
    schedule_id: Option<u32>,
    input: ScheduleInput,
) -> CommandResult<()> {
    let edit = releveo_db::ScheduleEdit::try_from(input)?;
    db(&state)?.write(|w| match schedule_id {
        Some(id) => w.update_schedule(id.into(), &edit),
        None => w.create_schedule(&edit).map(|_| ()),
    })?;
    Ok(())
}

#[tauri::command]
#[specta::specta]
pub fn delete_schedule(state: State<'_, AppState>, schedule_id: u32) -> CommandResult<()> {
    db(&state)?.write(|w| w.delete_schedule(schedule_id.into()))?;
    Ok(())
}

/// Ne pas insérer la prochaine occurrence.
#[tauri::command]
#[specta::specta]
pub fn skip_schedule(state: State<'_, AppState>, schedule_id: u32) -> CommandResult<()> {
    db(&state)?.write(|w| w.skip_schedule(schedule_id.into()))?;
    Ok(())
}

/// Insère tout de suite la prochaine occurrence, à sa date.
#[tauri::command]
#[specta::specta]
pub fn insert_schedule_now(state: State<'_, AppState>, schedule_id: u32) -> CommandResult<()> {
    db(&state)?.write(|w| w.insert_schedule_now(schedule_id.into()))?;
    Ok(())
}

/// Insère les échéances arrivées jusqu'à aujourd'hui (appelé à l'ouverture).
#[tauri::command]
#[specta::specta]
pub fn insert_due_schedules(
    state: State<'_, AppState>,
) -> CommandResult<releveo_db::InsertedSchedules> {
    Ok(db(&state)?.write(|w| w.insert_due_schedules(today()))?)
}

// --- Comptes ---------------------------------------------------------------------

/// Les comptes, avec tout ce qui se modifie.
#[tauri::command]
#[specta::specta]
pub fn accounts_admin(state: State<'_, AppState>) -> CommandResult<Vec<releveo_db::AccountAdmin>> {
    Ok(db(&state)?.accounts_admin()?)
}

/// Compte saisi dans l'écran de gestion.
#[derive(Debug, serde::Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct AccountInput {
    pub name: String,
    /// `bank`, `checking`, `savings`, `cash`, `credit_card`, `asset`, `liability`
    pub kind: String,
    pub group_name: Option<String>,
    pub institution: Option<String>,
    pub number: Option<String>,
    /// Solde initial, en centimes.
    pub initial_balance: f64,
    /// Découvert autorisé, en centimes (négatif).
    pub overdraft_limit: Option<f64>,
    pub exclude_reports: bool,
    pub notes: Option<String>,
}

fn cents(value: f64, what: &str) -> CommandResult<releveo_core::Money> {
    if value.fract() != 0.0 || value.abs() > 9e15 {
        return Err(CommandError::new(format!("{what} invalide")));
    }
    Ok(releveo_core::Money::from_cents(value as i64))
}

impl TryFrom<AccountInput> for releveo_db::AccountEdit {
    type Error = CommandError;
    fn try_from(i: AccountInput) -> Result<Self, Self::Error> {
        Ok(releveo_db::AccountEdit {
            name: i.name,
            kind: i
                .kind
                .parse()
                .map_err(|_| CommandError::new("type de compte invalide"))?,
            group_name: clean(i.group_name),
            institution: clean(i.institution),
            number: clean(i.number),
            initial_balance: cents(i.initial_balance, "solde initial")?,
            overdraft_limit: i
                .overdraft_limit
                .map(|v| cents(v, "découvert autorisé"))
                .transpose()?,
            exclude_reports: i.exclude_reports,
            notes: clean(i.notes),
        })
    }
}

/// Crée un compte. Renvoie son identifiant.
#[tauri::command]
#[specta::specta]
pub fn create_account(state: State<'_, AppState>, input: AccountInput) -> CommandResult<u32> {
    let edit = input.try_into()?;
    let id = db(&state)?.write(|w| w.create_account(&edit))?;
    u32::try_from(id).map_err(|_| CommandError::new("identifiant hors limites"))
}

#[tauri::command]
#[specta::specta]
pub fn update_account(
    state: State<'_, AppState>,
    account_id: u32,
    input: AccountInput,
) -> CommandResult<()> {
    let edit = input.try_into()?;
    db(&state)?.write(|w| w.update_account(account_id.into(), &edit))?;
    Ok(())
}

/// Clôture (ou rouvre) un compte : son historique est conservé.
#[tauri::command]
#[specta::specta]
pub fn set_account_closed(
    state: State<'_, AppState>,
    account_id: u32,
    closed: bool,
) -> CommandResult<()> {
    db(&state)?.write(|w| w.set_account_closed(account_id.into(), closed))?;
    Ok(())
}

/// Range les comptes dans l'ordre donné.
#[tauri::command]
#[specta::specta]
pub fn reorder_accounts(state: State<'_, AppState>, account_ids: Vec<u32>) -> CommandResult<()> {
    let ids: Vec<Id> = account_ids.into_iter().map(Id::from).collect();
    db(&state)?.write(|w| w.reorder_accounts(&ids))?;
    Ok(())
}

/// Supprime un compte sans opération.
#[tauri::command]
#[specta::specta]
pub fn delete_account(state: State<'_, AppState>, account_id: u32) -> CommandResult<()> {
    db(&state)?.write(|w| w.delete_account(account_id.into()))?;
    Ok(())
}

// --- Sauvegardes -----------------------------------------------------------------

fn backups_dir(app: &tauri::AppHandle) -> CommandResult<std::path::PathBuf> {
    crate::backups_dir(app).map_err(|e| CommandError::new(e.to_string()))
}

fn io_error(e: impl std::fmt::Display) -> CommandError {
    CommandError::new(e.to_string())
}

fn stamped(dir: &std::path::Path, kind: &str) -> std::path::PathBuf {
    let stamp = chrono::Local::now().format("%Y-%m-%d_%Hh%Mm%Ss");
    dir.join(format!("{kind}_{stamp}.db"))
}

fn file_name(path: &std::path::Path) -> String {
    path.file_name()
        .map(|f| f.to_string_lossy().into_owned())
        .unwrap_or_default()
}

/// Les sauvegardes et le dossier où elles sont rangées.
#[derive(Debug, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct BackupsOverview {
    /// Dossier où vont les sauvegardes.
    pub dir: String,
    /// Dossier choisi par l'utilisateur, s'il y en a un.
    pub chosen: Option<String>,
    /// Le dossier choisi est introuvable (clé USB débranchée…) : les
    /// sauvegardes vont dans le dossier par défaut en attendant.
    pub chosen_missing: bool,
    /// Nombre de sauvegardes automatiques conservées.
    pub kept: u32,
    pub items: Vec<releveo_db::BackupInfo>,
}

#[tauri::command]
#[specta::specta]
pub fn backups(app: tauri::AppHandle) -> CommandResult<BackupsOverview> {
    let dir = backups_dir(&app)?;
    let chosen = crate::chosen_backups_dir(&app).map_err(io_error)?;
    Ok(BackupsOverview {
        items: releveo_db::list_backups(&dir)?,
        dir: dir.display().to_string(),
        chosen_missing: chosen.as_ref().is_some_and(|c| !c.is_dir()),
        chosen: chosen.map(|c| c.display().to_string()),
        kept: crate::AUTO_BACKUPS_KEPT,
    })
}

/// Sauvegarde le portefeuille maintenant. Renvoie le nom du fichier.
#[tauri::command]
#[specta::specta]
pub fn backup_now(state: State<'_, AppState>, app: tauri::AppHandle) -> CommandResult<String> {
    let path = stamped(&backups_dir(&app)?, "manuelle");
    db(&state)?.backup_to(&path)?;
    Ok(file_name(&path))
}

/// Sauvegarde faite juste avant d'installer une mise à jour de Releveo.
#[tauri::command]
#[specta::specta]
pub fn backup_before_update(
    state: State<'_, AppState>,
    app: tauri::AppHandle,
) -> CommandResult<String> {
    let path = stamped(&backups_dir(&app)?, "avant-mise-a-jour");
    db(&state)?.backup_to(&path)?;
    Ok(file_name(&path))
}

/// Remplace le portefeuille par une sauvegarde, après avoir sauvegardé l'état
/// actuel. Renvoie le nom de cette sauvegarde de sécurité.
#[tauri::command]
#[specta::specta]
pub fn restore_backup(
    state: State<'_, AppState>,
    app: tauri::AppHandle,
    file_name: String,
) -> CommandResult<String> {
    let dir = backups_dir(&app)?;
    let source = releveo_db::backup_path(&dir, &file_name)?;
    let safety = stamped(&dir, "avant-restauration");
    let mut db = db(&state)?;
    db.backup_to(&safety)?;
    db.restore_from(&source)?;
    Ok(self::file_name(&safety))
}

/// Range les sauvegardes dans ce dossier (OneDrive, clé USB…), ou de nouveau
/// à côté de la base (`None`). Fait aussitôt une première sauvegarde dans le
/// dossier choisi et renvoie son nom.
#[tauri::command]
#[specta::specta]
pub fn set_backups_dir(
    state: State<'_, AppState>,
    app: tauri::AppHandle,
    path: Option<String>,
) -> CommandResult<Option<String>> {
    let Some(path) = clean(path) else {
        crate::set_chosen_backups_dir(&app, None).map_err(io_error)?;
        return Ok(None);
    };
    let dir = std::path::PathBuf::from(path);
    if !dir.is_dir() {
        return Err(CommandError::new("ce dossier est introuvable"));
    }
    let backup = stamped(&dir, "manuelle");
    db(&state)?
        .backup_to(&backup)
        .map_err(|_| CommandError::new("impossible d'écrire dans ce dossier"))?;
    crate::set_chosen_backups_dir(&app, Some(&dir)).map_err(io_error)?;
    Ok(Some(file_name(&backup)))
}

/// Ouvre le dossier des sauvegardes dans l'Explorateur.
#[tauri::command]
#[specta::specta]
pub fn open_backups_folder(app: tauri::AppHandle) -> CommandResult<()> {
    use tauri_plugin_opener::OpenerExt;
    let dir = backups_dir(&app)?;
    std::fs::create_dir_all(&dir).map_err(io_error)?;
    app.opener()
        .open_path(dir.display().to_string(), None::<&str>)
        .map_err(io_error)
}

// --- Export -------------------------------------------------------------------------

fn write_export(path: &str, content: &str) -> CommandResult<()> {
    std::fs::write(path, content)
        .map_err(|e| CommandError::new(format!("impossible d'écrire le fichier : {e}")))
}

// --- Filtres favoris et export des rapports ----------------------------------------

/// Clé des filtres favoris de l'analyse, dans le portefeuille.
const SAVED_FILTERS: &str = "analyse.filtres-favoris";
/// Au plus tant de filtres favoris.
const SAVED_FILTERS_MAX: usize = 50;

/// Les filtres favoris de l'analyse : une liste JSON `[{ name, filter }]`,
/// gérée par l'interface (`[]` s'il n'y en a pas).
#[tauri::command]
#[specta::specta]
pub fn saved_filters(state: State<'_, AppState>) -> CommandResult<String> {
    Ok(db(&state)?
        .meta(SAVED_FILTERS)?
        .unwrap_or_else(|| "[]".to_owned()))
}

/// Enregistre les filtres favoris (liste JSON).
#[tauri::command]
#[specta::specta]
pub fn set_saved_filters(state: State<'_, AppState>, json: String) -> CommandResult<()> {
    let list: Vec<serde_json::Value> =
        serde_json::from_str(&json).map_err(|_| CommandError::new("liste de filtres illisible"))?;
    if list.len() > SAVED_FILTERS_MAX {
        return Err(CommandError::new(format!(
            "au plus {SAVED_FILTERS_MAX} filtres favoris"
        )));
    }
    Ok(db(&state)?.write(|w| w.set_meta(SAVED_FILTERS, &json))?)
}

/// Un champ CSV : entre guillemets s'il contient un séparateur, un guillemet
/// ou un retour à la ligne.
fn csv_field(text: &str) -> String {
    if text.contains([';', '"', '\n', '\r']) {
        format!("\"{}\"", text.replace('"', "\"\""))
    } else {
        text.to_owned()
    }
}

/// Écrit un rapport en CSV (lisible par Excel : `;`, UTF-8 avec BOM) : la
/// première ligne est l'en-tête. Le fichier doit finir par `.csv`. Renvoie le
/// nombre de lignes de données.
#[tauri::command]
#[specta::specta]
pub fn export_report_csv(path: String, rows: Vec<Vec<String>>) -> CommandResult<u32> {
    if !path.to_lowercase().ends_with(".csv") {
        return Err(CommandError::new("le fichier doit finir par .csv"));
    }
    let mut out = String::from("\u{feff}");
    for row in &rows {
        let line: Vec<String> = row.iter().map(|f| csv_field(f)).collect();
        out.push_str(&line.join(";"));
        out.push_str("\r\n");
    }
    write_export(&path, &out)?;
    Ok(rows.len().saturating_sub(1) as u32)
}

#[cfg(test)]
mod report_tests {
    use super::csv_field;

    #[test]
    fn champs_csv() {
        assert_eq!(csv_field("Courses"), "Courses");
        assert_eq!(csv_field("a;b"), "\"a;b\"");
        assert_eq!(csv_field("dit \"oui\""), "\"dit \"\"oui\"\"\"");
    }
}

// --- Listes : catégories, tiers, budget en CSV ------------------------------------

/// Exporte une liste en CSV : `categories`, `payees` ou `budget`. Renvoie le
/// nombre de lignes.
#[tauri::command]
#[specta::specta]
pub fn export_list_csv(
    state: State<'_, AppState>,
    list: String,
    path: String,
) -> CommandResult<u32> {
    use releveo_import::lists::{budget_csv, categories_csv, payees_csv};
    let snapshot = db(&state)?.snapshot()?;
    let content = match list.as_str() {
        "categories" => categories_csv(&snapshot),
        "payees" => payees_csv(&snapshot),
        "budget" => budget_csv(&snapshot),
        _ => return Err(CommandError::new("liste inconnue")),
    };
    write_export(&path, &content)?;
    Ok(content.lines().count().saturating_sub(1) as u32)
}

/// Importe une liste depuis un CSV : ajoute ce qui manque, sans rien
/// supprimer ni écraser (le budget du fichier est fixé tel quel).
#[tauri::command]
#[specta::specta]
pub fn import_list_csv(
    state: State<'_, AppState>,
    list: String,
    path: String,
) -> CommandResult<releveo_import::lists::ListImport> {
    use releveo_import::lists::{import_budget, import_categories, import_payees};
    let bytes = std::fs::read(&path)
        .map_err(|e| CommandError::new(format!("impossible de lire le fichier : {e}")))?;
    let text = String::from_utf8_lossy(&bytes);
    let mut db = db(&state)?;
    let categories = db.category_options()?;
    let payees = db.payee_options()?;
    Ok(match list.as_str() {
        "categories" => db.write(|w| import_categories(w, &text, &categories))?,
        "payees" => db.write(|w| import_payees(w, &text, &payees, &categories))?,
        "budget" => db.write(|w| import_budget(w, &text, &categories))?,
        _ => return Err(CommandError::new("liste inconnue")),
    })
}

/// Exporte tout le portefeuille au format HomeBank (`.xhb`), pour revenir à
/// HomeBank ou garder une copie lisible ailleurs. Renvoie le nombre d'opérations.
#[tauri::command]
#[specta::specta]
pub fn export_xhb(state: State<'_, AppState>, path: String) -> CommandResult<u32> {
    use releveo_import::export::{budget_year, to_xhb};
    let snapshot = db(&state)?.snapshot()?;
    write_export(&path, &to_xhb(&snapshot, budget_year(&snapshot, today())))?;
    Ok(snapshot.transactions.len() as u32)
}

/// Exporte tous les comptes au format QIF (Microsoft Money, Quicken, GnuCash…).
#[tauri::command]
#[specta::specta]
pub fn export_qif(state: State<'_, AppState>, path: String) -> CommandResult<u32> {
    let snapshot = db(&state)?.snapshot()?;
    write_export(&path, &releveo_import::export::to_qif(&snapshot))?;
    Ok(snapshot.transactions.len() as u32)
}

/// Exporte en CSV pour Excel : toutes les opérations, ou celles du filtre.
/// Renvoie le nombre d'opérations exportées.
#[tauri::command]
#[specta::specta]
pub fn export_csv(
    state: State<'_, AppState>,
    path: String,
    filter: Option<TransactionFilterInput>,
) -> CommandResult<u32> {
    let db = db(&state)?;
    let snapshot = db.snapshot()?;
    let only = match filter {
        Some(f) => Some(db.filtered_ids(&to_filter(f)?)?.into_iter().collect()),
        None => None,
    };
    drop(db);
    let count = only
        .as_ref()
        .map_or(snapshot.transactions.len(), std::collections::HashSet::len);
    write_export(
        &path,
        &releveo_import::export::to_csv(&snapshot, only.as_ref()),
    )?;
    Ok(count as u32)
}

// --- Import de relevés bancaires ---------------------------------------------------

use releveo_import::csv::{CsvFile, CsvMapping};

/// Réglage de l'import d'un CSV : la correspondance des colonnes et ce qu'il
/// faut pour la vérifier.
#[derive(Debug, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct CsvSetup {
    pub mapping: CsvMapping,
    /// Titres des colonnes, ou « Colonne 3 ».
    pub columns: Vec<String>,
    /// Les premières lignes du tableau.
    pub sample: Vec<Vec<String>>,
    /// Lignes sans date lisible, ignorées (titres, solde en bas…).
    pub ignored: u32,
    /// Correspondance retenue lors d'un import précédent de ce format.
    pub remembered: bool,
    /// Pourquoi le relevé n'a pas pu être lu avec cette correspondance.
    pub error: Option<String>,
}

/// Un fichier de relevé lu.
struct BankFile {
    format: &'static str,
    statements: Vec<releveo_core::bank::BankStatement>,
    csv: Option<CsvSetup>,
    /// Clé sous laquelle retenir la correspondance des colonnes d'un CSV.
    csv_key: Option<String>,
}

fn csv_key(signature: &str) -> String {
    format!("csv_format:{signature}")
}

fn read_error(e: &dyn std::fmt::Display) -> CommandError {
    CommandError::new(e.to_string())
}

/// Lit un relevé OFX, QIF ou CSV. Pour un CSV : la correspondance donnée,
/// sinon celle retenue pour ce format, sinon celle devinée.
fn read_bank_file(db: &Database, path: &str, csv: Option<CsvMapping>) -> CommandResult<BankFile> {
    use releveo_import::FileFormat;
    let ext = std::path::Path::new(path)
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or_default();
    let format = match FileFormat::from_extension(ext) {
        Some(f @ (FileFormat::Ofx | FileFormat::Qif | FileFormat::Csv)) => f,
        _ => {
            return Err(CommandError::new(
                "format non reconnu : choisis un relevé OFX, QIF ou CSV",
            ));
        }
    };
    let bytes = std::fs::read(path)
        .map_err(|e| CommandError::new(format!("impossible de lire le fichier : {e}")))?;
    let simple = |format, statements| BankFile {
        format,
        statements,
        csv: None,
        csv_key: None,
    };
    match format {
        FileFormat::Qif => Ok(simple(
            "QIF",
            releveo_import::parse_qif(&bytes).map_err(|e| read_error(&e))?,
        )),
        FileFormat::Csv => {
            let file = CsvFile::new(&bytes);
            let detection = file.detect().map_err(|e| read_error(&e))?;
            let key = csv_key(&detection.signature);
            let saved = db
                .meta(&key)?
                .and_then(|json| serde_json::from_str::<CsvMapping>(&json).ok())
                .filter(|m| file.fits(m));
            // Une correspondance qui ne va pas au fichier (séparateur changé)
            // est redevinée avec son séparateur.
            let mut problem = None;
            let (mapping, remembered) = match (csv, saved) {
                (Some(m), _) if file.fits(&m) => (m, false),
                (Some(m), _) => match file.detect_with(Some(&m.delimiter)) {
                    Ok(d) => (d.mapping, false),
                    Err(_) => {
                        problem = Some(
                            "avec ce séparateur, le fichier n'a qu'une colonne : séparateur deviné rétabli"
                                .to_owned(),
                        );
                        (detection.mapping.clone(), false)
                    }
                },
                (None, Some(m)) => (m, true),
                (None, None) => (detection.mapping.clone(), false),
            };
            let preview = file.preview(&mapping);
            let (statements, ignored, error) =
                match file.statement(&mapping, format!("csv:{}", detection.signature)) {
                    Ok(read) => (vec![read.statement], read.ignored, problem),
                    Err(e) => (Vec::new(), 0, Some(e.to_string())),
                };
            Ok(BankFile {
                format: "CSV",
                statements,
                csv: Some(CsvSetup {
                    mapping,
                    columns: preview.columns,
                    sample: preview.sample,
                    ignored,
                    remembered,
                    error,
                }),
                csv_key: Some(key),
            })
        }
        _ => Ok(simple(
            "OFX",
            releveo_import::parse_ofx(&bytes).map_err(|e| read_error(&e))?,
        )),
    }
}

/// Aperçu d'un fichier de relevé : un aperçu par compte qu'il contient.
#[derive(Debug, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct BankImportPreview {
    pub file_name: String,
    pub format: String,
    pub statements: Vec<releveo_db::StatementPreview>,
    /// Pour un CSV : la correspondance des colonnes utilisée.
    pub csv: Option<CsvSetup>,
}

/// Prépare l'import d'un relevé. `accounts[i]` force le compte du relevé `i`
/// (sinon, compte reconnu ou proposé). `csv` : correspondance des colonnes
/// choisie par l'utilisateur, pour un CSV.
#[tauri::command]
#[specta::specta]
pub fn bank_import_preview(
    state: State<'_, AppState>,
    path: String,
    accounts: Vec<Option<u32>>,
    csv: Option<CsvMapping>,
) -> CommandResult<BankImportPreview> {
    let db = db(&state)?;
    let file = read_bank_file(&db, &path, csv)?;
    let previews = file
        .statements
        .iter()
        .enumerate()
        .map(|(i, st)| {
            let account = accounts.get(i).copied().flatten().map(Id::from);
            db.bank_import_preview(st, account)
        })
        .collect::<Result<Vec<_>, _>>()?;
    Ok(BankImportPreview {
        file_name: std::path::Path::new(&path)
            .file_name()
            .map(|f| f.to_string_lossy().into_owned())
            .unwrap_or_default(),
        format: file.format.into(),
        statements: previews,
        csv: file.csv,
    })
}

/// Choix de l'utilisateur pour un relevé du fichier.
#[derive(Debug, serde::Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct StatementPlanInput {
    /// Position du relevé dans le fichier.
    pub statement: u32,
    pub account_id: u32,
    /// Associer ce compte bancaire au compte choisi.
    pub remember: bool,
    pub skip: Vec<u32>,
    pub force_new: Vec<u32>,
}

/// Importe les relevés choisis, en une seule fois : si l'un échoue, rien
/// n'est écrit. La correspondance des colonnes d'un CSV est retenue pour les
/// prochains fichiers du même format.
#[tauri::command]
#[specta::specta]
pub fn import_bank_file(
    state: State<'_, AppState>,
    path: String,
    plans: Vec<StatementPlanInput>,
    csv: Option<CsvMapping>,
) -> CommandResult<Vec<releveo_db::ImportOutcome>> {
    let mut db = db(&state)?;
    let file = read_bank_file(&db, &path, csv)?;
    if let Some(error) = file.csv.as_ref().and_then(|c| c.error.clone()) {
        return Err(CommandError::new(error));
    }
    let remembered = match (&file.csv_key, &file.csv) {
        (Some(key), Some(setup)) => Some((
            key.clone(),
            serde_json::to_string(&setup.mapping).map_err(|e| read_error(&e))?,
        )),
        _ => None,
    };
    Ok(db.write(|w| {
        let outcomes = plans
            .iter()
            .map(|p| {
                let st = file.statements.get(p.statement as usize).ok_or_else(|| {
                    releveo_db::DbError::Invalid("relevé introuvable dans le fichier".into())
                })?;
                w.import_bank_statement(
                    st,
                    &releveo_db::ImportPlan {
                        account_id: p.account_id.into(),
                        remember: p.remember,
                        skip: p.skip.clone(),
                        force_new: p.force_new.clone(),
                    },
                )
            })
            .collect::<Result<Vec<_>, _>>()?;
        if let Some((key, json)) = &remembered {
            w.set_meta(key, json)?;
        }
        Ok(outcomes)
    })?)
}

// --- Veille : abonnements et signalements (fiche technique 1) -------------

/// Signalements déjà vus (pour la pastille de l'onglet), et récurrences
/// écartées (« ce n'est pas un abonnement ») : des listes dans `meta`.
const VEILLE_SEEN: &str = "veille.vus";
const VEILLE_DISMISSED: &str = "veille.ecartes";

fn meta_keys(db: &Database, key: &str) -> CommandResult<Vec<String>> {
    Ok(db
        .meta(key)?
        .unwrap_or_default()
        .split(',')
        .filter(|s| !s.is_empty())
        .map(str::to_owned)
        .collect())
}

/// Abonnements et signalements de l'onglet Veille, calculés à la volée
/// (quelques millisecondes).
#[tauri::command]
#[specta::specta]
pub fn veille(state: State<'_, AppState>) -> CommandResult<VeilleView> {
    let db = db(&state)?;
    let dismissed = meta_keys(&db, VEILLE_DISMISSED)?;
    let seen = meta_keys(&db, VEILLE_SEEN)?;
    Ok(releveo_ai::view::veille_view(
        &db,
        today(),
        &dismissed,
        &seen,
    )?)
}

/// Les signalements affichés sont vus : la liste remplace la précédente, ce
/// qui oublie d'elle-même les signalements disparus.
#[tauri::command]
#[specta::specta]
pub fn set_veille_seen(state: State<'_, AppState>, keys: Vec<String>) -> CommandResult<()> {
    let mut keys = keys;
    keys.retain(|k| !k.contains(','));
    keys.sort();
    keys.dedup();
    Ok(db(&state)?.write(|w| w.set_meta(VEILLE_SEEN, &keys.join(",")))?)
}

/// « Ce n'est pas un abonnement » : ne plus le montrer.
#[tauri::command]
#[specta::specta]
pub fn dismiss_subscription(state: State<'_, AppState>, key: String) -> CommandResult<()> {
    if key.is_empty() || key.contains(',') {
        return Err(CommandError::new("abonnement inconnu"));
    }
    let mut db = db(&state)?;
    let mut list = meta_keys(&db, VEILLE_DISMISSED)?;
    if !list.contains(&key) {
        list.push(key);
    }
    list.sort();
    Ok(db.write(|w| w.set_meta(VEILLE_DISMISSED, &list.join(",")))?)
}
