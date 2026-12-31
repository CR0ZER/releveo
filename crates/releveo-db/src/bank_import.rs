//! Import d'un relevé bancaire (OFX, QIF ou CSV).
//!
//! Deux temps :
//! 1. **l'aperçu** classe chaque ligne du relevé :
//!    - *déjà importée* : même identifiant de banque (ou même date, montant et
//!      libellé) qu'une opération du compte ;
//!    - *déjà saisie* : une opération du compte de même montant, à quelques
//!      jours près, qui ne vient pas de la banque (saisie à la main, ou
//!      reprise de HomeBank) ; on la relie au lieu de la dupliquer. Une
//!      opération déjà rapprochée ne correspond qu'à une ligne du même jour :
//!      elle a déjà été vérifiée sur un relevé précédent ;
//!    - *nouvelle* : si elle correspond à une échéance pas encore insérée
//!      (même montant, à quelques jours près), l'échéance passe à sa date
//!      suivante au lieu d'être insérée plus tard en double ;
//!      avec le tiers et la catégorie devinés (règles
//!      d'affectation, historique des libellés, tiers reconnu dans le libellé),
//!      ou la catégorie donnée par le fichier si elle existe dans Releveo
//!      (export de Money ou de Quicken) ;
//!
//!    L'export d'un logiciel de comptes (Money, Quicken) apporte en plus ses
//!    tiers, catégories, virements, ventilations et statuts : ils sont repris,
//!    et ce qui manque dans Releveo est créé si l'utilisateur le veut ;
//! 2. **l'import** refait l'aperçu (la base n'a pas changé entre-temps) et
//!    applique les choix de l'utilisateur.

use std::collections::{HashMap, HashSet};

use chrono::NaiveDate;
use releveo_core::Money;
use releveo_core::bank::{BankLine, BankStatement, normalize_label};
use releveo_core::model::{
    AssignMode, CategoryKind, CategorySource, Id, Payment, RuleField, Status, YearMonth,
};
use releveo_core::rules::{Assignment, CompiledRule, Rule, apply_first};
use rusqlite::{Connection, OptionalExtension, params};
use serde::Serialize;
use specta::Type;

use crate::write::{NewSplit, NewTransaction, Writer};
use crate::{DbError, Result};

/// Écart de dates toléré entre une ligne de la banque et une opération saisie
/// à la main (la banque enregistre souvent un paiement par carte un à trois
/// jours après l'achat).
pub const MATCH_DAYS: i64 = 5;

/// Ce que l'import fera d'une ligne.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Type)]
#[serde(rename_all = "snake_case")]
pub enum LineAction {
    /// Nouvelle opération.
    New,
    /// Correspond à une opération déjà saisie : on la relie.
    Matched,
    /// Déjà importée : ignorée.
    Duplicate,
}

/// D'où vient le tiers ou la catégorie proposés.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Type)]
#[serde(rename_all = "snake_case")]
pub enum GuessSource {
    /// Une règle d'affectation.
    Rule,
    /// Une opération passée au libellé semblable.
    History,
    /// Le nom d'un tiers trouvé dans le libellé.
    Payee,
    /// La catégorie indiquée dans le fichier.
    File,
}

/// L'opération existante à laquelle une ligne correspond.
#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct ExistingOp {
    #[specta(type = specta_typescript::Number)]
    pub id: Id,
    pub date: String,
    pub payee: Option<String>,
    pub memo: Option<String>,
    pub category: Option<String>,
    pub status: String,
}

/// L'échéance attendue qu'une nouvelle ligne remplace.
#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct ExpectedSchedule {
    #[specta(type = specta_typescript::Number)]
    pub id: Id,
    /// Date à laquelle elle était attendue.
    pub date: String,
    /// Tiers ou description de l'échéance.
    pub label: String,
}

/// Une ligne du relevé dans l'aperçu.
#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct ImportLine {
    pub index: u32,
    pub date: String,
    #[specta(type = specta_typescript::Number)]
    pub amount: i64,
    pub label: String,
    pub payment: String,
    pub action: LineAction,
    pub existing: Option<ExistingOp>,
    #[specta(type = Option<specta_typescript::Number>)]
    pub payee_id: Option<Id>,
    pub payee: Option<String>,
    #[specta(type = Option<specta_typescript::Number>)]
    pub category_id: Option<Id>,
    /// « Catégorie » ou « Catégorie:Sous-catégorie ».
    pub category: Option<String>,
    /// La ligne deviendra un virement avec ce compte (règle de virement).
    #[specta(type = Option<specta_typescript::Number>)]
    pub transfer_account_id: Option<Id>,
    pub transfer_account: Option<String>,
    pub guess: Option<GuessSource>,
    /// Échéance attendue que cette nouvelle ligne remplace.
    pub expected: Option<ExpectedSchedule>,
    /// Nombre de lignes de ventilation (0 : pas ventilée).
    pub split_count: u32,
}

/// Aperçu d'un relevé.
#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct StatementPreview {
    /// Fin du numéro de compte (« 1234 »), vide si le fichier ne le donne pas.
    pub account_hint: String,
    /// Nom du compte dans le logiciel qui a produit le fichier (QIF).
    pub account_name: Option<String>,
    pub kind: Option<String>,
    pub currency: Option<String>,
    pub start: Option<String>,
    pub end: Option<String>,
    #[specta(type = Option<specta_typescript::Number>)]
    pub closing_balance: Option<i64>,
    pub closing_on: Option<String>,
    /// Export d'un logiciel de comptes (Money, Quicken) : ses tiers et ses
    /// catégories peuvent être repris.
    pub software: bool,
    /// Solde du compte avant sa première opération, si le fichier le donne.
    #[specta(type = Option<specta_typescript::Number>)]
    pub opening_balance: Option<i64>,
    /// Catégories et tiers du fichier que Releveo n'a pas encore.
    pub new_categories: Vec<String>,
    pub new_payees: Vec<String>,
    /// Compte Releveo choisi ou reconnu ; `None` : à choisir.
    #[specta(type = Option<specta_typescript::Number>)]
    pub account_id: Option<Id>,
    /// Le compte a été reconnu (déjà associé à ce compte bancaire).
    pub account_known: bool,
    pub lines: Vec<ImportLine>,
    pub new_count: u32,
    pub matched_count: u32,
    pub duplicate_count: u32,
}

/// Choix de l'utilisateur pour importer un relevé.
#[derive(Debug, Clone, Default)]
pub struct ImportPlan {
    pub account_id: Id,
    /// Associer ce compte bancaire au compte, pour le reconnaître la prochaine fois.
    pub remember: bool,
    /// Lignes à ne pas importer.
    pub skip: Vec<u32>,
    /// Lignes « déjà saisies » à importer quand même comme nouvelles.
    pub force_new: Vec<u32>,
    /// Créer les tiers et les catégories du fichier qui manquent (export d'un
    /// logiciel de comptes seulement).
    pub create_missing: bool,
}

/// Résultat d'un import.
#[derive(Debug, Clone, Default, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct ImportOutcome {
    #[specta(type = specta_typescript::Number)]
    pub account_id: Id,
    pub created: u32,
    /// Parmi elles, celles qui restent à pointer.
    pub to_check: u32,
    pub linked: u32,
    pub duplicates: u32,
    pub skipped: u32,
    /// Échéances attendues arrivées par ce relevé.
    pub schedules: u32,
    /// Lignes devenues des virements (règles de virement).
    pub transfers: u32,
    /// Mois touchés (`AAAA-MM`), du plus ancien au plus récent.
    pub months: Vec<String>,
}

fn invalid<T>(message: impl Into<String>) -> Result<T> {
    Err(DbError::Invalid(message.into()))
}

/// Une opération du compte, candidate à la correspondance.
struct Candidate {
    id: Id,
    date: NaiveDate,
    amount: i64,
    bank_ref: Option<String>,
    raw_key: String,
    payee: Option<String>,
    memo: Option<String>,
    category: Option<String>,
    status: String,
}

fn candidates(
    conn: &Connection,
    account: Id,
    from: NaiveDate,
    to: NaiveDate,
) -> Result<Vec<Candidate>> {
    let mut stmt = conn.prepare(
        "SELECT t.id, t.date, t.amount, t.bank_ref, COALESCE(t.raw_label, ''),
                p.name, t.memo,
                CASE WHEN pc.id IS NULL THEN c.name ELSE pc.name || ':' || c.name END,
                t.status
         FROM transactions t
         LEFT JOIN payees p ON p.id = t.payee_id
         LEFT JOIN categories c ON c.id = t.category_id
         LEFT JOIN categories pc ON pc.id = c.parent_id
         WHERE t.account_id = ?1 AND t.date BETWEEN ?2 AND ?3
           AND t.status NOT IN ('void', 'remind')
         ORDER BY t.date, t.id",
    )?;
    let rows = stmt.query_map(params![account, from.to_string(), to.to_string()], |r| {
        Ok((
            r.get::<_, Id>(0)?,
            r.get::<_, String>(1)?,
            r.get::<_, i64>(2)?,
            r.get::<_, Option<String>>(3)?,
            r.get::<_, String>(4)?,
            r.get::<_, Option<String>>(5)?,
            r.get::<_, Option<String>>(6)?,
            r.get::<_, Option<String>>(7)?,
            r.get::<_, String>(8)?,
        ))
    })?;
    let mut out = Vec::new();
    for row in rows {
        let (id, date, amount, bank_ref, raw, payee, memo, category, status) = row?;
        let Ok(date) = date.parse() else { continue };
        out.push(Candidate {
            id,
            date,
            amount,
            bank_ref,
            raw_key: normalize_label(&raw),
            payee,
            memo,
            category,
            status,
        });
    }
    Ok(out)
}

/// Opérations reconnues par leur identifiant de banque, même hors période.
fn known_refs(conn: &Connection, account: Id, refs: &[&str]) -> Result<HashMap<String, Id>> {
    let mut stmt =
        conn.prepare("SELECT id FROM transactions WHERE account_id = ?1 AND bank_ref = ?2")?;
    let mut out = HashMap::new();
    for r in refs {
        if let Some(id) = stmt
            .query_row(params![account, r], |row| row.get::<_, Id>(0))
            .optional()?
        {
            out.insert((*r).to_owned(), id);
        }
    }
    Ok(out)
}

/// Tout ce qui sert à deviner le tiers et la catégorie.
struct Guesser {
    rules: Vec<CompiledRule>,
    /// Libellé normalisé → (tiers, catégorie) de l'opération la plus récente.
    history: HashMap<String, (Option<Id>, Option<Id>)>,
    /// Tiers visibles : (nom normalisé, id, catégorie par défaut).
    payees: Vec<(String, Id, Option<Id>)>,
    payee_names: HashMap<Id, String>,
    payee_defaults: HashMap<Id, Option<Id>>,
    category_names: HashMap<Id, String>,
    account_names: HashMap<Id, String>,
    /// Compte d'un virement du fichier : nom (ou nom dans le logiciel
    /// d'origine, retenu à l'import), en minuscules → compte ouvert.
    account_lookup: HashMap<String, Id>,
    /// Nom d'un tiers, en minuscules → tiers.
    payee_lookup: HashMap<String, Id>,
    /// Nom complet (« alimentation:courses ») ou nom seul, en minuscules →
    /// catégorie ; `None` si le nom seul est ambigu.
    category_lookup: HashMap<String, Option<Id>>,
}

impl Guesser {
    fn load(conn: &Connection) -> Result<Self> {
        let mut rules = Vec::new();
        let mut stmt = conn.prepare(
            "SELECT pattern, field, is_regex, case_sensitive, amount, payee_id, payee_mode,
                    category_id, category_mode, payment, payment_mode, transfer_account_id
             FROM assignment_rules ORDER BY position, id",
        )?;
        let rows = stmt.query_map([], |r| {
            Ok((
                r.get::<_, String>(0)?,
                r.get::<_, String>(1)?,
                r.get::<_, bool>(2)?,
                r.get::<_, bool>(3)?,
                r.get::<_, Option<i64>>(4)?,
                r.get::<_, Option<Id>>(5)?,
                r.get::<_, String>(6)?,
                r.get::<_, Option<Id>>(7)?,
                r.get::<_, String>(8)?,
                r.get::<_, Option<String>>(9)?,
                r.get::<_, String>(10)?,
                r.get::<_, Option<Id>>(11)?,
            ))
        })?;
        for row in rows {
            let (
                pattern,
                field,
                is_regex,
                case_sensitive,
                amount,
                payee_id,
                pm,
                category_id,
                cm,
                payment,
                paym,
                transfer_account_id,
            ) = row?;
            let mode = |m: &str| m.parse().unwrap_or(AssignMode::Off);
            let rule = Rule {
                pattern,
                field: field.parse().unwrap_or(RuleField::Memo),
                is_regex,
                case_sensitive,
                amount: amount.map(Money::from_cents),
                payee_id,
                payee_mode: mode(&pm),
                category_id,
                category_mode: mode(&cm),
                payment: payment.and_then(|p| p.parse().ok()),
                payment_mode: mode(&paym),
                transfer_account_id,
            };
            rules.extend(CompiledRule::new(rule));
        }

        // Historique : le libellé de la banque, ou à défaut le mémo (HomeBank
        // y range le libellé de ses imports).
        let mut history = HashMap::new();
        let mut stmt = conn.prepare(
            "SELECT COALESCE(t.raw_label, t.memo), t.payee_id, t.category_id
             FROM transactions t
             WHERE COALESCE(t.raw_label, t.memo) IS NOT NULL
               AND (t.payee_id IS NOT NULL OR t.category_id IS NOT NULL)
               AND t.status <> 'void'
               AND NOT EXISTS (SELECT 1 FROM splits s WHERE s.transaction_id = t.id)
             ORDER BY t.date DESC, t.id DESC",
        )?;
        let rows = stmt.query_map([], |r| {
            Ok((
                r.get::<_, String>(0)?,
                r.get::<_, Option<Id>>(1)?,
                r.get::<_, Option<Id>>(2)?,
            ))
        })?;
        for row in rows {
            let (label, payee, category) = row?;
            let key = normalize_label(&label);
            if key.len() >= 3 {
                history.entry(key).or_insert((payee, category));
            }
        }

        let mut payees = Vec::new();
        let mut payee_names = HashMap::new();
        let mut payee_lookup = HashMap::new();
        let mut payee_defaults = HashMap::new();
        let mut stmt =
            conn.prepare("SELECT id, name, default_category_id, hidden FROM payees ORDER BY id")?;
        let rows = stmt.query_map([], |r| {
            Ok((
                r.get::<_, Id>(0)?,
                r.get::<_, String>(1)?,
                r.get::<_, Option<Id>>(2)?,
                r.get::<_, bool>(3)?,
            ))
        })?;
        for row in rows {
            let (id, name, default, hidden) = row?;
            let key = normalize_label(&name);
            if !hidden && key.len() >= 3 {
                payees.push((key, id, default));
            }
            payee_lookup.entry(lookup_key(&name)).or_insert(id);
            payee_names.insert(id, name);
            payee_defaults.insert(id, default);
        }
        // Le nom le plus long d'abord : « FREE MOBILE » avant « FREE ».
        payees.sort_by_key(|p| std::cmp::Reverse(p.0.len()));

        let mut category_names = HashMap::new();
        let mut category_lookup: HashMap<String, Option<Id>> = HashMap::new();
        let mut stmt = conn.prepare(
            "SELECT c.id, CASE WHEN p.id IS NULL THEN c.name ELSE p.name || ':' || c.name END
             FROM categories c LEFT JOIN categories p ON p.id = c.parent_id",
        )?;
        let rows = stmt.query_map([], |r| Ok((r.get::<_, Id>(0)?, r.get::<_, String>(1)?)))?;
        let mut short_names = Vec::new();
        for row in rows {
            let (id, name) = row?;
            category_lookup.insert(name.to_lowercase(), Some(id));
            if let Some((_, child)) = name.split_once(':') {
                short_names.push((child.to_lowercase(), id));
            }
            category_names.insert(id, name);
        }
        // Une sous-catégorie peut être désignée par son seul nom, s'il n'est
        // pas ambigu (« Courses » pour « Alimentation:Courses »).
        let mut by_short: HashMap<String, Option<Id>> = HashMap::new();
        for (name, id) in short_names {
            by_short
                .entry(name)
                .and_modify(|e| *e = None)
                .or_insert(Some(id));
        }
        for (name, id) in by_short {
            category_lookup.entry(name).or_insert(id);
        }

        let mut account_names = HashMap::new();
        let mut account_lookup = HashMap::new();
        let mut stmt = conn.prepare("SELECT id, name, bank_ref, closed FROM accounts")?;
        for row in stmt.query_map([], |r| {
            Ok((
                r.get::<_, Id>(0)?,
                r.get::<_, String>(1)?,
                r.get::<_, Option<String>>(2)?,
                r.get::<_, bool>(3)?,
            ))
        })? {
            let (id, name, bank_ref, closed) = row?;
            if !closed {
                // Le nom du logiciel d'origine l'emporte sur un homonyme.
                if let Some(origin) = bank_ref.as_deref().and_then(|r| r.strip_prefix("qif:")) {
                    account_lookup.insert(origin.to_owned(), id);
                }
                account_lookup.entry(lookup_key(&name)).or_insert(id);
            }
            account_names.insert(id, name);
        }

        Ok(Guesser {
            rules,
            history,
            payees,
            payee_names,
            payee_defaults,
            category_names,
            category_lookup,
            account_names,
            account_lookup,
            payee_lookup,
        })
    }

    /// Tiers, catégorie et paiement proposés pour une nouvelle ligne. La
    /// catégorie donnée par le fichier l'emporte, si Releveo la connaît.
    fn guess(&self, line: &BankLine) -> (Assignment, Option<GuessSource>) {
        let (mut a, source) = self.guess_from_label(line);
        match line.category.as_deref().and_then(|c| self.category(c)) {
            Some(category) => {
                a.category_id = Some(category);
                (a, Some(GuessSource::File))
            }
            None => (a, source),
        }
    }

    fn category(&self, path: &str) -> Option<Id> {
        self.category_lookup
            .get(&lookup_key(path))
            .copied()
            .flatten()
    }

    /// Ligne d'un logiciel de comptes : son tiers, sa catégorie et son
    /// virement font foi. On ne devine que la catégorie qu'il n'a pas.
    fn guess_software(&self, line: &BankLine) -> (Assignment, Option<GuessSource>) {
        let (guessed, source) = self.guess(line);
        let mut a = Assignment {
            payee_id: self.payee_lookup.get(&lookup_key(&line.label)).copied(),
            payment: (line.payment != Payment::None).then_some(line.payment),
            ..Assignment::default()
        };
        if let Some(target) = &line.extra.transfer {
            a.transfer_account_id = self.account_lookup.get(&lookup_key(target)).copied();
            return (a, None);
        }
        if !line.extra.splits.is_empty() {
            return (a, None);
        }
        if line.category.is_some() {
            a.category_id = line.category.as_deref().and_then(|c| self.category(c));
            return (a, a.category_id.map(|_| GuessSource::File));
        }
        a.category_id = guessed.category_id;
        (a, source.filter(|_| guessed.category_id.is_some()))
    }

    fn guess_from_label(&self, line: &BankLine) -> (Assignment, Option<GuessSource>) {
        let text = line.full_label();
        let start = Assignment {
            payment: (line.payment != Payment::None).then_some(line.payment),
            ..Assignment::default()
        };
        // 1. Règles : le libellé de la banque tient lieu de mémo et de tiers.
        if let Some(a) = apply_first(&self.rules, &text, &text, line.amount, start)
            && (a.payee_id.is_some() || a.category_id.is_some() || a.transfer_account_id.is_some())
        {
            return (self.with_default(a), Some(GuessSource::Rule));
        }
        let key = normalize_label(&text);
        // 2. Historique des libellés.
        if let Some(&(payee_id, category_id)) = self.history.get(&key) {
            let a = Assignment {
                payee_id,
                category_id,
                ..start
            };
            return (self.with_default(a), Some(GuessSource::History));
        }
        // 3. Un tiers dont le nom figure dans le libellé, mot pour mot.
        let padded = format!(" {key} ");
        if let Some((_, id, _)) = self
            .payees
            .iter()
            .find(|(name, ..)| padded.contains(&format!(" {name} ")))
        {
            let a = Assignment {
                payee_id: Some(*id),
                ..start
            };
            return (self.with_default(a), Some(GuessSource::Payee));
        }
        (start, None)
    }

    /// Complète la catégorie avec celle du tiers, si elle manque (sauf pour
    /// un virement, qui n'en a pas).
    fn with_default(&self, mut a: Assignment) -> Assignment {
        if a.category_id.is_none()
            && a.transfer_account_id.is_none()
            && let Some(payee) = a.payee_id
        {
            a.category_id = self.payee_defaults.get(&payee).copied().flatten();
        }
        a
    }
}

/// Clé de comparaison d'un nom (tiers, catégorie, compte).
fn lookup_key(name: &str) -> String {
    name.trim().to_lowercase()
}

/// Les catégories qu'une ligne utilise : la sienne et celles de sa ventilation.
fn categories_of(line: &BankLine) -> impl Iterator<Item = (&str, i64)> {
    let own = line
        .category
        .as_deref()
        .filter(|_| line.extra.splits.is_empty())
        .map(|c| (c, line.amount.cents()));
    own.into_iter().chain(
        line.extra
            .splits
            .iter()
            .filter_map(|s| Some((s.category.as_deref()?, s.amount.cents()))),
    )
}

/// Note d'une opération venue d'un logiciel de comptes : la sienne, et le
/// compte d'un virement que Releveo ne connaît pas (rien n'est perdu). Son
/// tiers y figure s'il n'est pas repris comme tiers.
fn software_memo(line: &BankLine, payee_known: bool, transfer_known: bool) -> Option<String> {
    let transfer = line
        .extra
        .transfer
        .as_ref()
        .filter(|_| !transfer_known)
        .map(|t| format!("Virement : {t}"));
    let memo = if payee_known {
        line.memo.clone()
    } else {
        Some(line.full_label()).filter(|l| !l.is_empty())
    };
    match (memo, transfer) {
        (Some(m), Some(t)) => Some(format!("{m} · {t}")),
        (m, t) => m.or(t),
    }
}

/// Compte Releveo associé à ce compte bancaire, sinon un compte dont le numéro
/// correspond. `(compte, reconnu)`.
fn detect_account(conn: &Connection, st: &BankStatement) -> Result<(Option<Id>, bool)> {
    let known: Option<Id> = conn
        .query_row(
            "SELECT id FROM accounts WHERE bank_ref = ?1 AND closed = 0 ORDER BY position LIMIT 1",
            [&st.account_ref],
            |r| r.get(0),
        )
        .optional()?;
    if known.is_some() {
        return Ok((known, true));
    }
    // Le numéro saisi dans HomeBank contient souvent le numéro de compte
    // (que seuls les relevés OFX donnent).
    if !st.account_ref.starts_with("ofx:") {
        // Un logiciel de comptes donne le nom du compte : le même, sinon rien.
        let same_name = match &st.account_name {
            Some(name) => {
                let mut stmt = conn
                    .prepare("SELECT id, name FROM accounts WHERE closed = 0 ORDER BY position")?;
                let rows =
                    stmt.query_map([], |r| Ok((r.get::<_, Id>(0)?, r.get::<_, String>(1)?)))?;
                rows.collect::<std::result::Result<Vec<_>, _>>()?
                    .into_iter()
                    .find(|(_, n)| lookup_key(n) == lookup_key(name))
                    .map(|(id, _)| id)
            }
            None => None,
        };
        return Ok((same_name, false));
    }
    let acct: String = st
        .account_ref
        .rsplit(':')
        .next()
        .unwrap_or_default()
        .chars()
        .filter(char::is_ascii_alphanumeric)
        .collect();
    if acct.len() >= 4 {
        let mut stmt = conn
            .prepare("SELECT id, number FROM accounts WHERE closed = 0 AND number IS NOT NULL")?;
        let rows = stmt.query_map([], |r| Ok((r.get::<_, Id>(0)?, r.get::<_, String>(1)?)))?;
        for row in rows {
            let (id, number) = row?;
            let number: String = number.chars().filter(char::is_ascii_alphanumeric).collect();
            if number.len() >= 4 && (number.contains(&acct) || acct.contains(&number)) {
                return Ok((Some(id), false));
            }
        }
    }
    Ok((None, false))
}

/// Classe les lignes et devine le reste. Sans compte, aucune correspondance
/// n'est cherchée (toutes les lignes sont nouvelles).
pub(crate) fn preview(
    conn: &Connection,
    st: &BankStatement,
    account: Option<Id>,
) -> Result<StatementPreview> {
    let (account_id, account_known) = match account {
        Some(id) => {
            let bank_ref: Option<Option<String>> = conn
                .query_row("SELECT bank_ref FROM accounts WHERE id = ?1", [id], |r| {
                    r.get(0)
                })
                .optional()?;
            match bank_ref {
                Some(r) => (Some(id), r.as_deref() == Some(st.account_ref.as_str())),
                None => return invalid("ce compte n'existe plus"),
            }
        }
        None => detect_account(conn, st)?,
    };

    let guesser = Guesser::load(conn)?;
    let (mut pool, known) = match (account_id, st.lines.first(), st.lines.last()) {
        (Some(id), Some(first), Some(last)) => {
            let from = first.date - chrono::Duration::days(MATCH_DAYS);
            let to = last.date + chrono::Duration::days(MATCH_DAYS);
            let refs: Vec<&str> = st
                .lines
                .iter()
                .filter_map(|l| l.bank_ref.as_deref())
                .collect();
            (
                candidates(conn, id, from, to)?,
                known_refs(conn, id, &refs)?,
            )
        }
        _ => (Vec::new(), HashMap::new()),
    };
    let existing_of = |c: &Candidate| ExistingOp {
        id: c.id,
        date: c.date.to_string(),
        payee: c.payee.clone(),
        memo: c.memo.clone(),
        category: c.category.clone(),
        status: c.status.clone(),
    };

    let mut schedules = match account_id {
        Some(id) => crate::schedules::expected(conn, id)?,
        None => Vec::new(),
    };
    let mut new_categories: Vec<String> = Vec::new();
    let mut new_payees: Vec<String> = Vec::new();
    let mut used: HashSet<Id> = HashSet::new();
    let mut seen_refs: HashSet<&str> = HashSet::new();
    let mut lines = Vec::with_capacity(st.lines.len());
    for (index, line) in st.lines.iter().enumerate() {
        let index = u32::try_from(index).unwrap_or(u32::MAX);
        let mut action = LineAction::New;
        let mut existing = None;

        // Même identifiant de banque : déjà importée (ou en double dans le fichier).
        if let Some(r) = line.bank_ref.as_deref() {
            if !seen_refs.insert(r) {
                action = LineAction::Duplicate;
            } else if let Some(&id) = known.get(r) {
                action = LineAction::Duplicate;
                used.insert(id);
                existing = pool.iter().find(|c| c.id == id).map(existing_of);
            }
        }
        // Sinon : même montant à quelques jours près, la plus proche d'abord.
        if action == LineAction::New {
            let key = normalize_label(&line.full_label());
            let best = pool
                .iter()
                .filter(|c| c.amount == line.amount.cents() && !used.contains(&c.id))
                .filter(|c| (c.date - line.date).num_days().abs() <= MATCH_DAYS)
                .filter(|c| match &c.bank_ref {
                    // Une opération rapprochée a déjà été vérifiée sur un
                    // relevé : seule une ligne du même jour peut être elle
                    // (historique importé du même fichier, par HomeBank).
                    None if c.status == "reconciled" => c.date == line.date,
                    None => true,
                    // Importée d'un autre fichier, identifiant changé par la
                    // banque : même date et même libellé seulement.
                    Some(_) => c.date == line.date && !key.is_empty() && c.raw_key == key,
                })
                .min_by_key(|c| ((c.date - line.date).num_days().abs(), c.id));
            if let Some(c) = best {
                used.insert(c.id);
                action = if c.bank_ref.is_some() {
                    LineAction::Duplicate
                } else {
                    LineAction::Matched
                };
                existing = Some(existing_of(c));
            }
        }

        let (mut assignment, guess) = match action {
            LineAction::New if st.software.is_some() => guesser.guess_software(line),
            LineAction::New => guesser.guess(line),
            _ => (Assignment::default(), None),
        };
        // Un virement va vers un autre compte que celui du relevé.
        if assignment.transfer_account_id.is_some() && assignment.transfer_account_id == account_id
        {
            assignment.transfer_account_id = None;
        }
        // Ce que le fichier nomme et que Releveo n'a pas encore.
        let from_file = st.software.is_some() && action == LineAction::New;
        if from_file {
            let add = |list: &mut Vec<String>, name: &str| {
                if !list.iter().any(|n| lookup_key(n) == lookup_key(name)) {
                    list.push(name.trim().to_owned());
                }
            };
            for (path, _) in categories_of(line) {
                if guesser.category(path).is_none() {
                    add(&mut new_categories, path);
                }
            }
            if assignment.payee_id.is_none() && !line.label.trim().is_empty() {
                add(&mut new_payees, &line.label);
            }
        }
        let expected = match action {
            LineAction::New => schedules
                .iter()
                .position(|(e, amount)| {
                    *amount == line.amount && (e.date - line.date).num_days().abs() <= MATCH_DAYS
                })
                .map(|i| schedules.remove(i).0)
                .map(|e| ExpectedSchedule {
                    id: e.id,
                    date: e.date.to_string(),
                    label: e.label,
                }),
            _ => None,
        };
        let payment = assignment.payment.unwrap_or(line.payment);
        lines.push(ImportLine {
            index,
            date: line.date.to_string(),
            amount: line.amount.cents(),
            label: line.full_label(),
            payment: payment.as_str().to_owned(),
            action,
            existing,
            payee_id: assignment.payee_id,
            payee: assignment
                .payee_id
                .and_then(|id| guesser.payee_names.get(&id).cloned())
                .or_else(|| Some(line.label.clone()).filter(|l| from_file && !l.trim().is_empty())),
            category_id: assignment.category_id,
            category: assignment
                .category_id
                .and_then(|id| guesser.category_names.get(&id).cloned())
                .or_else(|| line.category.clone().filter(|_| from_file)),
            transfer_account_id: assignment.transfer_account_id,
            transfer_account: assignment
                .transfer_account_id
                .and_then(|id| guesser.account_names.get(&id).cloned())
                .or_else(|| line.extra.transfer.clone().filter(|_| from_file)),
            guess,
            expected,
            split_count: if from_file {
                u32::try_from(line.extra.splits.len()).unwrap_or(u32::MAX)
            } else {
                0
            },
        });
    }
    pool.clear();

    let count = |a: LineAction| {
        u32::try_from(lines.iter().filter(|l| l.action == a).count()).unwrap_or(u32::MAX)
    };
    Ok(StatementPreview {
        account_hint: st.account_hint.clone(),
        account_name: st.account_name.clone(),
        kind: st.kind.map(|k| k.as_str().to_owned()),
        currency: st.currency.clone(),
        start: st.start.map(|d| d.to_string()),
        end: st.end.map(|d| d.to_string()),
        closing_balance: st.closing.map(|(m, _)| m.cents()),
        closing_on: st.closing.map(|(_, d)| d.to_string()),
        software: st.software.is_some(),
        opening_balance: st
            .software
            .as_ref()
            .and_then(|s| s.opening)
            .map(Money::cents),
        new_categories,
        new_payees,
        account_id,
        account_known,
        new_count: count(LineAction::New),
        matched_count: count(LineAction::Matched),
        duplicate_count: count(LineAction::Duplicate),
        lines,
    })
}

impl Writer<'_> {
    /// Crée les tiers et les catégories que nomment les lignes à importer.
    /// Une catégorie principale nouvelle est un revenu si ses opérations
    /// rapportent plus qu'elles ne coûtent.
    fn create_missing(&self, st: &BankStatement, lines: &[(&BankLine, bool)]) -> Result<()> {
        let mut net: HashMap<String, i64> = HashMap::new();
        for (path, cents) in st.lines.iter().flat_map(categories_of) {
            let top = path.split(':').next().unwrap_or_default();
            *net.entry(lookup_key(top)).or_default() += cents;
        }
        let guesser = Guesser::load(self.tx)?;
        let mut known: HashMap<String, Id> = guesser
            .category_names
            .iter()
            .map(|(id, name)| (lookup_key(name), *id))
            .collect();
        let mut payees = guesser.payee_lookup.clone();
        for (line, _) in lines.iter().filter(|(_, wanted)| *wanted) {
            for (path, _) in categories_of(line) {
                if guesser.category(path).is_some() || known.contains_key(&lookup_key(path)) {
                    continue;
                }
                let (top, child) = match path.split_once(':') {
                    Some((top, child)) => (top, Some(child)),
                    None => (path, None),
                };
                let kind = if net.get(&lookup_key(top)).is_some_and(|n| *n > 0) {
                    CategoryKind::Income
                } else {
                    CategoryKind::Expense
                };
                let top_id = match known.get(&lookup_key(top)) {
                    Some(id) => *id,
                    None => {
                        let id = self.create_category(top, None, kind)?;
                        known.insert(lookup_key(top), id);
                        id
                    }
                };
                if let Some(child) = child {
                    let id = self.create_category(child, Some(top_id), kind)?;
                    known.insert(lookup_key(path), id);
                }
            }
            let name = line.label.trim();
            if !name.is_empty() && !payees.contains_key(&lookup_key(name)) {
                payees.insert(lookup_key(name), self.payee_by_name(name)?);
            }
        }
        Ok(())
    }

    /// Importe un relevé selon les choix de l'utilisateur.
    pub fn import_bank_statement(
        &self,
        st: &BankStatement,
        plan: &ImportPlan,
    ) -> Result<ImportOutcome> {
        let account: Option<(bool, String)> = self
            .tx
            .query_row(
                "SELECT a.closed, c.iso_code FROM accounts a
                 JOIN currencies c ON c.id = a.currency_id WHERE a.id = ?1",
                [plan.account_id],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .optional()?;
        let Some((closed, currency)) = account else {
            return invalid("ce compte n'existe plus");
        };
        if closed {
            return invalid("ce compte est clôturé : rouvre-le avant d'y importer un relevé");
        }
        if let Some(c) = &st.currency
            && !c.eq_ignore_ascii_case(&currency)
        {
            return invalid(format!(
                "ce relevé est en {c}, le compte est en {currency} : choisis un autre compte"
            ));
        }

        let mut preview = preview(self.tx, st, Some(plan.account_id))?;
        if plan.create_missing && st.software.is_some() {
            let lines: Vec<(&BankLine, bool)> = st
                .lines
                .iter()
                .zip(&preview.lines)
                .map(|(line, p)| {
                    let new = match p.action {
                        LineAction::New => true,
                        LineAction::Matched => plan.force_new.contains(&p.index),
                        LineAction::Duplicate => false,
                    };
                    (line, new && !plan.skip.contains(&p.index))
                })
                .collect();
            self.create_missing(st, &lines)?;
            preview = self::preview(self.tx, st, Some(plan.account_id))?;
        }
        // Le solde initial du logiciel d'origine, pour un compte qui n'en a pas
        // et dont Releveo ne connaît encore aucune opération propre (au plus
        // des moitiés de virements venues d'un autre compte).
        if let Some(opening) = st.software.as_ref().and_then(|s| s.opening) {
            self.tx.execute(
                "UPDATE accounts SET initial_balance = ?2
                 WHERE id = ?1 AND initial_balance = 0
                   AND NOT EXISTS (SELECT 1 FROM transactions t
                                   WHERE t.account_id = ?1 AND t.transfer_id IS NULL)",
                params![plan.account_id, opening.cents()],
            )?;
        }
        let guesser = Guesser::load(self.tx)?;
        let mut outcome = ImportOutcome {
            account_id: plan.account_id,
            ..ImportOutcome::default()
        };
        let mut months: Vec<YearMonth> = Vec::new();
        for (line, p) in st.lines.iter().zip(&preview.lines) {
            if plan.skip.contains(&p.index) {
                outcome.skipped += 1;
                continue;
            }
            let action = match p.action {
                LineAction::Matched if plan.force_new.contains(&p.index) => LineAction::New,
                a => a,
            };
            match action {
                LineAction::Duplicate => {
                    outcome.duplicates += 1;
                    continue;
                }
                LineAction::Matched => {
                    let Some(existing) = &p.existing else {
                        continue;
                    };
                    self.tx.execute(
                        "UPDATE transactions SET bank_ref = ?2, raw_label = COALESCE(raw_label, ?3)
                         WHERE id = ?1",
                        params![existing.id, line.bank_ref, line.full_label()],
                    )?;
                    // Pointée ou rapprochée dans le logiciel d'origine : jamais
                    // en arrière.
                    match line.extra.status {
                        Some(Status::Reconciled) => {
                            self.tx.execute(
                                "UPDATE transactions SET status = 'reconciled'
                                 WHERE id = ?1 AND status IN ('none', 'cleared')",
                                [existing.id],
                            )?;
                        }
                        Some(Status::Cleared) => {
                            self.tx.execute(
                                "UPDATE transactions SET status = 'cleared'
                                 WHERE id = ?1 AND status = 'none'",
                                [existing.id],
                            )?;
                        }
                        _ => {}
                    }
                    outcome.linked += 1;
                }
                LineAction::New => {
                    // Le tiers du fichier est un vrai tiers : inutile de le
                    // répéter dans la note.
                    let memo = if st.software.is_some() {
                        software_memo(line, p.payee_id.is_some(), p.transfer_account_id.is_some())
                    } else {
                        Some(line.full_label())
                    };
                    let splits = line
                        .extra
                        .splits
                        .iter()
                        .map(|s| NewSplit {
                            category_id: s.category.as_deref().and_then(|c| guesser.category(c)),
                            amount: s.amount,
                            memo: s.memo.clone(),
                        })
                        .collect();
                    let id = self.insert_transaction(&NewTransaction {
                        account_id: plan.account_id,
                        date: line.date,
                        amount: line.amount,
                        status: line.extra.status.unwrap_or(Status::None),
                        pending: false,
                        payment: p.payment.parse().unwrap_or(line.payment),
                        number: line.number.clone(),
                        payee_id: p.payee_id,
                        category_id: p.category_id,
                        memo,
                        raw_label: Some(line.full_label()),
                        flag: None,
                        bank_ref: line.bank_ref.clone(),
                        external_id: None,
                        splits,
                        tag_ids: Vec::new(),
                    })?;
                    let source = match p.guess {
                        Some(GuessSource::Rule) => Some(CategorySource::Rule),
                        Some(GuessSource::File) => Some(CategorySource::Import),
                        _ => None,
                    };
                    if let Some(source) = source.filter(|_| p.category_id.is_some()) {
                        self.tx.execute(
                            "UPDATE transactions SET category_source = ?2 WHERE id = ?1",
                            params![id, source.as_str()],
                        )?;
                    }
                    // Règle de virement : l'autre moitié est reliée ou créée.
                    if let Some(other) = p.transfer_account_id
                        && self.make_transfer(id, other)?
                    {
                        outcome.transfers += 1;
                    }
                    // Arrivée par le relevé : l'échéance ne sera pas insérée en double.
                    if let Some(e) = &p.expected
                        && action == p.action
                    {
                        self.consume_schedule(e.id)?;
                        outcome.schedules += 1;
                    }
                    outcome.created += 1;
                    if line.extra.status.is_none() {
                        outcome.to_check += 1;
                    }
                }
            }
            let month = YearMonth::of(line.date);
            if !months.contains(&month) {
                months.push(month);
            }
        }

        if plan.remember && !st.account_ref.is_empty() {
            self.tx.execute(
                "UPDATE accounts SET bank_ref = NULL WHERE bank_ref = ?1",
                [&st.account_ref],
            )?;
            self.tx.execute(
                "UPDATE accounts SET bank_ref = ?2 WHERE id = ?1",
                params![plan.account_id, st.account_ref],
            )?;
        }

        months.sort();
        for &month in &months {
            self.refresh_statement(plan.account_id, month)?;
            // Le relevé vient de la banque.
            self.tx.execute(
                "UPDATE statements SET source = ?3 WHERE account_id = ?1 AND month = ?2",
                params![plan.account_id, month.to_string(), st.source.as_str()],
            )?;
        }
        if let Some((balance, on)) = st.closing {
            self.tx.execute(
                "INSERT INTO statements (account_id, month, source, closing_balance, closing_on)
                 VALUES (?1, ?2, ?3, ?4, ?5)
                 ON CONFLICT (account_id, month) DO UPDATE SET
                     closing_balance = excluded.closing_balance,
                     closing_on = excluded.closing_on",
                params![
                    plan.account_id,
                    YearMonth::of(on).to_string(),
                    st.source.as_str(),
                    balance.cents(),
                    on.to_string()
                ],
            )?;
        }
        outcome.months = months.iter().map(ToString::to_string).collect();
        Ok(outcome)
    }
}
