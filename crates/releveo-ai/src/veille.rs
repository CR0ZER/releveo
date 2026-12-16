//! L'onglet « Veille » : les abonnements (récurrences de sortie à montant
//! fixe) et les signalements récents, chacun avec une clé stable pour savoir
//! lesquels l'utilisateur a déjà vus. Fiche technique 1, section 8.

use std::collections::HashMap;

use chrono::{Days, NaiveDate};
use releveo_core::model::Id;

use crate::History;
use crate::anomaly::{CategorySpike, UnusualOp, category_spikes, unusual_ops};
use crate::recurrence::{KnownSchedule, PriceChange, Recurrence, detect};

/// Un signalement reste « récent » pendant ce nombre de jours avant la date
/// de référence (deux mois environ).
pub const RECENT_DAYS: u64 = 62;
/// Un abonnement est « nouveau » si sa 3e occurrence est récente et sa
/// première a moins de ce nombre de jours : pas les abonnements de toujours
/// découverts au premier calcul.
pub const NEW_MAX_AGE_DAYS: i64 = 120;

#[derive(Debug, Clone, PartialEq)]
pub enum SignalKind {
    /// Un abonnement a changé de prix.
    PriceChange {
        recurrence: String,
        change: PriceChange,
    },
    /// Une sortie au montant inhabituel.
    UnusualOp(UnusualOp),
    /// Un total de catégorie au-dessus de l'habitude.
    CategorySpike(CategorySpike),
    /// Un abonnement vient d'apparaître (3e occurrence).
    NewSubscription { recurrence: String },
    /// Un abonnement attendu n'est pas passé.
    Stopped {
        recurrence: String,
        expected: NaiveDate,
    },
}

#[derive(Debug, Clone, PartialEq)]
pub struct Signal {
    /// Clé stable : le même signalement garde la même clé d'un calcul à
    /// l'autre (pour la pastille « pas encore vu »).
    pub key: String,
    pub date: NaiveDate,
    pub kind: SignalKind,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Veille {
    /// Toutes les récurrences (variables comprises, pour la prévision).
    pub recurrences: Vec<Recurrence>,
    /// Clés des récurrences écartées par l'utilisateur (« ce n'est pas un
    /// abonnement »).
    pub dismissed: Vec<String>,
    pub signals: Vec<Signal>,
    /// Date de référence du portefeuille : la dernière opération.
    pub reference: Option<NaiveDate>,
}

impl Veille {
    /// Les abonnements affichés : sorties à montant fixe, pas écartées.
    pub fn subscriptions(&self) -> impl Iterator<Item = &Recurrence> {
        self.recurrences
            .iter()
            .filter(|r| !r.income && r.is_fixed() && !self.dismissed.contains(&r.key))
    }
}

fn days_before(date: NaiveDate, days: u64) -> NaiveDate {
    date.checked_sub_days(Days::new(days)).unwrap_or(date)
}

pub fn analyse(
    history: &History,
    schedules: &[KnownSchedule],
    today: NaiveDate,
    dismissed: &[String],
) -> Veille {
    let recurrences = detect(history, schedules, today);
    let refs = history.reference_dates(today);
    let since: HashMap<Id, NaiveDate> = refs
        .iter()
        .map(|(&a, &d)| (a, days_before(d, RECENT_DAYS)))
        .collect();
    let reference = history.reference_date(today);
    let mut veille = Veille {
        recurrences,
        dismissed: dismissed.to_vec(),
        signals: Vec::new(),
        reference,
    };
    let mut signals = Vec::new();

    for r in veille.subscriptions() {
        let Some(&recent) = since.get(&r.account_id) else {
            continue;
        };
        if let Some(change) = r.price_change.filter(|c| r.active && c.date >= recent) {
            signals.push(Signal {
                key: format!("prix:{}:{}", r.key, change.date),
                date: change.date,
                kind: SignalKind::PriceChange {
                    recurrence: r.key.clone(),
                    change,
                },
            });
        }
        if r.active
            && let Some(third) = r.ops.get(2)
            && let Some(op) = history.ops.iter().find(|o| o.id == *third)
            && op.date >= recent
            && (op.date - r.first).num_days() <= NEW_MAX_AGE_DAYS
        {
            signals.push(Signal {
                key: format!("nouveau:{}", r.key),
                date: op.date,
                kind: SignalKind::NewSubscription {
                    recurrence: r.key.clone(),
                },
            });
        }
        if !r.active && r.next >= recent {
            signals.push(Signal {
                key: format!("arret:{}", r.key),
                date: r.next,
                kind: SignalKind::Stopped {
                    recurrence: r.key.clone(),
                    expected: r.next,
                },
            });
        }
    }

    let visible: Vec<Recurrence> = veille
        .recurrences
        .iter()
        .filter(|r| !veille.dismissed.contains(&r.key))
        .cloned()
        .collect();
    for u in unusual_ops(history, &visible, &since) {
        signals.push(Signal {
            key: format!("montant:{}", u.op_id),
            date: u.date,
            kind: SignalKind::UnusualOp(u),
        });
    }
    if let Some(reference) = reference {
        for s in category_spikes(history, reference) {
            signals.push(Signal {
                key: format!("categorie:{}:{}", s.category_id, s.month),
                date: s
                    .to_day
                    .and_then(|d| {
                        s.month
                            .first_day()
                            .checked_add_days(Days::new(u64::from(d) - 1))
                    })
                    .unwrap_or(s.month.last_day()),
                kind: SignalKind::CategorySpike(s),
            });
        }
    }
    signals.sort_by(|a, b| b.date.cmp(&a.date).then_with(|| a.key.cmp(&b.key)));
    veille.signals = signals;
    veille
}
