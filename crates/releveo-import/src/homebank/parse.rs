//! Lecture du XML d'un fichier HomeBank (voir `docs/FORMAT_XHB.md`).

use std::collections::HashMap;

use chrono::NaiveDate;
use quick_xml::Reader;
use quick_xml::XmlVersion;
use quick_xml::events::{BytesStart, Event};
use releveo_core::Money;

use super::model::*;
use crate::report::{Anomaly, AnomalyKind};

#[derive(Debug, thiserror::Error)]
pub enum ParseError {
    #[error("ce fichier n'est pas un portefeuille HomeBank (balise <homebank> absente)")]
    NotHomeBank,
    #[error("XML illisible : {0}")]
    Xml(#[from] quick_xml::Error),
}

type Attrs = HashMap<String, String>;

fn attributes(e: &BytesStart<'_>) -> Result<Attrs, ParseError> {
    let mut map = HashMap::new();
    for attr in e.attributes() {
        let attr = attr.map_err(quick_xml::Error::from)?;
        let key = attr.key.as_ref().to_owned();
        let value = attr.normalized_value(XmlVersion::Implicit1_0)?.into_owned();
        map.insert(key, value);
    }
    Ok(map)
}

/// Lit les attributs d'un élément et note les valeurs illisibles.
struct Fields<'a> {
    attrs: Attrs,
    element: &'static str,
    anomalies: &'a mut Vec<Anomaly>,
}

impl Fields<'_> {
    fn int(&mut self, name: &str) -> u32 {
        match self.attrs.get(name) {
            None => 0,
            Some(v) => v.trim().parse::<i64>().map_or_else(
                |_| {
                    self.bad(name);
                    0
                },
                |n| u32::try_from(n).unwrap_or(0),
            ),
        }
    }

    fn signed(&mut self, name: &str) -> i64 {
        match self.attrs.get(name) {
            None => 0,
            Some(v) => v.trim().parse::<i64>().unwrap_or_else(|_| {
                self.bad(name);
                0
            }),
        }
    }

    fn text(&self, name: &str) -> Option<String> {
        self.attrs
            .get(name)
            .map(|s| s.trim().to_owned())
            .filter(|s| !s.is_empty())
    }

    fn amount(&mut self, name: &str) -> Money {
        match self.attrs.get(name) {
            None => Money::ZERO,
            Some(v) => parse_amount(v).unwrap_or_else(|| {
                self.bad(name);
                Money::ZERO
            }),
        }
    }

    fn date(&mut self, name: &str) -> Option<NaiveDate> {
        let raw = self.attrs.get(name)?.trim();
        // 0 = « aucune date » dans HomeBank.
        if raw == "0" {
            return None;
        }
        let date = raw.parse::<i32>().ok().and_then(julian_to_date);
        if date.is_none() {
            self.bad(name);
        }
        date
    }

    fn bad(&mut self, name: &str) {
        self.anomalies.push(Anomaly::new(
            AnomalyKind::UnreadableValue,
            format!(
                "valeur illisible pour « {name} » dans un élément <{}>",
                self.element
            ),
        ));
    }
}

/// Montant décimal écrit par un `double` → centimes, arrondi au plus proche.
pub fn parse_amount(raw: &str) -> Option<Money> {
    let value: f64 = raw.trim().parse().ok()?;
    if !value.is_finite() || value.abs() > 1e15 {
        return None;
    }
    Some(Money::from_cents((value * 100.0).round() as i64))
}

/// Jour julien GLib (1 = 1ᵉʳ janvier de l'an 1) → date.
pub fn julian_to_date(julian: i32) -> Option<NaiveDate> {
    (julian > 0)
        .then(|| NaiveDate::from_num_days_from_ce_opt(julian))
        .flatten()
}

fn tag_names(raw: Option<String>) -> Vec<String> {
    raw.map(|s| s.split_whitespace().map(str::to_owned).collect())
        .unwrap_or_default()
}

fn splits(f: &mut Fields<'_>) -> Vec<XhbSplit> {
    let (Some(cats), Some(amts)) = (f.attrs.get("scat").cloned(), f.attrs.get("samt").cloned())
    else {
        return Vec::new();
    };
    let mems = f.attrs.get("smem").cloned().unwrap_or_default();
    let cats: Vec<&str> = cats.split("||").collect();
    let amts: Vec<&str> = amts.split("||").collect();
    let mems: Vec<&str> = mems.split("||").collect();
    if cats.len() != amts.len() {
        f.anomalies.push(Anomaly::new(
            AnomalyKind::UnreadableValue,
            "ventilation dont les listes de catégories et de montants n'ont pas la même longueur",
        ));
    }
    cats.iter()
        .zip(&amts)
        .enumerate()
        .map(|(i, (cat, amt))| {
            let amount = parse_amount(amt).unwrap_or_else(|| {
                f.bad("samt");
                Money::ZERO
            });
            XhbSplit {
                category: cat.trim().parse().unwrap_or(0),
                amount,
                memo: mems
                    .get(i)
                    .map(|m| m.trim().to_owned())
                    .filter(|m| !m.is_empty()),
            }
        })
        .collect()
}

fn txn_fields(f: &mut Fields<'_>) -> XhbTxnFields {
    XhbTxnFields {
        amount: f.amount("amount"),
        account: f.int("account"),
        dst_account: f.int("dst_account"),
        paymode: f.int("paymode"),
        status: f.int("st"),
        flags: f.int("flags"),
        payee: f.int("payee"),
        category: f.int("category"),
        memo: f.text("wording"),
        info: f.text("info"),
        tags: tag_names(f.text("tags")),
        splits: splits(f),
    }
}

/// Lit le contenu d'un fichier `.xhb`. Les valeurs illisibles sont remplacées
/// par une valeur neutre et signalées dans `anomalies` ; seule une erreur de
/// structure XML fait échouer la lecture.
pub fn parse(xml: &str, anomalies: &mut Vec<Anomaly>) -> Result<XhbFile, ParseError> {
    let mut reader = Reader::from_str(xml);
    let mut file = XhbFile::default();
    let mut seen_root = false;

    loop {
        let event = reader.read_event()?;
        let e = match &event {
            Event::Start(e) | Event::Empty(e) => e,
            Event::Eof => break,
            _ => continue,
        };
        let name = e.name();
        let element: &'static str = match name.as_ref() {
            "homebank" => "homebank",
            "properties" => "properties",
            "cur" => "cur",
            "account" => "account",
            "pay" => "pay",
            "cat" => "cat",
            "tag" => "tag",
            "asg" => "asg",
            "fav" => "fav",
            "ope" => "ope",
            other => {
                anomalies.push(Anomaly::new(
                    AnomalyKind::Ignored,
                    format!("élément <{other}> non pris en charge, ignoré"),
                ));
                continue;
            }
        };
        let mut f = Fields {
            attrs: attributes(e)?,
            element,
            anomalies,
        };

        match element {
            "homebank" => {
                seen_root = true;
                file.version = f.text("v").unwrap_or_default();
            }
            "properties" => {
                file.title = f.text("title");
                file.base_currency = f.int("curr");
            }
            "cur" => file.currencies.push(XhbCurrency {
                key: f.int("key"),
                iso: f.text("iso").unwrap_or_default(),
                name: f.text("name").unwrap_or_default(),
                symbol: f.text("symb").unwrap_or_default(),
                symbol_prefix: f.int("syprf") != 0,
                decimal_char: f.attrs.get("dchar").cloned().unwrap_or_else(|| ",".into()),
                group_char: f.attrs.get("gchar").cloned().unwrap_or_else(|| " ".into()),
                frac: f.int("frac").min(8) as u8,
                rate: f
                    .attrs
                    .get("rate")
                    .and_then(|r| r.trim().parse().ok())
                    .unwrap_or(0.0),
                rate_date: f.date("mdate"),
            }),
            "account" => file.accounts.push(XhbAccount {
                key: f.int("key"),
                position: f.signed("pos"),
                name: f.text("name").unwrap_or_default(),
                kind: f.int("type"),
                currency: f.int("curr"),
                flags: f.int("flags"),
                number: f.text("number"),
                bank_name: f.text("bankname"),
                group: f.text("group"),
                notes: f.text("notes"),
                initial: f.amount("initial"),
                minimum: f.amount("minimum"),
                maximum: f.amount("maximum"),
                reconciled_on: f.date("rdate"),
            }),
            "pay" => file.payees.push(XhbPayee {
                key: f.int("key"),
                name: f.text("name").unwrap_or_default(),
                category: f.int("category"),
                paymode: f.int("paymode"),
            }),
            "cat" => {
                let mut budget_by_month = [None; 12];
                for (i, slot) in budget_by_month.iter_mut().enumerate() {
                    let key = format!("b{}", i + 1);
                    if f.attrs.contains_key(&key) {
                        *slot = Some(f.amount(&key));
                    }
                }
                let budget_every_month = f.attrs.contains_key("b0").then(|| f.amount("b0"));
                file.categories.push(XhbCategory {
                    key: f.int("key"),
                    parent: f.int("parent"),
                    flags: f.int("flags"),
                    name: f.text("name").unwrap_or_default(),
                    budget_every_month,
                    budget_by_month,
                });
            }
            "tag" => file.tags.push(XhbTag {
                key: f.int("key"),
                name: f.text("name").unwrap_or_default(),
            }),
            "asg" => file.rules.push(XhbRule {
                key: f.int("key"),
                position: f.signed("pos"),
                flags: f.int("flags"),
                field: f.int("field"),
                pattern: f.attrs.get("name").cloned().unwrap_or_default(),
                payee: f.int("payee"),
                category: f.int("category"),
                paymode: f.int("paymode"),
                amount: f.amount("amount"),
                tags: tag_names(f.text("tags")),
            }),
            "fav" => {
                let fields = txn_fields(&mut f);
                file.templates.push(XhbTemplate {
                    key: f.int("key"),
                    next_date: f.date("nextdate"),
                    every: f.int("every"),
                    unit: f.int("unit"),
                    limit: f.int("limit"),
                    weekend: f.int("weekend"),
                    fields,
                });
            }
            "ope" => {
                let index = file.operations.len();
                let Some(date) = f.date("date") else {
                    // `date` a déjà été signalée comme illisible.
                    continue;
                };
                let kxfer = f.int("kxfer");
                let fields = txn_fields(&mut f);
                file.operations.push(XhbOperation {
                    index,
                    date,
                    kxfer,
                    fields,
                });
            }
            _ => unreachable!(),
        }
    }

    if !seen_root {
        return Err(ParseError::NotHomeBank);
    }
    Ok(file)
}

#[cfg(test)]
mod tests {
    use chrono::Datelike;

    use super::*;

    #[test]
    fn montants_arrondis_au_centime() {
        assert_eq!(parse_amount("12.300000000000001").unwrap().cents(), 1230);
        assert_eq!(parse_amount("-45.990000000000002").unwrap().cents(), -4599);
        assert_eq!(parse_amount("-0.1").unwrap().cents(), -10);
        assert_eq!(parse_amount("2450").unwrap().cents(), 245_000);
        assert_eq!(parse_amount("1e3").unwrap().cents(), 100_000);
        assert!(parse_amount("abc").is_none());
        assert!(parse_amount("inf").is_none());
    }

    #[test]
    fn dates_juliennes() {
        // 1 = 1er janvier de l'an 1 (calendrier GLib).
        assert_eq!(julian_to_date(1), NaiveDate::from_ymd_opt(1, 1, 1));
        let d = NaiveDate::from_ymd_opt(2026, 11, 28).unwrap();
        assert_eq!(julian_to_date(d.num_days_from_ce()), Some(d));
        assert_eq!(julian_to_date(0), None);
    }

    #[test]
    fn refuse_un_fichier_qui_n_est_pas_homebank() {
        let mut a = Vec::new();
        assert!(matches!(
            parse("<autre/>", &mut a),
            Err(ParseError::NotHomeBank)
        ));
    }

    #[test]
    fn valeurs_illisibles_signalees_sans_echouer() {
        let mut a = Vec::new();
        let f = parse(
            r#"<homebank v="1.6"><ope date="pas-une-date" amount="-1" account="1"/><ope date="739000" amount="x" account="1"/></homebank>"#,
            &mut a,
        )
        .unwrap();
        assert_eq!(f.operations.len(), 1, "l'opération sans date est écartée");
        assert_eq!(f.operations[0].fields.amount, Money::ZERO);
        assert_eq!(a.len(), 2);
        assert!(a.iter().all(|x| x.kind == AnomalyKind::UnreadableValue));
    }
}
