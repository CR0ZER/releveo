//! Écran des règles d'affectation : les lister, les créer, les modifier, les
//! ordonner, voir les opérations qu'elles concernent et les appliquer.
//!
//! Une règle cherche son motif dans le **libellé** d'une opération (sa
//! description et le libellé de la banque) ou dans le nom de son **tiers**.
//! Comme à l'import, la première règle qui correspond s'applique, seule.

use releveo_core::Money;
use releveo_core::model::{AssignMode, Id, Payment, RuleField};
use releveo_core::rules::{Assignment, CompiledRule, Rule};
use rusqlite::{Connection, OptionalExtension, params};
use serde::Serialize;
use specta::Type;

use crate::write::{NewRule, Writer};
use crate::{DbError, Result};

fn invalid<T>(message: impl Into<String>) -> Result<T> {
    Err(DbError::Invalid(message.into()))
}

/// Nombre d'opérations montrées dans l'aperçu d'une règle.
pub const RULE_PREVIEW_LINES: usize = 100;

/// Une règle dans l'écran de gestion.
#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct RuleAdmin {
    #[specta(type = specta_typescript::Number)]
    pub id: Id,
    pub pattern: String,
    /// `memo` (libellé) ou `payee` (tiers).
    pub field: String,
    pub is_regex: bool,
    pub case_sensitive: bool,
    #[specta(type = Option<specta_typescript::Number>)]
    pub amount: Option<i64>,
    #[specta(type = Option<specta_typescript::Number>)]
    pub payee_id: Option<Id>,
    pub payee: Option<String>,
    /// `off`, `if_empty` ou `overwrite`.
    pub payee_mode: String,
    #[specta(type = Option<specta_typescript::Number>)]
    pub category_id: Option<Id>,
    /// « Catégorie » ou « Catégorie:Sous-catégorie ».
    pub category: Option<String>,
    pub category_mode: String,
    pub payment: Option<String>,
    pub payment_mode: String,
    /// Virement avec ce compte.
    #[specta(type = Option<specta_typescript::Number>)]
    pub transfer_account_id: Option<Id>,
    pub transfer_account: Option<String>,
    pub notes: Option<String>,
    /// Faux si l'expression régulière est invalide : la règle est ignorée.
    pub valid: bool,
}

/// Saisie d'une règle (création ou modification).
#[derive(Debug, Clone)]
pub struct RuleEdit {
    pub pattern: String,
    pub field: RuleField,
    pub is_regex: bool,
    pub case_sensitive: bool,
    pub amount: Option<Money>,
    pub payee_id: Option<Id>,
    pub payee_mode: AssignMode,
    pub category_id: Option<Id>,
    pub category_mode: AssignMode,
    pub payment: Option<Payment>,
    pub payment_mode: AssignMode,
    /// Virement avec ce compte (la catégorie est alors ignorée).
    pub transfer_account_id: Option<Id>,
    pub notes: Option<String>,
}

impl RuleEdit {
    fn rule(&self) -> Rule {
        // Un mode sans valeur ne fait rien : on le range à « non ».
        let mode = |m: AssignMode, set: bool| if set { m } else { AssignMode::Off };
        let transfer = self.transfer_account_id.is_some();
        Rule {
            pattern: self.pattern.trim().to_owned(),
            field: self.field,
            is_regex: self.is_regex,
            case_sensitive: self.case_sensitive,
            amount: self.amount,
            payee_id: self.payee_id,
            payee_mode: mode(self.payee_mode, self.payee_id.is_some()),
            category_id: self.category_id.filter(|_| !transfer),
            category_mode: mode(self.category_mode, self.category_id.is_some() && !transfer),
            payment: self.payment.filter(|_| !transfer),
            payment_mode: mode(self.payment_mode, self.payment.is_some() && !transfer),
            transfer_account_id: self.transfer_account_id,
        }
    }

    /// La règle prête à l'emploi, ou pourquoi elle ne l'est pas.
    fn compile(&self) -> Result<CompiledRule> {
        let rule = self.rule();
        if rule.pattern.is_empty() {
            return invalid("indique le texte à chercher");
        }
        if rule.is_regex
            && let Err(e) = regex::Regex::new(&rule.pattern)
        {
            let detail = e.to_string();
            let last = detail.lines().last().unwrap_or_default().trim();
            return invalid(format!("expression régulière invalide : {last}"));
        }
        if rule.payee_mode == AssignMode::Off
            && rule.category_mode == AssignMode::Off
            && rule.payment_mode == AssignMode::Off
            && rule.transfer_account_id.is_none()
        {
            return invalid(
                "choisis au moins un tiers, une catégorie, un moyen de paiement ou un virement",
            );
        }
        CompiledRule::new(rule).ok_or_else(|| DbError::Invalid("règle invalide".into()))
    }
}

/// Une opération concernée par une règle, et ce qu'elle deviendrait.
#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct RuleMatch {
    #[specta(type = specta_typescript::Number)]
    pub id: Id,
    pub date: String,
    pub account_name: String,
    #[specta(type = specta_typescript::Number)]
    pub amount: i64,
    /// Le libellé de l'opération.
    pub label: String,
    pub payee: Option<String>,
    pub category: Option<String>,
    pub new_payee: Option<String>,
    pub new_category: Option<String>,
    /// Le compte du virement que la règle créerait.
    pub new_transfer: Option<String>,
    /// La règle changerait quelque chose.
    pub changes: bool,
}

/// Les opérations concernées par une règle.
#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct RulePreview {
    /// Opérations dont le libellé (ou le tiers) correspond.
    pub matched: u32,
    /// Celles que la règle modifierait.
    pub changed: u32,
    /// Les plus récentes d'abord, celles qui changent en premier.
    pub lines: Vec<RuleMatch>,
}

/// Règle proposée à partir d'une opération.
#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct RuleDraft {
    /// Le texte de l'opération dont on part.
    pub label: String,
    /// Les mots qui la reconnaissent (sans dates, montants ni références).
    pub pattern: String,
    #[specta(type = Option<specta_typescript::Number>)]
    pub payee_id: Option<Id>,
    #[specta(type = Option<specta_typescript::Number>)]
    pub category_id: Option<Id>,
    pub payment: Option<String>,
    /// L'opération est un virement avec ce compte.
    #[specta(type = Option<specta_typescript::Number>)]
    pub transfer_account_id: Option<Id>,
}

/// Une opération, telle que les règles la voient.
struct Op {
    id: Id,
    date: String,
    account_id: Id,
    account_name: String,
    amount: Money,
    /// Description et libellé de la banque.
    label: String,
    payee_id: Option<Id>,
    payee: Option<String>,
    category_id: Option<Id>,
    payment: Option<Payment>,
    /// Compte de l'autre moitié, si c'est un virement.
    transfer_account: Option<Id>,
    has_splits: bool,
}

impl Op {
    fn current(&self) -> Assignment {
        Assignment {
            payee_id: self.payee_id,
            category_id: self.category_id,
            payment: self.payment,
            transfer_account_id: self.transfer_account,
        }
    }

    fn matches(&self, rule: &CompiledRule) -> bool {
        rule.matches(
            &self.label,
            self.payee.as_deref().unwrap_or_default(),
            self.amount,
        )
    }

    /// Ce que la règle en ferait.
    fn assigned(&self, rule: &CompiledRule) -> Assignment {
        let target = rule.rule().transfer_account_id;
        // Un virement vers son propre compte ou une opération ventilée ne
        // deviennent pas des virements : seul le reste de la règle s'applique.
        if target == Some(self.account_id) || (target.is_some() && self.has_splits) {
            let mut plain = rule.rule().clone();
            plain.transfer_account_id = None;
            if let Some(plain) = CompiledRule::new(plain) {
                return self.assigned(&plain);
            }
        }
        let mut a = rule.assign(self.current());
        // Ventilée ou déjà un virement : la catégorie ne se change pas.
        if self.has_splits || self.transfer_account.is_some() {
            a.category_id = self.category_id;
        }
        a
    }
}

/// Libellé d'une opération : sa description, puis le libellé de la banque
/// s'il apporte autre chose.
fn label_of(memo: Option<String>, raw: Option<String>) -> String {
    match (memo, raw) {
        (Some(m), Some(r)) if !r.is_empty() && !m.contains(r.as_str()) => format!("{m} {r}"),
        (Some(m), _) => m,
        (None, Some(r)) => r,
        (None, None) => String::new(),
    }
}

/// Les opérations (non annulées), toutes ou celles-ci.
fn load_ops(conn: &Connection, ids: Option<&[Id]>) -> Result<Vec<Op>> {
    let sql = "SELECT t.id, t.date, a.name, t.amount, t.memo, t.raw_label, t.payee_id, p.name,
                      t.category_id, t.payment,
                      EXISTS (SELECT 1 FROM splits s WHERE s.transaction_id = t.id),
                      t.account_id,
                      (SELECT x.account_id FROM transactions x WHERE x.id = t.transfer_id)
               FROM transactions t
               JOIN accounts a ON a.id = t.account_id
               LEFT JOIN payees p ON p.id = t.payee_id
               WHERE t.status <> 'void'";
    let map = |r: &rusqlite::Row<'_>| {
        let payment: String = r.get(9)?;
        Ok(Op {
            id: r.get(0)?,
            date: r.get(1)?,
            account_name: r.get(2)?,
            amount: Money::from_cents(r.get(3)?),
            label: label_of(r.get(4)?, r.get(5)?),
            payee_id: r.get(6)?,
            payee: r.get(7)?,
            category_id: r.get(8)?,
            payment: payment.parse().ok().filter(|p| *p != Payment::None),
            has_splits: r.get(10)?,
            account_id: r.get(11)?,
            transfer_account: r.get(12)?,
        })
    };
    let mut out = Vec::new();
    match ids {
        None => {
            let mut stmt = conn.prepare(&format!("{sql} ORDER BY t.date DESC, t.id DESC"))?;
            for op in stmt.query_map([], map)? {
                out.push(op?);
            }
        }
        Some(ids) => {
            let mut stmt = conn.prepare(&format!("{sql} AND t.id = ?1"))?;
            for id in ids {
                if let Some(op) = stmt.query_row([id], map).optional()? {
                    out.push(op);
                }
            }
        }
    }
    Ok(out)
}

fn compiled_rules(conn: &Connection) -> Result<Vec<CompiledRule>> {
    Ok(rules_admin(conn)?
        .into_iter()
        .filter_map(|r| {
            let mode = |m: &str| m.parse().unwrap_or(AssignMode::Off);
            CompiledRule::new(Rule {
                pattern: r.pattern,
                field: r.field.parse().unwrap_or(RuleField::Memo),
                is_regex: r.is_regex,
                case_sensitive: r.case_sensitive,
                amount: r.amount.map(Money::from_cents),
                payee_id: r.payee_id,
                payee_mode: mode(&r.payee_mode),
                category_id: r.category_id,
                category_mode: mode(&r.category_mode),
                payment: r.payment.and_then(|p| p.parse().ok()),
                payment_mode: mode(&r.payment_mode),
                transfer_account_id: r.transfer_account_id,
            })
        })
        .collect())
}

pub(crate) fn rules_admin(conn: &Connection) -> Result<Vec<RuleAdmin>> {
    let mut stmt = conn.prepare(
        "SELECT r.id, r.pattern, r.field, r.is_regex, r.case_sensitive, r.amount,
                r.payee_id, p.name, r.payee_mode, r.category_id,
                CASE WHEN pc.id IS NULL THEN c.name ELSE pc.name || ':' || c.name END,
                r.category_mode, r.payment, r.payment_mode, r.notes,
                r.transfer_account_id, ta.name
         FROM assignment_rules r
         LEFT JOIN accounts ta ON ta.id = r.transfer_account_id
         LEFT JOIN payees p ON p.id = r.payee_id
         LEFT JOIN categories c ON c.id = r.category_id
         LEFT JOIN categories pc ON pc.id = c.parent_id
         ORDER BY r.position, r.id",
    )?;
    let rows = stmt.query_map([], |r| {
        let pattern: String = r.get(1)?;
        let is_regex: bool = r.get(3)?;
        Ok(RuleAdmin {
            id: r.get(0)?,
            valid: !is_regex || regex::Regex::new(&pattern).is_ok(),
            pattern,
            field: r.get(2)?,
            is_regex,
            case_sensitive: r.get(4)?,
            amount: r.get(5)?,
            payee_id: r.get(6)?,
            payee: r.get(7)?,
            payee_mode: r.get(8)?,
            category_id: r.get(9)?,
            category: r.get(10)?,
            category_mode: r.get(11)?,
            payment: r.get(12)?,
            payment_mode: r.get(13)?,
            notes: r.get(14)?,
            transfer_account_id: r.get(15)?,
            transfer_account: r.get(16)?,
        })
    })?;
    Ok(rows.collect::<std::result::Result<_, _>>()?)
}

/// Les opérations que cette règle concerne, et ce qu'elle y changerait.
pub(crate) fn preview_rule(conn: &Connection, edit: &RuleEdit) -> Result<RulePreview> {
    let rule = edit.compile()?;
    let names = Names::load(conn)?;
    let mut matched = 0u32;
    let mut lines = Vec::new();
    for op in load_ops(conn, None)? {
        if !op.matches(&rule) {
            continue;
        }
        matched += 1;
        let after = op.assigned(&rule);
        lines.push(RuleMatch {
            id: op.id,
            date: op.date.clone(),
            account_name: op.account_name.clone(),
            amount: op.amount.cents(),
            label: op.label.clone(),
            payee: op.payee.clone(),
            category: op.category_id.and_then(|c| names.category(c)),
            new_payee: after.payee_id.and_then(|p| names.payee(p)),
            new_category: after.category_id.and_then(|c| names.category(c)),
            new_transfer: after
                .transfer_account_id
                .filter(|_| op.transfer_account.is_none())
                .and_then(|a| names.account(a)),
            changes: after != op.current(),
        });
    }
    let changed = u32::try_from(lines.iter().filter(|l| l.changes).count()).unwrap_or(u32::MAX);
    // Celles qui changent d'abord (tri stable : les plus récentes en tête).
    lines.sort_by_key(|l| !l.changes);
    lines.truncate(RULE_PREVIEW_LINES);
    Ok(RulePreview {
        matched,
        changed,
        lines,
    })
}

/// Mots d'un libellé qui reconnaissent l'opération : sans les préfixes de la
/// banque (« CB », « PRLV SEPA »), ni dates, montants ou références.
pub fn suggest_pattern(label: &str) -> String {
    const NOISE: [&str; 33] = [
        "CB",
        "CARTE",
        "FACTURE",
        "PAIEMENT",
        "PRLV",
        "PRELEVEMENT",
        "PRÉLÈVEMENT",
        "SEPA",
        "VIR",
        "VIREMENT",
        "INST",
        "RECU",
        "REÇU",
        "EMIS",
        "ÉMIS",
        "ACHAT",
        "TPE",
        "RETRAIT",
        "X",
        // Petits mots, qui ne distinguent rien.
        "DU",
        "DE",
        "DES",
        "D",
        "LE",
        "LA",
        "LES",
        "L",
        "ET",
        "AU",
        "AUX",
        "EN",
        "PAR",
        "POUR",
    ];
    let words: Vec<&str> = label
        .split(|c: char| c.is_whitespace() || c == '/' || c == '*')
        .filter(|w| !w.is_empty())
        .filter(|w| !w.chars().any(|c| c.is_ascii_digit()))
        .filter(|w| !NOISE.contains(&w.to_uppercase().as_str()))
        .collect();
    let picked: Vec<&str> = words.iter().take(2).copied().collect();
    if picked.is_empty() {
        label.trim().to_owned()
    } else {
        picked.join(" ")
    }
}

pub(crate) fn rule_draft(conn: &Connection, transaction: Id) -> Result<RuleDraft> {
    struct Row {
        memo: Option<String>,
        raw: Option<String>,
        payee_id: Option<Id>,
        payee: Option<String>,
        category_id: Option<Id>,
        payment: String,
        transfer_account: Option<Id>,
    }
    let row = conn
        .query_row(
            "SELECT t.memo, t.raw_label, t.payee_id, p.name, t.category_id, t.payment,
                    (SELECT x.account_id FROM transactions x WHERE x.id = t.transfer_id)
             FROM transactions t LEFT JOIN payees p ON p.id = t.payee_id
             WHERE t.id = ?1",
            [transaction],
            |r| {
                Ok(Row {
                    memo: r.get(0)?,
                    raw: r.get(1)?,
                    payee_id: r.get(2)?,
                    payee: r.get(3)?,
                    category_id: r.get(4)?,
                    payment: r.get(5)?,
                    transfer_account: r.get(6)?,
                })
            },
        )
        .optional()?;
    let Some(Row {
        memo,
        raw,
        payee_id,
        payee,
        category_id,
        payment,
        transfer_account,
    }) = row
    else {
        return invalid("opération introuvable");
    };
    // Le libellé de la banque reconnaît mieux l'opération que la description.
    let label = raw
        .filter(|r| !r.trim().is_empty())
        .or(memo)
        .or(payee)
        .unwrap_or_default();
    Ok(RuleDraft {
        pattern: suggest_pattern(&label),
        label,
        payee_id,
        category_id,
        payment: Some(payment).filter(|p| p != "none" && transfer_account.is_none()),
        transfer_account_id: transfer_account,
    })
}

/// Noms des tiers et des catégories, pour l'aperçu.
struct Names {
    payees: std::collections::HashMap<Id, String>,
    categories: std::collections::HashMap<Id, String>,
    accounts: std::collections::HashMap<Id, String>,
}

impl Names {
    fn load(conn: &Connection) -> Result<Self> {
        let mut payees = std::collections::HashMap::new();
        let mut stmt = conn.prepare("SELECT id, name FROM payees")?;
        for row in stmt.query_map([], |r| Ok((r.get::<_, Id>(0)?, r.get::<_, String>(1)?)))? {
            let (id, name) = row?;
            payees.insert(id, name);
        }
        let mut categories = std::collections::HashMap::new();
        let mut stmt = conn.prepare(
            "SELECT c.id, CASE WHEN p.id IS NULL THEN c.name ELSE p.name || ':' || c.name END
             FROM categories c LEFT JOIN categories p ON p.id = c.parent_id",
        )?;
        for row in stmt.query_map([], |r| Ok((r.get::<_, Id>(0)?, r.get::<_, String>(1)?)))? {
            let (id, name) = row?;
            categories.insert(id, name);
        }
        let mut accounts = std::collections::HashMap::new();
        let mut stmt = conn.prepare("SELECT id, name FROM accounts")?;
        for row in stmt.query_map([], |r| Ok((r.get::<_, Id>(0)?, r.get::<_, String>(1)?)))? {
            let (id, name) = row?;
            accounts.insert(id, name);
        }
        Ok(Names {
            payees,
            categories,
            accounts,
        })
    }

    fn account(&self, id: Id) -> Option<String> {
        self.accounts.get(&id).cloned()
    }

    fn payee(&self, id: Id) -> Option<String> {
        self.payees.get(&id).cloned()
    }

    fn category(&self, id: Id) -> Option<String> {
        self.categories.get(&id).cloned()
    }
}

impl Writer<'_> {
    fn check_rule_refs(&self, edit: &RuleEdit) -> Result<()> {
        let exists =
            |sql: &str, id: Id| -> Result<bool> { Ok(self.tx.query_row(sql, [id], |r| r.get(0))?) };
        if let Some(p) = edit.payee_id
            && !exists("SELECT EXISTS (SELECT 1 FROM payees WHERE id = ?1)", p)?
        {
            return invalid("ce tiers n'existe plus");
        }
        if let Some(c) = edit.category_id
            && !exists("SELECT EXISTS (SELECT 1 FROM categories WHERE id = ?1)", c)?
        {
            return invalid("cette catégorie n'existe plus");
        }
        if let Some(a) = edit.transfer_account_id
            && !exists(
                "SELECT EXISTS (SELECT 1 FROM accounts WHERE id = ?1 AND closed = 0)",
                a,
            )?
        {
            return invalid("le compte du virement n'existe plus ou est clôturé");
        }
        Ok(())
    }

    /// Crée une règle, **en tête de liste** : une règle précise doit passer
    /// avant les règles générales, la première qui correspond s'appliquant.
    pub fn create_rule(&self, edit: &RuleEdit) -> Result<Id> {
        edit.compile()?;
        self.check_rule_refs(edit)?;
        self.tx
            .execute("UPDATE assignment_rules SET position = position + 1", [])?;
        let rule = edit.rule();
        self.insert_rule(&NewRule {
            position: 1,
            pattern: rule.pattern,
            field: rule.field,
            is_regex: rule.is_regex,
            case_sensitive: rule.case_sensitive,
            amount: rule.amount,
            payee_id: rule.payee_id,
            payee_mode: rule.payee_mode,
            category_id: rule.category_id,
            category_mode: rule.category_mode,
            payment: rule.payment,
            payment_mode: rule.payment_mode,
            transfer_account_id: rule.transfer_account_id,
            notes: edit.notes.clone().filter(|n| !n.trim().is_empty()),
            external_id: None,
            tag_ids: Vec::new(),
        })
    }

    pub fn update_rule(&self, id: Id, edit: &RuleEdit) -> Result<()> {
        edit.compile()?;
        self.check_rule_refs(edit)?;
        let rule = edit.rule();
        let changed = self.tx.execute(
            "UPDATE assignment_rules SET pattern = ?2, field = ?3, is_regex = ?4,
                 case_sensitive = ?5, amount = ?6, payee_id = ?7, payee_mode = ?8,
                 category_id = ?9, category_mode = ?10, payment = ?11, payment_mode = ?12,
                 notes = ?13, transfer_account_id = ?14
             WHERE id = ?1",
            params![
                id,
                rule.pattern,
                rule.field.as_str(),
                rule.is_regex,
                rule.case_sensitive,
                rule.amount.map(Money::cents),
                rule.payee_id,
                rule.payee_mode.as_str(),
                rule.category_id,
                rule.category_mode.as_str(),
                rule.payment.map(Payment::as_str),
                rule.payment_mode.as_str(),
                edit.notes.clone().filter(|n| !n.trim().is_empty()),
                rule.transfer_account_id,
            ],
        )?;
        if changed == 0 {
            return invalid("cette règle n'existe plus");
        }
        Ok(())
    }

    pub fn delete_rule(&self, id: Id) -> Result<()> {
        self.tx
            .execute("DELETE FROM assignment_rules WHERE id = ?1", [id])?;
        Ok(())
    }

    /// Range les règles dans cet ordre (toutes les règles, la première d'abord).
    pub fn reorder_rules(&self, ids: &[Id]) -> Result<()> {
        let total: i64 = self
            .tx
            .query_row("SELECT COUNT(*) FROM assignment_rules", [], |r| r.get(0))?;
        if usize::try_from(total).ok() != Some(ids.len()) {
            return invalid("la liste des règles a changé : recharge l'écran");
        }
        for (i, id) in ids.iter().enumerate() {
            let position = i64::try_from(i).unwrap_or(i64::MAX) + 1;
            self.tx.execute(
                "UPDATE assignment_rules SET position = ?2 WHERE id = ?1",
                params![id, position],
            )?;
        }
        Ok(())
    }

    fn write_assignment(&self, op: &Op, after: Assignment) -> Result<bool> {
        if after == op.current() {
            return Ok(false);
        }
        if let Some(other) = after.transfer_account_id
            && op.transfer_account.is_none()
        {
            if after.payee_id != op.payee_id {
                self.tx.execute(
                    "UPDATE transactions SET payee_id = ?2 WHERE id = ?1",
                    params![op.id, after.payee_id],
                )?;
            }
            return self.make_transfer(op.id, other);
        }
        let category_changed = after.category_id != op.category_id;
        self.tx.execute(
            "UPDATE transactions SET payee_id = ?2, category_id = ?3, payment = ?4,
                 category_source = CASE WHEN ?5 THEN 'rule' ELSE category_source END,
                 category_confidence = CASE WHEN ?5 THEN NULL ELSE category_confidence END
             WHERE id = ?1",
            params![
                op.id,
                after.payee_id,
                after.category_id,
                after.payment.unwrap_or(Payment::None).as_str(),
                category_changed,
            ],
        )?;
        Ok(true)
    }

    /// Applique une règle (pas encore enregistrée, ou modifiée) à toutes les
    /// opérations qu'elle concerne. Renvoie le nombre d'opérations modifiées.
    pub fn apply_rule(&self, edit: &RuleEdit) -> Result<u32> {
        let rule = edit.compile()?;
        let mut changed = 0;
        for op in load_ops(self.tx, None)? {
            if op.matches(&rule) && self.write_assignment(&op, op.assigned(&rule))? {
                changed += 1;
            }
        }
        Ok(changed)
    }

    /// Applique les règles enregistrées à ces opérations : pour chacune, la
    /// première règle qui correspond. Renvoie le nombre d'opérations modifiées.
    pub fn apply_rules_to(&self, ids: &[Id]) -> Result<u32> {
        let rules = compiled_rules(self.tx)?;
        let mut changed = 0;
        for op in load_ops(self.tx, Some(ids))? {
            if let Some(rule) = rules.iter().find(|r| op.matches(r))
                && self.write_assignment(&op, op.assigned(rule))?
            {
                changed += 1;
            }
        }
        Ok(changed)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn motif_propose() {
        assert_eq!(
            suggest_pattern("CB CARREFOUR MARKET 12/09"),
            "CARREFOUR MARKET"
        );
        assert_eq!(suggest_pattern("PRLV SEPA EDF SA REF 12345"), "EDF SA");
        assert_eq!(suggest_pattern("VIR SEPA EMPLOYEUR"), "EMPLOYEUR");
        assert_eq!(suggest_pattern("Boulangerie"), "Boulangerie");
        assert_eq!(suggest_pattern("Pain et croissants"), "Pain croissants");
        assert_eq!(suggest_pattern("12345"), "12345");
    }

    #[test]
    fn libelle_complet() {
        let s = |v: &str| Some(v.to_owned());
        assert_eq!(
            label_of(s("Livre"), s("CB LIBRAIRIE")),
            "Livre CB LIBRAIRIE"
        );
        assert_eq!(
            label_of(s("CB LIBRAIRIE"), s("CB LIBRAIRIE")),
            "CB LIBRAIRIE"
        );
        assert_eq!(label_of(None, s("CB X")), "CB X");
        assert_eq!(label_of(None, None), "");
    }
}
