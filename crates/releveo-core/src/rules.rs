//! Règles d'affectation, comme dans HomeBank : si le texte d'une opération
//! contient un motif (texte ou expression régulière), on lui donne un tiers,
//! une catégorie et un moyen de paiement — ou on en fait un virement vers un
//! autre compte.
//!
//! Les règles sont essayées dans l'ordre ; **la première qui correspond est
//! appliquée**, et elle seule (comportement de HomeBank).

use regex::{Regex, RegexBuilder};

use crate::Money;
use crate::model::{AssignMode, Id, Payment, RuleField};

/// Une règle telle qu'elle est stockée.
#[derive(Debug, Clone)]
pub struct Rule {
    pub pattern: String,
    pub field: RuleField,
    pub is_regex: bool,
    pub case_sensitive: bool,
    /// Condition supplémentaire : montant exact.
    pub amount: Option<Money>,
    pub payee_id: Option<Id>,
    pub payee_mode: AssignMode,
    pub category_id: Option<Id>,
    pub category_mode: AssignMode,
    pub payment: Option<Payment>,
    pub payment_mode: AssignMode,
    /// L'opération est un virement avec ce compte : pas de catégorie, et sa
    /// contrepartie dans l'autre compte.
    pub transfer_account_id: Option<Id>,
}

/// Ce qu'on sait d'une opération, avant et après les règles.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Assignment {
    pub payee_id: Option<Id>,
    pub category_id: Option<Id>,
    pub payment: Option<Payment>,
    /// Virement avec ce compte.
    pub transfer_account_id: Option<Id>,
}

enum Matcher {
    Text {
        needle: String,
        case_sensitive: bool,
    },
    Regex(Regex),
}

/// Une règle prête à être essayée (motif compilé une seule fois).
pub struct CompiledRule {
    rule: Rule,
    matcher: Matcher,
}

impl CompiledRule {
    /// `None` si le motif est vide ou si l'expression régulière est invalide :
    /// la règle est alors ignorée plutôt que de bloquer l'import.
    pub fn new(rule: Rule) -> Option<Self> {
        if rule.pattern.trim().is_empty() {
            return None;
        }
        let matcher = if rule.is_regex {
            Matcher::Regex(
                RegexBuilder::new(&rule.pattern)
                    .case_insensitive(!rule.case_sensitive)
                    .build()
                    .ok()?,
            )
        } else {
            Matcher::Text {
                needle: if rule.case_sensitive {
                    rule.pattern.clone()
                } else {
                    rule.pattern.to_lowercase()
                },
                case_sensitive: rule.case_sensitive,
            }
        };
        Some(CompiledRule { rule, matcher })
    }

    pub fn rule(&self) -> &Rule {
        &self.rule
    }

    /// Le motif correspond-il au texte (et au montant, si la règle en exige un) ?
    pub fn matches(&self, memo: &str, payee: &str, amount: Money) -> bool {
        if self.rule.amount.is_some_and(|a| a != amount) {
            return false;
        }
        let text = match self.rule.field {
            RuleField::Memo => memo,
            RuleField::Payee => payee,
        };
        match &self.matcher {
            Matcher::Regex(re) => re.is_match(text),
            Matcher::Text {
                needle,
                case_sensitive: true,
            } => text.contains(needle.as_str()),
            Matcher::Text { needle, .. } => text.to_lowercase().contains(needle.as_str()),
        }
    }

    /// Applique la règle à ce qu'on sait déjà de l'opération.
    pub fn assign(&self, current: Assignment) -> Assignment {
        fn pick<T: Copy>(mode: AssignMode, value: Option<T>, current: Option<T>) -> Option<T> {
            match (mode, value) {
                (AssignMode::Overwrite, Some(v)) => Some(v),
                (AssignMode::IfEmpty, Some(v)) if current.is_none() => Some(v),
                _ => current,
            }
        }
        let r = &self.rule;
        let assigned = Assignment {
            payee_id: pick(r.payee_mode, r.payee_id, current.payee_id),
            category_id: pick(r.category_mode, r.category_id, current.category_id),
            payment: pick(r.payment_mode, r.payment, current.payment),
            transfer_account_id: current.transfer_account_id,
        };
        // Un virement n'a pas de catégorie.
        match (r.transfer_account_id, current.transfer_account_id) {
            (Some(account), None) => Assignment {
                category_id: None,
                payment: Some(Payment::InternalTransfer),
                transfer_account_id: Some(account),
                ..assigned
            },
            _ => assigned,
        }
    }
}

/// La première règle qui correspond, appliquée ; `None` si aucune ne
/// correspond.
pub fn apply_first(
    rules: &[CompiledRule],
    memo: &str,
    payee: &str,
    amount: Money,
    current: Assignment,
) -> Option<Assignment> {
    rules
        .iter()
        .find(|r| r.matches(memo, payee, amount))
        .map(|r| r.assign(current))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rule(pattern: &str) -> Rule {
        Rule {
            pattern: pattern.into(),
            field: RuleField::Memo,
            is_regex: false,
            case_sensitive: false,
            amount: None,
            payee_id: Some(1),
            payee_mode: AssignMode::IfEmpty,
            category_id: Some(10),
            category_mode: AssignMode::Overwrite,
            payment: Some(Payment::DebitCard),
            payment_mode: AssignMode::Off,
            transfer_account_id: None,
        }
    }

    const M: Money = Money::from_cents(-1234);

    #[test]
    fn texte_sans_tenir_compte_de_la_casse() {
        let r = CompiledRule::new(rule("carrefour")).unwrap();
        assert!(r.matches("CB CARREFOUR 12/09", "", M));
        assert!(!r.matches("CB AUCHAN", "", M));

        let mut strict = rule("Carrefour");
        strict.case_sensitive = true;
        let r = CompiledRule::new(strict).unwrap();
        assert!(!r.matches("CB CARREFOUR", "", M));
        assert!(r.matches("CB Carrefour", "", M));
    }

    #[test]
    fn expression_reguliere_champ_et_montant() {
        let mut re = rule(r"^PRLV .*EDF");
        re.is_regex = true;
        let r = CompiledRule::new(re).unwrap();
        assert!(r.matches("prlv sepa EDF", "", M));
        assert!(!r.matches("CB EDF", "", M));

        let mut invalid = rule("(");
        invalid.is_regex = true;
        assert!(
            CompiledRule::new(invalid).is_none(),
            "règle invalide ignorée"
        );
        assert!(CompiledRule::new(rule("  ")).is_none());

        let mut on_payee = rule("free");
        on_payee.field = RuleField::Payee;
        let r = CompiledRule::new(on_payee).unwrap();
        assert!(r.matches("", "Free Mobile", M));
        assert!(!r.matches("FREE MOBILE", "", M));

        let mut amount = rule("free");
        amount.amount = Some(Money::from_cents(-1999));
        let r = CompiledRule::new(amount).unwrap();
        assert!(!r.matches("FREE", "", M));
        assert!(r.matches("FREE", "", Money::from_cents(-1999)));
    }

    #[test]
    fn modes_d_affectation_et_premiere_regle() {
        let rules: Vec<CompiledRule> = [rule("shop"), {
            let mut r = rule("shop");
            r.category_id = Some(99);
            r
        }]
        .into_iter()
        .filter_map(CompiledRule::new)
        .collect();

        let current = Assignment {
            payee_id: Some(7),
            category_id: Some(3),
            payment: None,
            transfer_account_id: None,
        };
        let got = apply_first(&rules, "SHOP", "", M, current).unwrap();
        assert_eq!(got.payee_id, Some(7), "« si vide » ne remplace pas");
        assert_eq!(
            got.category_id,
            Some(10),
            "« écraser » remplace, 1re règle seule"
        );
        assert_eq!(got.payment, None, "« non » ne touche à rien");

        assert!(apply_first(&rules, "AUTRE", "", M, current).is_none());
    }

    #[test]
    fn regle_de_virement() {
        let mut r = rule("livret");
        r.transfer_account_id = Some(4);
        let r = CompiledRule::new(r).unwrap();
        let got = r.assign(Assignment {
            category_id: Some(3),
            ..Assignment::default()
        });
        assert_eq!(got.transfer_account_id, Some(4));
        assert_eq!(got.category_id, None, "un virement n'a pas de catégorie");
        assert_eq!(got.payment, Some(Payment::InternalTransfer));

        // Déjà un virement : il reste tel quel.
        let already = Assignment {
            transfer_account_id: Some(9),
            ..Assignment::default()
        };
        assert_eq!(r.assign(already).transfer_account_id, Some(9));
    }
}
