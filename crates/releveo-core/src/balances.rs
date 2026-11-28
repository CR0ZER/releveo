//! Les 4 soldes d'un compte.

use chrono::NaiveDate;
use serde::Serialize;

use crate::Money;
use crate::model::{Entry, Status};

/// Les 4 soldes, du plus sûr au plus prévisionnel.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize)]
pub struct Balances {
    /// Solde initial + opérations rapprochées : doit égaler le dernier relevé vérifié.
    pub reconciled: Money,
    /// Solde initial + opérations rapprochées et pointées.
    pub cleared: Money,
    /// Solde initial + toutes les opérations jusqu'à aujourd'hui inclus.
    pub today: Money,
    /// Solde initial + toutes les opérations, y compris futures.
    pub future: Money,
}

/// Calcule les soldes d'un compte. Les rappels, les opérations annulées et
/// celles en attente d'approbation sont exclus.
pub fn balances<'a>(
    initial: Money,
    entries: impl IntoIterator<Item = &'a Entry>,
    today: NaiveDate,
) -> Balances {
    let mut b = Balances {
        reconciled: initial,
        cleared: initial,
        today: initial,
        future: initial,
    };
    for e in entries.into_iter().filter(|e| e.counts()) {
        b.future += e.amount;
        if e.date <= today {
            b.today += e.amount;
        }
        match e.status {
            Status::Reconciled => {
                b.reconciled += e.amount;
                b.cleared += e.amount;
            }
            Status::Cleared => b.cleared += e.amount,
            _ => {}
        }
    }
    b
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::entry;

    fn d(day: u32) -> NaiveDate {
        NaiveDate::from_ymd_opt(2026, 11, day).unwrap()
    }

    #[test]
    fn compte_vide_vaut_le_solde_initial() {
        let b = balances(Money::from_cents(10_000), [], d(15));
        assert_eq!(b.reconciled.cents(), 10_000);
        assert_eq!(b.future.cents(), 10_000);
    }

    #[test]
    fn les_quatre_soldes() {
        let entries = [
            entry(1, d(1), -1_000, Status::Reconciled),
            entry(2, d(5), -2_000, Status::Cleared),
            entry(3, d(10), -3_000, Status::None),
            entry(4, d(20), -4_000, Status::None), // future
        ];
        let b = balances(Money::from_cents(100_000), &entries, d(15));
        assert_eq!(b.reconciled.cents(), 99_000);
        assert_eq!(b.cleared.cents(), 97_000);
        assert_eq!(b.today.cents(), 94_000);
        assert_eq!(b.future.cents(), 90_000);
    }

    #[test]
    fn rappels_annulees_et_en_attente_exclus() {
        let mut pending = entry(3, d(3), -300, Status::Cleared);
        pending.pending = true;
        let entries = [
            entry(1, d(1), -100, Status::Remind),
            entry(2, d(2), -200, Status::Void),
            pending,
        ];
        let b = balances(Money::ZERO, &entries, d(15));
        assert_eq!(b, Balances::default());
    }
}
