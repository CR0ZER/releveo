//! Coquille Tauri de Releveo : ouvre la fenêtre, la base de données, et expose
//! à l'interface les commandes du cœur Rust.
//!
//! Les types TypeScript de ces commandes sont **générés** dans
//! `src/lib/bindings.ts` (tauri-specta) : l'interface ne peut pas se désynchroniser
//! du Rust.

mod commands;

use std::sync::Mutex;

use releveo_db::Database;
use tauri::Manager;
use tauri_specta::{Builder, collect_commands};

/// Nom du fichier de la base, dans le dossier de données de l'application
/// (`%APPDATA%\com.releveo.desktop\` sous Windows).
const DB_FILE_NAME: &str = "releveo.db";

/// Nombre de sauvegardes automatiques quotidiennes conservées.
pub const AUTO_BACKUPS_KEPT: u32 = 30;

/// Dossier des sauvegardes, à côté de la base.
pub fn backups_dir(app: &tauri::AppHandle) -> tauri::Result<std::path::PathBuf> {
    Ok(app.path().app_data_dir()?.join("sauvegardes"))
}

/// État partagé entre les commandes.
pub struct AppState {
    pub db: Mutex<Database>,
}

/// Liste des commandes exposées à l'interface.
pub fn specta_builder() -> Builder<tauri::Wry> {
    Builder::<tauri::Wry>::new().commands(collect_commands![
        commands::app_info,
        commands::wallet_stats,
        commands::accounts,
        commands::months,
        commands::month_detail,
        commands::import_homebank,
        commands::reset_wallet,
        commands::categories,
        commands::set_status,
        commands::set_category,
        commands::reconcile_transactions,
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
        commands::year_view,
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
        commands::restore_backup,
        commands::open_backups_folder,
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
        .invoke_handler(builder.invoke_handler())
        .setup(move |app| {
            builder.mount_events(app);

            let data_dir = app.path().app_data_dir()?;
            let db = Database::open(data_dir.join(DB_FILE_NAME))?;
            // Sauvegarde du jour, à l'ouverture. Un échec ne doit pas
            // empêcher d'utiliser l'app.
            let today = chrono::Local::now().date_naive();
            let kept = AUTO_BACKUPS_KEPT as usize;
            if let Err(e) = db.daily_backup(&backups_dir(app.handle())?, today, kept) {
                eprintln!("sauvegarde automatique impossible : {e}");
            }
            app.manage(AppState { db: Mutex::new(db) });
            Ok(())
        })
        .run(tauri::generate_context!())
        .expect("erreur au lancement de Releveo");
}
