//! Écritures, regroupées dans une transaction SQLite : soit tout passe, soit
//! rien n'est écrit. Utilisé par les imports.

use chrono::NaiveDate;
use releveo_core::Money;
use releveo_core::model::{
    AccountKind, AssignMode, CategoryKind, Flag, Id, Payment, RecurrenceUnit, RuleField,
    StatementSource, Status, WeekendRule, YearMonth,
};
use rusqlite::{OptionalExtension, params};

use crate::Result;

/// Accès en écriture, valable le temps d'une transaction (`Database::write`).
pub struct Writer<'a> {
    pub(crate) tx: &'a rusqlite::Transaction<'a>,
}

#[derive(Debug, Clone, Default)]
pub struct NewCurrency {
    pub iso_code: String,
    pub name: String,
    pub symbol: String,
    pub symbol_prefix: bool,
    pub decimal_char: String,
    pub group_char: String,
    pub frac_digits: u8,
    pub rate: f64,
    pub rate_updated_on: Option<NaiveDate>,
    pub is_base: bool,
    pub external_id: Option<String>,
}

#[derive(Debug, Clone)]
pub struct NewAccount {
    pub name: String,
    pub kind: AccountKind,
    pub group_name: Option<String>,
    pub institution: Option<String>,
    pub number: Option<String>,
    pub currency_id: Id,
    pub initial_balance: Money,
    pub overdraft_limit: Option<Money>,
    pub max_balance: Option<Money>,
    pub closed: bool,
    pub exclude_summary: bool,
    pub exclude_budget: bool,
    pub exclude_reports: bool,
    pub last_reconciled_on: Option<NaiveDate>,
    pub website: Option<String>,
    pub notes: Option<String>,
    pub position: i64,
    pub external_id: Option<String>,
}

#[derive(Debug, Clone)]
pub struct NewCategory {
    pub parent_id: Option<Id>,
    pub name: String,
    pub kind: CategoryKind,
    pub hidden: bool,
    pub budget_forced: bool,
    pub external_id: Option<String>,
}

#[derive(Debug, Clone, Default)]
pub struct NewPayee {
    pub name: String,
    pub default_category_id: Option<Id>,
    pub default_payment: Option<Payment>,
    pub hidden: bool,
    pub notes: Option<String>,
    pub external_id: Option<String>,
}

#[derive(Debug, Clone)]
pub struct NewSplit {
    pub category_id: Option<Id>,
    pub amount: Money,
    pub memo: Option<String>,
}

#[derive(Debug, Clone)]
pub struct NewTransaction {
    pub account_id: Id,
    pub date: NaiveDate,
    pub amount: Money,
    pub status: Status,
    pub pending: bool,
    pub payment: Payment,
    pub number: Option<String>,
    pub payee_id: Option<Id>,
    pub category_id: Option<Id>,
    pub memo: Option<String>,
    pub raw_label: Option<String>,
    pub flag: Option<Flag>,
    pub bank_ref: Option<String>,
    pub external_id: Option<String>,
    pub splits: Vec<NewSplit>,
    pub tag_ids: Vec<Id>,
}

#[derive(Debug, Clone)]
pub struct NewTemplate {
    pub account_id: Option<Id>,
    pub transfer_account_id: Option<Id>,
    pub amount: Money,
    pub status: Status,
    pub payment: Payment,
    pub payee_id: Option<Id>,
    pub category_id: Option<Id>,
    pub memo: Option<String>,
    pub flag: Option<Flag>,
    pub scheduled: bool,
    pub next_date: Option<NaiveDate>,
    pub every: u32,
    pub unit: RecurrenceUnit,
    pub ordinal: Option<i8>,
    pub weekday: Option<u8>,
    pub weekend: WeekendRule,
    pub remaining: Option<u32>,
    pub external_id: Option<String>,
    pub splits: Vec<NewSplit>,
    pub tag_ids: Vec<Id>,
}

#[derive(Debug, Clone)]
pub struct NewRule {
    pub position: i64,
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
    /// Virement avec ce compte.
    pub transfer_account_id: Option<Id>,
    pub notes: Option<String>,
    pub external_id: Option<String>,
    pub tag_ids: Vec<Id>,
}

fn date(d: Option<NaiveDate>) -> Option<String> {
    d.map(|d| d.to_string())
}

/// `-1234.56` → `-1234,56 €`, pour les messages.
fn euros(m: Money) -> String {
    format!("{} €", m.to_string().replace('.', ","))
}

fn cents(m: Option<Money>) -> Option<i64> {
    m.map(Money::cents)
}

impl Writer<'_> {
    fn last_id(&self) -> Id {
        self.tx.last_insert_rowid()
    }

    pub fn set_meta(&self, key: &str, value: &str) -> Result<()> {
        self.tx.execute(
            "INSERT INTO meta (key, value) VALUES (?1, ?2)
             ON CONFLICT (key) DO UPDATE SET value = excluded.value",
            params![key, value],
        )?;
        Ok(())
    }

    pub fn insert_currency(&self, c: &NewCurrency) -> Result<Id> {
        self.tx.execute(
            "INSERT INTO currencies (iso_code, name, symbol, symbol_prefix, decimal_char, group_char,
                                     frac_digits, rate, rate_updated_on, is_base, external_id)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11)",
            params![
                c.iso_code,
                c.name,
                c.symbol,
                c.symbol_prefix,
                c.decimal_char,
                c.group_char,
                c.frac_digits,
                c.rate,
                date(c.rate_updated_on),
                c.is_base,
                c.external_id
            ],
        )?;
        Ok(self.last_id())
    }

    pub fn insert_account(&self, a: &NewAccount) -> Result<Id> {
        self.tx.execute(
            "INSERT INTO accounts (name, kind, group_name, institution, number, currency_id,
                                   initial_balance, overdraft_limit, max_balance, closed,
                                   exclude_summary, exclude_budget, exclude_reports,
                                   last_reconciled_on, website, notes, position, external_id)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16, ?17, ?18)",
            params![
                a.name,
                a.kind.as_str(),
                a.group_name,
                a.institution,
                a.number,
                a.currency_id,
                a.initial_balance.cents(),
                cents(a.overdraft_limit),
                cents(a.max_balance),
                a.closed,
                a.exclude_summary,
                a.exclude_budget,
                a.exclude_reports,
                date(a.last_reconciled_on),
                a.website,
                a.notes,
                a.position,
                a.external_id
            ],
        )?;
        Ok(self.last_id())
    }

    pub fn insert_category(&self, c: &NewCategory) -> Result<Id> {
        self.tx.execute(
            "INSERT INTO categories (parent_id, name, kind, hidden, budget_forced, external_id)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
            params![
                c.parent_id,
                c.name,
                c.kind.as_str(),
                c.hidden,
                c.budget_forced,
                c.external_id
            ],
        )?;
        Ok(self.last_id())
    }

    pub fn insert_payee(&self, p: &NewPayee) -> Result<Id> {
        self.tx.execute(
            "INSERT INTO payees (name, default_category_id, default_payment, hidden, notes, external_id)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
            params![
                p.name,
                p.default_category_id,
                p.default_payment.map(Payment::as_str),
                p.hidden,
                p.notes,
                p.external_id
            ],
        )?;
        Ok(self.last_id())
    }

    pub fn insert_tag(&self, name: &str, external_id: Option<&str>) -> Result<Id> {
        self.tx.execute(
            "INSERT INTO tags (name, external_id) VALUES (?1, ?2)",
            params![name, external_id],
        )?;
        Ok(self.last_id())
    }

    pub fn insert_transaction(&self, t: &NewTransaction) -> Result<Id> {
        self.tx.execute(
            "INSERT INTO transactions (account_id, date, amount, status, pending, payment, number,
                                       payee_id, category_id, memo, raw_label, category_source,
                                       flag, bank_ref, external_id)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15)",
            params![
                t.account_id,
                t.date.to_string(),
                t.amount.cents(),
                t.status.as_str(),
                t.pending,
                t.payment.as_str(),
                t.number,
                t.payee_id,
                t.category_id,
                t.memo,
                t.raw_label,
                t.category_id.map(|_| "import"),
                t.flag.map(Flag::as_str),
                t.bank_ref,
                t.external_id
            ],
        )?;
        let id = self.last_id();
        for (position, s) in t.splits.iter().enumerate() {
            self.tx.execute(
                "INSERT INTO splits (transaction_id, position, category_id, amount, memo)
                 VALUES (?1, ?2, ?3, ?4, ?5)",
                params![id, position as i64, s.category_id, s.amount.cents(), s.memo],
            )?;
        }
        for tag in &t.tag_ids {
            self.tx.execute(
                "INSERT OR IGNORE INTO transaction_tags (transaction_id, tag_id) VALUES (?1, ?2)",
                params![id, tag],
            )?;
        }
        Ok(id)
    }

    /// Relie les deux moitiés d'un virement interne.
    pub fn link_transfer(&self, a: Id, b: Id) -> Result<()> {
        self.tx.execute(
            "UPDATE transactions SET transfer_id = ?2 WHERE id = ?1",
            params![a, b],
        )?;
        self.tx.execute(
            "UPDATE transactions SET transfer_id = ?1 WHERE id = ?2",
            params![a, b],
        )?;
        Ok(())
    }

    /// Crée (ou met à jour) le relevé d'un compte pour un mois.
    pub fn upsert_statement(
        &self,
        account_id: Id,
        month: YearMonth,
        source: StatementSource,
        reconciled: bool,
        closing_balance: Option<Money>,
    ) -> Result<Id> {
        self.tx.execute(
            "INSERT INTO statements (account_id, month, source, reconciled_at, closing_balance)
             VALUES (?1, ?2, ?3, CASE WHEN ?4 THEN strftime('%Y-%m-%dT%H:%M:%SZ', 'now') END, ?5)
             ON CONFLICT (account_id, month) DO UPDATE SET
                 reconciled_at = CASE WHEN ?4 THEN COALESCE(statements.reconciled_at, excluded.reconciled_at) END,
                 closing_balance = COALESCE(excluded.closing_balance, statements.closing_balance)",
            params![
                account_id,
                month.to_string(),
                source.as_str(),
                reconciled,
                cents(closing_balance)
            ],
        )?;
        Ok(self.tx.query_row(
            "SELECT id FROM statements WHERE account_id = ?1 AND month = ?2",
            params![account_id, month.to_string()],
            |row| row.get(0),
        )?)
    }

    pub fn insert_template(&self, t: &NewTemplate) -> Result<Id> {
        self.tx.execute(
            "INSERT INTO templates (account_id, transfer_account_id, amount, status, payment, payee_id,
                                    category_id, memo, flag, scheduled, next_date, every, unit,
                                    ordinal, weekday, weekend, remaining, external_id)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16, ?17, ?18)",
            params![
                t.account_id,
                t.transfer_account_id,
                t.amount.cents(),
                t.status.as_str(),
                t.payment.as_str(),
                t.payee_id,
                t.category_id,
                t.memo,
                t.flag.map(Flag::as_str),
                t.scheduled,
                date(t.next_date),
                t.every.max(1),
                t.unit.as_str(),
                t.ordinal,
                t.weekday,
                t.weekend.as_str(),
                t.remaining,
                t.external_id
            ],
        )?;
        let id = self.last_id();
        for (position, s) in t.splits.iter().enumerate() {
            self.tx.execute(
                "INSERT INTO template_splits (template_id, position, category_id, amount, memo)
                 VALUES (?1, ?2, ?3, ?4, ?5)",
                params![id, position as i64, s.category_id, s.amount.cents(), s.memo],
            )?;
        }
        for tag in &t.tag_ids {
            self.tx.execute(
                "INSERT OR IGNORE INTO template_tags (template_id, tag_id) VALUES (?1, ?2)",
                params![id, tag],
            )?;
        }
        Ok(id)
    }

    pub fn insert_rule(&self, r: &NewRule) -> Result<Id> {
        self.tx.execute(
            "INSERT INTO assignment_rules (position, pattern, field, is_regex, case_sensitive, amount,
                                           payee_id, payee_mode, category_id, category_mode,
                                           payment, payment_mode, notes, external_id,
                                           transfer_account_id)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15)",
            params![
                r.position,
                r.pattern,
                r.field.as_str(),
                r.is_regex,
                r.case_sensitive,
                cents(r.amount),
                r.payee_id,
                r.payee_mode.as_str(),
                r.category_id,
                r.category_mode.as_str(),
                r.payment.map(Payment::as_str),
                r.payment_mode.as_str(),
                r.notes,
                r.external_id,
                r.transfer_account_id
            ],
        )?;
        let id = self.last_id();
        for tag in &r.tag_ids {
            self.tx.execute(
                "INSERT OR IGNORE INTO assignment_rule_tags (rule_id, tag_id) VALUES (?1, ?2)",
                params![id, tag],
            )?;
        }
        Ok(id)
    }

    pub fn set_budget(&self, category_id: Id, year: i32, month: u32, amount: Money) -> Result<()> {
        self.tx.execute(
            "INSERT INTO budgets (category_id, year, month, amount) VALUES (?1, ?2, ?3, ?4)
             ON CONFLICT (category_id, year, month) DO UPDATE SET amount = excluded.amount",
            params![category_id, year, month, amount.cents()],
        )?;
        Ok(())
    }

    /// Change le statut d'opérations. Renvoie le nombre d'opérations modifiées.
    pub fn set_status(&self, ids: &[Id], status: Status) -> Result<usize> {
        let mut changed = 0;
        for id in ids {
            changed += self.tx.execute(
                "UPDATE transactions SET status = ?2 WHERE id = ?1",
                params![id, status.as_str()],
            )?;
        }
        // Un mois n'est rapproché que si toutes ses opérations le sont.
        for (account_id, month) in self.account_months(ids)? {
            self.refresh_statement(account_id, month)?;
        }
        Ok(changed)
    }

    /// Pose (ou retire, avec `None`) un drapeau sur des opérations. Renvoie
    /// le nombre d'opérations modifiées.
    pub fn set_flag(&self, ids: &[Id], flag: Option<Flag>) -> Result<usize> {
        let mut changed = 0;
        for id in ids {
            changed += self.tx.execute(
                "UPDATE transactions SET flag = ?2 WHERE id = ?1",
                params![id, flag.map(Flag::as_str)],
            )?;
        }
        Ok(changed)
    }

    /// Approuve des opérations en attente : elles comptent désormais dans
    /// les soldes. Renvoie le nombre d'opérations approuvées.
    pub fn approve_pending(&self, ids: &[Id]) -> Result<usize> {
        let mut changed = 0;
        for id in ids {
            changed += self.tx.execute(
                "UPDATE transactions SET pending = 0 WHERE id = ?1 AND pending = 1",
                [id],
            )?;
        }
        for (account_id, month) in self.account_months(ids)? {
            self.refresh_statement(account_id, month)?;
        }
        Ok(changed)
    }

    /// Choisit la catégorie d'une opération (choix manuel). Refusé pour une
    /// opération ventilée : ses catégories sont celles des ventilations.
    pub fn set_category(&self, id: Id, category_id: Option<Id>) -> Result<()> {
        let changed = self.tx.execute(
            "UPDATE transactions
             SET category_id = ?2,
                 category_source = CASE WHEN ?2 IS NULL THEN NULL ELSE 'manual' END,
                 category_confidence = NULL
             WHERE id = ?1 AND NOT EXISTS (SELECT 1 FROM splits WHERE transaction_id = ?1)",
            params![id, category_id],
        )?;
        if changed == 0 {
            return Err(crate::DbError::Invalid(
                "opération introuvable, ou ventilée : sa catégorie se choisit ligne par ligne"
                    .into(),
            ));
        }
        Ok(())
    }

    /// Comptes et mois touchés par des opérations.
    pub(crate) fn account_months(&self, ids: &[Id]) -> Result<Vec<(Id, YearMonth)>> {
        let mut out: Vec<(Id, YearMonth)> = Vec::new();
        for id in ids {
            let row: Option<(Id, String)> = self
                .tx
                .query_row(
                    "SELECT account_id, date FROM transactions WHERE id = ?1",
                    [id],
                    |r| Ok((r.get(0)?, r.get(1)?)),
                )
                .optional()?;
            if let Some((account, date)) = row
                && let Ok(date) = date.parse::<NaiveDate>()
            {
                let key = (account, YearMonth::of(date));
                if !out.contains(&key) {
                    out.push(key);
                }
            }
        }
        Ok(out)
    }

    /// Met à jour le relevé d'un compte pour un mois : rapproché si toutes ses
    /// opérations actives sont rapprochées.
    pub(crate) fn refresh_statement(&self, account_id: Id, month: YearMonth) -> Result<()> {
        let (active, open): (i64, i64) = self.tx.query_row(
            "SELECT COUNT(*), COALESCE(SUM(status <> 'reconciled'), 0) FROM transactions
             WHERE account_id = ?1 AND date BETWEEN ?2 AND ?3
               AND status NOT IN ('remind', 'void') AND pending = 0",
            params![
                account_id,
                month.first_day().to_string(),
                month.last_day().to_string()
            ],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )?;
        if active == 0 {
            return Ok(());
        }
        self.upsert_statement(account_id, month, StatementSource::Manual, open == 0, None)?;
        Ok(())
    }

    /// Rapproche des opérations (celles qu'on a vérifiées sur le relevé) : elles
    /// deviennent rapprochées et verrouillées. Les rappels, annulées et
    /// opérations en attente sont ignorés. Renvoie le nombre d'opérations
    /// rapprochées.
    pub fn reconcile_transactions(&self, ids: &[Id]) -> Result<usize> {
        let mut changed = 0;
        for id in ids {
            changed += self.tx.execute(
                "UPDATE transactions SET status = 'reconciled'
                 WHERE id = ?1 AND status IN ('none', 'cleared') AND pending = 0",
                [id],
            )?;
        }
        for (account_id, month) in self.account_months(ids)? {
            self.refresh_statement(account_id, month)?;
            self.tx.execute(
                "UPDATE accounts SET last_reconciled_on = (
                     SELECT MAX(date) FROM transactions
                     WHERE account_id = ?1 AND status = 'reconciled')
                 WHERE id = ?1",
                [account_id],
            )?;
        }
        Ok(changed)
    }

    /// Supprime plusieurs opérations ; refusé (et rien n'est supprimé) si
    /// l'une d'elles est rapprochée.
    pub fn delete_transactions(&self, ids: &[Id]) -> Result<usize> {
        let months = self.account_months(ids)?;
        let mut deleted = 0;
        for id in ids {
            let exists: bool = self.tx.query_row(
                "SELECT EXISTS (SELECT 1 FROM transactions WHERE id = ?1)",
                [id],
                |r| r.get(0),
            )?;
            // Déjà supprimée avec l'autre moitié de son virement.
            if !exists {
                continue;
            }
            self.delete_transaction(*id)?;
            deleted += 1;
        }
        for (account_id, month) in months {
            self.refresh_statement(account_id, month)?;
        }
        Ok(deleted)
    }

    /// Retrouve un tiers par son nom (sans tenir compte de la casse ni des
    /// espaces autour), ou le crée.
    pub fn payee_by_name(&self, name: &str) -> Result<Id> {
        let name = name.trim();
        let existing: Option<Id> = self
            .tx
            .query_row(
                "SELECT id FROM payees WHERE name = ?1 COLLATE NOCASE ORDER BY id LIMIT 1",
                [name],
                |r| r.get(0),
            )
            .optional()?;
        match existing {
            Some(id) => Ok(id),
            None => self.insert_payee(&NewPayee {
                name: name.to_owned(),
                ..Default::default()
            }),
        }
    }

    /// Une opération rapprochée ne se modifie pas.
    fn check_not_reconciled(&self, id: Id) -> Result<(Option<Id>, Status)> {
        let row: Option<(String, Option<Id>)> = self
            .tx
            .query_row(
                "SELECT status, transfer_id FROM transactions WHERE id = ?1",
                [id],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .optional()?;
        let Some((status, transfer)) = row else {
            return Err(crate::DbError::Invalid("opération introuvable".into()));
        };
        if status == "reconciled" {
            return Err(crate::DbError::Invalid(
                "opération rapprochée : repasse-la en « pointée » pour la modifier".into(),
            ));
        }
        Ok((transfer, status.parse().unwrap_or(Status::None)))
    }

    /// Vérifie une saisie : virement vers un autre compte ouvert, ventilation
    /// d'au moins deux lignes dont la somme fait le montant.
    fn check_edit(&self, e: &EditTransaction) -> Result<()> {
        let open = |id: Id| -> Result<bool> {
            Ok(self
                .tx
                .query_row("SELECT closed FROM accounts WHERE id = ?1", [id], |r| {
                    r.get::<_, bool>(0)
                })
                .optional()?
                .is_some_and(|closed| !closed))
        };
        if !open(e.account_id)? {
            return Err(crate::DbError::Invalid(
                "ce compte n'existe plus ou est clôturé".into(),
            ));
        }
        if let Some(other) = e.transfer_account_id {
            if other == e.account_id {
                return Err(crate::DbError::Invalid(
                    "un virement va vers un autre compte".into(),
                ));
            }
            if !open(other)? {
                return Err(crate::DbError::Invalid(
                    "le compte du virement n'existe plus ou est clôturé".into(),
                ));
            }
            if !e.splits.is_empty() {
                return Err(crate::DbError::Invalid(
                    "un virement ne se ventile pas".into(),
                ));
            }
        }
        if !e.splits.is_empty() {
            if e.splits.len() < 2 {
                return Err(crate::DbError::Invalid(
                    "une ventilation a au moins deux lignes".into(),
                ));
            }
            let total: Money = e.splits.iter().map(|s| s.amount).sum();
            if total != e.amount {
                return Err(crate::DbError::Invalid(format!(
                    "les lignes font {}, le montant est de {} : il reste {} à répartir",
                    euros(total),
                    euros(e.amount),
                    euros(e.amount - total)
                )));
            }
        }
        Ok(())
    }

    fn payee_of(&self, e: &EditTransaction) -> Result<Option<Id>> {
        match e.payee.as_deref().map(str::trim) {
            Some(name) if !name.is_empty() => Ok(Some(self.payee_by_name(name)?)),
            _ => Ok(None),
        }
    }

    fn replace_splits(&self, id: Id, splits: &[NewSplit]) -> Result<()> {
        self.tx
            .execute("DELETE FROM splits WHERE transaction_id = ?1", [id])?;
        for (position, s) in splits.iter().enumerate() {
            self.tx.execute(
                "INSERT INTO splits (transaction_id, position, category_id, amount, memo)
                 VALUES (?1, ?2, ?3, ?4, ?5)",
                params![
                    id,
                    position as i64,
                    s.category_id,
                    s.amount.cents(),
                    s.memo.as_deref().map(str::trim).filter(|m| !m.is_empty())
                ],
            )?;
        }
        Ok(())
    }

    /// L'autre moitié d'un virement : même date, tiers et description, montant opposé.
    fn insert_counterpart(
        &self,
        id: Id,
        other: Id,
        e: &EditTransaction,
        payee: Option<Id>,
    ) -> Result<Id> {
        let pair = self.insert_transaction(&NewTransaction {
            account_id: other,
            date: e.date,
            amount: Money::from_cents(-e.amount.cents()),
            status: Status::None,
            pending: false,
            payment: Payment::InternalTransfer,
            number: None,
            payee_id: payee,
            category_id: None,
            memo: e.memo.clone(),
            raw_label: None,
            flag: None,
            bank_ref: None,
            external_id: None,
            splits: Vec::new(),
            tag_ids: Vec::new(),
        })?;
        self.link_transfer(id, pair)?;
        Ok(pair)
    }

    /// L'autre moitié d'un nouveau virement : l'opération existante choisie
    /// (`link_to`), ou une opération créée.
    fn counterpart(&self, id: Id, other: Id, e: &EditTransaction, payee: Option<Id>) -> Result<Id> {
        match e.link_to {
            Some(pair) => {
                self.link_existing(id, pair, Some(other))?;
                Ok(pair)
            }
            None => self.insert_counterpart(id, other, e, payee),
        }
    }

    /// Relie deux opérations en un virement. Refusé si l'une est déjà un
    /// virement, ventilée ou annulée, si elles sont dans le même compte (ou
    /// si `pair` n'est pas dans `other`), ou si les montants ne sont pas opposés.
    pub(crate) fn link_existing(&self, id: Id, pair: Id, other: Option<Id>) -> Result<()> {
        // Compte, montant, et « libre » : pas d'autre virement, ni ventilée, ni annulée.
        let load = |this: Id, partner: Id| -> Result<Option<(Id, i64, bool)>> {
            Ok(self
                .tx
                .query_row(
                    "SELECT account_id, amount,
                            (transfer_id IS NULL OR transfer_id = ?2)
                            AND status <> 'void'
                            AND NOT EXISTS (SELECT 1 FROM splits s WHERE s.transaction_id = t.id)
                     FROM transactions t WHERE id = ?1",
                    params![this, partner],
                    |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
                )
                .optional()?)
        };
        let (Some(a), Some(b)) = (load(id, pair)?, load(pair, id)?) else {
            return Err(crate::DbError::Invalid("opération introuvable".into()));
        };
        let ok = a.2 && b.2 && a.0 != b.0 && other.is_none_or(|o| o == b.0) && a.1 == -b.1;
        if !ok {
            return Err(crate::DbError::Invalid(
                "ces deux opérations ne peuvent pas former un virement (même compte, montants non opposés, déjà un virement, ventilée ou annulée)"
                    .into(),
            ));
        }
        self.tx.execute(
            "UPDATE transactions SET payment = ?3, category_id = NULL, category_source = NULL
             WHERE id IN (?1, ?2)",
            params![id, pair, Payment::InternalTransfer.as_str()],
        )?;
        self.link_transfer(id, pair)?;
        let months = self.account_months(&[id, pair])?;
        self.refresh_months(months)
    }

    /// Fait de cette opération un virement avec le compte `other` (règle de
    /// virement). L'opération inverse déjà présente dans l'autre compte (montant
    /// opposé, à quelques jours près, pas encore un virement) lui est reliée,
    /// par exemple quand les relevés des deux comptes sont importés ; sinon elle
    /// est créée. Renvoie `false` si ce n'est pas possible : même compte, déjà
    /// un virement, opération ventilée ou annulée, compte clôturé.
    pub fn make_transfer(&self, id: Id, other: Id) -> Result<bool> {
        struct Op {
            account: Id,
            date: String,
            amount: i64,
            payee: Option<Id>,
            memo: Option<String>,
            free: bool,
        }
        let op = self
            .tx
            .query_row(
                "SELECT account_id, date, amount, payee_id, memo,
                        transfer_id IS NULL
                        AND NOT EXISTS (SELECT 1 FROM splits s WHERE s.transaction_id = t.id)
                 FROM transactions t WHERE id = ?1 AND status <> 'void'",
                [id],
                |r| {
                    Ok(Op {
                        account: r.get(0)?,
                        date: r.get(1)?,
                        amount: r.get(2)?,
                        payee: r.get(3)?,
                        memo: r.get(4)?,
                        free: r.get(5)?,
                    })
                },
            )
            .optional()?;
        let Some(op) = op.filter(|o| o.free && o.account != other) else {
            return Ok(false);
        };
        let open: bool = self
            .tx
            .query_row(
                "SELECT closed = 0 FROM accounts WHERE id = ?1",
                [other],
                |r| r.get(0),
            )
            .optional()?
            .unwrap_or(false);
        if !open {
            return Ok(false);
        }
        let existing: Option<Id> = self
            .tx
            .query_row(
                "SELECT id FROM transactions t
                 WHERE account_id = ?1 AND amount = ?2 AND transfer_id IS NULL
                   AND status <> 'void'
                   AND NOT EXISTS (SELECT 1 FROM splits s WHERE s.transaction_id = t.id)
                   AND abs(julianday(date) - julianday(?3)) <= ?4
                 ORDER BY abs(julianday(date) - julianday(?3)), id
                 LIMIT 1",
                params![other, -op.amount, op.date, crate::bank_import::MATCH_DAYS],
                |r| r.get(0),
            )
            .optional()?;
        let pair = match existing {
            Some(pair) => pair,
            None => self.insert_transaction(&NewTransaction {
                account_id: other,
                date: op
                    .date
                    .parse()
                    .map_err(|_| crate::DbError::Invalid("date invalide".into()))?,
                amount: Money::from_cents(-op.amount),
                status: Status::None,
                pending: false,
                payment: Payment::InternalTransfer,
                number: None,
                payee_id: op.payee,
                category_id: None,
                memo: op.memo,
                raw_label: None,
                flag: None,
                bank_ref: None,
                external_id: None,
                splits: Vec::new(),
                tag_ids: Vec::new(),
            })?,
        };
        self.tx.execute(
            "UPDATE transactions SET payment = ?3, category_id = NULL, category_source = NULL
             WHERE id IN (?1, ?2)",
            params![id, pair, Payment::InternalTransfer.as_str()],
        )?;
        self.link_transfer(id, pair)?;
        let months = self.account_months(&[id, pair])?;
        self.refresh_months(months)?;
        Ok(true)
    }

    fn refresh_months(&self, months: Vec<(Id, YearMonth)>) -> Result<()> {
        let mut done = Vec::new();
        for key in months {
            if !done.contains(&key) {
                self.refresh_statement(key.0, key.1)?;
                done.push(key);
            }
        }
        Ok(())
    }

    /// Ajoute une opération saisie à la main : simple, ventilée, ou virement
    /// (les deux moitiés sont créées et reliées).
    pub fn create_transaction(&self, e: &EditTransaction) -> Result<Id> {
        self.check_edit(e)?;
        let payee_id = self.payee_of(e)?;
        let simple = e.splits.is_empty() && e.transfer_account_id.is_none();
        let id = self.insert_transaction(&NewTransaction {
            account_id: e.account_id,
            date: e.date,
            amount: e.amount,
            status: e.status,
            pending: false,
            payment: if e.transfer_account_id.is_some() {
                Payment::InternalTransfer
            } else {
                e.payment
            },
            number: e.number.clone(),
            payee_id,
            category_id: if simple { e.category_id } else { None },
            memo: e.memo.clone(),
            raw_label: None,
            flag: None,
            bank_ref: None,
            external_id: None,
            splits: Vec::new(),
            tag_ids: Vec::new(),
        })?;
        self.replace_splits(id, &e.splits)?;
        // Saisie à la main : la catégorie vient de l'utilisateur.
        self.tx.execute(
            "UPDATE transactions SET category_source = CASE WHEN category_id IS NULL
                 THEN NULL ELSE 'manual' END WHERE id = ?1",
            [id],
        )?;
        let mut ids = vec![id];
        if let Some(other) = e.transfer_account_id {
            ids.push(self.counterpart(id, other, e, payee_id)?);
        }
        let months = self.account_months(&ids)?;
        self.refresh_months(months)?;
        Ok(id)
    }

    /// Modifie une opération non rapprochée, y compris ses lignes de
    /// ventilation et l'autre moitié d'un virement (créée, déplacée ou
    /// supprimée selon la saisie).
    pub fn update_transaction(&self, id: Id, e: &EditTransaction) -> Result<()> {
        let (transfer, _) = self.check_not_reconciled(id)?;
        self.check_edit(e)?;
        let counterpart_reconciled = match transfer {
            Some(other) => self
                .tx
                .query_row(
                    "SELECT status = 'reconciled' FROM transactions WHERE id = ?1",
                    [other],
                    |r| r.get::<_, bool>(0),
                )
                .optional()?
                .unwrap_or(false),
            None => false,
        };
        if counterpart_reconciled {
            return Err(crate::DbError::Invalid(
                "l'autre moitié de ce virement est rapprochée : repasse-la en « pointée » pour le modifier"
                    .into(),
            ));
        }
        let mut before = vec![id];
        before.extend(transfer);
        let mut months = self.account_months(&before)?;

        let payee_id = self.payee_of(e)?;
        let simple = e.splits.is_empty() && e.transfer_account_id.is_none();
        self.tx.execute(
            "UPDATE transactions SET account_id = ?2, date = ?3, amount = ?4, status = ?5,
                 payment = ?6, number = ?7, payee_id = ?8, memo = ?9,
                 category_source = CASE
                     WHEN ?10 IS NULL THEN NULL
                     WHEN category_id IS ?10 THEN category_source
                     ELSE 'manual' END,
                 category_id = ?10
             WHERE id = ?1",
            params![
                id,
                e.account_id,
                e.date.to_string(),
                e.amount.cents(),
                e.status.as_str(),
                if e.transfer_account_id.is_some() {
                    Payment::InternalTransfer
                } else {
                    e.payment
                }
                .as_str(),
                e.number,
                payee_id,
                e.memo,
                if simple { e.category_id } else { None }
            ],
        )?;
        self.replace_splits(id, &e.splits)?;

        let mut after = vec![id];
        match (transfer, e.transfer_account_id) {
            (Some(pair), Some(other)) => {
                self.tx.execute(
                    "UPDATE transactions SET account_id = ?2, date = ?3, amount = ?4,
                         payee_id = ?5, memo = ?6
                     WHERE id = ?1",
                    params![
                        pair,
                        other,
                        e.date.to_string(),
                        -e.amount.cents(),
                        payee_id,
                        e.memo
                    ],
                )?;
                after.push(pair);
            }
            (Some(pair), None) => {
                self.tx.execute(
                    "UPDATE transactions SET transfer_id = NULL WHERE id = ?1",
                    [id],
                )?;
                self.tx
                    .execute("DELETE FROM transactions WHERE id = ?1", [pair])?;
            }
            (None, Some(other)) => {
                after.push(self.counterpart(id, other, e, payee_id)?);
            }
            (None, None) => {}
        }
        months.extend(self.account_months(&after)?);
        self.refresh_months(months)
    }

    /// Change plusieurs opérations d'un coup. Les champs à `None` ne changent
    /// pas. Une opération ventilée ou un virement garde sa catégorie (il n'en
    /// a pas). Renvoie le nombre d'opérations modifiées.
    pub fn edit_transactions(&self, ids: &[Id], edit: &BulkEdit) -> Result<BulkOutcome> {
        let payee = match &edit.payee {
            Some(Some(name)) if !name.trim().is_empty() => Some(Some(self.payee_by_name(name)?)),
            Some(_) => Some(None),
            None => None,
        };
        let mut out = BulkOutcome::default();
        for &id in ids {
            let row: Option<(bool, bool)> = self
                .tx
                .query_row(
                    "SELECT transfer_id IS NOT NULL,
                            EXISTS (SELECT 1 FROM splits WHERE transaction_id = ?1)
                     FROM transactions WHERE id = ?1",
                    [id],
                    |r| Ok((r.get(0)?, r.get(1)?)),
                )
                .optional()?;
            let Some((is_transfer, has_splits)) = row else {
                continue;
            };
            let mut changed = 0;
            if let Some(p) = payee {
                changed += self.tx.execute(
                    "UPDATE transactions SET payee_id = ?2 WHERE id = ?1 AND payee_id IS NOT ?2",
                    params![id, p],
                )?;
            }
            if let Some(category) = edit.category_id {
                if is_transfer || has_splits {
                    out.kept_category += 1;
                } else {
                    changed += self.tx.execute(
                        "UPDATE transactions SET category_id = ?2,
                             category_source = CASE WHEN ?2 IS NULL THEN NULL ELSE 'manual' END,
                             category_confidence = NULL
                         WHERE id = ?1 AND category_id IS NOT ?2",
                        params![id, category],
                    )?;
                }
            }
            if let Some(payment) = edit.payment
                && !is_transfer
            {
                changed += self.tx.execute(
                    "UPDATE transactions SET payment = ?2 WHERE id = ?1 AND payment <> ?2",
                    params![id, payment.as_str()],
                )?;
            }
            if let Some(memo) = &edit.memo {
                let memo = memo.as_deref().map(str::trim).filter(|m| !m.is_empty());
                changed += self.tx.execute(
                    "UPDATE transactions SET memo = ?2 WHERE id = ?1 AND memo IS NOT ?2",
                    params![id, memo],
                )?;
            }
            if changed > 0 {
                out.changed += 1;
            }
        }
        Ok(out)
    }

    /// Supprime une opération non rapprochée (et l'autre moitié d'un virement).
    pub fn delete_transaction(&self, id: Id) -> Result<()> {
        let row: Option<(String, Option<Id>)> = self
            .tx
            .query_row(
                "SELECT status, transfer_id FROM transactions WHERE id = ?1",
                [id],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .optional()?;
        let Some((status, transfer)) = row else {
            return Err(crate::DbError::Invalid("opération introuvable".into()));
        };
        if status == "reconciled" {
            return Err(crate::DbError::Invalid(
                "opération rapprochée : repasse-la en « pointée » pour la supprimer".into(),
            ));
        }
        self.tx
            .execute("DELETE FROM transactions WHERE id = ?1", [id])?;
        if let Some(other) = transfer {
            self.tx
                .execute("DELETE FROM transactions WHERE id = ?1", [other])?;
        }
        Ok(())
    }
}

/// Opération saisie ou modifiée à la main.
#[derive(Debug, Clone)]
pub struct EditTransaction {
    pub account_id: Id,
    pub date: NaiveDate,
    pub amount: Money,
    /// Nom du tiers : retrouvé, ou créé s'il n'existe pas.
    pub payee: Option<String>,
    /// Ignorée pour une opération ventilée ou un virement.
    pub category_id: Option<Id>,
    pub memo: Option<String>,
    pub number: Option<String>,
    pub status: Status,
    pub payment: Payment,
    /// Lignes de ventilation (au moins deux, dont la somme fait le montant) ;
    /// vide : opération simple.
    pub splits: Vec<NewSplit>,
    /// Virement vers (ou depuis) ce compte : l'autre moitié porte le montant opposé.
    pub transfer_account_id: Option<Id>,
    /// Pour un nouveau virement : relier cette opération déjà présente dans
    /// l'autre compte, au lieu de créer la contrepartie.
    pub link_to: Option<Id>,
}

/// Modification de plusieurs opérations : `None` ne change rien,
/// `Some(None)` vide le champ.
#[derive(Debug, Clone, Default)]
pub struct BulkEdit {
    /// Nom du tiers : retrouvé, ou créé.
    pub payee: Option<Option<String>>,
    pub category_id: Option<Option<Id>>,
    pub payment: Option<Payment>,
    pub memo: Option<Option<String>>,
}

/// Résultat d'une modification multiple.
#[derive(Debug, Clone, Default, serde::Serialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct BulkOutcome {
    /// Opérations modifiées.
    pub changed: u32,
    /// Opérations ventilées ou virements, qui n'ont pas pris la catégorie.
    pub kept_category: u32,
}
