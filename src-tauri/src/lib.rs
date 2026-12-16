//! Coquille Tauri de Releveo : ouvre la fenêtre, la base de données, et expose
//! à l'interface les commandes du cœur Rust.
//!
//! Les types TypeScript de ces commandes sont **générés** dans
//! `src/lib/bindings.ts` (tauri-specta) : l'interface ne peut pas se désynchroniser
//! du Rust.

mod commands;

use std::path::{Path, PathBuf};
use std::sync::Mutex;

use releveo_db::{Database, DbError};
use tauri::Manager;
use tauri_specta::{Builder, collect_commands};

/// Nom du fichier de la base, dans le dossier de données de l'application
/// (`%APPDATA%\com.releveo.desktop\` sous Windows).
const DB_FILE_NAME: &str = "releveo.db";

/// Nombre de sauvegardes automatiques conservées : une par jour d'utilisation.
pub const AUTO_BACKUPS_KEPT: u32 = 10;

/// Fichier qui retient le dossier des sauvegardes choisi. Il est à côté de la
/// base et non dedans : restaurer une sauvegarde ne doit pas le changer.
const BACKUPS_DIR_SETTING: &str = "dossier-sauvegardes.txt";

/// Dossier des sauvegardes par défaut, à côté de la base.
pub fn default_backups_dir(app: &tauri::AppHandle) -> tauri::Result<PathBuf> {
    Ok(app.path().app_data_dir()?.join("sauvegardes"))
}

/// Dossier choisi par l'utilisateur (OneDrive, clé USB…), s'il y en a un.
pub fn chosen_backups_dir(app: &tauri::AppHandle) -> tauri::Result<Option<PathBuf>> {
    let setting = app.path().app_data_dir()?.join(BACKUPS_DIR_SETTING);
    Ok(std::fs::read_to_string(setting)
        .ok()
        .map(|s| s.trim().to_owned())
        .filter(|s| !s.is_empty())
        .map(PathBuf::from))
}

/// Retient le dossier des sauvegardes, ou revient au dossier par défaut.
pub fn set_chosen_backups_dir(app: &tauri::AppHandle, dir: Option<&Path>) -> std::io::Result<()> {
    let data_dir = app.path().app_data_dir().map_err(std::io::Error::other)?;
    let setting = data_dir.join(BACKUPS_DIR_SETTING);
    match dir {
        Some(dir) => {
            std::fs::create_dir_all(&data_dir)?;
            std::fs::write(setting, dir.display().to_string())
        }
        None if setting.exists() => std::fs::remove_file(setting),
        None => Ok(()),
    }
}

/// Dossier où ranger les sauvegardes : celui choisi s'il est accessible (une
/// clé USB peut être débranchée), sinon le dossier par défaut.
pub fn backups_dir(app: &tauri::AppHandle) -> tauri::Result<PathBuf> {
    match chosen_backups_dir(app)? {
        Some(dir) if dir.is_dir() => Ok(dir),
        _ => default_backups_dir(app),
    }
}

/// État partagé entre les commandes.
pub struct AppState {
    pub db: Mutex<Database>,
}

/// La base n'a pas pu être ouverte au démarrage : l'app s'ouvre quand même et
/// l'explique, au lieu de se fermer sans rien dire.
#[derive(Debug, Clone, serde::Serialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct StartupProblem {
    /// La base vient d'une version plus récente de Releveo : il faut mettre à jour.
    pub newer_database: bool,
    pub message: String,
    /// Version de cette app.
    pub app_version: String,
    pub db_path: String,
}

/// Problème rencontré au démarrage, s'il y en a un.
pub struct Startup(pub Option<StartupProblem>);

/// Liste des commandes exposées à l'interface.
pub fn specta_builder() -> Builder<tauri::Wry> {
    Builder::<tauri::Wry>::new().commands(collect_commands![
        commands::startup_problem,
        commands::open_latest_release,
        commands::app_info,
        commands::wallet_stats,
        commands::accounts,
        commands::months,
        commands::month_detail,
        commands::years,
        commands::balance_history,
        commands::year_detail,
        commands::import_homebank,
        commands::reset_wallet,
        commands::categories,
        commands::set_status,
        commands::set_category,
        commands::reconcile_transactions,
        commands::set_flag,
        commands::approve_pending,
        commands::account_checks,
        commands::ignore_duplicate,
        commands::ignore_wrong_sign,
        commands::transfer_candidates,
        commands::transfer_issues,
        commands::link_as_transfer,
        commands::unlink_transfer,
        commands::align_transfer_amount,
        commands::statement_check,
        commands::reconcile_statement,
        commands::statement_start,
        commands::payees,
        commands::create_transaction,
        commands::update_transaction,
        commands::delete_transactions,
        commands::transaction_detail,
        commands::search_transactions,
        commands::edit_transactions,
        commands::categories_admin,
        commands::create_category,
        commands::update_category,
        commands::merge_categories,
        commands::delete_category,
        commands::create_payee,
        commands::update_payee,
        commands::merge_payees,
        commands::delete_unused_payees,
        commands::tags_admin,
        commands::create_tag,
        commands::rename_tag,
        commands::merge_tags,
        commands::delete_tag,
        commands::rules,
        commands::rule_preview,
        commands::rule_draft,
        commands::save_rule,
        commands::delete_rule,
        commands::reorder_rules,
        commands::apply_rules,
        commands::budget_view,
        commands::set_budget,
        commands::remove_budget,
        commands::filter_transactions,
        commands::schedules,
        commands::save_schedule,
        commands::delete_schedule,
        commands::skip_schedule,
        commands::insert_schedule_now,
        commands::insert_due_schedules,
        commands::accounts_admin,
        commands::create_account,
        commands::update_account,
        commands::set_account_closed,
        commands::reorder_accounts,
        commands::delete_account,
        commands::backups,
        commands::backup_now,
        commands::backup_before_update,
        commands::restore_backup,
        commands::open_backups_folder,
        commands::set_backups_dir,
        commands::export_xhb,
        commands::export_qif,
        commands::export_csv,
        commands::saved_filters,
        commands::set_saved_filters,
        commands::export_report_csv,
        commands::export_list_csv,
        commands::import_list_csv,
        commands::veille,
        commands::set_veille_seen,
        commands::dismiss_subscription,
        commands::bank_import_preview,
        commands::import_bank_file,
    ])
}

/// Écrit les types TypeScript des commandes dans `src/lib/bindings.ts`.
pub fn export_bindings(builder: &Builder<tauri::Wry>) {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../src/lib/bindings.ts");
    builder
        .export(
            specta_typescript::Typescript::default()
                .header("// Fichier généré par tauri-specta : ne pas modifier à la main.\n// @ts-nocheck\n/* eslint-disable */"),
            &path,
        )
        .expect("échec de l'export des bindings TypeScript");
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let builder = specta_builder();

    #[cfg(debug_assertions)]
    export_bindings(&builder);

    tauri::Builder::default()
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_updater::Builder::new().build())
        .plugin(tauri_plugin_process::init())
        .invoke_handler(builder.invoke_handler())
        .setup(move |app| {
            builder.mount_events(app);

            let data_dir = app.path().app_data_dir()?;
            let db_path = data_dir.join(DB_FILE_NAME);
            let db = match Database::open(&db_path) {
                Ok(db) => db,
                Err(e) => {
                    eprintln!("base impossible à ouvrir : {e}");
                    app.manage(Startup(Some(StartupProblem {
                        newer_database: matches!(e, DbError::TooNew { .. }),
                        message: e.to_string(),
                        app_version: env!("CARGO_PKG_VERSION").to_owned(),
                        db_path: db_path.display().to_string(),
                    })));
                    return Ok(());
                }
            };
            // Sauvegarde du jour à l'ouverture, si elle manque (l'app a pu
            // s'arrêter sans sauvegarder). Un échec ne doit pas empêcher
            // d'utiliser l'app.
            let today = chrono::Local::now().date_naive();
            let kept = AUTO_BACKUPS_KEPT as usize;
            if let Err(e) = db.daily_backup(&backups_dir(app.handle())?, today, kept) {
                eprintln!("sauvegarde automatique impossible : {e}");
            }
            app.manage(AppState { db: Mutex::new(db) });
            app.manage(Startup(None));
            Ok(())
        })
        .build(tauri::generate_context!())
        .expect("erreur au lancement de Releveo")
        .run(|app, event| {
            if let tauri::RunEvent::Exit = event {
                closing_backup(app);
            }
        });
}

/// À la fermeture : la copie du jour est remplacée par l'état actuel, pour
/// qu'elle contienne tout le travail de la journée.
fn closing_backup(app: &tauri::AppHandle) {
    let Some(state) = app.try_state::<AppState>() else {
        return;
    };
    let Ok(db) = state.db.lock() else { return };
    let today = chrono::Local::now().date_naive();
    let result = backups_dir(app).map_err(|e| e.to_string()).and_then(|dir| {
        db.closing_backup(&dir, today, AUTO_BACKUPS_KEPT as usize)
            .map_err(|e| e.to_string())
    });
    if let Err(e) = result {
        eprintln!("sauvegarde de fermeture impossible : {e}");
    }
}
