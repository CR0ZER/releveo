//! Outils communs aux lecteurs de relevés : encodage, dates, montants.

use chrono::NaiveDate;
use releveo_core::Money;
use serde::{Deserialize, Serialize};
use specta::Type;

/// Texte du fichier : UTF-8 s'il est valide, sinon Windows-1252 (le jeu de
/// caractères de la plupart des banques françaises et de Microsoft Money).
pub(crate) fn decode(bytes: &[u8]) -> String {
    let bytes = bytes.strip_prefix(b"\xEF\xBB\xBF").unwrap_or(bytes);
    match std::str::from_utf8(bytes) {
        Ok(s) => s.to_owned(),
        Err(_) => bytes.iter().map(|&b| cp1252(b)).collect(),
    }
}

fn cp1252(b: u8) -> char {
    const HIGH: [char; 32] = [
        '€', '\u{81}', '‚', 'ƒ', '„', '…', '†', '‡', 'ˆ', '‰', 'Š', '‹', 'Œ', '\u{8D}', 'Ž',
        '\u{8F}', '\u{90}', '‘', '’', '“', '”', '•', '–', '—', '˜', '™', 'š', '›', 'œ', '\u{9D}',
        'ž', 'Ÿ',
    ];
    match b {
        0x80..=0x9F => HIGH[usize::from(b - 0x80)],
        _ => char::from(b),
    }
}

/// Ordre du jour, du mois et de l'année dans une date écrite en chiffres.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "snake_case")]
pub enum DateOrder {
    /// 31/12/2026, à la française.
    Dmy,
    /// 12/31/2026, à l'américaine.
    Mdy,
    /// 2026-12-31.
    Ymd,
}

/// Les nombres d'une date : `3/11'26` → `["3", "11", "26"]`. Une date collée
/// sur 8 chiffres est découpée (`20261103`, ou `03112026`).
fn date_parts(value: &str) -> Vec<&str> {
    let value = value.trim();
    if value.len() == 8 && value.bytes().all(|b| b.is_ascii_digit()) {
        return if value.starts_with("19") || value.starts_with("20") {
            vec![&value[..4], &value[4..6], &value[6..]]
        } else {
            vec![&value[..2], &value[2..4], &value[4..]]
        };
    }
    value
        .split(|c: char| !c.is_ascii_digit())
        .filter(|p| !p.is_empty())
        .take(3)
        .collect()
}

/// Année sur 2 chiffres : 00 à 69 → 2000 à 2069, 70 à 99 → 1970 à 1999.
fn full_year(y: &str) -> Option<i32> {
    let n: i32 = y.parse().ok()?;
    Some(match y.len() {
        4 => n,
        1 | 2 if n < 70 => 2000 + n,
        1 | 2 => 1900 + n,
        _ => return None,
    })
}

/// Lit une date écrite en chiffres, quel que soit le séparateur (`/`, `.`,
/// `-`, l'apostrophe des QIF : `1/2'26`). Une année en tête l'emporte sur
/// l'ordre demandé.
pub(crate) fn parse_date(value: &str, order: DateOrder) -> Option<NaiveDate> {
    let parts = date_parts(value);
    let [a, b, c] = parts.as_slice() else {
        return None;
    };
    let (y, m, d) = if a.len() == 4 {
        (*a, *b, *c)
    } else {
        match order {
            DateOrder::Dmy | DateOrder::Ymd => (*c, *b, *a),
            DateOrder::Mdy => (*c, *a, *b),
        }
    };
    NaiveDate::from_ymd_opt(full_year(y)?, m.parse().ok()?, d.parse().ok()?)
}

/// Devine l'ordre des dates d'après toutes les valeurs : un premier nombre
/// au-dessus de 12 signe une date à la française, un deuxième au-dessus de 12
/// une date à l'américaine. Sans indice, à la française.
pub(crate) fn detect_date_order<'a>(values: impl IntoIterator<Item = &'a str>) -> DateOrder {
    let (mut dmy, mut mdy, mut ymd) = (0, 0, 0);
    for v in values {
        let parts = date_parts(v);
        let [a, b, _] = parts.as_slice() else {
            continue;
        };
        let n = |s: &str| s.parse::<u32>().unwrap_or(0);
        if a.len() == 4 {
            ymd += 1;
        } else if n(a) > 12 {
            dmy += 1;
        } else if n(b) > 12 {
            mdy += 1;
        }
    }
    if ymd > dmy + mdy {
        DateOrder::Ymd
    } else if mdy > dmy {
        DateOrder::Mdy
    } else {
        DateOrder::Dmy
    }
}

/// Séparateur décimal d'un montant.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "snake_case")]
pub enum Decimal {
    /// 1 234,56
    Comma,
    /// 1,234.56
    Point,
}

/// Lit un montant : `-1 234,56`, `1.234,56 €`, `(12.30)`, `12,30-`, `+5`.
/// Sans séparateur décimal imposé, il est deviné : le dernier des deux s'il y
/// en a deux, sinon une virgule ou un point suivi de 1 ou 2 chiffres.
pub(crate) fn parse_money(value: &str, decimal: Option<Decimal>) -> Option<Money> {
    let value = value.trim();
    let mut negative = false;
    let mut body = String::with_capacity(value.len());
    for c in value.chars() {
        match c {
            '0'..='9' | ',' | '.' => body.push(c),
            '-' | '−' | '(' => negative = true,
            _ => {} // espaces, €, $, +, apostrophes, parenthèse fermante
        }
    }
    if body.is_empty() || !body.bytes().any(|b| b.is_ascii_digit()) {
        return None;
    }
    let decimal = decimal.or_else(|| guess_decimal(&body));
    let normalized: String = match decimal {
        Some(Decimal::Comma) => body
            .chars()
            .filter(|&c| c != '.')
            .map(|c| if c == ',' { '.' } else { c })
            .collect(),
        Some(Decimal::Point) => body.chars().filter(|&c| c != ',').collect(),
        None => body.chars().filter(|c| c.is_ascii_digit()).collect(),
    };
    if normalized.matches('.').count() > 1 {
        return None;
    }
    let mut normalized = normalized;
    // Plus de deux décimales : acceptées seulement si ce sont des zéros.
    if let Some(pos) = normalized.find('.') {
        while normalized.len() - pos - 1 > 2 && normalized.ends_with('0') {
            normalized.pop();
        }
    }
    let money: Money = normalized.parse().ok()?;
    Some(if negative {
        Money::from_cents(-money.cents())
    } else {
        money
    })
}

/// `None` : pas de partie décimale (`1234`, `1.234.567`).
pub(crate) fn guess_decimal(body: &str) -> Option<Decimal> {
    let as_decimal = |c: char| match c {
        ',' => Decimal::Comma,
        _ => Decimal::Point,
    };
    let last = body.rfind([',', '.'])?;
    let sep = body[last..].chars().next()?;
    let other = if sep == ',' { '.' } else { ',' };
    if body.contains(other) {
        return Some(as_decimal(sep));
    }
    // Un seul type de séparateur : plusieurs fois, c'est celui des milliers.
    if body.matches(sep).count() > 1 {
        return None;
    }
    let after = body.len() - last - 1;
    (after != 3).then(|| as_decimal(sep))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn encodage() {
        assert_eq!(decode(b"\xC9t\xE9 \x80"), "Été €");
        assert_eq!(decode("Été".as_bytes()), "Été");
        assert_eq!(decode(b"\xEF\xBB\xBFabc"), "abc");
    }

    #[test]
    fn dates() {
        let d = |y, m, j| NaiveDate::from_ymd_opt(y, m, j);
        assert_eq!(parse_date("03/11/2026", DateOrder::Dmy), d(2026, 11, 3));
        assert_eq!(parse_date("11/03/2026", DateOrder::Mdy), d(2026, 11, 3));
        assert_eq!(parse_date("2026-11-03", DateOrder::Dmy), d(2026, 11, 3));
        assert_eq!(parse_date(" 1/ 2'26", DateOrder::Mdy), d(2026, 1, 2));
        assert_eq!(parse_date("1/2'98", DateOrder::Dmy), d(1998, 2, 1));
        assert_eq!(parse_date("03.11.26", DateOrder::Dmy), d(2026, 11, 3));
        assert_eq!(parse_date("20261103", DateOrder::Dmy), d(2026, 11, 3));
        assert_eq!(parse_date("03112026", DateOrder::Dmy), d(2026, 11, 3));
        assert_eq!(
            parse_date("03/11/2026 10:42", DateOrder::Dmy),
            d(2026, 11, 3)
        );
        assert_eq!(parse_date("31/02/2026", DateOrder::Dmy), None);
        assert_eq!(parse_date("Solde", DateOrder::Dmy), None);
    }

    #[test]
    fn ordre_des_dates() {
        assert_eq!(
            detect_date_order(["01/02/2026", "13/02/2026"]),
            DateOrder::Dmy
        );
        assert_eq!(
            detect_date_order(["01/02/2026", "02/13/2026"]),
            DateOrder::Mdy
        );
        assert_eq!(detect_date_order(["2026-02-13"]), DateOrder::Ymd);
        assert_eq!(
            detect_date_order(["01/02/2026"]),
            DateOrder::Dmy,
            "par défaut"
        );
    }

    #[test]
    fn montants() {
        let m = |c| Some(Money::from_cents(c));
        assert_eq!(parse_money("-1 234,56", None), m(-123_456));
        assert_eq!(parse_money("1.234,56 €", None), m(123_456));
        assert_eq!(parse_money("1,234.56", None), m(123_456));
        assert_eq!(parse_money("12,3", None), m(1230));
        assert_eq!(parse_money("+5", None), m(500));
        assert_eq!(parse_money("(12.30)", None), m(-1230));
        assert_eq!(parse_money("12,30-", None), m(-1230));
        assert_eq!(parse_money("1,234", None), m(123_400), "milliers");
        assert_eq!(
            parse_money("1,234", Some(Decimal::Comma)),
            None,
            "3 décimales"
        );
        assert_eq!(parse_money("12.340", Some(Decimal::Point)), m(1234));
        assert_eq!(parse_money("1.234.567", None), m(123_456_700));
        assert_eq!(parse_money("12.345", Some(Decimal::Point)), None);
        assert_eq!(parse_money("", None), None);
        assert_eq!(parse_money("abc", None), None);
    }
}
