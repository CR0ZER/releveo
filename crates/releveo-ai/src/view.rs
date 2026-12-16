//! La vue de l'onglet Veille, telle que l'interface l'affiche : abonnements
//! et signalements avec les noms (comptes, tiers, catégories), montants en
//! centimes et dates ISO. Construite ici pour servir aussi bien à l'app
//! (commande `veille`) qu'à l'aperçu dans un navigateur.

use std::collections::HashMap;

use chrono::NaiveDate;
use releveo_core::model::Id;
use releveo_db::{Database, Result};
use serde::Serialize;
use specta::Type;

use crate::History;
use crate::anomaly::{SpikeMethod, UnusualReason};
use crate::recurrence::{KnownSchedule, Period, Recurrence};
use crate::veille::{SignalKind, analyse};

/// Un abonnement : une récurrence de sortie à montant fixe.
#[derive(Debug, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct SubscriptionDto {
    pub key: String,
    #[specta(type = specta_typescript::Number)]
    pub account_id: Id,
    pub account_name: String,
    pub payee: Option<String>,
    /// Libellé reconnu, quand l'abonnement n'a pas de tiers.
    pub label: Option<String>,
    #[specta(type = Option<specta_typescript::Number>)]
    pub category_id: Option<Id>,
    pub category: Option<String>,
    /// `weekly`, `biweekly`, `monthly`, `bimonthly`, `quarterly`,
    /// `semiannual` ou `annual`.
    pub period: String,
    pub day_of_month: Option<u32>,
    /// Montant actuel, positif, en centimes.
    #[specta(type = specta_typescript::Number)]
    pub amount: i64,
    #[specta(type = specta_typescript::Number)]
    pub monthly: i64,
    #[specta(type = specta_typescript::Number)]
    pub yearly: i64,
    pub first: String,
    pub last: String,
    pub next: String,
    pub active: bool,
    /// Une échéance existe déjà pour lui.
    pub tracked: bool,
    pub occurrences: u32,
    pub regularity: f64,
    pub confidence: f64,
    pub payment: String,
    pub price_change: Option<PriceChangeDto>,
}

#[derive(Debug, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct PriceChangeDto {
    pub date: String,
    #[specta(type = specta_typescript::Number)]
    pub before: i64,
    #[specta(type = specta_typescript::Number)]
    pub after: i64,
}

/// Un signalement. Les champs remplis dépendent de `kind` :
/// `price_change`, `unusual_op`, `category_spike`, `new_subscription`,
/// `stopped`.
#[derive(Debug, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct SignalDto {
    pub key: String,
    pub kind: String,
    pub date: String,
    pub seen: bool,
    #[specta(type = Option<specta_typescript::Number>)]
    pub account_id: Option<Id>,
    pub account_name: Option<String>,
    pub payee: Option<String>,
    pub category: Option<String>,
    /// Le montant constaté (nouveau prix, opération, total du mois), positif.
    #[specta(type = Option<specta_typescript::Number>)]
    pub amount: Option<i64>,
    /// Le montant habituel (ancien prix, montant fixe, médiane), positif.
    #[specta(type = Option<specta_typescript::Number>)]
    pub typical: Option<i64>,
    #[specta(type = Option<specta_typescript::Number>)]
    pub transaction_id: Option<Id>,
    pub subscription_key: Option<String>,
    /// Mois concerné (`category_spike`), compté jusqu'au jour `to_day` s'il
    /// est en cours.
    pub month: Option<String>,
    pub to_day: Option<u32>,
    /// Nombre de mois (catégorie) ou d'opérations (tiers) comparés.
    pub compared: Option<u32>,
    /// `fixed`, `payee`, `small_sample` ou `robust_z`.
    pub method: Option<String>,
    pub z: Option<f64>,
    /// Confiance de l'abonnement concerné.
    pub confidence: Option<f64>,
}

#[derive(Debug, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct VeilleView {
    /// Dernière opération du portefeuille : les analyses raisonnent à cette date.
    pub reference_date: Option<String>,
    pub subscriptions: Vec<SubscriptionDto>,
    /// Coût des abonnements actifs.
    #[specta(type = specta_typescript::Number)]
    pub monthly_total: i64,
    #[specta(type = specta_typescript::Number)]
    pub yearly_total: i64,
    pub signals: Vec<SignalDto>,
    /// Signalements pas encore vus.
    pub unseen: u32,
}

fn period_name(p: Period) -> &'static str {
    use Period;
    match p {
        Period::Weekly => "weekly",
        Period::Biweekly => "biweekly",
        Period::Monthly => "monthly",
        Period::Bimonthly => "bimonthly",
        Period::Quarterly => "quarterly",
        Period::Semiannual => "semiannual",
        Period::Annual => "annual",
    }
}

/// La vue de l'onglet Veille à la date `today`. `dismissed` : récurrences
/// écartées par l'utilisateur ; `seen` : signalements déjà vus.
pub fn veille_view(
    db: &Database,
    today: NaiveDate,
    dismissed: &[String],
    seen: &[String],
) -> Result<VeilleView> {
    let history = History::load(db)?;
    let accounts: HashMap<Id, String> = db
        .accounts_admin()?
        .into_iter()
        .map(|a| (a.id, a.name))
        .collect();
    let payees: HashMap<Id, String> = db
        .payee_options()?
        .into_iter()
        .map(|p| (p.id, p.name))
        .collect();
    let payee_ids: HashMap<&str, Id> = payees.iter().map(|(id, n)| (n.as_str(), *id)).collect();
    let categories: HashMap<Id, String> = db
        .category_options()?
        .into_iter()
        .map(|c| (c.id, c.full_name))
        .collect();
    let schedules: Vec<KnownSchedule> = db
        .schedules(today)?
        .into_iter()
        .filter_map(|s| {
            Some(KnownSchedule {
                account_id: s.account_id?,
                payee_id: s.payee.as_deref().and_then(|n| payee_ids.get(n).copied()),
                cents: s.amount,
            })
        })
        .collect();
    let veille = analyse(&history, &schedules, today, dismissed);

    let by_key: HashMap<&str, &Recurrence> = veille
        .recurrences
        .iter()
        .map(|r| (r.key.as_str(), r))
        .collect();
    let tx_of = |id: Id| history.ops.iter().find(|o| o.id == id);

    let subscriptions: Vec<SubscriptionDto> = veille
        .subscriptions()
        .map(|r| SubscriptionDto {
            key: r.key.clone(),
            account_id: r.account_id,
            account_name: accounts.get(&r.account_id).cloned().unwrap_or_default(),
            payee: r.payee_id.and_then(|p| payees.get(&p).cloned()),
            label: r.label.clone(),
            category_id: r.category_id,
            category: r.category_id.and_then(|c| categories.get(&c).cloned()),
            period: period_name(r.period).to_owned(),
            day_of_month: r.day_of_month,
            amount: r.typical(),
            monthly: r.monthly(),
            yearly: r.yearly(),
            first: r.first.to_string(),
            last: r.last.to_string(),
            next: r.next.to_string(),
            active: r.active,
            tracked: r.tracked,
            occurrences: r.occurrences() as u32,
            regularity: r.regularity,
            confidence: r.confidence,
            payment: r.payment.as_str().to_owned(),
            price_change: r.price_change.map(|c| PriceChangeDto {
                date: c.date.to_string(),
                before: c.before,
                after: c.after,
            }),
        })
        .collect();
    let active: Vec<&SubscriptionDto> = subscriptions.iter().filter(|s| s.active).collect();
    let monthly_total = active.iter().map(|s| s.monthly).sum();
    let yearly_total = active.iter().map(|s| s.yearly).sum();

    let blank = |key: &str, kind: &str, date: NaiveDate| SignalDto {
        key: key.to_owned(),
        kind: kind.to_owned(),
        date: date.to_string(),
        seen: seen.iter().any(|k| k == key),
        account_id: None,
        account_name: None,
        payee: None,
        category: None,
        amount: None,
        typical: None,
        transaction_id: None,
        subscription_key: None,
        month: None,
        to_day: None,
        compared: None,
        method: None,
        z: None,
        confidence: None,
    };
    let from_subscription = |mut s: SignalDto, key: &str| {
        if let Some(r) = by_key.get(key) {
            s.account_id = Some(r.account_id);
            s.account_name = accounts.get(&r.account_id).cloned();
            s.payee = r
                .payee_id
                .and_then(|p| payees.get(&p).cloned())
                .or_else(|| r.label.clone());
            s.category = r.category_id.and_then(|c| categories.get(&c).cloned());
            s.amount = Some(r.typical());
            s.confidence = Some(r.confidence);
            s.subscription_key = Some(key.to_owned());
        }
        s
    };
    let signals: Vec<SignalDto> = veille
        .signals
        .iter()
        .map(|sig| match &sig.kind {
            SignalKind::PriceChange { recurrence, change } => {
                let mut s =
                    from_subscription(blank(&sig.key, "price_change", sig.date), recurrence);
                s.amount = Some(change.after);
                s.typical = Some(change.before);
                s.transaction_id = Some(change.op_id);
                s
            }
            SignalKind::NewSubscription { recurrence } => {
                from_subscription(blank(&sig.key, "new_subscription", sig.date), recurrence)
            }
            SignalKind::Stopped { recurrence, .. } => {
                from_subscription(blank(&sig.key, "stopped", sig.date), recurrence)
            }
            SignalKind::UnusualOp(u) => {
                let mut s = blank(&sig.key, "unusual_op", sig.date);
                s.account_id = Some(u.account_id);
                s.account_name = accounts.get(&u.account_id).cloned();
                s.payee = u.payee_id.and_then(|p| payees.get(&p).cloned());
                s.category = tx_of(u.op_id)
                    .and_then(|o| o.category_id)
                    .and_then(|c| categories.get(&c).cloned());
                s.amount = Some(u.cents);
                s.typical = Some(u.typical);
                s.transaction_id = Some(u.op_id);
                match &u.reason {
                    UnusualReason::FixedRecurrence { recurrence } => {
                        s.method = Some("fixed".to_owned());
                        s.subscription_key = Some(recurrence.clone());
                        s.confidence = by_key.get(recurrence.as_str()).map(|r| r.confidence);
                    }
                    UnusualReason::PayeeHistory { ops, z } => {
                        s.method = Some("payee".to_owned());
                        s.compared = Some(*ops as u32);
                        s.z = *z;
                    }
                }
                s
            }
            SignalKind::CategorySpike(c) => {
                let mut s = blank(&sig.key, "category_spike", sig.date);
                s.category = categories.get(&c.category_id).cloned();
                s.amount = Some(c.total);
                s.typical = Some(c.median);
                s.month = Some(c.month.to_string());
                s.to_day = c.to_day;
                s.compared = Some(c.months_compared as u32);
                match c.method {
                    SpikeMethod::SmallSample => s.method = Some("small_sample".to_owned()),
                    SpikeMethod::RobustZ { z } => {
                        s.method = Some("robust_z".to_owned());
                        s.z = z.is_finite().then_some(z);
                    }
                }
                s
            }
        })
        .collect();
    let unseen = signals.iter().filter(|s| !s.seen).count() as u32;

    Ok(VeilleView {
        reference_date: veille.reference.map(|d| d.to_string()),
        subscriptions,
        monthly_total,
        yearly_total,
        signals,
        unseen,
    })
}
