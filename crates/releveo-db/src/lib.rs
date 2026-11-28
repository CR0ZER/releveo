//! Stockage SQLite de Releveo.
//!
//! La base est un simple fichier. Les migrations sont versionnées dans
//! `migrations/` et appliquées automatiquement à l'ouverture : la version du
//! schéma est stockée dans `PRAGMA user_version`.

use std::path::{Path, PathBuf};
use std::sync::LazyLock;

use rusqlite::Connection;
use rusqlite_migration::{M, Migrations};

/// Liste ordonnée des migrations. Ne jamais modifier une migration publiée :
/// toujours en ajouter une nouvelle à la fin.
static MIGRATIONS: LazyLock<Migrations<'static>> =
    LazyLock::new(|| Migrations::new(vec![M::up(include_str!("../migrations/0001_init.sql"))]));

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
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn les_migrations_sont_valides() {
        assert!(MIGRATIONS.validate().is_ok());
    }

    #[test]
    fn base_en_memoire_a_jour() {
        let db = Database::open_in_memory().unwrap();
        assert_eq!(db.schema_version().unwrap(), 1);
        assert!(db.created_at().unwrap().ends_with('Z'));
    }

    #[test]
    fn cree_le_fichier_et_ses_dossiers_puis_le_rouvre() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("sous-dossier").join("releveo.db");

        let created_at = {
            let db = Database::open(&path).unwrap();
            assert_eq!(db.path(), Some(path.as_path()));
            db.created_at().unwrap()
        };
        assert!(path.exists());

        // Réouverture : migrations déjà appliquées, données conservées.
        let db = Database::open(&path).unwrap();
        assert_eq!(db.schema_version().unwrap(), 1);
        assert_eq!(db.created_at().unwrap(), created_at);
    }
}
