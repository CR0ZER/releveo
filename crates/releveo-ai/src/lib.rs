//! Analyses automatiques de Releveo (« IA légère », nom interne ; « Veille »
//! dans l'interface) : des statistiques en Rust pur, sans modèle à
//! télécharger, qui tournent sur n'importe quel PC. Voir `docs/IA_LOCALE.md`
//! et les fiches techniques de `docs/fiches/`.
//!
//! Chaque analyse part de l'[`History`] du portefeuille et n'écrit jamais
//! dans la base : elle produit des propositions, que l'app présente.

pub mod anomaly;
mod dataset;
mod history;
mod metrics;
pub mod recurrence;
pub mod veille;
pub mod view;

pub use dataset::{AccountSpan, DatasetStats};
pub use history::{History, HistoryAccount, HistoryCategory};
pub use metrics::VeilleMetrics;
