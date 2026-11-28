//! Montants monétaires.
//!
//! Un montant est stocké en **centimes** dans un entier signé 64 bits : jamais de
//! nombres à virgule, donc aucune erreur d'arrondi (0,10 + 0,20 vaut exactement 0,30).

use std::fmt;
use std::iter::Sum;
use std::ops::{Add, AddAssign, Neg, Sub, SubAssign};
use std::str::FromStr;

use serde::{Deserialize, Serialize};

/// Montant en centimes. Négatif = dépense, positif = revenu.
#[derive(
    Debug, Clone, Copy, Default, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize,
)]
#[serde(transparent)]
pub struct Money(i64);

impl Money {
    pub const ZERO: Money = Money(0);

    pub const fn from_cents(cents: i64) -> Self {
        Money(cents)
    }

    pub const fn cents(self) -> i64 {
        self.0
    }

    pub const fn is_negative(self) -> bool {
        self.0 < 0
    }

    pub const fn abs(self) -> Self {
        Money(self.0.abs())
    }
}

impl Add for Money {
    type Output = Money;
    fn add(self, rhs: Money) -> Money {
        Money(self.0 + rhs.0)
    }
}

impl AddAssign for Money {
    fn add_assign(&mut self, rhs: Money) {
        self.0 += rhs.0;
    }
}

impl Sub for Money {
    type Output = Money;
    fn sub(self, rhs: Money) -> Money {
        Money(self.0 - rhs.0)
    }
}

impl SubAssign for Money {
    fn sub_assign(&mut self, rhs: Money) {
        self.0 -= rhs.0;
    }
}

impl Neg for Money {
    type Output = Money;
    fn neg(self) -> Money {
        Money(-self.0)
    }
}

impl Sum for Money {
    fn sum<I: Iterator<Item = Money>>(iter: I) -> Money {
        iter.fold(Money::ZERO, Add::add)
    }
}

/// Affichage technique, indépendant de la langue : `-1234.56`.
/// Le formatage pour l'utilisateur (`-1 234,56 €`) est fait par l'interface.
impl fmt::Display for Money {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let sign = if self.0 < 0 { "-" } else { "" };
        let abs = self.0.unsigned_abs();
        write!(f, "{sign}{}.{:02}", abs / 100, abs % 100)
    }
}

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum MoneyParseError {
    #[error("montant vide")]
    Empty,
    #[error("montant invalide : « {0} »")]
    Invalid(String),
    #[error("plus de deux décimales : « {0} »")]
    TooManyDecimals(String),
    #[error("montant trop grand : « {0} »")]
    Overflow(String),
}

/// Lit un montant écrit par un humain ou un fichier bancaire.
///
/// Accepte `12`, `-12,5`, `+12.50`, `1 234,56`, `1234.56`.
/// Le dernier `,` ou `.` est le séparateur décimal ; les espaces (y compris
/// insécables) sont ignorés.
impl FromStr for Money {
    type Err = MoneyParseError;

    fn from_str(input: &str) -> Result<Self, Self::Err> {
        let cleaned: String = input
            .chars()
            .filter(|c| !c.is_whitespace() && *c != '\u{202F}')
            .collect();
        if cleaned.is_empty() {
            return Err(MoneyParseError::Empty);
        }

        let (negative, digits) = match cleaned.as_bytes()[0] {
            b'-' => (true, &cleaned[1..]),
            b'+' => (false, &cleaned[1..]),
            _ => (false, cleaned.as_str()),
        };

        let (int_part, frac_part) = match digits.rfind([',', '.']) {
            Some(pos) => (&digits[..pos], &digits[pos + 1..]),
            None => (digits, ""),
        };

        let valid = |s: &str| s.chars().all(|c| c.is_ascii_digit());
        if (int_part.is_empty() && frac_part.is_empty()) || !valid(int_part) || !valid(frac_part) {
            return Err(MoneyParseError::Invalid(input.to_owned()));
        }
        if frac_part.len() > 2 {
            return Err(MoneyParseError::TooManyDecimals(input.to_owned()));
        }

        let overflow = || MoneyParseError::Overflow(input.to_owned());
        let units: i64 = if int_part.is_empty() {
            0
        } else {
            int_part.parse().map_err(|_| overflow())?
        };
        let frac: i64 = format!("{frac_part:0<2}").parse().unwrap_or(0);
        let cents = units
            .checked_mul(100)
            .and_then(|c| c.checked_add(frac))
            .ok_or_else(overflow)?;

        Ok(Money(if negative { -cents } else { cents }))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse(s: &str) -> Money {
        s.parse().unwrap()
    }

    #[test]
    fn pas_d_erreur_d_arrondi() {
        assert_eq!(parse("0.10") + parse("0.20"), parse("0.30"));
    }

    #[test]
    fn lit_les_formats_courants() {
        assert_eq!(parse("12"), Money::from_cents(1200));
        assert_eq!(parse("-12,5"), Money::from_cents(-1250));
        assert_eq!(parse("+12.50"), Money::from_cents(1250));
        assert_eq!(parse("1 234,56"), Money::from_cents(123_456));
        assert_eq!(parse("1\u{a0}234,56"), Money::from_cents(123_456));
        assert_eq!(parse(",99"), Money::from_cents(99));
        assert_eq!(parse("-0,05"), Money::from_cents(-5));
    }

    #[test]
    fn refuse_les_formats_invalides() {
        assert_eq!("".parse::<Money>(), Err(MoneyParseError::Empty));
        assert!(matches!(
            "12,345".parse::<Money>(),
            Err(MoneyParseError::TooManyDecimals(_))
        ));
        assert!(matches!(
            "12a".parse::<Money>(),
            Err(MoneyParseError::Invalid(_))
        ));
        assert!(matches!(
            "-".parse::<Money>(),
            Err(MoneyParseError::Invalid(_))
        ));
        assert!(matches!(
            "99999999999999999999".parse::<Money>(),
            Err(MoneyParseError::Overflow(_))
        ));
    }

    #[test]
    fn affichage_technique() {
        assert_eq!(Money::from_cents(-123_456).to_string(), "-1234.56");
        assert_eq!(Money::from_cents(5).to_string(), "0.05");
        assert_eq!(Money::ZERO.to_string(), "0.00");
    }

    #[test]
    fn somme() {
        let total: Money = [1050, -320, 15].into_iter().map(Money::from_cents).sum();
        assert_eq!(total, Money::from_cents(745));
    }
}
