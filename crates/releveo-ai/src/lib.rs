//! Analyses automatiques de Releveo (« IA légère », nom interne) : des
//! statistiques en Rust pur, sans modèle à télécharger, qui tournent sur
//! n'importe quel PC. Voir `docs/IA_LOCALE.md`.
//!
//! Chaque analyse part de l'[`History`] du portefeuille et n'écrit jamais
//! dans la base : elle produit des propositions, que l'app présente.

mod dataset;
mod history;

pub use dataset::{AccountSpan, DatasetStats};
pub use history::{History, HistoryAccount};
