//! Écriture d'un fichier HomeBank lu dans la base Releveo.

use std::collections::{BTreeMap, HashMap};

use chrono::{Datelike, NaiveDate};
use releveo_core::Money;
use releveo_core::model::{
    AccountKind, AssignMode, CategoryKind, Id, Payment, RecurrenceUnit, RuleField, StatementSource,
    Status, WeekendRule, YearMonth,
};
use releveo_db::{
    Database, DbError, NewAccount, NewCategory, NewCurrency, NewPayee, NewRule, NewSplit,
    NewTemplate, NewTransaction, Writer,
};

use super::model::{XhbFile, XhbTxnFields, flags};
use super::parse::{ParseError, parse};
use crate::report::{Anomaly, AnomalyKind, ImportReport};

#[derive(Debug, thiserror::Error)]
pub enum ImportError {
    #[error(
        "le portefeuille contient déjà des données : l'import HomeBank se fait dans un portefeuille vide"
    )]
    NotEmpty,
    #[error("{0}")]
    Parse(#[from] ParseError),
    #[error("{0}")]
    Db(#[from] DbError),
}

fn account_kind(code: u32, anomalies: &mut Vec<Anomaly>) -> AccountKind {
    match code {
        0 | 1 => AccountKind::Bank,
        2 => AccountKind::Cash,
        3 => AccountKind::Asset,
        4 => AccountKind::CreditCard,
        5 => AccountKind::Liability,
        6 => AccountKind::Checking,
        7 => AccountKind::Savings,
        other => {
            anomalies.push(Anomaly::new(
                AnomalyKind::UnknownCode,
                format!("type de compte inconnu ({other}), importé comme « banque »"),
            ));
            AccountKind::Bank
        }
    }
}

fn status(code: u32, anomalies: &mut Vec<Anomaly>) -> Status {
    match code {
        0 => Status::None,
        1 => Status::Cleared,
        2 => Status::Reconciled,
        3 => Status::Remind,
        4 => Status::Void,
        other => {
            anomalies.push(Anomaly::new(
                AnomalyKind::UnknownCode,
                format!("statut d'opération inconnu ({other}), importé comme « aucun »"),
            ));
            Status::None
        }
    }
}

fn payment(code: u32, anomalies: &mut Vec<Anomaly>) -> Payment {
    match code {
        0 => Payment::None,
        1 => Payment::CreditCard,
        2 => Payment::Check,
        3 => Payment::Cash,
        4 => Payment::BankTransfer,
        5 => Payment::InternalTransfer,
        6 => Payment::DebitCard,
        7 => Payment::StandingOrder,
        8 => Payment::ElectronicPayment,
        9 => Payment::Deposit,
        10 => Payment::Fee,
        11 => Payment::DirectDebit,
        12 => Payment::MobilePhone,
        other => {
            anomalies.push(Anomaly::new(
                AnomalyKind::UnknownCode,
                format!("moyen de paiement inconnu ({other}), importé comme « aucun »"),
            ));
            Payment::None
        }
    }
}

fn mode(flag_do: bool, flag_overwrite: bool) -> AssignMode {
    match (flag_do, flag_overwrite) {
        (false, _) => AssignMode::Off,
        (true, false) => AssignMode::IfEmpty,
        (true, true) => AssignMode::Overwrite,
    }
}

/// Correspondance clé HomeBank → identifiant Releveo, qui signale les clés
/// inconnues.
struct Keys {
    map: HashMap<u32, Id>,
    what: &'static str,
}

impl Keys {
    fn new(what: &'static str) -> Self {
        Keys {
            map: HashMap::new(),
            what,
        }
    }

    fn get(&self, key: u32, anomalies: &mut Vec<Anomaly>) -> Option<Id> {
        if key == 0 {
            return None;
        }
        let id = self.map.get(&key).copied();
        if id.is_none() {
            anomalies.push(Anomaly::new(
                AnomalyKind::MissingReference,
                format!("{} introuvable (clé {key}), référence ignorée", self.what),
            ));
        }
        id
    }
}

struct Importer<'w, 'a> {
    w: &'w Writer<'a>,
    anomalies: Vec<Anomaly>,
    currencies: Keys,
    accounts: Keys,
    categories: Keys,
    payees: Keys,
    tags_by_name: HashMap<String, Id>,
    tags_by_key: HashMap<u32, Id>,
}

impl Importer<'_, '_> {
    fn tag_ids(&mut self, names: &[String]) -> Result<Vec<Id>, DbError> {
        let mut ids = Vec::new();
        for name in names {
            // Selon la version, un tag est référencé par son nom ou par sa clé.
            let id = match name
                .parse::<u32>()
                .ok()
                .and_then(|k| self.tags_by_key.get(&k))
            {
                Some(id) => *id,
                None => match self.tags_by_name.get(name) {
                    Some(id) => *id,
                    None => {
                        let id = self.w.insert_tag(name, None)?;
                        self.tags_by_name.insert(name.clone(), id);
                        id
                    }
                },
            };
            if !ids.contains(&id) {
                ids.push(id);
            }
        }
        Ok(ids)
    }

    fn splits(&mut self, f: &XhbTxnFields, what: &str) -> Vec<NewSplit> {
        if f.splits.is_empty() {
            return Vec::new();
        }
        let total: Money = f.splits.iter().map(|s| s.amount).sum();
        if total != f.amount {
            self.anomalies.push(Anomaly::new(
                AnomalyKind::UnbalancedSplit,
                format!(
                    "{what} : ventilation de {total} pour un montant de {}, importée telle quelle",
                    f.amount
                ),
            ));
        }
        f.splits
            .iter()
            .map(|s| NewSplit {
                category_id: self.categories.get(s.category, &mut self.anomalies),
                amount: s.amount,
                memo: s.memo.clone(),
            })
            .collect()
    }
}

fn write_file(w: &Writer<'_>, file: &XhbFile, today: NaiveDate) -> Result<Vec<Anomaly>, DbError> {
    let mut im = Importer {
        w,
        anomalies: Vec::new(),
        currencies: Keys::new("devise"),
        accounts: Keys::new("compte"),
        categories: Keys::new("catégorie"),
        payees: Keys::new("tiers"),
        tags_by_name: HashMap::new(),
        tags_by_key: HashMap::new(),
    };

    if let Some(title) = &file.title {
        w.set_meta("title", title)?;
    }
    w.set_meta("imported_from", "homebank")?;

    // Devises (une devise euro par défaut si le fichier n'en déclare aucune).
    if file.currencies.is_empty() {
        let id = w.insert_currency(&NewCurrency {
            iso_code: "EUR".into(),
            name: "Euro".into(),
            symbol: "€".into(),
            decimal_char: ",".into(),
            group_char: " ".into(),
            frac_digits: 2,
            rate: 1.0,
            is_base: true,
            ..Default::default()
        })?;
        im.currencies.map.insert(file.base_currency.max(1), id);
    }
    for c in &file.currencies {
        let is_base = c.key == file.base_currency || file.currencies.len() == 1;
        let id = w.insert_currency(&NewCurrency {
            iso_code: c.iso.clone(),
            name: c.name.clone(),
            symbol: c.symbol.clone(),
            symbol_prefix: c.symbol_prefix,
            decimal_char: c.decimal_char.clone(),
            group_char: c.group_char.clone(),
            frac_digits: c.frac,
            rate: if is_base || c.rate == 0.0 {
                1.0
            } else {
                c.rate
            },
            rate_updated_on: c.rate_date,
            is_base,
            external_id: Some(c.key.to_string()),
        })?;
        im.currencies.map.insert(c.key, id);
    }
    let default_currency = *im
        .currencies
        .map
        .get(&file.base_currency)
        .or_else(|| im.currencies.map.values().next())
        .expect("au moins une devise");

    // Comptes.
    for a in &file.accounts {
        let kind = account_kind(a.kind, &mut im.anomalies);
        let currency_id = im
            .currencies
            .get(a.currency, &mut im.anomalies)
            .unwrap_or(default_currency);
        let id = w.insert_account(&NewAccount {
            name: a.name.clone(),
            kind,
            group_name: a.group.clone(),
            institution: a.bank_name.clone(),
            number: a.number.clone(),
            currency_id,
            initial_balance: a.initial,
            overdraft_limit: (a.minimum != Money::ZERO).then_some(a.minimum),
            max_balance: (a.maximum != Money::ZERO).then_some(a.maximum),
            closed: a.flags & flags::ACC_CLOSED != 0,
            exclude_summary: a.flags & flags::ACC_NO_SUMMARY != 0,
            exclude_budget: a.flags & flags::ACC_NO_BUDGET != 0,
            exclude_reports: a.flags & flags::ACC_NO_REPORT != 0,
            last_reconciled_on: a.reconciled_on,
            website: None,
            notes: a.notes.clone(),
            position: a.position,
            external_id: Some(a.key.to_string()),
        })?;
        im.accounts.map.insert(a.key, id);
    }

    // Catégories : principales d'abord, puis sous-catégories.
    let mut ordered: Vec<_> = file.categories.iter().collect();
    ordered.sort_by_key(|c| (c.parent != 0, c.key));
    for c in ordered {
        let parent_id = if c.parent == 0 {
            None
        } else {
            im.categories.get(c.parent, &mut im.anomalies)
        };
        let id = w.insert_category(&NewCategory {
            parent_id,
            name: c.name.clone(),
            kind: if c.flags & flags::CAT_INCOME != 0 {
                CategoryKind::Income
            } else {
                CategoryKind::Expense
            },
            hidden: false,
            budget_forced: c.flags & flags::CAT_FORCED != 0,
            external_id: Some(c.key.to_string()),
        })?;
        im.categories.map.insert(c.key, id);
    }

    // Tags.
    for t in &file.tags {
        let id = w.insert_tag(&t.name, Some(&t.key.to_string()))?;
        im.tags_by_name.insert(t.name.clone(), id);
        im.tags_by_key.insert(t.key, id);
    }

    // Tiers.
    for p in &file.payees {
        let default_category_id = im.categories.get(p.category, &mut im.anomalies);
        let default_payment = (p.paymode != 0).then(|| payment(p.paymode, &mut im.anomalies));
        let id = w.insert_payee(&NewPayee {
            name: p.name.clone(),
            default_category_id,
            default_payment,
            hidden: false,
            notes: None,
            external_id: Some(p.key.to_string()),
        })?;
        im.payees.map.insert(p.key, id);
    }

    // Règles d'affectation.
    let mut rules: Vec<_> = file.rules.iter().collect();
    rules.sort_by_key(|r| (r.position, r.key));
    for (i, r) in rules.into_iter().enumerate() {
        let tag_ids = im.tag_ids(&r.tags)?;
        let has = |bit: u32| r.flags & bit != 0;
        let payee_id = im.payees.get(r.payee, &mut im.anomalies);
        let category_id = im.categories.get(r.category, &mut im.anomalies);
        let pay = (r.paymode != 0).then(|| payment(r.paymode, &mut im.anomalies));
        w.insert_rule(&NewRule {
            position: i as i64 + 1,
            pattern: r.pattern.clone(),
            field: if r.field == 1 {
                RuleField::Payee
            } else {
                RuleField::Memo
            },
            is_regex: has(flags::ASG_REGEX),
            case_sensitive: has(flags::ASG_EXACT),
            amount: (r.amount != Money::ZERO).then_some(r.amount),
            payee_id,
            payee_mode: mode(has(flags::ASG_DO_PAYEE), has(flags::ASG_OVW_PAYEE)),
            category_id,
            category_mode: mode(has(flags::ASG_DO_CATEGORY), has(flags::ASG_OVW_CATEGORY)),
            payment: pay,
            payment_mode: mode(has(flags::ASG_DO_PAYMENT), has(flags::ASG_OVW_PAYMENT)),
            transfer_account_id: None,
            notes: None,
            external_id: Some(r.key.to_string()),
            tag_ids,
        })?;
    }

    // Modèles et échéances.
    for t in &file.templates {
        let f = &t.fields;
        let splits = im.splits(f, "modèle");
        let tag_ids = im.tag_ids(&f.tags)?;
        let scheduled = f.flags & flags::TXN_AUTO != 0;
        let unit = match t.unit {
            0 => RecurrenceUnit::Day,
            1 => RecurrenceUnit::Week,
            2 => RecurrenceUnit::Month,
            3 => RecurrenceUnit::Year,
            other => {
                im.anomalies.push(Anomaly::new(
                    AnomalyKind::UnknownCode,
                    format!("unité de récurrence inconnue ({other}), importée comme « mois »"),
                ));
                RecurrenceUnit::Month
            }
        };
        let account_id = im.accounts.get(f.account, &mut im.anomalies);
        let transfer_account_id = im.accounts.get(f.dst_account, &mut im.anomalies);
        let payee_id = im.payees.get(f.payee, &mut im.anomalies);
        let category_id = im.categories.get(f.category, &mut im.anomalies);
        let st = status(f.status, &mut im.anomalies);
        let pay = payment(f.paymode, &mut im.anomalies);
        w.insert_template(&NewTemplate {
            account_id,
            transfer_account_id,
            amount: f.amount,
            status: st,
            payment: pay,
            payee_id,
            category_id: if splits.is_empty() { category_id } else { None },
            memo: f.memo.clone(),
            flag: None,
            scheduled,
            next_date: t.next_date,
            every: t.every.max(1),
            unit,
            ordinal: None,
            weekday: None,
            weekend: match t.weekend {
                1 => WeekendRule::Before,
                2 => WeekendRule::After,
                _ => WeekendRule::Possible,
            },
            remaining: (f.flags & flags::TXN_LIMIT != 0).then_some(t.limit),
            external_id: Some(t.key.to_string()),
            splits,
            tag_ids,
        })?;
    }

    // Opérations.
    let mut transfers: BTreeMap<u32, Vec<Id>> = BTreeMap::new();
    let mut by_month: BTreeMap<(Id, YearMonth), bool> = BTreeMap::new();
    let mut years = (today.year(), today.year());
    for op in &file.operations {
        let f = &op.fields;
        let Some(account_id) = im.accounts.get(f.account, &mut im.anomalies) else {
            im.anomalies.push(Anomaly::new(
                AnomalyKind::MissingReference,
                format!(
                    "opération du {} sans compte valide, ignorée",
                    op.date.format("%d/%m/%Y")
                ),
            ));
            continue;
        };
        let what = format!("opération du {}", op.date.format("%d/%m/%Y"));
        let splits = im.splits(f, &what);
        let tag_ids = im.tag_ids(&f.tags)?;
        let st = status(f.status, &mut im.anomalies);
        let pay = payment(f.paymode, &mut im.anomalies);
        let payee_id = im.payees.get(f.payee, &mut im.anomalies);
        let category_id = if splits.is_empty() {
            im.categories.get(f.category, &mut im.anomalies)
        } else {
            None
        };
        let id = w.insert_transaction(&NewTransaction {
            account_id,
            date: op.date,
            amount: f.amount,
            status: st,
            pending: false,
            payment: pay,
            number: f.info.clone(),
            payee_id,
            category_id,
            memo: f.memo.clone(),
            raw_label: None,
            flag: None,
            bank_ref: None,
            external_id: Some(format!("ope:{}", op.index)),
            splits,
            tag_ids,
        })?;
        if op.kxfer != 0 {
            transfers.entry(op.kxfer).or_default().push(id);
        } else if f.dst_account != 0 || pay == Payment::InternalTransfer {
            im.anomalies.push(Anomaly::new(
                AnomalyKind::UnpairedTransfer,
                format!(
                    "{what} : virement interne sans contrepartie, importé comme opération simple"
                ),
            ));
        }
        if st.counts() {
            let reconciled = by_month
                .entry((account_id, YearMonth::of(op.date)))
                .or_insert(true);
            *reconciled &= st == Status::Reconciled;
        }
        years.0 = years.0.min(op.date.year());
    }

    for (key, ids) in &transfers {
        if let [a, b] = ids.as_slice() {
            w.link_transfer(*a, *b)?;
        } else {
            im.anomalies.push(Anomaly::new(
                AnomalyKind::UnpairedTransfer,
                format!(
                    "virement interne (clé {key}) avec {} moitié(s) au lieu de 2, importé sans lien",
                    ids.len()
                ),
            ));
        }
    }

    // Un relevé par compte et par mois ; rapproché si tout l'est.
    for ((account_id, month), reconciled) in by_month {
        w.upsert_statement(
            account_id,
            month,
            StatementSource::HomeBank,
            reconciled,
            None,
        )?;
    }

    // Budget : HomeBank applique le même budget chaque année.
    for c in &file.categories {
        let Some(category_id) = im.categories.map.get(&c.key).copied() else {
            continue;
        };
        for month in 1..=12u32 {
            let amount = c.budget_by_month[month as usize - 1].or(c.budget_every_month);
            if let Some(amount) = amount.filter(|a| *a != Money::ZERO) {
                for year in years.0..=years.1 {
                    w.set_budget(category_id, year, month, amount)?;
                }
            }
        }
    }

    Ok(im.anomalies)
}

/// Importe le contenu d'un fichier HomeBank dans un portefeuille **vide**. Tout
/// est écrit dans une seule transaction : en cas d'erreur, rien n'est écrit.
pub fn import_homebank(
    db: &mut Database,
    xml: &str,
    today: NaiveDate,
) -> Result<ImportReport, ImportError> {
    if !db.is_empty()? {
        return Err(ImportError::NotEmpty);
    }
    let mut anomalies = Vec::new();
    let file = parse(xml, &mut anomalies)?;
    let mut written = db.write(|w| write_file(w, &file, today))?;
    anomalies.append(&mut written);
    anomalies.sort_by_key(|a| a.kind);

    Ok(ImportReport {
        file_version: file.version.clone(),
        stats: db.stats()?,
        accounts: db.accounts(today)?,
        anomalies,
    })
}
