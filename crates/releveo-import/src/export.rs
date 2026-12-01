//! Exports du portefeuille : XHB (HomeBank), QIF et CSV.
//!
//! Le XHB est le chemin du retour vers HomeBank : un aller-retour (export puis
//! réimport) redonne les mêmes soldes, au centime. Le QIF est lu par la
//! plupart des logiciels de comptes ; le CSV par Excel.

use std::collections::{HashMap, HashSet};
use std::fmt::Write as _;

use chrono::{Datelike, NaiveDate};
use releveo_core::Money;
use releveo_core::model::{
    AccountKind, AssignMode, CategoryKind, Id, Payment, RecurrenceUnit, RuleField, Status,
    WeekendRule,
};
use releveo_db::{SnapSplit, WalletSnapshot};

// --- Utilitaires -----------------------------------------------------------------

/// `-1234.5` en centimes → `-12.35` : le format des nombres du XHB et du QIF.
fn decimal(m: Money) -> String {
    m.to_string()
}

/// `-1234.56` → `-1234,56`, pour Excel en français.
fn decimal_fr(m: Money) -> String {
    m.to_string().replace('.', ",")
}

fn xml_escape(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for c in s.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\n' => out.push_str("&#10;"),
            '\r' => {}
            c => out.push(c),
        }
    }
    out
}

/// Un attribut XML ` nom="valeur"`, omis si la valeur est vide.
fn attr(out: &mut String, name: &str, value: impl AsRef<str>) {
    let v = value.as_ref();
    if !v.is_empty() {
        let _ = write!(out, " {name}=\"{}\"", xml_escape(v));
    }
}

/// Un attribut numérique, omis s'il vaut 0.
fn num(out: &mut String, name: &str, value: i64) {
    if value != 0 {
        let _ = write!(out, " {name}=\"{value}\"");
    }
}

/// Jour julien GLib (1 = 1ᵉʳ janvier de l'an 1).
fn julian(d: NaiveDate) -> i64 {
    i64::from(d.num_days_from_ce())
}

fn account_code(k: AccountKind) -> i64 {
    match k {
        AccountKind::Bank => 1,
        AccountKind::Cash => 2,
        AccountKind::Asset => 3,
        AccountKind::CreditCard => 4,
        AccountKind::Liability => 5,
        AccountKind::Checking => 6,
        AccountKind::Savings => 7,
    }
}

fn status_code(s: Status) -> i64 {
    match s {
        Status::None => 0,
        Status::Cleared => 1,
        Status::Reconciled => 2,
        Status::Remind => 3,
        Status::Void => 4,
    }
}

fn payment_code(p: Payment) -> i64 {
    match p {
        Payment::None => 0,
        Payment::CreditCard => 1,
        Payment::Check => 2,
        Payment::Cash => 3,
        Payment::BankTransfer => 4,
        Payment::InternalTransfer => 5,
        Payment::DebitCard => 6,
        Payment::StandingOrder => 7,
        Payment::ElectronicPayment => 8,
        Payment::Deposit => 9,
        Payment::Fee => 10,
        Payment::DirectDebit => 11,
        Payment::MobilePhone => 12,
    }
}

/// Bits des options HomeBank.
mod bits {
    pub const ACC_CLOSED: i64 = 1 << 1;
    pub const ACC_NO_SUMMARY: i64 = 1 << 4;
    pub const ACC_NO_BUDGET: i64 = 1 << 5;
    pub const ACC_NO_REPORT: i64 = 1 << 6;

    pub const CAT_SUB: i64 = 1 << 0;
    pub const CAT_INCOME: i64 = 1 << 1;
    pub const CAT_CUSTOM: i64 = 1 << 2;
    pub const CAT_BUDGET: i64 = 1 << 3;
    pub const CAT_FORCED: i64 = 1 << 4;

    pub const TXN_INCOME: i64 = 1 << 1;
    pub const TXN_AUTO: i64 = 1 << 2;
    pub const TXN_LIMIT: i64 = 1 << 7;
    pub const TXN_SPLIT: i64 = 1 << 8;

    pub const ASG_EXACT: i64 = 1 << 0;
    pub const ASG_DO_PAYEE: i64 = 1 << 1;
    pub const ASG_DO_CATEGORY: i64 = 1 << 2;
    pub const ASG_DO_PAYMENT: i64 = 1 << 3;
    pub const ASG_REGEX: i64 = 1 << 8;
    pub const ASG_OVW_PAYEE: i64 = 1 << 9;
    pub const ASG_OVW_CATEGORY: i64 = 1 << 10;
    pub const ASG_OVW_PAYMENT: i64 = 1 << 11;
}

fn mode_bits(mode: AssignMode, on: i64, overwrite: i64) -> i64 {
    match mode {
        AssignMode::Off => 0,
        AssignMode::IfEmpty => on,
        AssignMode::Overwrite => on | overwrite,
    }
}

fn split_attrs(out: &mut String, splits: &[SnapSplit]) {
    if splits.is_empty() {
        return;
    }
    let join =
        |f: &dyn Fn(&SnapSplit) -> String| splits.iter().map(f).collect::<Vec<_>>().join("||");
    let _ = write!(
        out,
        " scat=\"{}\" samt=\"{}\" smem=\"{}\"",
        join(&|s| s.category_id.unwrap_or(0).to_string()),
        join(&|s| decimal(s.amount)),
        xml_escape(&join(&|s| s.memo.clone().unwrap_or_default()))
    );
}

// --- XHB -----------------------------------------------------------------------

/// Écrit le portefeuille au format HomeBank (`.xhb`). Le budget de l'année
/// `budget_year` devient le budget HomeBank (qui est le même chaque année).
pub fn to_xhb(s: &WalletSnapshot, budget_year: i32) -> String {
    let mut out = String::from("<?xml version=\"1.0\"?>\n");
    out.push_str("<homebank v=\"1.6000000000000001\" d=\"050800\">\n");

    let base = s
        .currencies
        .iter()
        .find(|c| c.is_base)
        .or(s.currencies.first())
        .map_or(1, |c| c.id);
    out.push_str("<properties");
    attr(&mut out, "title", s.title.as_deref().unwrap_or("Releveo"));
    num(&mut out, "curr", base);
    out.push_str(" auto_smode=\"1\" auto_weekday=\"1\"/>\n");

    for c in &s.currencies {
        out.push_str("<cur");
        num(&mut out, "key", c.id);
        out.push_str(" flags=\"0\"");
        attr(&mut out, "iso", &c.iso);
        attr(&mut out, "name", &c.name);
        attr(&mut out, "symb", &c.symbol);
        let _ = write!(out, " syprf=\"{}\"", i64::from(c.symbol_prefix));
        attr(&mut out, "dchar", &c.decimal_char);
        attr(&mut out, "gchar", &c.group_char);
        let _ = write!(out, " frac=\"{}\"", c.frac_digits);
        let _ = write!(out, " rate=\"{}\"", if c.is_base { 0.0 } else { c.rate });
        let _ = write!(out, " mdate=\"{}\"", c.rate_updated_on.map_or(0, julian));
        out.push_str("/>\n");
    }

    for a in &s.accounts {
        let mut flags = 0;
        if a.closed {
            flags |= bits::ACC_CLOSED;
        }
        if a.exclude_summary {
            flags |= bits::ACC_NO_SUMMARY;
        }
        if a.exclude_budget {
            flags |= bits::ACC_NO_BUDGET;
        }
        if a.exclude_reports {
            flags |= bits::ACC_NO_REPORT;
        }
        out.push_str("<account");
        num(&mut out, "key", a.id);
        num(&mut out, "flags", flags);
        let _ = write!(out, " pos=\"{}\"", a.position);
        let _ = write!(out, " type=\"{}\"", account_code(a.kind));
        num(&mut out, "curr", a.currency_id);
        attr(&mut out, "name", &a.name);
        attr(&mut out, "number", a.number.as_deref().unwrap_or_default());
        attr(
            &mut out,
            "bankname",
            a.institution.as_deref().unwrap_or_default(),
        );
        attr(
            &mut out,
            "group",
            a.group_name.as_deref().unwrap_or_default(),
        );
        let _ = write!(out, " initial=\"{}\"", decimal(a.initial_balance));
        if let Some(m) = a.overdraft_limit {
            let _ = write!(out, " minimum=\"{}\"", decimal(m));
        }
        if let Some(m) = a.max_balance {
            let _ = write!(out, " maximum=\"{}\"", decimal(m));
        }
        num(&mut out, "rdate", a.last_reconciled_on.map_or(0, julian));
        attr(&mut out, "notes", a.notes.as_deref().unwrap_or_default());
        out.push_str("/>\n");
    }

    for p in &s.payees {
        out.push_str("<pay");
        num(&mut out, "key", p.id);
        attr(&mut out, "name", &p.name);
        num(&mut out, "category", p.default_category_id.unwrap_or(0));
        num(
            &mut out,
            "paymode",
            p.default_payment.map_or(0, payment_code),
        );
        out.push_str("/>\n");
    }

    // Budget de l'année choisie : un montant par mois.
    let mut budgets: HashMap<Id, [i64; 12]> = HashMap::new();
    for b in s.budgets.iter().filter(|b| b.year == budget_year) {
        if (1..=12).contains(&b.month) {
            budgets.entry(b.category_id).or_insert([0; 12])[(b.month - 1) as usize] =
                b.amount.cents();
        }
    }
    for c in &s.categories {
        let mut flags = 0;
        if c.parent_id.is_some() {
            flags |= bits::CAT_SUB;
        }
        if c.kind == CategoryKind::Income {
            flags |= bits::CAT_INCOME;
        }
        if c.budget_forced {
            flags |= bits::CAT_FORCED;
        }
        let budget = budgets.get(&c.id).filter(|b| b.iter().any(|v| *v != 0));
        if let Some(b) = budget {
            flags |= bits::CAT_BUDGET;
            if b.iter().any(|v| *v != b[0]) {
                flags |= bits::CAT_CUSTOM;
            }
        }
        out.push_str("<cat");
        num(&mut out, "key", c.id);
        num(&mut out, "parent", c.parent_id.unwrap_or(0));
        num(&mut out, "flags", flags);
        attr(&mut out, "name", &c.name);
        if let Some(b) = budget {
            if b.iter().all(|v| *v == b[0]) {
                let _ = write!(out, " b0=\"{}\"", decimal(Money::from_cents(b[0])));
            } else {
                for (i, v) in b.iter().enumerate() {
                    if *v != 0 {
                        let _ = write!(out, " b{}=\"{}\"", i + 1, decimal(Money::from_cents(*v)));
                    }
                }
            }
        }
        out.push_str("/>\n");
    }

    for (id, name) in &s.tags {
        out.push_str("<tag");
        num(&mut out, "key", *id);
        attr(&mut out, "name", name);
        out.push_str("/>\n");
    }

    for (i, r) in s.rules.iter().enumerate() {
        let mut flags = mode_bits(r.payee_mode, bits::ASG_DO_PAYEE, bits::ASG_OVW_PAYEE)
            | mode_bits(
                r.category_mode,
                bits::ASG_DO_CATEGORY,
                bits::ASG_OVW_CATEGORY,
            )
            | mode_bits(r.payment_mode, bits::ASG_DO_PAYMENT, bits::ASG_OVW_PAYMENT);
        if r.case_sensitive {
            flags |= bits::ASG_EXACT;
        }
        if r.is_regex {
            flags |= bits::ASG_REGEX;
        }
        out.push_str("<asg");
        num(&mut out, "key", r.id);
        num(&mut out, "flags", flags);
        let _ = write!(out, " pos=\"{}\"", i + 1);
        num(&mut out, "field", i64::from(r.field == RuleField::Payee));
        attr(&mut out, "name", &r.pattern);
        num(&mut out, "payee", r.payee_id.unwrap_or(0));
        num(&mut out, "category", r.category_id.unwrap_or(0));
        num(&mut out, "paymode", r.payment.map_or(0, payment_code));
        if let Some(a) = r.amount {
            let _ = write!(out, " amount=\"{}\"", decimal(a));
        }
        attr(&mut out, "tags", r.tags.join(" "));
        out.push_str("/>\n");
    }

    for t in &s.templates {
        let mut flags = 0;
        if t.scheduled {
            flags |= bits::TXN_AUTO;
        }
        if t.remaining.is_some() {
            flags |= bits::TXN_LIMIT;
        }
        if !t.splits.is_empty() {
            flags |= bits::TXN_SPLIT;
        }
        if t.amount.cents() > 0 {
            flags |= bits::TXN_INCOME;
        }
        out.push_str("<fav");
        num(&mut out, "key", t.id);
        let _ = write!(out, " amount=\"{}\"", decimal(t.amount));
        num(&mut out, "account", t.account_id.unwrap_or(0));
        num(&mut out, "dst_account", t.transfer_account_id.unwrap_or(0));
        num(&mut out, "paymode", payment_code(t.payment));
        num(&mut out, "st", status_code(t.status));
        num(&mut out, "flags", flags);
        num(&mut out, "payee", t.payee_id.unwrap_or(0));
        num(&mut out, "category", t.category_id.unwrap_or(0));
        attr(&mut out, "wording", t.memo.as_deref().unwrap_or_default());
        attr(&mut out, "tags", t.tags.join(" "));
        split_attrs(&mut out, &t.splits);
        num(&mut out, "nextdate", t.next_date.map_or(0, julian));
        let _ = write!(out, " every=\"{}\"", t.every.max(1));
        let _ = write!(
            out,
            " unit=\"{}\"",
            match t.unit {
                RecurrenceUnit::Day => 0,
                RecurrenceUnit::Week => 1,
                RecurrenceUnit::Month => 2,
                RecurrenceUnit::Year => 3,
            }
        );
        num(&mut out, "limit", i64::from(t.remaining.unwrap_or(0)));
        num(
            &mut out,
            "weekend",
            match t.weekend {
                WeekendRule::Possible => 0,
                WeekendRule::Before => 1,
                WeekendRule::After => 2,
            },
        );
        out.push_str("/>\n");
    }

    // Virements : une clé commune aux deux moitiés.
    let account_of: HashMap<Id, Id> = s
        .transactions
        .iter()
        .map(|t| (t.id, t.account_id))
        .collect();
    let mut pair_key: HashMap<Id, i64> = HashMap::new();
    let mut next_pair = 1;
    for t in &s.transactions {
        out.push_str("<ope");
        let _ = write!(out, " date=\"{}\"", julian(t.date));
        let _ = write!(out, " amount=\"{}\"", decimal(t.amount));
        num(&mut out, "account", t.account_id);
        let dst = t.transfer_id.and_then(|o| account_of.get(&o).copied());
        num(&mut out, "dst_account", dst.unwrap_or(0));
        num(&mut out, "paymode", payment_code(t.payment));
        num(&mut out, "st", status_code(t.status));
        let mut flags = 0;
        if t.amount.cents() > 0 {
            flags |= bits::TXN_INCOME;
        }
        if !t.splits.is_empty() {
            flags |= bits::TXN_SPLIT;
        }
        num(&mut out, "flags", flags);
        num(&mut out, "payee", t.payee_id.unwrap_or(0));
        num(&mut out, "category", t.category_id.unwrap_or(0));
        attr(&mut out, "wording", t.memo.as_deref().unwrap_or_default());
        attr(&mut out, "info", t.number.as_deref().unwrap_or_default());
        attr(&mut out, "tags", t.tags.join(" "));
        if let Some(other) = t.transfer_id {
            let key = *pair_key.entry(t.id.min(other)).or_insert_with(|| {
                next_pair += 1;
                next_pair - 1
            });
            num(&mut out, "kxfer", key);
        }
        split_attrs(&mut out, &t.splits);
        out.push_str("/>\n");
    }
    out.push_str("</homebank>\n");
    out
}

// --- QIF -----------------------------------------------------------------------

fn qif_type(k: AccountKind) -> &'static str {
    match k {
        AccountKind::Cash => "Cash",
        AccountKind::CreditCard => "CCard",
        AccountKind::Asset => "Oth A",
        AccountKind::Liability => "Oth L",
        AccountKind::Bank | AccountKind::Checking | AccountKind::Savings => "Bank",
    }
}

/// Écrit tous les comptes au format QIF (dates jj/mm/aaaa, point décimal).
/// Les rappels et les opérations annulées, qui ne comptent pas dans les
/// soldes, ne sont pas exportés.
pub fn to_qif(s: &WalletSnapshot) -> String {
    let mut out = String::from("!Option:AutoSwitch\n");
    for a in &s.accounts {
        let _ = write!(out, "!Account\nN{}\nT{}\n^\n", a.name, qif_type(a.kind));
    }
    out.push_str("!Clear:AutoSwitch\n");
    let name_of: HashMap<Id, &str> = s.accounts.iter().map(|a| (a.id, a.name.as_str())).collect();
    let account_of: HashMap<Id, Id> = s
        .transactions
        .iter()
        .map(|t| (t.id, t.account_id))
        .collect();

    for a in &s.accounts {
        let ops: Vec<_> = s
            .transactions
            .iter()
            .filter(|t| t.account_id == a.id && t.status.counts())
            .collect();
        let _ = write!(
            out,
            "!Account\nN{}\nT{}\n^\n!Type:{}\n",
            a.name,
            qif_type(a.kind),
            qif_type(a.kind)
        );
        // Solde de départ : un virement du compte vers lui-même.
        let start = ops
            .first()
            .map_or_else(|| chrono::Local::now().date_naive(), |t| t.date);
        let _ = write!(
            out,
            "D{}\nT{}\nCX\nPOpening Balance\nL[{}]\n^\n",
            start.format("%d/%m/%Y"),
            decimal(a.initial_balance),
            a.name
        );
        for t in ops {
            let _ = writeln!(out, "D{}", t.date.format("%d/%m/%Y"));
            let _ = writeln!(out, "T{}", decimal(t.amount));
            match t.status {
                Status::Cleared => out.push_str("C*\n"),
                Status::Reconciled => out.push_str("CX\n"),
                _ => {}
            }
            if let Some(n) = &t.number {
                let _ = writeln!(out, "N{n}");
            }
            if let Some(p) = s.payee_name(t.payee_id) {
                let _ = writeln!(out, "P{p}");
            }
            if let Some(m) = &t.memo {
                let _ = writeln!(out, "M{}", m.replace('\n', " "));
            }
            let transfer = t
                .transfer_id
                .and_then(|o| account_of.get(&o))
                .and_then(|acc| name_of.get(acc));
            if let Some(other) = transfer {
                let _ = writeln!(out, "L[{other}]");
            } else if let Some(c) = s.category_path(t.category_id) {
                let _ = writeln!(out, "L{c}");
            }
            for sp in &t.splits {
                let _ = writeln!(
                    out,
                    "S{}",
                    s.category_path(sp.category_id).unwrap_or_default()
                );
                if let Some(m) = &sp.memo {
                    let _ = writeln!(out, "E{m}");
                }
                let _ = writeln!(out, "${}", decimal(sp.amount));
            }
            out.push_str("^\n");
        }
    }
    out
}

// --- CSV -----------------------------------------------------------------------

fn csv_field(s: &str) -> String {
    if s.contains([';', '"', '\n', '\r']) {
        format!("\"{}\"", s.replace('"', "\"\""))
    } else {
        s.to_owned()
    }
}

fn status_label(s: Status) -> &'static str {
    match s {
        Status::None => "À pointer",
        Status::Cleared => "Pointée",
        Status::Reconciled => "Rapprochée",
        Status::Remind => "Rappel",
        Status::Void => "Annulée",
    }
}

fn payment_label(p: Payment) -> &'static str {
    match p {
        Payment::None => "",
        Payment::CreditCard => "Carte de crédit",
        Payment::Check => "Chèque",
        Payment::Cash => "Espèces",
        Payment::BankTransfer => "Virement",
        Payment::InternalTransfer => "Virement interne",
        Payment::DebitCard => "Carte bancaire",
        Payment::StandingOrder => "Virement permanent",
        Payment::ElectronicPayment => "Paiement électronique",
        Payment::Deposit => "Dépôt",
        Payment::Fee => "Frais",
        Payment::DirectDebit => "Prélèvement",
        Payment::MobilePhone => "Paiement mobile",
    }
}

/// Écrit des opérations en CSV pour Excel : point-virgule, virgule décimale,
/// UTF-8 avec marque d'ordre des octets. Une opération ventilée donne une
/// ligne par ventilation, pour que les totaux par catégorie restent justes.
/// `only` : les opérations à garder (toutes si `None`).
pub fn to_csv(s: &WalletSnapshot, only: Option<&HashSet<Id>>) -> String {
    let mut out = String::from(
        "\u{feff}Date;Compte;Tiers;Catégorie;Description;Montant;Statut;Paiement;Numéro\r\n",
    );
    let name_of: HashMap<Id, &str> = s.accounts.iter().map(|a| (a.id, a.name.as_str())).collect();
    let account_of: HashMap<Id, Id> = s
        .transactions
        .iter()
        .map(|t| (t.id, t.account_id))
        .collect();
    let mut rows: Vec<_> = s
        .transactions
        .iter()
        .filter(|t| only.is_none_or(|ids| ids.contains(&t.id)))
        .collect();
    rows.sort_by(|a, b| b.date.cmp(&a.date).then(b.id.cmp(&a.id)));
    for t in rows {
        let account = name_of.get(&t.account_id).copied().unwrap_or_default();
        let payee = s.payee_name(t.payee_id).unwrap_or_default();
        let memo = t.memo.as_deref().unwrap_or_default();
        let mut line = |category: &str, description: &str, amount: Money| {
            let fields = [
                t.date.format("%d/%m/%Y").to_string(),
                account.to_owned(),
                payee.to_owned(),
                category.to_owned(),
                description.to_owned(),
                decimal_fr(amount),
                status_label(t.status).to_owned(),
                payment_label(t.payment).to_owned(),
                t.number.clone().unwrap_or_default(),
            ];
            let joined: Vec<String> = fields.iter().map(|f| csv_field(f)).collect();
            out.push_str(&joined.join(";"));
            out.push_str("\r\n");
        };
        if let Some(other) = t.transfer_id.and_then(|o| account_of.get(&o)) {
            let other = name_of.get(other).copied().unwrap_or_default();
            let label = if t.amount.cents() < 0 {
                format!("Virement vers {other}")
            } else {
                format!("Virement depuis {other}")
            };
            line(&label, memo, t.amount);
        } else if t.splits.is_empty() {
            let category = s.category_path(t.category_id).unwrap_or_default();
            line(&category.replace(':', " / "), memo, t.amount);
        } else {
            for sp in &t.splits {
                let category = s.category_path(sp.category_id).unwrap_or_default();
                let description = sp.memo.as_deref().filter(|m| !m.is_empty()).unwrap_or(memo);
                line(&category.replace(':', " / "), description, sp.amount);
            }
        }
    }
    out
}

/// Année du budget à exporter vers HomeBank : l'année en cours si elle a un
/// budget, sinon la dernière qui en a un.
pub fn budget_year(s: &WalletSnapshot, today: NaiveDate) -> i32 {
    if s.budgets.iter().any(|b| b.year == today.year()) {
        return today.year();
    }
    s.budgets
        .iter()
        .map(|b| b.year)
        .max()
        .unwrap_or(today.year())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn echappements() {
        assert_eq!(xml_escape("R&D <\"x\">"), "R&amp;D &lt;&quot;x&quot;&gt;");
        assert_eq!(csv_field("a;b"), "\"a;b\"");
        assert_eq!(csv_field("dit \"x\""), "\"dit \"\"x\"\"\"");
        assert_eq!(csv_field("simple"), "simple");
        assert_eq!(decimal(Money::from_cents(-8735)), "-87.35");
        assert_eq!(
            decimal_fr(Money::from_cents(245_000)),
            "2450.00".replace('.', ",")
        );
    }
}
