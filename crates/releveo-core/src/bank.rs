//! Relevé bancaire importé, quel que soit son format (OFX, QIF, CSV).
//!
//! Les lecteurs de fichiers produisent ces types ; la base s'en sert pour
//! préparer l'aperçu de l'import (doublons, opérations déjà saisies,
//! catégories devinées), puis pour écrire les opérations.

use chrono::NaiveDate;

use crate::Money;
use crate::model::{AccountKind, Payment, StatementSource, Status};

/// Un relevé : les opérations d'un compte bancaire sur une période.
#[derive(Debug, Clone, PartialEq)]
pub struct BankStatement {
    /// Identifiant stable du compte à la banque (pour le reconnaître au
    /// prochain import). Jamais affiché tel quel.
    pub account_ref: String,
    /// Fin du numéro de compte, pour l'afficher (« •••• 1234 ») ; vide si le
    /// fichier ne le donne pas.
    pub account_hint: String,
    /// Nom du compte dans le logiciel qui a produit le fichier (QIF de Money
    /// ou de Quicken), s'il est connu.
    pub account_name: Option<String>,
    /// Format du fichier.
    pub source: StatementSource,
    pub kind: Option<AccountKind>,
    /// Code ISO de la devise (`EUR`).
    pub currency: Option<String>,
    pub start: Option<NaiveDate>,
    pub end: Option<NaiveDate>,
    /// Solde indiqué par la banque, et sa date.
    pub closing: Option<(Money, NaiveDate)>,
    /// Le fichier vient d'un logiciel de comptes (Money, Quicken) et non d'une
    /// banque : ses tiers et ses catégories sont ceux de l'utilisateur.
    pub software: Option<SoftwareExport>,
    pub lines: Vec<BankLine>,
}

/// Ce que donne en plus l'export d'un logiciel de comptes.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct SoftwareExport {
    /// Solde du compte avant sa première opération.
    pub opening: Option<Money>,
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
    /// Catégorie donnée par le fichier (« Alimentation:Courses »), si le
    /// logiciel qui l'a produit en a une.
    pub category: Option<String>,
    /// Ce que seul un logiciel de comptes connaît.
    pub extra: LineExtra,
}

/// Détails d'une ligne exportée par un logiciel de comptes (Money, Quicken).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct LineExtra {
    /// Pointée ou rapprochée dans ce logiciel.
    pub status: Option<Status>,
    /// Virement avec ce compte (son nom dans ce logiciel).
    pub transfer: Option<String>,
    /// Ventilation : la somme des lignes vaut le montant de l'opération.
    pub splits: Vec<LineSplit>,
}

/// Une ligne de ventilation.
#[derive(Debug, Clone, PartialEq)]
pub struct LineSplit {
    pub category: Option<String>,
    pub amount: Money,
    pub memo: Option<String>,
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

impl BankStatement {
    /// Donne un identifiant aux lignes qui n'en ont pas (QIF, CSV), pour
    /// reconnaître les doublons au prochain import du même relevé, ou d'un
    /// relevé qui le chevauche. Il est construit à partir de la date, du
    /// montant et du libellé, et numérote les lignes identiques d'un même jour.
    pub fn fill_missing_refs(&mut self) {
        let mut seen: std::collections::HashMap<String, u32> = std::collections::HashMap::new();
        for line in &mut self.lines {
            if line.bank_ref.is_some() {
                continue;
            }
            let base = format!(
                "gen:{}:{}:{}",
                line.date,
                line.amount.cents(),
                normalize_label(&line.full_label())
            );
            let n = seen.entry(base.clone()).or_insert(0);
            *n += 1;
            line.bank_ref = Some(format!("{base}:{n}"));
        }
    }

    /// Période couverte, d'après les lignes, si le fichier ne la donne pas.
    pub fn fill_period(&mut self) {
        if self.start.is_none() {
            self.start = self.lines.iter().map(|l| l.date).min();
        }
        if self.end.is_none() {
            self.end = self.lines.iter().map(|l| l.date).max();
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
            category: None,
            extra: LineExtra::default(),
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

    #[test]
    fn identifiants_generes() {
        let line = |day, label: &str, bank_ref: Option<&str>| BankLine {
            bank_ref: bank_ref.map(str::to_owned),
            date: NaiveDate::from_ymd_opt(2026, 9, day).unwrap(),
            amount: Money::from_cents(-250),
            label: label.into(),
            memo: None,
            number: None,
            payment: Payment::None,
            category: None,
            extra: LineExtra::default(),
        };
        let mut st = BankStatement {
            account_ref: String::new(),
            account_hint: String::new(),
            account_name: None,
            source: StatementSource::Csv,
            kind: None,
            currency: None,
            start: None,
            end: None,
            closing: None,
            software: None,
            lines: vec![
                line(3, "Boulangerie 12", None),
                line(3, "BOULANGERIE 15", None),
                line(4, "Boulangerie", Some("FIT1")),
                line(1, "Café", None),
            ],
        };
        st.fill_missing_refs();
        st.fill_period();
        let refs: Vec<_> = st
            .lines
            .iter()
            .map(|l| l.bank_ref.as_deref().unwrap())
            .collect();
        assert_eq!(
            refs,
            [
                "gen:2026-09-03:-250:BOULANGERIE:1",
                "gen:2026-09-03:-250:BOULANGERIE:2",
                "FIT1",
                "gen:2026-09-01:-250:CAFE:1",
            ]
        );
        assert_eq!(st.start, NaiveDate::from_ymd_opt(2026, 9, 1));
        assert_eq!(st.end, NaiveDate::from_ymd_opt(2026, 9, 4));
    }
}
