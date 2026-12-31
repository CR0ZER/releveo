//! Lecteur de relevés CSV.
//!
//! Chaque banque a son CSV : séparateur (`;` le plus souvent en France),
//! lignes d'en-tête avant le tableau, une colonne « Montant » ou deux colonnes
//! « Débit » et « Crédit », dates jj/mm/aaaa, virgule décimale… Le lecteur
//! devine une **correspondance des colonnes** ([`CsvMapping`]) que
//! l'utilisateur peut corriger ; l'app la retient pour les fichiers qui ont
//! les mêmes colonnes (la [`signature`](CsvDetection::signature)).
//!
//! Les lignes sans date lisible (titres, solde en bas du tableau) sont
//! ignorées et comptées.

use releveo_core::bank::{BankLine, BankStatement, LineExtra, normalize_label};
use releveo_core::model::{Payment, StatementSource};
use serde::{Deserialize, Serialize};
use specta::Type;

use crate::text::{
    DateOrder, Decimal, decode, detect_date_order, guess_decimal, parse_date, parse_money,
};

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum CsvError {
    #[error("ce fichier n'est pas un tableau CSV")]
    NotCsv,
    #[error("aucune date reconnue dans ce fichier CSV")]
    NoDates,
    #[error("{0}")]
    Mapping(String),
    #[error("ligne {line} : {what}")]
    Line { line: usize, what: String },
    #[error("aucune opération lue : vérifie la colonne des dates et son format")]
    NoLines,
}

/// Où trouver chaque information dans les colonnes du fichier (numérotées à
/// partir de 0).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct CsvMapping {
    /// `;`, `,`, tabulation ou `|`.
    pub delimiter: String,
    /// Ligne des titres de colonnes, s'il y en a une.
    pub header: Option<u32>,
    pub date: u32,
    pub date_order: DateOrder,
    pub label: u32,
    pub memo: Option<u32>,
    pub category: Option<u32>,
    /// Montant signé. Sinon, `debit` et `credit`.
    pub amount: Option<u32>,
    /// Dépenses (le signe du fichier est ignoré : toujours négatif).
    pub debit: Option<u32>,
    /// Recettes (toujours positif).
    pub credit: Option<u32>,
    pub decimal: Decimal,
}

/// Correspondance devinée, et la signature du format du fichier.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CsvDetection {
    pub mapping: CsvMapping,
    /// Titres des colonnes et séparateur : identique pour tous les relevés
    /// d'une même banque, sert à retenir la correspondance choisie.
    pub signature: String,
}

/// Ce que l'écran de correspondance affiche.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct CsvPreview {
    /// Titres des colonnes (« Colonne 3 » s'il n'y en a pas).
    pub columns: Vec<String>,
    /// Les premières lignes du tableau.
    pub sample: Vec<Vec<String>>,
}

/// Un relevé lu, et le nombre de lignes ignorées faute de date.
#[derive(Debug, Clone, PartialEq)]
pub struct CsvStatement {
    pub statement: BankStatement,
    pub ignored: u32,
}

const DELIMITERS: [char; 4] = [';', ',', '\t', '|'];
const SAMPLE_ROWS: usize = 6;

fn delimiter_char(s: &str) -> Result<char, CsvError> {
    match s {
        "\\t" | "tab" => Ok('\t'),
        _ => {
            let mut chars = s.chars();
            match (chars.next(), chars.next()) {
                (Some(c), None) => Ok(c),
                _ => Err(CsvError::Mapping("séparateur de colonnes invalide".into())),
            }
        }
    }
}

/// Une cellule sans espaces autour, ses retours à la ligne et espaces
/// multiples réduits à un espace.
fn clean(field: &str) -> String {
    field.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Date d'une cellule : elle doit commencer par un chiffre (« Solde au
/// 30/11/2026 » n'est pas une date d'opération) et ne pas dépasser une date
/// suivie d'une heure.
fn csv_date(value: &str, order: DateOrder) -> Option<chrono::NaiveDate> {
    let value = value.trim();
    if !value.starts_with(|c: char| c.is_ascii_digit()) || value.len() > 19 {
        return None;
    }
    parse_date(value, order)
}

/// Découpe le texte en lignes et en cellules (guillemets doublés, retours à
/// la ligne entre guillemets). Les lignes vides sont sautées.
fn parse_rows(text: &str, delim: char, limit: usize) -> Vec<Vec<String>> {
    let mut rows = Vec::new();
    let mut row: Vec<String> = Vec::new();
    let mut field = String::new();
    let mut quoted = false;
    let mut chars = text.chars().peekable();
    let end_row = |row: &mut Vec<String>, field: &mut String, rows: &mut Vec<Vec<String>>| {
        row.push(clean(field));
        field.clear();
        let full = std::mem::take(row);
        if full.iter().any(|c| !c.is_empty()) {
            rows.push(full);
        }
    };
    while let Some(c) = chars.next() {
        if rows.len() >= limit {
            return rows;
        }
        match c {
            '"' if quoted => {
                if chars.peek() == Some(&'"') {
                    chars.next();
                    field.push('"');
                } else {
                    quoted = false;
                }
            }
            '"' if field.trim().is_empty() => {
                field.clear();
                quoted = true;
            }
            '\r' if !quoted => {}
            '\n' if !quoted => end_row(&mut row, &mut field, &mut rows),
            c if c == delim && !quoted => {
                row.push(clean(&field));
                field.clear();
            }
            c => field.push(c),
        }
    }
    if !field.is_empty() || !row.is_empty() {
        end_row(&mut row, &mut field, &mut rows);
    }
    rows.truncate(limit);
    rows
}

/// Le séparateur qui donne le plus de lignes au même nombre de colonnes.
fn detect_delimiter(text: &str) -> Option<char> {
    let mut best: Option<(usize, char)> = None;
    for d in DELIMITERS {
        let rows = parse_rows(text, d, 60);
        let mut counts: std::collections::HashMap<usize, usize> = std::collections::HashMap::new();
        for r in &rows {
            *counts.entry(r.len()).or_default() += 1;
        }
        let score = counts
            .iter()
            .filter(|(width, _)| **width >= 2)
            .map(|(width, n)| n * 100 + width)
            .max()
            .unwrap_or(0);
        if score > 0 && best.is_none_or(|(s, _)| score > s) {
            best = Some((score, d));
        }
    }
    best.map(|(_, d)| d)
}

/// Nombre de colonnes utiles : sans les cellules vides en bout de ligne
/// (beaucoup de banques terminent chaque ligne par un séparateur).
fn used_width<'a>(rows: impl IntoIterator<Item = &'a Vec<String>>) -> usize {
    rows.into_iter()
        .map(|r| r.iter().rposition(|c| !c.is_empty()).map_or(0, |p| p + 1))
        .max()
        .unwrap_or(0)
}

fn cell(row: &[String], col: Option<u32>) -> &str {
    col.and_then(|c| row.get(c as usize))
        .map_or("", String::as_str)
}

fn looks_like_date(value: &str) -> bool {
    value.chars().filter(char::is_ascii_digit).count() >= 6
        && (csv_date(value, DateOrder::Dmy).is_some() || csv_date(value, DateOrder::Mdy).is_some())
}

fn looks_like_amount(value: &str) -> bool {
    !value.chars().any(char::is_alphabetic)
        && value.chars().any(|c| c.is_ascii_digit())
        && parse_money(value, None).is_some()
}

/// Choix de la banque dans le libellé : « CB … », « PRLV … »…
fn payment_of(label: &str) -> Payment {
    let key = normalize_label(label);
    let first = key.split(' ').next().unwrap_or_default();
    match first {
        _ if key.starts_with("FACTURE CARTE") => Payment::DebitCard,
        "CB" | "CARTE" => Payment::DebitCard,
        "PRLV" | "PRELEVEMENT" | "PRELEV" => Payment::DirectDebit,
        "VIR" | "VIREMENT" => Payment::BankTransfer,
        "CHQ" | "CHEQUE" => Payment::Check,
        "RETRAIT" | "DAB" => Payment::Cash,
        "FRAIS" | "COMMISSION" | "COTISATION" => Payment::Fee,
        "REMISE" => Payment::Deposit,
        _ => Payment::None,
    }
}

/// Le fichier, décodé.
pub struct CsvFile {
    text: String,
}

impl CsvFile {
    pub fn new(bytes: &[u8]) -> Self {
        CsvFile {
            text: decode(bytes),
        }
    }

    fn rows(&self, mapping: &CsvMapping) -> Result<Vec<Vec<String>>, CsvError> {
        Ok(parse_rows(
            &self.text,
            delimiter_char(&mapping.delimiter)?,
            usize::MAX,
        ))
    }

    /// Devine la correspondance des colonnes.
    pub fn detect(&self) -> Result<CsvDetection, CsvError> {
        self.detect_with(None)
    }

    /// Devine la correspondance des colonnes avec ce séparateur (choisi par
    /// l'utilisateur), ou le séparateur deviné.
    pub fn detect_with(&self, delimiter: Option<&str>) -> Result<CsvDetection, CsvError> {
        let delim = match delimiter {
            Some(d) => delimiter_char(d)?,
            None => detect_delimiter(&self.text).ok_or(CsvError::NotCsv)?,
        };
        let rows = parse_rows(&self.text, delim, usize::MAX);
        let width = used_width(&rows);
        if width < 2 {
            return Err(CsvError::NotCsv);
        }

        // La colonne des dates : celle qui en contient le plus.
        let date_hits = |c: usize| {
            rows.iter()
                .filter(|r| r.get(c).is_some_and(|v| looks_like_date(v)))
                .count()
        };
        let (date, hits) = (0..width)
            .map(|c| (c, date_hits(c)))
            .fold((0, 0), |best, cur| if cur.1 > best.1 { cur } else { best });
        if hits == 0 {
            return Err(CsvError::NoDates);
        }
        let is_data = |r: &Vec<String>| r.get(date).is_some_and(|v| looks_like_date(v));
        let first_data = rows.iter().position(is_data).unwrap_or(0);
        let header = rows[..first_data]
            .iter()
            .rposition(|r| r.iter().filter(|c| !c.is_empty()).count() >= 2);
        let data: Vec<&Vec<String>> = rows.iter().filter(|r| is_data(r)).collect();
        let names: Vec<String> = (0..width)
            .map(|c| {
                header
                    .and_then(|h| rows[h].get(c))
                    .map(|n| normalize_label(n))
                    .unwrap_or_default()
            })
            .collect();
        let named = |test: &dyn Fn(&str) -> bool| {
            (0..width).find(|&c| c != date && !names[c].contains("DATE") && test(&names[c]))
        };
        let has = |n: &str, words: &[&str]| words.iter().any(|w| n.contains(w));

        let mut debit = named(&|n| has(n, &["DEBIT"]));
        let mut credit = named(&|n| has(n, &["CREDIT"]));
        let mut amount = named(&|n| has(n, &["MONTANT", "AMOUNT", "SOMME"]));
        let memo = named(&|n| has(n, &["COMPLEMENT", "DETAIL", "COMMENT", "INFORMATION"]));
        let category = named(&|n| has(n, &["CATEGOR"]));
        let mut label = named(&|n| {
            has(
                n,
                &[
                    "LIBELLE",
                    "LABEL",
                    "DESCRIPTION",
                    "INTITULE",
                    "OPERATION",
                    "NATURE",
                    "WORDING",
                ],
            ) && !has(n, &["COMPLEMENT", "DETAIL"])
        });

        let numeric = |c: usize| {
            let values: Vec<&str> = data
                .iter()
                .filter_map(|r| r.get(c))
                .map(String::as_str)
                .filter(|v| !v.is_empty())
                .collect();
            !values.is_empty() && values.iter().all(|v| looks_like_amount(v))
        };
        if amount.is_none() && (debit.is_none() || credit.is_none()) {
            debit = None;
            credit = None;
            let candidates: Vec<usize> = (0..width)
                .filter(|&c| c != date && !has(&names[c], &["SOLDE", "BALANCE"]) && numeric(c))
                .collect();
            // Deux colonnes jamais remplies ensemble : débit et crédit.
            let exclusive = |a: usize, b: usize| {
                data.iter().all(|r| {
                    cell(r, Some(a as u32)).is_empty() != cell(r, Some(b as u32)).is_empty()
                })
            };
            match candidates.as_slice() {
                [a, b, ..] if exclusive(*a, *b) => {
                    debit = Some(*a);
                    credit = Some(*b);
                }
                [a, ..] => amount = Some(*a),
                [] => {}
            }
        }
        let money_cols: Vec<usize> = [amount, debit, credit].into_iter().flatten().collect();
        if label.is_none() {
            // Le texte le plus long en moyenne.
            label = (0..width)
                .filter(|c| *c != date && !money_cols.contains(c) && Some(*c) != memo)
                .max_by_key(|&c| {
                    let total: usize = data.iter().map(|r| cell(r, Some(c as u32)).len()).sum();
                    (total, std::cmp::Reverse(c))
                });
        }
        let label = label.unwrap_or(if date == 0 { 1 } else { 0 });

        let (mut comma, mut point) = (0, 0);
        for c in &money_cols {
            for r in &data {
                let digits: String = cell(r, Some(*c as u32))
                    .chars()
                    .filter(|ch| ch.is_ascii_digit() || *ch == ',' || *ch == '.')
                    .collect();
                match guess_decimal(&digits) {
                    Some(Decimal::Comma) => comma += 1,
                    Some(Decimal::Point) => point += 1,
                    None => {}
                }
            }
        }
        let decimal = if point > comma {
            Decimal::Point
        } else {
            Decimal::Comma
        };
        let date_order = detect_date_order(data.iter().map(|r| cell(r, Some(date as u32))));

        let to_u32 = |c: usize| u32::try_from(c).unwrap_or(u32::MAX);
        let signature = format!(
            "{}|{}",
            if delim == '\t' {
                "tab".into()
            } else {
                delim.to_string()
            },
            match header {
                Some(_) => names.join("|"),
                None => format!("{width} colonnes"),
            }
        );
        Ok(CsvDetection {
            mapping: CsvMapping {
                delimiter: delim.to_string(),
                header: header.map(to_u32),
                date: to_u32(date),
                date_order,
                label: to_u32(label),
                memo: memo.map(to_u32),
                category: category.map(to_u32),
                amount: amount.map(to_u32),
                debit: debit.map(to_u32),
                credit: credit.map(to_u32),
                decimal,
            },
            signature,
        })
    }

    /// Vrai si la correspondance désigne des colonnes qui existent.
    pub fn fits(&self, mapping: &CsvMapping) -> bool {
        let Ok(rows) = self.rows(mapping) else {
            return false;
        };
        let width = rows.iter().map(Vec::len).max().unwrap_or(0);
        let ok = |c: Option<u32>| c.is_none_or(|c| (c as usize) < width);
        ok(Some(mapping.date))
            && ok(Some(mapping.label))
            && ok(mapping.memo)
            && ok(mapping.category)
            && ok(mapping.amount)
            && ok(mapping.debit)
            && ok(mapping.credit)
            && mapping.header.is_none_or(|h| (h as usize) < rows.len())
    }

    /// Titres des colonnes et premières lignes, pour l'écran de correspondance.
    pub fn preview(&self, mapping: &CsvMapping) -> CsvPreview {
        let rows = self.rows(mapping).unwrap_or_default();
        let start = mapping.header.map_or(0, |h| h as usize + 1);
        let sample: Vec<Vec<String>> = rows
            .iter()
            .skip(start)
            .filter(|r| csv_date(cell(r, Some(mapping.date)), mapping.date_order).is_some())
            .take(SAMPLE_ROWS)
            .cloned()
            .collect();
        let width = used_width(
            rows.iter()
                .skip(start)
                .chain(mapping.header.and_then(|h| rows.get(h as usize))),
        );
        let columns = (0..width)
            .map(|c| {
                mapping
                    .header
                    .and_then(|h| rows.get(h as usize))
                    .and_then(|r| r.get(c))
                    .filter(|n| !n.is_empty())
                    .cloned()
                    .unwrap_or_else(|| format!("Colonne {}", c + 1))
            })
            .collect();
        CsvPreview { columns, sample }
    }

    /// Lit les opérations selon la correspondance.
    pub fn statement(
        &self,
        mapping: &CsvMapping,
        account_ref: String,
    ) -> Result<CsvStatement, CsvError> {
        if mapping.amount.is_none() && mapping.debit.is_none() && mapping.credit.is_none() {
            return Err(CsvError::Mapping(
                "choisis la colonne du montant, ou celles du débit et du crédit".into(),
            ));
        }
        let rows = self.rows(mapping)?;
        let start = mapping.header.map_or(0, |h| h as usize + 1);
        let mut lines = Vec::new();
        let mut ignored = 0u32;
        for (i, row) in rows.iter().enumerate().skip(start) {
            let line_no = i + 1;
            let Some(date) = csv_date(cell(row, Some(mapping.date)), mapping.date_order) else {
                ignored += 1;
                continue;
            };
            let bad = |what: &str| CsvError::Line {
                line: line_no,
                what: what.into(),
            };
            let read = |c: Option<u32>| {
                let v = cell(row, c);
                if v.is_empty() {
                    Ok(None)
                } else {
                    parse_money(v, Some(mapping.decimal))
                        .map(Some)
                        .ok_or_else(|| bad(&format!("montant illisible « {v} »")))
                }
            };
            let amount = if mapping.amount.is_some() {
                read(mapping.amount)?.ok_or_else(|| bad("montant vide"))?
            } else {
                let debit = read(mapping.debit)?.filter(|m| m.cents() != 0);
                let credit = read(mapping.credit)?.filter(|m| m.cents() != 0);
                match (debit, credit) {
                    (Some(d), _) => releveo_core::Money::from_cents(-d.cents().abs()),
                    (None, Some(c)) => releveo_core::Money::from_cents(c.cents().abs()),
                    (None, None) => {
                        // Ligne à zéro (information de la banque) : ignorée.
                        if read(mapping.debit)?.is_some() || read(mapping.credit)?.is_some() {
                            ignored += 1;
                            continue;
                        }
                        return Err(bad("ni débit ni crédit"));
                    }
                }
            };
            let label = cell(row, Some(mapping.label)).to_owned();
            let memo = Some(cell(row, mapping.memo))
                .filter(|m| !m.is_empty() && *m != label)
                .map(str::to_owned);
            let category = Some(cell(row, mapping.category))
                .filter(|c| !c.is_empty())
                .map(str::to_owned);
            lines.push(BankLine {
                bank_ref: None,
                date,
                amount,
                payment: payment_of(&label),
                label,
                memo,
                number: None,
                category,
                extra: LineExtra::default(),
            });
        }
        if lines.is_empty() {
            return Err(CsvError::NoLines);
        }
        lines.sort_by_key(|l| l.date);
        let mut statement = BankStatement {
            account_ref,
            account_hint: String::new(),
            account_name: None,
            source: StatementSource::Csv,
            kind: None,
            currency: None,
            start: None,
            end: None,
            closing: None,
            software: None,
            lines,
        };
        statement.fill_missing_refs();
        statement.fill_period();
        Ok(CsvStatement { statement, ignored })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cellules_entre_guillemets() {
        let rows = parse_rows(
            "a;\"b;c\";\"d \"\"e\"\"\"\r\n\r\n\"f\r\ng\";h\n",
            ';',
            usize::MAX,
        );
        assert_eq!(
            rows,
            vec![vec!["a", "b;c", "d \"e\""], vec!["f g", "h"]],
            "retour à la ligne entre guillemets réduit à un espace"
        );
    }

    #[test]
    fn separateur() {
        assert_eq!(detect_delimiter("a;b;c\n1;2,5;3\n"), Some(';'));
        assert_eq!(detect_delimiter("a,b,c\n1,2.5,3\n"), Some(','));
        assert_eq!(detect_delimiter("a\tb\n1\t2\n"), Some('\t'));
        assert_eq!(detect_delimiter("une seule colonne\n"), None);
        let file = CsvFile::new(b"02/11/2026;Achat;-1,50\n03/11/2026;Vente;2,00\n");
        assert_eq!(file.detect_with(Some(";")).unwrap().mapping.amount, Some(2));
        assert_eq!(file.detect_with(Some("|")), Err(CsvError::NotCsv));
    }

    #[test]
    fn paiement_d_apres_le_libelle() {
        assert_eq!(payment_of("CB CARREFOUR 12/09"), Payment::DebitCard);
        assert_eq!(payment_of("PRLV SEPA EDF"), Payment::DirectDebit);
        assert_eq!(payment_of("VIR SEPA EMPLOYEUR"), Payment::BankTransfer);
        assert_eq!(payment_of("FACTURE CARTE DU 03/11"), Payment::DebitCard);
        assert_eq!(payment_of("Boulangerie"), Payment::None);
    }

    #[test]
    fn pas_un_csv() {
        assert_eq!(CsvFile::new(b"bonjour\n").detect(), Err(CsvError::NotCsv));
        assert_eq!(CsvFile::new(b"a;b\nc;d\n").detect(), Err(CsvError::NoDates));
    }
}
