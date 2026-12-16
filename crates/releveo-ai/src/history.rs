//! L'historique du portefeuille, chargé une fois en mémoire pour les analyses.

use std::collections::HashMap;

use chrono::NaiveDate;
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

/// Une catégorie, réduite à sa place dans l'arbre et à son sens.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HistoryCategory {
    pub id: Id,
    pub parent_id: Option<Id>,
    pub income: bool,
}

/// Toutes les opérations, tous les comptes et toutes les catégories.
#[derive(Debug, Clone, Default)]
pub struct History {
    /// Dans l'ordre d'affichage.
    pub accounts: Vec<HistoryAccount>,
    pub categories: Vec<HistoryCategory>,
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
        let categories = db
            .category_options()?
            .into_iter()
            .map(|c| HistoryCategory {
                id: c.id,
                parent_id: c.parent_id,
                income: c.kind == "income",
            })
            .collect();
        Ok(History {
            accounts,
            categories,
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

    /// La date de référence de chaque compte : sa dernière opération, sans
    /// dépasser `today`. Les analyses raisonnent à cette date plutôt qu'à la
    /// date du jour : un relevé pas encore importé ne doit pas faire croire
    /// que tous les abonnements se sont arrêtés.
    pub fn reference_dates(&self, today: NaiveDate) -> HashMap<Id, NaiveDate> {
        let mut out: HashMap<Id, NaiveDate> = HashMap::new();
        for o in self.analysed().filter(|o| o.date <= today) {
            let d = out.entry(o.account_id).or_insert(o.date);
            *d = (*d).max(o.date);
        }
        out
    }

    /// La date de référence du portefeuille : la dernière opération, tous
    /// comptes confondus, sans dépasser `today`.
    pub fn reference_date(&self, today: NaiveDate) -> Option<NaiveDate> {
        self.analysed()
            .filter(|o| o.date <= today)
            .map(|o| o.date)
            .max()
    }

    /// Pour chaque catégorie, sa catégorie principale (racine) : les totaux
    /// par catégorie se font à ce niveau.
    pub fn roots(&self) -> HashMap<Id, &HistoryCategory> {
        let by_id: HashMap<Id, &HistoryCategory> =
            self.categories.iter().map(|c| (c.id, c)).collect();
        self.categories
            .iter()
            .map(|c| {
                let mut current = c;
                // Deux niveaux au plus, mais on reste prudent face à une boucle.
                for _ in 0..8 {
                    match current.parent_id.and_then(|p| by_id.get(&p)) {
                        Some(parent) => current = parent,
                        None => break,
                    }
                }
                (c.id, current)
            })
            .collect()
    }
}
