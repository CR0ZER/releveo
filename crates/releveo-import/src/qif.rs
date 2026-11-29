//! Lecteur de fichiers QIF (Quicken Interchange Format).
//!
//! Format texte produit par les banques, Quicken et **Microsoft Money** :
//! - une ligne d'en-tête `!Type:Bank` (ou `Cash`, `CCard`, `Oth A`, `Oth L`)
//!   ouvre une liste d'opérations ;
//! - chaque opération est une suite de lignes « code + valeur » (`D` date,
//!   `T` montant, `P` tiers, `M` mémo, `N` numéro, `L` catégorie…), terminée
//!   par `^` ;
//! - un export de plusieurs comptes (Money, Quicken) précède chaque liste d'un
//!   bloc `!Account` qui donne le nom (`N`) et le type (`T`) du compte.
//!
//! Le format n'impose ni l'ordre des dates (jj/mm ou mm/jj, années sur 2
//! chiffres avec une apostrophe) ni le séparateur décimal : les deux sont
//! devinés sur l'ensemble du fichier. Les comptes de placement, les listes de
//! catégories et les opérations mémorisées sont ignorés. Les ventilations sont
//! importées comme une seule opération, de leur montant total.

use releveo_core::bank::{BankLine, BankStatement};
use releveo_core::model::{AccountKind, Payment, StatementSource};

use crate::text::{decode, detect_date_order, parse_date, parse_money};

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum QifError {
    #[error("ce fichier n'est pas un relevé QIF")]
    NotQif,
    #[error("ce fichier QIF ne contient aucune opération de compte bancaire")]
    NoTransactions,
    #[error("relevé QIF illisible : {0}")]
    Invalid(String),
}

/// Ce que contient la section en cours.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Section {
    /// Avant tout en-tête.
    Start,
    /// Description de comptes (`!Account`).
    Account,
    /// Opérations d'un compte.
    Transactions(AccountKind),
    /// Tout le reste : placements, catégories, classes, mémorisées…
    Ignored,
}

fn kind_of(value: &str) -> Option<AccountKind> {
    let v: String = value
        .chars()
        .filter(|c| !c.is_whitespace())
        .collect::<String>()
        .to_ascii_uppercase();
    match v.as_str() {
        "BANK" => Some(AccountKind::Bank),
        "CASH" => Some(AccountKind::Cash),
        "CCARD" => Some(AccountKind::CreditCard),
        "OTHA" => Some(AccountKind::Asset),
        "OTHL" => Some(AccountKind::Liability),
        _ => None,
    }
}

/// Une opération lue, avant de connaître l'ordre des dates du fichier.
struct RawLine {
    record: usize,
    date: String,
    amount: String,
    payee: Option<String>,
    memo: Option<String>,
    number: Option<String>,
    category: Option<String>,
}

/// Opérations d'un compte du fichier.
struct RawStatement {
    name: Option<String>,
    kind: AccountKind,
    lines: Vec<RawLine>,
}

fn payment_of(number: Option<&str>) -> Payment {
    let Some(n) = number else {
        return Payment::None;
    };
    if !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit()) {
        return Payment::Check;
    }
    match n.to_ascii_uppercase().as_str() {
        "ATM" | "RETRAIT" | "DAB" => Payment::Cash,
        "DEP" | "DEPOT" | "DÉPÔT" | "REMISE" => Payment::Deposit,
        "XFER" | "TXFR" | "VIR" | "VIREMENT" => Payment::BankTransfer,
        "EFT" | "PRLV" | "PRELEVEMENT" | "PRÉLÈVEMENT" => Payment::DirectDebit,
        "CB" | "CARTE" | "POS" => Payment::DebitCard,
        _ => Payment::None,
    }
}

/// Le solde d'ouverture que Quicken et Money placent en tête de chaque
/// compte : un virement du compte vers lui-même. Ce n'est pas une opération.
fn is_opening_balance(line: &RawLine, account: Option<&str>, first: bool) -> bool {
    let Some(category) = line.category.as_deref() else {
        return false;
    };
    let Some(target) = category
        .strip_prefix('[')
        .and_then(|c| c.split(']').next())
        .map(str::trim)
    else {
        return false;
    };
    if let Some(name) = account
        && target.eq_ignore_ascii_case(name.trim())
    {
        return true;
    }
    let payee = line.payee.as_deref().unwrap_or_default().to_lowercase();
    first
        && (payee.contains("opening balance")
            || payee.contains("solde d'ouverture")
            || payee.contains("solde initial"))
}

/// `Alimentation:Courses/Classe` → `Alimentation:Courses` ; un virement
/// `[Compte]` n'est pas une catégorie.
fn category_of(value: Option<&str>) -> Option<String> {
    let v = value?.trim();
    if v.starts_with('[') {
        return None;
    }
    let v = v.split('/').next().unwrap_or_default().trim();
    (!v.is_empty()).then(|| v.to_owned())
}

/// Lit un fichier QIF : un relevé par compte qu'il contient.
pub fn parse_qif(bytes: &[u8]) -> Result<Vec<BankStatement>, QifError> {
    let text = decode(bytes);
    let has_header = text.lines().any(|l| {
        let l = l.trim_start().to_ascii_uppercase();
        l.starts_with("!TYPE") || l.starts_with("!ACCOUNT") || l.starts_with("!OPTION")
    });
    if !has_header {
        return Err(QifError::NotQif);
    }

    let mut section = Section::Start;
    let mut account: Option<(String, Option<AccountKind>)> = None;
    let mut statements: Vec<RawStatement> = Vec::new();
    let mut fields: Vec<(char, String)> = Vec::new();
    let mut records = 0usize;

    let flush = |section: Section,
                 fields: &mut Vec<(char, String)>,
                 account: &mut Option<(String, Option<AccountKind>)>,
                 statements: &mut Vec<RawStatement>,
                 records: &mut usize| {
        if fields.is_empty() {
            return;
        }
        let get = |code: char| {
            fields
                .iter()
                .find(|(c, _)| *c == code)
                .map(|(_, v)| v.trim().to_owned())
                .filter(|v| !v.is_empty())
        };
        match section {
            Section::Account => {
                if let Some(name) = get('N') {
                    *account = Some((name, get('T').as_deref().and_then(kind_of)));
                }
            }
            Section::Transactions(kind) => {
                *records += 1;
                let name = account.as_ref().map(|(n, _)| n.clone());
                let pos = match statements.iter().position(|s| s.name == name) {
                    Some(pos) => pos,
                    None => {
                        statements.push(RawStatement {
                            name: name.clone(),
                            kind: account.as_ref().and_then(|(_, k)| *k).unwrap_or(kind),
                            lines: Vec::new(),
                        });
                        statements.len() - 1
                    }
                };
                statements[pos].lines.push(RawLine {
                    record: *records,
                    date: get('D').unwrap_or_default(),
                    amount: get('T').or_else(|| get('U')).unwrap_or_default(),
                    payee: get('P'),
                    memo: get('M'),
                    number: get('N'),
                    category: get('L'),
                });
            }
            Section::Start | Section::Ignored => {}
        }
        fields.clear();
    };

    for raw in text.lines() {
        let line = raw.trim();
        if line.is_empty() {
            continue;
        }
        if let Some(header) = line.strip_prefix('!') {
            flush(
                section,
                &mut fields,
                &mut account,
                &mut statements,
                &mut records,
            );
            let header: String = header
                .chars()
                .filter(|c| !c.is_whitespace())
                .collect::<String>()
                .to_ascii_uppercase();
            if header.starts_with("OPTION") || header.starts_with("CLEAR") {
                continue;
            }
            section = if header == "ACCOUNT" {
                Section::Account
            } else if let Some(t) = header.strip_prefix("TYPE:") {
                kind_of(t).map_or(Section::Ignored, Section::Transactions)
            } else {
                Section::Ignored
            };
            continue;
        }
        if line.starts_with('^') {
            flush(
                section,
                &mut fields,
                &mut account,
                &mut statements,
                &mut records,
            );
            continue;
        }
        let mut chars = line.chars();
        if let Some(code) = chars.next() {
            fields.push((code.to_ascii_uppercase(), chars.as_str().to_owned()));
        }
    }
    flush(
        section,
        &mut fields,
        &mut account,
        &mut statements,
        &mut records,
    );

    let order = detect_date_order(
        statements
            .iter()
            .flat_map(|s| s.lines.iter().map(|l| l.date.as_str())),
    );
    let mut out = Vec::new();
    for raw in statements {
        let mut lines = Vec::with_capacity(raw.lines.len());
        for (i, l) in raw.lines.iter().enumerate() {
            if is_opening_balance(l, raw.name.as_deref(), i == 0) {
                continue;
            }
            let bad = |what: &str| QifError::Invalid(format!("opération n° {} : {what}", l.record));
            let date = parse_date(&l.date, order).ok_or_else(|| bad("date illisible"))?;
            let amount = parse_money(&l.amount, None).ok_or_else(|| bad("montant illisible"))?;
            let label = l
                .payee
                .clone()
                .or_else(|| l.memo.clone())
                .unwrap_or_default();
            lines.push(BankLine {
                bank_ref: None,
                date,
                amount,
                memo: l.memo.clone().filter(|_| l.payee.is_some()),
                label,
                number: l
                    .number
                    .clone()
                    .filter(|n| n.bytes().all(|b| b.is_ascii_digit())),
                payment: payment_of(l.number.as_deref()),
                category: category_of(l.category.as_deref()),
            });
        }
        if lines.is_empty() {
            continue;
        }
        lines.sort_by_key(|l| l.date);
        let mut st = BankStatement {
            account_ref: format!(
                "qif:{}",
                raw.name
                    .as_deref()
                    .unwrap_or_default()
                    .trim()
                    .to_lowercase()
            ),
            account_hint: String::new(),
            account_name: raw.name,
            source: StatementSource::Qif,
            kind: Some(raw.kind),
            currency: None,
            start: None,
            end: None,
            closing: None,
            lines,
        };
        st.fill_missing_refs();
        st.fill_period();
        out.push(st);
    }
    if out.is_empty() {
        return Err(QifError::NoTransactions);
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pas_un_qif() {
        assert_eq!(parse_qif(b"Date;Montant\n"), Err(QifError::NotQif));
        assert_eq!(
            parse_qif(b"!Type:Cat\nNAlimentation\nE\n^\n"),
            Err(QifError::NoTransactions)
        );
    }

    #[test]
    fn categories_et_paiements() {
        assert_eq!(
            category_of(Some("Auto:Carburant/Vacances")).as_deref(),
            Some("Auto:Carburant")
        );
        assert_eq!(category_of(Some("[Livret A]")), None);
        assert_eq!(category_of(Some("  ")), None);
        assert_eq!(payment_of(Some("1234")), Payment::Check);
        assert_eq!(payment_of(Some("ATM")), Payment::Cash);
        assert_eq!(payment_of(None), Payment::None);
    }

    #[test]
    fn date_invalide() {
        let err = parse_qif(b"!Type:Bank\nD32/13/2026\nT-1.00\n^\n").unwrap_err();
        assert_eq!(
            err,
            QifError::Invalid("opération n° 1 : date illisible".into())
        );
    }
}
