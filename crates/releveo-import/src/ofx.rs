//! Lecteur de relevés OFX/QFX.
//!
//! Deux variantes existent :
//! - **OFX 1.x (SGML)**, la plus courante dans les banques françaises : un
//!   en-tête `CLÉ:VALEUR`, puis des balises dont les feuilles ne sont pas
//!   fermées (`<TRNAMT>-12.34`) ;
//! - **OFX 2.x (XML)** : un prologue `<?xml?>` / `<?OFX?>`, toutes les balises
//!   fermées.
//!
//! Le lecteur accepte les deux avec la même règle : une balise suivie d'un
//! texte est une feuille, une balise suivie d'une autre balise ouvre un
//! groupe. Les comptes bancaires (`STMTRS`) et les cartes (`CCSTMTRS`) sont
//! lus ; le reste (titres, prêts) est ignoré.

use chrono::NaiveDate;
use releveo_core::Money;
use releveo_core::bank::{BankLine, BankStatement};
use releveo_core::model::{AccountKind, Payment};

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum OfxError {
    #[error("ce fichier n'est pas un relevé OFX")]
    NotOfx,
    #[error("ce fichier OFX ne contient aucun relevé de compte bancaire ou de carte")]
    NoStatement,
    #[error("relevé OFX illisible : {0}")]
    Invalid(String),
}

/// Un élément du fichier : une feuille (avec une valeur) ou un groupe.
#[derive(Debug, Default)]
struct Node {
    name: String,
    value: Option<String>,
    children: Vec<Node>,
}

impl Node {
    fn child(&self, name: &str) -> Option<&Node> {
        self.children.iter().find(|c| c.name == name)
    }

    /// Valeur d'une feuille enfant, sans espaces autour ; `None` si vide.
    fn text(&self, name: &str) -> Option<&str> {
        self.child(name)
            .and_then(|c| c.value.as_deref())
            .map(str::trim)
            .filter(|v| !v.is_empty())
    }

    /// Tous les descendants qui portent ce nom, dans l'ordre du fichier.
    fn find_all<'a>(&'a self, name: &str, out: &mut Vec<&'a Node>) {
        for c in &self.children {
            if c.name == name {
                out.push(c);
            } else {
                c.find_all(name, out);
            }
        }
    }
}

/// Texte du fichier : UTF-8 s'il est valide, sinon Windows-1252 (le jeu de
/// caractères annoncé par la plupart des banques françaises).
fn decode(bytes: &[u8]) -> String {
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

fn unescape(s: &str) -> String {
    if !s.contains('&') {
        return s.to_owned();
    }
    let mut out = String::with_capacity(s.len());
    let mut rest = s;
    while let Some(pos) = rest.find('&') {
        out.push_str(&rest[..pos]);
        rest = &rest[pos..];
        let Some(end) = rest.find(';').filter(|&e| e <= 10) else {
            out.push('&');
            rest = &rest[1..];
            continue;
        };
        let entity = &rest[1..end];
        let decoded = match entity {
            "amp" => Some('&'),
            "lt" => Some('<'),
            "gt" => Some('>'),
            "quot" => Some('"'),
            "apos" => Some('\''),
            "nbsp" => Some(' '),
            _ => entity
                .strip_prefix("#x")
                .or_else(|| entity.strip_prefix("#X"))
                .and_then(|h| u32::from_str_radix(h, 16).ok())
                .or_else(|| entity.strip_prefix('#').and_then(|d| d.parse().ok()))
                .and_then(char::from_u32),
        };
        match decoded {
            Some(c) => {
                out.push(c);
                rest = &rest[end + 1..];
            }
            None => {
                out.push('&');
                rest = &rest[1..];
            }
        }
    }
    out.push_str(rest);
    out
}

/// Construit l'arbre des éléments à partir de `<OFX>`.
fn parse_tree(text: &str) -> Result<Node, OfxError> {
    let upper = text.to_ascii_uppercase();
    let start = upper.find("<OFX>").ok_or(OfxError::NotOfx)?;
    let body = &text[start..];

    let mut stack: Vec<Node> = vec![Node::default()];
    let mut rest = body;
    while let Some(lt) = rest.find('<') {
        rest = &rest[lt..];
        // Commentaires et instructions de traitement.
        if rest.starts_with("<!--") {
            rest = rest.find("-->").map_or("", |e| &rest[e + 3..]);
            continue;
        }
        if rest.starts_with("<?") || rest.starts_with("<!") {
            rest = rest.find('>').map_or("", |e| &rest[e + 1..]);
            continue;
        }
        let gt = rest
            .find('>')
            .ok_or_else(|| OfxError::Invalid("balise non terminée".into()))?;
        let tag = rest[1..gt].trim();
        rest = &rest[gt + 1..];
        let value_end = rest.find('<').unwrap_or(rest.len());
        let value = &rest[..value_end];

        if let Some(name) = tag.strip_prefix('/') {
            let name = name.trim().to_ascii_uppercase();
            // Ferme le groupe correspondant ; une feuille fermée (XML) a déjà
            // été rangée, sa balise fermante est ignorée.
            if let Some(pos) = stack.iter().rposition(|n| n.name == name)
                && pos > 0
            {
                while stack.len() > pos {
                    let node = stack.pop().unwrap_or_default();
                    if let Some(parent) = stack.last_mut() {
                        parent.children.push(node);
                    }
                }
            }
            continue;
        }

        let name = tag
            .split_whitespace()
            .next()
            .unwrap_or_default()
            .to_ascii_uppercase();
        if tag.ends_with('/') {
            continue; // <BALISE/> : vide
        }
        if value.trim().is_empty() {
            stack.push(Node {
                name,
                ..Node::default()
            });
        } else if let Some(parent) = stack.last_mut() {
            parent.children.push(Node {
                name,
                value: Some(unescape(value.trim())),
                children: Vec::new(),
            });
        }
    }
    // Groupes jamais fermés : on les range quand même.
    while stack.len() > 1 {
        let node = stack.pop().unwrap_or_default();
        if let Some(parent) = stack.last_mut() {
            parent.children.push(node);
        }
    }
    stack.pop().ok_or(OfxError::NotOfx)
}

/// `20261028`, `20261028120000`, `20261028120000.000[+1:CET]` → 28/10/2026.
fn parse_date(value: &str) -> Option<NaiveDate> {
    let digits = value.get(..8)?;
    NaiveDate::parse_from_str(digits, "%Y%m%d").ok()
}

/// `-12.34`, `12,3`, `+1 234.50`, `12.340` → centimes.
fn parse_amount(value: &str) -> Option<Money> {
    let mut v: String = value.chars().filter(|c| !c.is_whitespace()).collect();
    // Plus de deux décimales : acceptées seulement si ce sont des zéros.
    if let Some(pos) = v.rfind(['.', ',']) {
        while v.len() - pos - 1 > 2 && v.ends_with('0') {
            v.pop();
        }
    }
    v.parse().ok()
}

fn payment(trn_type: Option<&str>) -> Payment {
    match trn_type.unwrap_or_default().to_ascii_uppercase().as_str() {
        "CHECK" => Payment::Check,
        "ATM" | "CASH" => Payment::Cash,
        "POS" => Payment::DebitCard,
        "XFER" | "DIRECTDEP" => Payment::BankTransfer,
        "DIRECTDEBIT" | "PAYMENT" => Payment::DirectDebit,
        "REPEATPMT" => Payment::StandingOrder,
        "FEE" | "SRVCHG" => Payment::Fee,
        "DEP" => Payment::Deposit,
        _ => Payment::None,
    }
}

fn account_kind(acct_type: Option<&str>) -> Option<AccountKind> {
    match acct_type?.to_ascii_uppercase().as_str() {
        "CHECKING" => Some(AccountKind::Checking),
        "SAVINGS" | "MONEYMRKT" => Some(AccountKind::Savings),
        "CREDITLINE" => Some(AccountKind::CreditCard),
        _ => None,
    }
}

fn hint(acct_id: &str) -> String {
    let digits: String = acct_id.chars().filter(|c| !c.is_whitespace()).collect();
    let tail: String = digits
        .chars()
        .rev()
        .take(4)
        .collect::<Vec<_>>()
        .into_iter()
        .rev()
        .collect();
    tail
}

fn statement(st: &Node, credit_card: bool) -> Result<BankStatement, OfxError> {
    let (account_ref, account_hint, kind) = if credit_card {
        let from = st.child("CCACCTFROM");
        let id = from.and_then(|f| f.text("ACCTID")).unwrap_or_default();
        (
            format!("ofx:cc:{id}"),
            hint(id),
            Some(AccountKind::CreditCard),
        )
    } else {
        let from = st.child("BANKACCTFROM");
        let get = |k: &str| from.and_then(|f| f.text(k)).unwrap_or_default();
        (
            format!(
                "ofx:{}:{}:{}",
                get("BANKID"),
                get("BRANCHID"),
                get("ACCTID")
            ),
            hint(get("ACCTID")),
            account_kind(from.and_then(|f| f.text("ACCTTYPE"))),
        )
    };

    let list = st.child("BANKTRANLIST");
    let mut lines = Vec::new();
    for (i, t) in list
        .map(|l| l.children.iter().filter(|c| c.name == "STMTTRN"))
        .into_iter()
        .flatten()
        .enumerate()
    {
        let bad = |what: &str| OfxError::Invalid(format!("opération n° {} : {what}", i + 1));
        let date = t
            .text("DTPOSTED")
            .or_else(|| t.text("DTUSER"))
            .and_then(parse_date)
            .ok_or_else(|| bad("date illisible"))?;
        let amount = t
            .text("TRNAMT")
            .and_then(parse_amount)
            .ok_or_else(|| bad("montant illisible"))?;
        let name = t
            .text("NAME")
            .or_else(|| t.child("PAYEE").and_then(|p| p.text("NAME")));
        let memo = t.text("MEMO");
        let label = name.or(memo).unwrap_or_default().to_owned();
        lines.push(BankLine {
            bank_ref: t.text("FITID").map(str::to_owned),
            date,
            amount,
            memo: memo.filter(|m| Some(*m) != name).map(str::to_owned),
            label,
            number: t.text("CHECKNUM").map(str::to_owned),
            payment: payment(t.text("TRNTYPE")),
        });
    }
    // Les banques listent souvent du plus récent au plus ancien.
    lines.sort_by_key(|l| l.date);

    let closing = st.child("LEDGERBAL").and_then(|b| {
        Some((
            b.text("BALAMT").and_then(parse_amount)?,
            b.text("DTASOF").and_then(parse_date)?,
        ))
    });

    Ok(BankStatement {
        account_ref,
        account_hint,
        kind,
        currency: st.text("CURDEF").map(str::to_ascii_uppercase),
        start: list.and_then(|l| l.text("DTSTART")).and_then(parse_date),
        end: list.and_then(|l| l.text("DTEND")).and_then(parse_date),
        closing,
        lines,
    })
}

/// Lit un fichier OFX/QFX : un relevé par compte qu'il contient.
pub fn parse_ofx(bytes: &[u8]) -> Result<Vec<BankStatement>, OfxError> {
    let root = parse_tree(&decode(bytes))?;
    let mut out = Vec::new();
    let mut found = Vec::new();
    root.find_all("STMTRS", &mut found);
    for st in found {
        out.push(statement(st, false)?);
    }
    let mut found = Vec::new();
    root.find_all("CCSTMTRS", &mut found);
    for st in found {
        out.push(statement(st, true)?);
    }
    if out.is_empty() {
        return Err(OfxError::NoStatement);
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dates_et_montants() {
        let d = |y, m, j| NaiveDate::from_ymd_opt(y, m, j);
        assert_eq!(parse_date("20261028"), d(2026, 10, 28));
        assert_eq!(parse_date("20261028120000.000[+1:CET]"), d(2026, 10, 28));
        assert_eq!(parse_date("2026"), None);

        let m = |c| Some(Money::from_cents(c));
        assert_eq!(parse_amount("-12.34"), m(-1234));
        assert_eq!(parse_amount("12,3"), m(1230));
        assert_eq!(parse_amount("+1 234.50"), m(123_450));
        assert_eq!(parse_amount("12.340"), m(1234));
        assert_eq!(parse_amount("12.345"), None);
        assert_eq!(parse_amount("abc"), None);
    }

    #[test]
    fn entites_et_encodage() {
        assert_eq!(unescape("A &amp; B &#233;t&#xE9; &lt;"), "A & B été <");
        assert_eq!(unescape("R&D"), "R&D");
        assert_eq!(decode(b"\xC9t\xE9 \x80"), "Été €");
        assert_eq!(decode("Été".as_bytes()), "Été");
    }

    #[test]
    fn pas_un_ofx() {
        assert_eq!(parse_ofx(b"Date;Montant\n"), Err(OfxError::NotOfx));
        assert_eq!(
            parse_ofx(b"<OFX><SIGNONMSGSRSV1></SIGNONMSGSRSV1></OFX>"),
            Err(OfxError::NoStatement)
        );
    }
}
