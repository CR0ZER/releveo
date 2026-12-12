//! Import et export CSV des listes : catégories, tiers et budget. Même format
//! que les autres exports (point-virgule, virgule décimale, UTF-8 avec BOM),
//! pour Excel. L'import ajoute ce qui manque et ne supprime jamais rien.

use std::collections::HashMap;

use releveo_core::Money;
use releveo_core::model::{CategoryKind, Id, Payment};
use releveo_db::{CategoryOption, PayeeEdit, PayeeOption, Result, WalletSnapshot, Writer};
use serde::Serialize;
use specta::Type;

/// Ce qu'un import a fait.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct ListImport {
    /// Éléments ajoutés (ou budgets fixés).
    pub added: u32,
    /// Éléments déjà présents, ou complétés.
    pub existing: u32,
    /// Lignes ignorées, avec la raison (« ligne 4 : … »).
    pub skipped: Vec<String>,
}

// --- CSV --------------------------------------------------------------------------

fn field(text: &str) -> String {
    if text.contains([';', '"', '\n', '\r']) {
        format!("\"{}\"", text.replace('"', "\"\""))
    } else {
        text.to_owned()
    }
}

fn csv(rows: &[Vec<String>]) -> String {
    let mut out = String::from("\u{feff}");
    for row in rows {
        let line: Vec<String> = row.iter().map(|f| field(f)).collect();
        out.push_str(&line.join(";"));
        out.push_str("\r\n");
    }
    out
}

/// Découpe un fichier CSV (`;`, `,` ou tabulation, guillemets) en lignes de
/// champs, sans la ligne d'en-tête ; chaque ligne garde son numéro.
fn parse(text: &str) -> Vec<(usize, Vec<String>)> {
    let text = text.trim_start_matches('\u{feff}');
    let first = text.lines().next().unwrap_or_default();
    let sep = [';', '\t', ',']
        .into_iter()
        .max_by_key(|c| first.matches(*c).count())
        .unwrap_or(';');
    let mut rows = Vec::new();
    for (i, line) in text.lines().enumerate().skip(1) {
        if line.trim().is_empty() {
            continue;
        }
        let mut fields = Vec::new();
        let mut current = String::new();
        let mut quoted = false;
        let mut chars = line.chars().peekable();
        while let Some(c) = chars.next() {
            match c {
                '"' if quoted && chars.peek() == Some(&'"') => {
                    current.push('"');
                    chars.next();
                }
                '"' => quoted = !quoted,
                c if c == sep && !quoted => fields.push(std::mem::take(&mut current)),
                c => current.push(c),
            }
        }
        fields.push(current);
        rows.push((
            i + 1,
            fields.into_iter().map(|f| f.trim().to_owned()).collect(),
        ));
    }
    rows
}

fn get(row: &[String], i: usize) -> &str {
    row.get(i).map_or("", String::as_str)
}

fn same(a: &str, b: &str) -> bool {
    a.trim().to_lowercase() == b.trim().to_lowercase()
}

/// Montant « 1 234,56 » ou « 1234.56 » en centimes (positif).
fn money(text: &str) -> Option<Money> {
    let cleaned: String = text
        .chars()
        .filter(|c| !c.is_whitespace() && *c != '€' && *c != '\u{a0}' && *c != '\u{202f}')
        .collect::<String>()
        .replace(',', ".");
    let value: f64 = cleaned.parse().ok()?;
    let cents = (value * 100.0).round();
    (cents.is_finite() && cents.abs() < 9e15).then(|| Money::from_cents(cents.abs() as i64))
}

/// « Catégorie / Sous-catégorie » ou « Catégorie:Sous-catégorie ».
fn split_path(path: &str) -> (String, Option<String>) {
    let (parent, child) = path
        .split_once(" / ")
        .or_else(|| path.split_once(':'))
        .map_or((path, None), |(p, c)| (p, Some(c)));
    (
        parent.trim().to_owned(),
        child
            .map(str::trim)
            .filter(|c| !c.is_empty())
            .map(str::to_owned),
    )
}

const PAYMENTS: [(Payment, &str); 12] = [
    (Payment::DebitCard, "Carte bancaire"),
    (Payment::DirectDebit, "Prélèvement"),
    (Payment::BankTransfer, "Virement"),
    (Payment::StandingOrder, "Virement permanent"),
    (Payment::Check, "Chèque"),
    (Payment::Cash, "Espèces"),
    (Payment::Deposit, "Dépôt"),
    (Payment::ElectronicPayment, "Paiement en ligne"),
    (Payment::MobilePhone, "Paiement mobile"),
    (Payment::CreditCard, "Carte de crédit"),
    (Payment::Fee, "Frais bancaires"),
    (Payment::InternalTransfer, "Virement interne"),
];

fn payment_label(p: Payment) -> &'static str {
    PAYMENTS
        .iter()
        .find(|(x, _)| *x == p)
        .map_or("", |(_, l)| l)
}

fn payment_of(text: &str) -> Option<Payment> {
    PAYMENTS
        .iter()
        .find(|(_, l)| same(l, text))
        .map(|(p, _)| *p)
        .or_else(|| text.trim().parse().ok())
}

// --- Export -----------------------------------------------------------------------

/// Les catégories : une ligne par catégorie principale, puis une par
/// sous-catégorie. Colonnes : Catégorie ; Sous-catégorie ; Sens.
pub fn categories_csv(s: &WalletSnapshot) -> String {
    let kind = |k: CategoryKind| match k {
        CategoryKind::Expense => "Dépense",
        CategoryKind::Income => "Revenu",
    };
    let mut tops: Vec<_> = s
        .categories
        .iter()
        .filter(|c| c.parent_id.is_none())
        .collect();
    tops.sort_by_key(|c| c.name.to_lowercase());
    let mut rows = vec![vec![
        "Catégorie".into(),
        "Sous-catégorie".into(),
        "Sens".into(),
    ]];
    for top in tops {
        rows.push(vec![top.name.clone(), String::new(), kind(top.kind).into()]);
        let mut children: Vec<_> = s
            .categories
            .iter()
            .filter(|c| c.parent_id == Some(top.id))
            .collect();
        children.sort_by_key(|c| c.name.to_lowercase());
        for c in children {
            rows.push(vec![top.name.clone(), c.name.clone(), kind(c.kind).into()]);
        }
    }
    csv(&rows)
}

/// Les tiers. Colonnes : Tiers ; Catégorie par défaut ; Paiement par défaut.
pub fn payees_csv(s: &WalletSnapshot) -> String {
    let mut payees: Vec<_> = s.payees.iter().collect();
    payees.sort_by_key(|p| p.name.to_lowercase());
    let mut rows = vec![vec![
        "Tiers".into(),
        "Catégorie par défaut".into(),
        "Paiement par défaut".into(),
    ]];
    for p in payees {
        rows.push(vec![
            p.name.clone(),
            s.category_path(p.default_category_id)
                .map(|c| c.replace(':', " / "))
                .unwrap_or_default(),
            p.default_payment
                .map(payment_label)
                .unwrap_or_default()
                .into(),
        ]);
    }
    csv(&rows)
}

/// Le budget, mois par mois. Colonnes : Année ; Mois ; Catégorie ; Montant
/// (positif).
pub fn budget_csv(s: &WalletSnapshot) -> String {
    let names: HashMap<Id, &str> = s
        .categories
        .iter()
        .map(|c| (c.id, c.name.as_str()))
        .collect();
    let mut lines: Vec<_> = s.budgets.iter().collect();
    lines.sort_by(|a, b| {
        (a.year, a.month, names.get(&a.category_id)).cmp(&(
            b.year,
            b.month,
            names.get(&b.category_id),
        ))
    });
    let mut rows = vec![vec![
        "Année".into(),
        "Mois".into(),
        "Catégorie".into(),
        "Montant".into(),
    ]];
    for b in lines {
        rows.push(vec![
            b.year.to_string(),
            b.month.to_string(),
            names
                .get(&b.category_id)
                .copied()
                .unwrap_or_default()
                .into(),
            Money::from_cents(b.amount.cents().abs())
                .to_string()
                .replace('.', ","),
        ]);
    }
    csv(&rows)
}

// --- Import -----------------------------------------------------------------------

/// Les catégories connues, par chemin (« parent » ou « parent:enfant » en
/// minuscules), mises à jour au fil de l'import.
struct Known(HashMap<String, Id>);

impl Known {
    fn new(categories: &[CategoryOption]) -> Self {
        Known(
            categories
                .iter()
                .map(|c| (c.full_name.to_lowercase(), c.id))
                .collect(),
        )
    }

    fn key(parent: &str, child: Option<&str>) -> String {
        match child {
            Some(c) => format!("{}:{}", parent.to_lowercase(), c.to_lowercase()),
            None => parent.to_lowercase(),
        }
    }

    fn get(&self, parent: &str, child: Option<&str>) -> Option<Id> {
        self.0.get(&Self::key(parent, child)).copied()
    }
}

/// Ajoute les catégories qui manquent (et leur catégorie principale).
pub fn import_categories(
    w: &Writer<'_>,
    text: &str,
    existing: &[CategoryOption],
) -> Result<ListImport> {
    let mut known = Known::new(existing);
    let mut out = ListImport::default();
    for (line, row) in parse(text) {
        let parent = get(&row, 0);
        let child = Some(get(&row, 1)).filter(|c| !c.is_empty());
        let kind = if same(get(&row, 2), "revenu") || same(get(&row, 2), "income") {
            CategoryKind::Income
        } else {
            CategoryKind::Expense
        };
        if parent.is_empty() {
            out.skipped.push(format!("ligne {line} : catégorie vide"));
            continue;
        }
        if known.get(parent, child).is_some() {
            out.existing += 1;
            continue;
        }
        let parent_id = match known.get(parent, None) {
            Some(id) => id,
            None => {
                let id = w.create_category(parent, None, kind)?;
                known.0.insert(Known::key(parent, None), id);
                if child.is_none() {
                    out.added += 1;
                    continue;
                }
                id
            }
        };
        if let Some(child) = child {
            match w.create_category(child, Some(parent_id), kind) {
                Ok(id) => {
                    known.0.insert(Known::key(parent, Some(child)), id);
                    out.added += 1;
                }
                Err(e) => out.skipped.push(format!("ligne {line} : {e}")),
            }
        }
    }
    Ok(out)
}

/// Ajoute les tiers qui manquent ; complète la catégorie et le paiement par
/// défaut d'un tiers existant s'il n'en a pas (sans rien écraser).
pub fn import_payees(
    w: &Writer<'_>,
    text: &str,
    payees: &[PayeeOption],
    categories: &[CategoryOption],
) -> Result<ListImport> {
    let known = Known::new(categories);
    let mut existing: HashMap<String, &PayeeOption> =
        payees.iter().map(|p| (p.name.to_lowercase(), p)).collect();
    let mut out = ListImport::default();
    for (line, row) in parse(text) {
        let name = get(&row, 0);
        if name.is_empty() {
            out.skipped.push(format!("ligne {line} : tiers vide"));
            continue;
        }
        let category = Some(get(&row, 1))
            .filter(|c| !c.is_empty())
            .and_then(|path| {
                let (parent, child) = split_path(path);
                known.get(&parent, child.as_deref())
            });
        let payment = Some(get(&row, 2))
            .filter(|p| !p.is_empty())
            .and_then(payment_of);
        let (id, hidden, current_cat, current_pay, is_new) =
            match existing.get(&name.to_lowercase()) {
                Some(p) => (
                    p.id,
                    p.hidden,
                    p.default_category_id,
                    p.default_payment.as_deref().and_then(|x| x.parse().ok()),
                    false,
                ),
                None => (w.payee_by_name(name)?, false, None, None, true),
            };
        let new_cat = current_cat.or(category);
        let new_pay = current_pay.or(payment);
        if new_cat != current_cat || new_pay != current_pay {
            w.update_payee(
                id,
                &PayeeEdit {
                    name: name.to_owned(),
                    hidden,
                    default_category_id: new_cat,
                    default_payment: new_pay,
                },
            )?;
        }
        if is_new {
            out.added += 1;
        } else {
            out.existing += 1;
        }
        existing.remove(&name.to_lowercase());
    }
    Ok(out)
}

/// Fixe les budgets du fichier (mois par mois). Une catégorie inconnue, une
/// sous-catégorie ou une catégorie de revenu est ignorée.
pub fn import_budget(
    w: &Writer<'_>,
    text: &str,
    categories: &[CategoryOption],
) -> Result<ListImport> {
    let known = Known::new(categories);
    let mut out = ListImport::default();
    for (line, row) in parse(text) {
        let (Ok(year), Ok(month)) = (get(&row, 0).parse::<i32>(), get(&row, 1).parse::<u32>())
        else {
            out.skipped
                .push(format!("ligne {line} : année ou mois illisible"));
            continue;
        };
        let Some(category) = known.get(get(&row, 2), None) else {
            out.skipped.push(format!(
                "ligne {line} : catégorie « {} » inconnue",
                get(&row, 2)
            ));
            continue;
        };
        let Some(amount) = money(get(&row, 3)) else {
            out.skipped
                .push(format!("ligne {line} : montant illisible"));
            continue;
        };
        match w.set_category_budget(category, year, Some(month), amount) {
            Ok(()) => out.added += 1,
            Err(e) => out.skipped.push(format!("ligne {line} : {e}")),
        }
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lire_un_csv() {
        let rows = parse("\u{feff}A;B;C\r\n\"x;y\";\"dit \"\"oui\"\"\";3\r\n\r\nz;;\r\n");
        assert_eq!(rows.len(), 2);
        assert_eq!(
            rows[0],
            (2, vec!["x;y".into(), "dit \"oui\"".into(), "3".into()])
        );
        assert_eq!(rows[1].0, 4);
        let comma = parse("A,B\nx,y\n");
        assert_eq!(comma[0].1, vec!["x", "y"]);
    }

    #[test]
    fn montants_et_chemins() {
        assert_eq!(money("1 234,56 €").map(Money::cents), Some(123_456));
        assert_eq!(money("12.5").map(Money::cents), Some(1_250));
        assert_eq!(money("abc"), None);
        assert_eq!(
            split_path("Alimentation / Courses"),
            ("Alimentation".into(), Some("Courses".into()))
        );
        assert_eq!(
            split_path("Logement:Loyer"),
            ("Logement".into(), Some("Loyer".into()))
        );
        assert_eq!(split_path("Loisirs"), ("Loisirs".into(), None));
        assert_eq!(payment_of("prélèvement"), Some(Payment::DirectDebit));
        assert_eq!(payment_of("debit_card"), Some(Payment::DebitCard));
    }
}
