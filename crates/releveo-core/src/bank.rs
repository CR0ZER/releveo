//! Relevé bancaire importé, quel que soit son format (OFX, QIF, CSV).
//!
//! Les lecteurs de fichiers produisent ces types ; la base s'en sert pour
//! préparer l'aperçu de l'import (doublons, opérations déjà saisies,
//! catégories devinées), puis pour écrire les opérations.

use chrono::NaiveDate;

use crate::Money;
use crate::model::{AccountKind, Payment};

/// Un relevé : les opérations d'un compte bancaire sur une période.
#[derive(Debug, Clone, PartialEq)]
pub struct BankStatement {
    /// Identifiant stable du compte à la banque (pour le reconnaître au
    /// prochain import). Jamais affiché tel quel.
    pub account_ref: String,
    /// Fin du numéro de compte, pour l'afficher (« •••• 1234 »).
    pub account_hint: String,
    pub kind: Option<AccountKind>,
    /// Code ISO de la devise (`EUR`).
    pub currency: Option<String>,
    pub start: Option<NaiveDate>,
    pub end: Option<NaiveDate>,
    /// Solde indiqué par la banque, et sa date.
    pub closing: Option<(Money, NaiveDate)>,
    pub lines: Vec<BankLine>,
}

/// Une ligne du relevé.
#[derive(Debug, Clone, PartialEq)]
pub struct BankLine {
    /// Identifiant de la ligne à la banque (FITID en OFX), s'il existe.
    pub bank_ref: Option<String>,
    pub date: NaiveDate,
    pub amount: Money,
    /// Libellé de la banque, tel quel.
    pub label: String,
    /// Complément de libellé, si le fichier en fournit un.
    pub memo: Option<String>,
    /// Numéro de chèque.
    pub number: Option<String>,
    pub payment: Payment,
}

impl BankLine {
    /// Le texte complet de la ligne : libellé, puis complément s'il diffère.
    pub fn full_label(&self) -> String {
        match &self.memo {
            Some(memo) if !memo.is_empty() && !self.label.contains(memo.as_str()) => {
                format!("{} {memo}", self.label)
            }
            _ => self.label.clone(),
        }
    }
}

/// Forme comparable d'un libellé : majuscules sans accents, sans chiffres ni
/// ponctuation, espaces réduits. « CB Carrefour 12/09 » et « CB CARREFOUR
/// 03/10 » donnent tous deux « CB CARREFOUR ».
pub fn normalize_label(label: &str) -> String {
    let mut out = String::with_capacity(label.len());
    let mut space = false;
    for c in label.chars() {
        let c = fold_accent(c).to_ascii_uppercase();
        if c.is_ascii_alphabetic() {
            if space && !out.is_empty() {
                out.push(' ');
            }
            space = false;
            out.push(c);
        } else {
            space = true;
        }
    }
    out
}

fn fold_accent(c: char) -> char {
    match c {
        'à' | 'â' | 'ä' | 'á' | 'À' | 'Â' | 'Ä' | 'Á' => 'a',
        'é' | 'è' | 'ê' | 'ë' | 'É' | 'È' | 'Ê' | 'Ë' => 'e',
        'î' | 'ï' | 'í' | 'Î' | 'Ï' | 'Í' => 'i',
        'ô' | 'ö' | 'ó' | 'Ô' | 'Ö' | 'Ó' => 'o',
        'ù' | 'û' | 'ü' | 'ú' | 'Ù' | 'Û' | 'Ü' | 'Ú' => 'u',
        'ç' | 'Ç' => 'c',
        'ÿ' => 'y',
        other => other,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn libelles_comparables() {
        assert_eq!(normalize_label("CB Carrefour 12/09"), "CB CARREFOUR");
        assert_eq!(normalize_label("CB CARREFOUR 03/10"), "CB CARREFOUR");
        assert_eq!(
            normalize_label("  Prélèvement  EDF-123 "),
            "PRELEVEMENT EDF"
        );
        assert_eq!(normalize_label("1234"), "");
    }

    #[test]
    fn libelle_complet() {
        let mut line = BankLine {
            bank_ref: None,
            date: NaiveDate::from_ymd_opt(2026, 9, 1).unwrap(),
            amount: Money::from_cents(-100),
            label: "CB SHOP".into(),
            memo: None,
            number: None,
            payment: Payment::DebitCard,
        };
        assert_eq!(line.full_label(), "CB SHOP");
        line.memo = Some("PARIS".into());
        assert_eq!(line.full_label(), "CB SHOP PARIS");
        line.memo = Some("SHOP".into());
        assert_eq!(
            line.full_label(),
            "CB SHOP",
            "complément déjà dans le libellé"
        );
    }
}
