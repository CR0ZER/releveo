//! Rapport d'import : ce qui a été importé, les soldes obtenus, et les écarts
//! détectés (jamais corrigés en silence).

use releveo_db::{AccountSummary, WalletStats};
use serde::Serialize;
use specta::Type;

/// Type d'écart détecté pendant un import.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Type)]
#[serde(rename_all = "snake_case")]
pub enum AnomalyKind {
    /// Date, montant ou nombre illisible (remplacé par une valeur neutre).
    UnreadableValue,
    /// Code inconnu (statut, type de compte, moyen de paiement…).
    UnknownCode,
    /// Référence vers un compte, une catégorie, un tiers… inexistant.
    MissingReference,
    /// Ventilation dont la somme diffère du montant de l'opération.
    UnbalancedSplit,
    /// Virement interne sans contrepartie, ou avec plusieurs.
    UnpairedTransfer,
    /// Élément non pris en charge, ignoré.
    Ignored,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Type)]
pub struct Anomaly {
    pub kind: AnomalyKind,
    pub detail: String,
}

impl Anomaly {
    pub fn new(kind: AnomalyKind, detail: impl Into<String>) -> Self {
        Anomaly {
            kind,
            detail: detail.into(),
        }
    }
}

/// Résultat d'un import réussi.
#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct ImportReport {
    /// Version du format du fichier importé.
    pub file_version: String,
    pub stats: WalletStats,
    /// Les comptes et leurs 4 soldes, à comparer avec HomeBank.
    pub accounts: Vec<AccountSummary>,
    pub anomalies: Vec<Anomaly>,
}
