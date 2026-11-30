//! Logique métier de Releveo.
//!
//! Ce crate ne dépend ni de Tauri ni de la base de données : tout ce qui est ici
//! se teste avec un simple `cargo test`, et pourra être réutilisé tel quel par
//! les outils de l'IA locale.

pub mod balances;
pub mod bank;
pub mod model;
pub mod money;
pub mod months;
pub mod rules;
pub mod schedule;

pub use balances::{Balances, balances};
pub use money::{Money, MoneyParseError};

/// Aides pour les tests des autres crates.
#[cfg(any(test, feature = "testing"))]
pub mod testing {
    use chrono::NaiveDate;

    use crate::Money;
    use crate::model::{Entry, Id, Status};

    /// Opération minimale du compte 1.
    pub fn entry(id: Id, date: NaiveDate, cents: i64, status: Status) -> Entry {
        Entry {
            id,
            account_id: 1,
            date,
            amount: Money::from_cents(cents),
            status,
            pending: false,
            category_id: None,
            is_transfer: false,
            splits: Vec::new(),
        }
    }
}
