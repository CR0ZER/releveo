//! Sauvegardes : une copie automatique par jour (faite à l'ouverture si elle
//! manque, remplacée à chaque fermeture), des copies à la demande, et la
//! restauration d'une copie.
//!
//! Les sauvegardes sont de simples fichiers SQLite dans un dossier, nommés
//! d'après leur origine : `auto_AAAA-MM-JJ.db`, `manuelle_…`,
//! `avant-restauration_…`, `avant-reinitialisation_…`, `avant-mise-a-jour_…`.

use std::path::{Path, PathBuf};
use std::time::Duration;

use chrono::{DateTime, Local, NaiveDate};
use rusqlite::{Connection, OpenFlags};
use serde::Serialize;
use specta::Type;

use crate::{Database, DbError, MIGRATIONS, Result};

/// Préfixe des sauvegardes automatiques quotidiennes.
const AUTO_PREFIX: &str = "auto_";

/// Une sauvegarde présente dans le dossier.
#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct BackupInfo {
    pub file_name: String,
    /// `auto`, `manuelle`, `avant-restauration`, `avant-reinitialisation`,
    /// `avant-mise-a-jour` ou `autre`.
    pub kind: String,
    /// Date de la copie (ISO 8601, heure locale).
    pub created_at: String,
    #[specta(type = specta_typescript::Number)]
    pub size: u64,
}

fn io_error(path: &Path, source: std::io::Error) -> DbError {
    DbError::Invalid(format!("« {} » : {source}", path.display()))
}

fn kind_of(file_name: &str) -> &'static str {
    for kind in [
        "auto",
        "manuelle",
        "avant-restauration",
        "avant-reinitialisation",
        "avant-mise-a-jour",
    ] {
        if file_name.starts_with(&format!("{kind}_")) {
            return kind;
        }
    }
    "autre"
}

/// Les sauvegardes du dossier, de la plus récente à la plus ancienne. Un
/// dossier absent est une liste vide.
pub fn list_backups(dir: &Path) -> Result<Vec<BackupInfo>> {
    let entries = match std::fs::read_dir(dir) {
        Ok(entries) => entries,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(Vec::new()),
        Err(e) => return Err(io_error(dir, e)),
    };
    let mut out = Vec::new();
    for entry in entries {
        let entry = entry.map_err(|e| io_error(dir, e))?;
        let file_name = entry.file_name().to_string_lossy().into_owned();
        let meta = entry.metadata().map_err(|e| io_error(&entry.path(), e))?;
        if !meta.is_file() || !file_name.ends_with(".db") {
            continue;
        }
        let modified: DateTime<Local> = meta
            .modified()
            .map_err(|e| io_error(&entry.path(), e))?
            .into();
        out.push(BackupInfo {
            kind: kind_of(&file_name).to_owned(),
            file_name,
            created_at: modified.format("%Y-%m-%dT%H:%M:%S").to_string(),
            size: meta.len(),
        });
    }
    out.sort_by(|a, b| {
        b.created_at
            .cmp(&a.created_at)
            .then(b.file_name.cmp(&a.file_name))
    });
    Ok(out)
}

/// Chemin d'une sauvegarde du dossier à partir de son nom, en refusant tout
/// ce qui sortirait du dossier.
pub fn backup_path(dir: &Path, file_name: &str) -> Result<PathBuf> {
    let plain = Path::new(file_name)
        .file_name()
        .is_some_and(|f| f == file_name);
    if !plain || !file_name.ends_with(".db") {
        return Err(DbError::Invalid(format!(
            "nom de sauvegarde invalide : « {file_name} »"
        )));
    }
    let path = dir.join(file_name);
    if !path.is_file() {
        return Err(DbError::Invalid(format!(
            "la sauvegarde « {file_name} » n'existe plus"
        )));
    }
    Ok(path)
}

/// Ne garde que les `keep` sauvegardes automatiques les plus récentes.
/// Renvoie le nombre de fichiers supprimés.
fn prune_auto(dir: &Path, keep: usize) -> Result<usize> {
    let mut autos: Vec<PathBuf> = std::fs::read_dir(dir)
        .map_err(|e| io_error(dir, e))?
        .filter_map(|e| e.ok())
        .map(|e| e.path())
        .filter(|p| {
            p.file_name()
                .and_then(|f| f.to_str())
                .is_some_and(|f| f.starts_with(AUTO_PREFIX) && f.ends_with(".db"))
        })
        .collect();
    // `auto_AAAA-MM-JJ.db` : l'ordre des noms est l'ordre des dates.
    autos.sort();
    let excess = autos.len().saturating_sub(keep);
    for path in &autos[..excess] {
        std::fs::remove_file(path).map_err(|e| io_error(path, e))?;
    }
    Ok(excess)
}

impl Database {
    /// Sauvegarde automatique du jour, si elle n'existe pas encore et que le
    /// portefeuille n'est pas vide ; puis ne garde que les `keep` plus
    /// récentes. Renvoie le chemin de la copie faite, le cas échéant.
    pub fn daily_backup(
        &self,
        dir: &Path,
        today: NaiveDate,
        keep: usize,
    ) -> Result<Option<PathBuf>> {
        let path = dir.join(format!("{AUTO_PREFIX}{}.db", today.format("%Y-%m-%d")));
        if path.exists() || self.is_empty()? {
            return Ok(None);
        }
        self.backup_to(&path)?;
        prune_auto(dir, keep.max(1))?;
        Ok(Some(path))
    }

    /// Sauvegarde de fermeture : remplace la copie automatique du jour par
    /// l'état actuel, pour qu'elle contienne tout le travail de la journée ;
    /// puis ne garde que les `keep` plus récentes.
    ///
    /// La copie est d'abord écrite à part, puis remplace l'ancienne d'un coup :
    /// une coupure pendant l'écriture laisse l'ancienne intacte.
    pub fn closing_backup(
        &self,
        dir: &Path,
        today: NaiveDate,
        keep: usize,
    ) -> Result<Option<PathBuf>> {
        if self.is_empty()? {
            return Ok(None);
        }
        let name = format!("{AUTO_PREFIX}{}", today.format("%Y-%m-%d"));
        let path = dir.join(format!("{name}.db"));
        let partial = dir.join(format!("{name}.en-cours"));
        if partial.exists() {
            std::fs::remove_file(&partial).map_err(|e| io_error(&partial, e))?;
        }
        self.backup_to(&partial)?;
        std::fs::rename(&partial, &path).map_err(|e| io_error(&path, e))?;
        prune_auto(dir, keep.max(1))?;
        Ok(Some(path))
    }

    /// Remplace tout le contenu de la base par celui d'une sauvegarde, puis
    /// met son schéma à jour si elle vient d'une version plus ancienne.
    ///
    /// La sauvegarde est d'abord vérifiée (intégrité, schéma Releveo, pas plus
    /// récente que l'app) : en cas de problème, la base n'est pas touchée.
    pub fn restore_from(&mut self, path: &Path) -> Result<()> {
        let src = Connection::open_with_flags(
            path,
            OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_NO_MUTEX,
        )?;
        let check: String = src
            .query_row("PRAGMA quick_check", [], |r| r.get(0))
            .map_err(|_| {
                DbError::Invalid("ce fichier n'est pas une base Releveo lisible".into())
            })?;
        if check != "ok" {
            return Err(DbError::Invalid(format!(
                "la sauvegarde est abîmée ({check})"
            )));
        }
        let is_releveo: bool = src.query_row(
            "SELECT EXISTS (SELECT 1 FROM sqlite_master WHERE type = 'table' AND name = 'meta')",
            [],
            |r| r.get(0),
        )?;
        if !is_releveo {
            return Err(DbError::Invalid(
                "ce fichier n'est pas une sauvegarde Releveo".into(),
            ));
        }
        let version: u32 = src.pragma_query_value(None, "user_version", |r| r.get(0))?;
        if version > self.schema_version()? {
            return Err(DbError::Invalid(
                "cette sauvegarde vient d'une version plus récente de Releveo".into(),
            ));
        }

        rusqlite::backup::Backup::new(&src, &mut self.conn)?.run_to_completion(
            256,
            Duration::ZERO,
            None,
        )?;
        MIGRATIONS.to_latest(&mut self.conn)?;
        Ok(())
    }
}
