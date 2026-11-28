//! Types du domaine : comptes, opérations, catégories…
//!
//! Les énumérations ont une représentation texte stable (`as_str` / `parse`),
//! celle qui est stockée en base.

use std::fmt;
use std::str::FromStr;

use chrono::{Datelike, NaiveDate};
use serde::{Deserialize, Serialize};

use crate::Money;

pub type Id = i64;

/// Erreur de lecture d'une valeur d'énumération inconnue.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("valeur inconnue pour {kind} : « {value} »")]
pub struct UnknownValue {
    pub kind: &'static str,
    pub value: String,
}

/// Déclare une énumération avec sa représentation texte en base.
macro_rules! text_enum {
    ($(#[$meta:meta])* $name:ident, $label:literal { $($(#[$vmeta:meta])* $variant:ident => $text:literal),+ $(,)? }) => {
        $(#[$meta])*
        #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
        #[serde(rename_all = "snake_case")]
        pub enum $name { $($(#[$vmeta])* $variant),+ }

        impl $name {
            pub const ALL: &'static [$name] = &[$($name::$variant),+];

            pub const fn as_str(self) -> &'static str {
                match self { $($name::$variant => $text),+ }
            }
        }

        impl FromStr for $name {
            type Err = UnknownValue;
            fn from_str(s: &str) -> Result<Self, Self::Err> {
                match s {
                    $($text => Ok($name::$variant),)+
                    _ => Err(UnknownValue { kind: $label, value: s.to_owned() }),
                }
            }
        }

        impl fmt::Display for $name {
            fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                f.write_str(self.as_str())
            }
        }
    };
}

text_enum!(
    /// Type de compte (classement visuel, sans comportement particulier).
    AccountKind, "type de compte" {
        Bank => "bank",
        Cash => "cash",
        Asset => "asset",
        CreditCard => "credit_card",
        Liability => "liability",
        Checking => "checking",
        Savings => "savings",
    }
);

text_enum!(
    /// Statut d'une opération.
    Status, "statut" {
        /// Saisie, pas encore vue par la banque.
        None => "none",
        /// Pointée : la banque l'a enregistrée.
        Cleared => "cleared",
        /// Rapprochée : vérifiée sur le relevé.
        Reconciled => "reconciled",
        /// Rappel (argent prêté, facture à suivre) : exclue des soldes.
        Remind => "remind",
        /// Annulée : ignorée partout.
        Void => "void",
    }
);

impl Status {
    /// Compte dans les soldes et les totaux.
    pub const fn counts(self) -> bool {
        !matches!(self, Status::Remind | Status::Void)
    }
}

text_enum!(
    /// Moyen de paiement.
    Payment, "moyen de paiement" {
        None => "none",
        CreditCard => "credit_card",
        Check => "check",
        Cash => "cash",
        BankTransfer => "bank_transfer",
        InternalTransfer => "internal_transfer",
        DebitCard => "debit_card",
        StandingOrder => "standing_order",
        ElectronicPayment => "electronic_payment",
        Deposit => "deposit",
        Fee => "fee",
        DirectDebit => "direct_debit",
        MobilePhone => "mobile_phone",
    }
);

text_enum!(
    /// Sens d'une catégorie.
    CategoryKind, "sens de catégorie" {
        Expense => "expense",
        Income => "income",
    }
);

text_enum!(
    /// Origine de la catégorie d'une opération.
    CategorySource, "origine de catégorie" {
        Manual => "manual",
        Rule => "rule",
        Import => "import",
        Ai => "ai",
    }
);

text_enum!(
    /// Drapeau de couleur.
    Flag, "drapeau" {
        Red => "red",
        Orange => "orange",
        Yellow => "yellow",
        Green => "green",
        Blue => "blue",
        Purple => "purple",
    }
);

text_enum!(
    /// Unité de récurrence d'une échéance.
    RecurrenceUnit, "unité de récurrence" {
        Day => "day",
        Week => "week",
        Month => "month",
        Year => "year",
    }
);

text_enum!(
    /// Que faire quand une échéance tombe un week-end.
    WeekendRule, "règle de week-end" {
        Possible => "possible",
        Before => "before",
        After => "after",
    }
);

text_enum!(
    /// Mode d'application d'une affectation automatique.
    AssignMode, "mode d'affectation" {
        Off => "off",
        IfEmpty => "if_empty",
        Overwrite => "overwrite",
    }
);

text_enum!(
    /// Champ cherché par une règle d'affectation.
    RuleField, "champ de règle" {
        Memo => "memo",
        Payee => "payee",
    }
);

text_enum!(
    /// Origine d'un relevé mensuel.
    StatementSource, "origine de relevé" {
        HomeBank => "homebank",
        Ofx => "ofx",
        Qif => "qif",
        Csv => "csv",
        Manual => "manual",
    }
);

/// Un mois civil, par exemple novembre 2026 (`2026-11`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(into = "String", try_from = "String")]
pub struct YearMonth {
    year: i32,
    month: u32,
}

impl YearMonth {
    pub fn new(year: i32, month: u32) -> Option<Self> {
        (1..=12)
            .contains(&month)
            .then_some(YearMonth { year, month })
    }

    pub fn of(date: NaiveDate) -> Self {
        YearMonth {
            year: date.year(),
            month: date.month(),
        }
    }

    pub const fn year(self) -> i32 {
        self.year
    }

    pub const fn month(self) -> u32 {
        self.month
    }

    pub fn first_day(self) -> NaiveDate {
        NaiveDate::from_ymd_opt(self.year, self.month, 1).expect("mois valide")
    }

    pub fn last_day(self) -> NaiveDate {
        self.next().first_day().pred_opt().expect("date valide")
    }

    pub fn contains(self, date: NaiveDate) -> bool {
        YearMonth::of(date) == self
    }

    pub fn next(self) -> Self {
        self.add_months(1)
    }

    pub fn prev(self) -> Self {
        self.add_months(-1)
    }

    /// Ajoute (ou retire) des mois.
    pub fn add_months(self, delta: i32) -> Self {
        let index = self.year * 12 + self.month as i32 - 1 + delta;
        YearMonth {
            year: index.div_euclid(12),
            month: index.rem_euclid(12) as u32 + 1,
        }
    }
}

impl fmt::Display for YearMonth {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{:04}-{:02}", self.year, self.month)
    }
}

impl FromStr for YearMonth {
    type Err = UnknownValue;
    fn from_str(s: &str) -> Result<Self, Self::Err> {
        let err = || UnknownValue {
            kind: "mois",
            value: s.to_owned(),
        };
        let (y, m) = s.split_once('-').ok_or_else(err)?;
        let year = y.parse().map_err(|_| err())?;
        let month = m.parse().map_err(|_| err())?;
        YearMonth::new(year, month).ok_or_else(err)
    }
}

impl From<YearMonth> for String {
    fn from(value: YearMonth) -> Self {
        value.to_string()
    }
}

impl TryFrom<String> for YearMonth {
    type Error = UnknownValue;
    fn try_from(value: String) -> Result<Self, Self::Error> {
        value.parse()
    }
}

/// Ventilation d'une opération sur une catégorie.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Split {
    pub category_id: Option<Id>,
    pub amount: Money,
    pub memo: Option<String>,
}

/// Ce dont les calculs (soldes, totaux) ont besoin d'une opération.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Entry {
    pub id: Id,
    pub account_id: Id,
    pub date: NaiveDate,
    pub amount: Money,
    pub status: Status,
    pub pending: bool,
    pub category_id: Option<Id>,
    /// Virement interne : exclu des entrées / sorties.
    pub is_transfer: bool,
    pub splits: Vec<Split>,
}

impl Entry {
    /// Compte dans les soldes : ni rappel, ni annulée, ni en attente.
    pub fn counts(&self) -> bool {
        self.status.counts() && !self.pending
    }

    /// Montants par catégorie : les ventilations si elles existent, sinon
    /// l'opération entière.
    pub fn category_amounts(&self) -> Vec<(Option<Id>, Money)> {
        if self.splits.is_empty() {
            vec![(self.category_id, self.amount)]
        } else {
            self.splits
                .iter()
                .map(|s| (s.category_id, s.amount))
                .collect()
        }
    }
}

/// Catégorie (deux niveaux : une catégorie principale et ses sous-catégories).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Category {
    pub id: Id,
    pub parent_id: Option<Id>,
    pub name: String,
    pub kind: CategoryKind,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn enums_aller_retour_texte() {
        for s in Status::ALL {
            assert_eq!(s.as_str().parse::<Status>(), Ok(*s));
        }
        for p in Payment::ALL {
            assert_eq!(p.as_str().parse::<Payment>(), Ok(*p));
        }
        assert!("inconnu".parse::<AccountKind>().is_err());
    }

    #[test]
    fn mois_calculs() {
        let nov = YearMonth::new(2026, 11).unwrap();
        assert_eq!(nov.to_string(), "2026-11");
        assert_eq!(nov.next().to_string(), "2026-12");
        assert_eq!(nov.add_months(2).to_string(), "2027-01");
        assert_eq!(nov.add_months(-11).to_string(), "2025-12");
        assert_eq!(
            nov.last_day(),
            NaiveDate::from_ymd_opt(2026, 11, 30).unwrap()
        );
        assert_eq!(
            YearMonth::new(2028, 2).unwrap().last_day(),
            NaiveDate::from_ymd_opt(2028, 2, 29).unwrap()
        );
        assert_eq!("2026-11".parse::<YearMonth>(), Ok(nov));
        assert!("2026-13".parse::<YearMonth>().is_err());
        assert!(YearMonth::new(2026, 12).unwrap() > nov);
    }

    #[test]
    fn statuts_qui_comptent() {
        assert!(Status::None.counts());
        assert!(Status::Reconciled.counts());
        assert!(!Status::Remind.counts());
        assert!(!Status::Void.counts());
    }
}
