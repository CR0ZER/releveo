//! L'historique du portefeuille, chargé une fois en mémoire pour les analyses.

use releveo_core::model::Id;
use releveo_db::{Database, HistoryOp, Result};

/// Un compte, réduit à ce que les analyses en utilisent.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HistoryAccount {
    pub id: Id,
    pub closed: bool,
    /// Exclu des relevés « Tous les comptes » et des analyses par l'utilisateur.
    pub excluded: bool,
}

/// Toutes les opérations et tous les comptes du portefeuille.
#[derive(Debug, Clone, Default)]
pub struct History {
    /// Dans l'ordre d'affichage.
    pub accounts: Vec<HistoryAccount>,
    /// Par date.
    pub ops: Vec<HistoryOp>,
}

impl History {
    pub fn load(db: &Database) -> Result<Self> {
        let accounts = db
            .accounts_admin()?
            .into_iter()
            .map(|a| HistoryAccount {
                id: a.id,
                closed: a.closed,
                excluded: a.exclude_reports,
            })
            .collect();
        Ok(History {
            accounts,
            ops: db.history()?,
        })
    }

    /// La base des analyses : les opérations qui comptent dans les soldes
    /// (ni annulées, ni rappels, ni en attente), hors virements entre
    /// comptes, sur les comptes que l'utilisateur n'a pas exclus.
    pub fn analysed(&self) -> impl Iterator<Item = &HistoryOp> {
        let excluded: Vec<Id> = self
            .accounts
            .iter()
            .filter(|a| a.excluded)
            .map(|a| a.id)
            .collect();
        self.ops.iter().filter(move |o| {
            o.status.counts() && !o.pending && !o.is_transfer && !excluded.contains(&o.account_id)
        })
    }
}
