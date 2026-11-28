//! Commandes appelables depuis l'interface.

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

impl From<releveo_db::DbError> for CommandError {
    fn from(err: releveo_db::DbError) -> Self {
        CommandError {
            message: err.to_string(),
        }
    }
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
pub fn app_info(state: State<'_, AppState>) -> Result<AppInfo, CommandError> {
    let db = state.db.lock().map_err(|_| CommandError {
        message: "base de données indisponible".into(),
    })?;
    Ok(AppInfo {
        version: env!("CARGO_PKG_VERSION").to_owned(),
        db_path: db.path().map(|p| p.display().to_string()),
        schema_version: db.schema_version()?,
        db_created_at: db.created_at()?,
    })
}
