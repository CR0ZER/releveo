//! Logique métier de Releveo.
//!
//! Ce crate ne dépend ni de Tauri ni de la base de données : tout ce qui est ici
//! se teste avec un simple `cargo test`, et pourra être réutilisé tel quel par
//! les outils de l'IA locale.

pub mod money;

pub use money::{Money, MoneyParseError};
