//! Récurrences, changements de prix et montants inhabituels sur des données
//! inventées dont on connaît la vérité (fiche technique 1, section 5 a).

use chrono::NaiveDate;
use releveo_ai::anomaly::{SpikeMethod, UnusualReason, category_spikes, unusual_ops};
use releveo_ai::recurrence::{AmountProfile, KnownSchedule, Period, PriceChange, detect};
use releveo_ai::veille::{SignalKind, analyse};
use releveo_ai::{History, HistoryAccount, HistoryCategory};
use releveo_core::model::{Id, Payment, Status};
use releveo_db::HistoryOp;

const COURANT: Id = 1;
const LIVRET: Id = 2;
// Catégories : 10 Loisirs > 11 Abonnements, 20 Alimentation > 21 Courses,
// 30 Restaurants, 40 Revenus (rentrées).
const ABONNEMENTS: Id = 11;
const COURSES: Id = 21;
const RESTAURANTS: Id = 30;

fn d(y: i32, m: u32, day: u32) -> NaiveDate {
    NaiveDate::from_ymd_opt(y, m, day).unwrap()
}

#[derive(Default)]
struct Builder {
    ops: Vec<HistoryOp>,
}

impl Builder {
    fn add(
        &mut self,
        account: Id,
        date: NaiveDate,
        cents: i64,
        payee: Option<Id>,
        category: Option<Id>,
    ) -> Id {
        let id = self.ops.len() as Id + 1;
        self.ops.push(HistoryOp {
            id,
            account_id: account,
            date,
            cents,
            status: Status::Reconciled,
            pending: false,
            payment: Payment::DirectDebit,
            payee_id: payee,
            category_id: category,
            category_source: None,
            splits: Vec::new(),
            is_transfer: false,
            raw_label: None,
            memo: None,
        });
        id
    }

    fn label(&mut self, date: NaiveDate, cents: i64, raw: &str) -> Id {
        let id = self.add(COURANT, date, cents, None, Some(ABONNEMENTS));
        self.ops.last_mut().unwrap().raw_label = Some(raw.to_owned());
        id
    }

    /// Une opération par mois, de `from` à `to` (année, mois), au jour donné.
    fn monthly(
        &mut self,
        payee: Id,
        from: (i32, u32),
        months: u32,
        day: u32,
        cents: i64,
    ) -> Vec<Id> {
        (0..months)
            .map(|i| {
                let mi = from.0 * 12 + from.1 as i32 - 1 + i as i32;
                let date = d(mi / 12, (mi % 12) as u32 + 1, day);
                self.add(COURANT, date, cents, Some(payee), Some(ABONNEMENTS))
            })
            .collect()
    }

    fn build(mut self) -> History {
        self.ops.sort_by_key(|o| (o.date, o.id));
        History {
            accounts: vec![
                HistoryAccount {
                    id: COURANT,
                    closed: false,
                    excluded: false,
                },
                HistoryAccount {
                    id: LIVRET,
                    closed: false,
                    excluded: false,
                },
            ],
            categories: vec![
                HistoryCategory {
                    id: 10,
                    parent_id: None,
                    income: false,
                },
                HistoryCategory {
                    id: ABONNEMENTS,
                    parent_id: Some(10),
                    income: false,
                },
                HistoryCategory {
                    id: 20,
                    parent_id: None,
                    income: false,
                },
                HistoryCategory {
                    id: COURSES,
                    parent_id: Some(20),
                    income: false,
                },
                HistoryCategory {
                    id: RESTAURANTS,
                    parent_id: None,
                    income: false,
                },
                HistoryCategory {
                    id: 40,
                    parent_id: None,
                    income: true,
                },
            ],
            ops: self.ops,
        }
    }
}

/// Une opération le dernier jour, pour fixer la date de référence du compte.
fn anchor(b: &mut Builder, date: NaiveDate) {
    b.add(COURANT, date, -100, Some(999), None);
}

#[test]
fn abonnement_mensuel_decale_par_les_week_ends() {
    let mut b = Builder::default();
    // Le 15, sauf quand il tombe un week-end : avancé ou reporté de 1 à 2 jours.
    for (m, day) in [(1, 15), (2, 17), (3, 14), (4, 15), (5, 13), (6, 16)] {
        b.add(COURANT, d(2026, m, day), -1349, Some(7), Some(ABONNEMENTS));
    }
    anchor(&mut b, d(2026, 6, 30));
    let found = detect(&b.build(), &[], d(2026, 6, 30));
    let r = found
        .iter()
        .find(|r| r.payee_id == Some(7))
        .expect("récurrence");
    assert_eq!(r.period, Period::Monthly);
    assert_eq!(r.day_of_month, Some(15));
    assert_eq!(r.amount, AmountProfile::Fixed { cents: 1349 });
    assert_eq!(r.occurrences(), 6);
    assert!(r.active);
    assert_eq!(r.next, d(2026, 7, 15));
    assert!((r.confidence - 1.0).abs() < 1e-9);
    assert_eq!(r.monthly(), 1349);
}

#[test]
fn un_mois_manquant_est_tolere_une_fois() {
    let mut b = Builder::default();
    for m in [1, 2, 4, 5, 6] {
        b.add(COURANT, d(2026, m, 5), -2999, Some(3), Some(ABONNEMENTS));
    }
    anchor(&mut b, d(2026, 6, 20));
    let found = detect(&b.build(), &[], d(2026, 6, 20));
    assert!(
        found
            .iter()
            .any(|r| r.payee_id == Some(3) && r.period == Period::Monthly)
    );
}

#[test]
fn deux_mois_manquants_cassent_la_serie() {
    let mut b = Builder::default();
    for m in [1, 3, 5, 6] {
        b.add(COURANT, d(2026, m, 5), -2999, Some(3), Some(ABONNEMENTS));
    }
    anchor(&mut b, d(2026, 6, 20));
    let found = detect(&b.build(), &[], d(2026, 6, 20));
    assert!(found.iter().all(|r| r.payee_id != Some(3)));
}

#[test]
fn hausse_de_prix_signalee() {
    let mut b = Builder::default();
    b.monthly(5, (2026, 1), 4, 8, -1099);
    let raised = b.monthly(5, (2026, 5), 2, 8, -1199);
    anchor(&mut b, d(2026, 6, 30));
    let history = b.build();
    let found = detect(&history, &[], d(2026, 6, 30));
    let r = found
        .iter()
        .find(|r| r.payee_id == Some(5))
        .expect("récurrence");
    assert_eq!(r.amount, AmountProfile::Fixed { cents: 1199 });
    assert_eq!(
        r.price_change,
        Some(PriceChange {
            op_id: raised[0],
            date: d(2026, 5, 8),
            before: 1099,
            after: 1199
        })
    );
    let veille = analyse(&history, &[], d(2026, 6, 30), &[]);
    assert!(veille.signals.iter().any(
        |s| matches!(&s.kind, SignalKind::PriceChange { change, .. } if change.after == 1199)
    ));
}

#[test]
fn achat_ponctuel_chez_le_meme_tiers_ne_casse_pas_la_serie() {
    let mut b = Builder::default();
    b.monthly(4, (2026, 1), 6, 3, -3490);
    // Un achat au même montant au milieu d'un mois.
    b.add(COURANT, d(2026, 3, 18), -3490, Some(4), Some(ABONNEMENTS));
    anchor(&mut b, d(2026, 6, 30));
    let found = detect(&b.build(), &[], d(2026, 6, 30));
    let r = found
        .iter()
        .find(|r| r.payee_id == Some(4))
        .expect("récurrence");
    assert_eq!(r.occurrences(), 6);
    assert!(r.regularity >= 0.99);
}

#[test]
fn deux_abonnements_chez_le_meme_tiers() {
    let mut b = Builder::default();
    b.monthly(6, (2026, 1), 5, 10, -1999); // forfait mobile
    b.monthly(6, (2026, 1), 5, 12, -3999); // box
    anchor(&mut b, d(2026, 5, 31));
    let found = detect(&b.build(), &[], d(2026, 5, 31));
    let mut amounts: Vec<i64> = found
        .iter()
        .filter(|r| r.payee_id == Some(6))
        .map(|r| r.typical())
        .collect();
    amounts.sort_unstable();
    assert_eq!(amounts, vec![1999, 3999]);
}

#[test]
fn abonnement_resilie_arrete_et_signale() {
    let mut b = Builder::default();
    b.monthly(8, (2026, 1), 4, 20, -899); // janvier à avril
    // Le compte continue d'être utilisé jusqu'à fin juin.
    anchor(&mut b, d(2026, 6, 10));
    let history = b.build();
    let found = detect(&history, &[], d(2026, 6, 10));
    let r = found
        .iter()
        .find(|r| r.payee_id == Some(8))
        .expect("récurrence");
    assert!(!r.active);
    assert_eq!(r.next, d(2026, 5, 20));
    let veille = analyse(&history, &[], d(2026, 6, 10), &[]);
    assert!(veille.signals.iter().any(
        |s| matches!(&s.kind, SignalKind::Stopped { expected, .. } if *expected == d(2026, 5, 20))
    ));
}

#[test]
fn releve_pas_encore_importe_ne_fait_pas_croire_a_un_arret() {
    let mut b = Builder::default();
    b.monthly(8, (2026, 1), 6, 20, -899);
    anchor(&mut b, d(2026, 6, 30));
    // Trois mois plus tard, sans nouvel import : on raisonne au 30 juin.
    let found = detect(&b.build(), &[], d(2026, 9, 30));
    assert!(found.iter().find(|r| r.payee_id == Some(8)).unwrap().active);
}

#[test]
fn courses_irregulieres_ne_sont_pas_une_recurrence() {
    let mut b = Builder::default();
    let gaps = [3, 9, 4, 12, 2, 8, 5, 11, 3, 10, 6];
    let mut date = d(2026, 1, 2);
    for (i, g) in gaps.iter().enumerate() {
        b.add(
            COURANT,
            date,
            -4000 - (i as i64 % 3) * 700,
            Some(9),
            Some(COURSES),
        );
        date = date + chrono::Days::new(*g);
    }
    let found = detect(&b.build(), &[], d(2026, 4, 1));
    assert!(found.iter().all(|r| r.payee_id != Some(9)));
}

#[test]
fn deux_occurrences_ne_suffisent_pas() {
    let mut b = Builder::default();
    b.monthly(2, (2026, 1), 2, 1, -5000);
    anchor(&mut b, d(2026, 2, 28));
    assert!(
        detect(&b.build(), &[], d(2026, 2, 28))
            .iter()
            .all(|r| r.payee_id != Some(2))
    );
}

#[test]
fn reconnue_par_le_libelle_sans_tiers() {
    let mut b = Builder::default();
    for (m, ref_) in [(1, "4471"), (2, "5512"), (3, "6034"), (4, "7290")] {
        b.label(
            d(2026, m, 15),
            -1349,
            &format!("PRLV SEPA STREAMFLIX {ref_}"),
        );
    }
    anchor(&mut b, d(2026, 4, 30));
    let found = detect(&b.build(), &[], d(2026, 4, 30));
    let r = found
        .iter()
        .find(|r| r.payee_id.is_none())
        .expect("récurrence par libellé");
    assert_eq!(r.label.as_deref(), Some("STREAMFLIX"));
}

#[test]
fn deja_suivie_par_une_echeance() {
    let mut b = Builder::default();
    b.monthly(5, (2026, 1), 4, 8, -1099);
    anchor(&mut b, d(2026, 4, 30));
    let schedules = [KnownSchedule {
        account_id: COURANT,
        payee_id: Some(5),
        cents: -1099,
    }];
    let found = detect(&b.build(), &schedules, d(2026, 4, 30));
    assert!(
        found
            .iter()
            .find(|r| r.payee_id == Some(5))
            .unwrap()
            .tracked
    );
}

#[test]
fn salaire_est_une_recurrence_de_rentree_pas_un_abonnement() {
    let mut b = Builder::default();
    for m in 1..=5 {
        b.add(COURANT, d(2026, m, 28), 253_140, Some(1), Some(40));
    }
    let history = b.build();
    let veille = analyse(&history, &[], d(2026, 5, 31), &[]);
    assert!(
        veille
            .recurrences
            .iter()
            .any(|r| r.income && r.payee_id == Some(1))
    );
    assert!(veille.subscriptions().all(|r| r.payee_id != Some(1)));
}

#[test]
fn ecarter_un_abonnement() {
    let mut b = Builder::default();
    b.monthly(5, (2026, 1), 4, 8, -1099);
    anchor(&mut b, d(2026, 4, 30));
    let history = b.build();
    let key = detect(&history, &[], d(2026, 4, 30))[0].key.clone();
    let veille = analyse(&history, &[], d(2026, 4, 30), std::slice::from_ref(&key));
    assert!(veille.subscriptions().all(|r| r.key != key));
}

#[test]
fn montant_inhabituel_d_un_abonnement_fixe() {
    let mut b = Builder::default();
    let ids = [(1, 2000), (2, 2000), (3, 4500), (4, 2000), (5, 2000)]
        .map(|(m, c)| b.add(COURANT, d(2026, m, 10), -c, Some(11), Some(ABONNEMENTS)));
    anchor(&mut b, d(2026, 5, 31));
    let history = b.build();
    let found = detect(&history, &[], d(2026, 5, 31));
    let r = found.iter().find(|r| r.payee_id == Some(11)).unwrap();
    assert_eq!(r.amount, AmountProfile::Fixed { cents: 2000 });
    assert_eq!(r.outliers, vec![ids[2]]);
    let since = [(COURANT, d(2026, 1, 1))].into_iter().collect();
    let unusual = unusual_ops(&history, &found, &since);
    assert!(unusual.iter().any(|u| u.op_id == ids[2]
        && matches!(u.reason, UnusualReason::FixedRecurrence { .. })
        && u.typical == 2000));
}

#[test]
fn montant_inhabituel_chez_un_tiers_frequent() {
    let mut b = Builder::default();
    let mut date = d(2026, 1, 3);
    for c in [4800, 5200, 5000, 4600, 5500, 4900, 5100, 5300] {
        b.add(COURANT, date, -c, Some(12), Some(COURSES));
        date = date + chrono::Days::new(9);
    }
    let big = b.add(COURANT, d(2026, 4, 2), -15_000, Some(12), Some(COURSES));
    // Un écart modeste (+20 %) ne doit pas alerter.
    let normal = b.add(COURANT, d(2026, 4, 5), -6000, Some(12), Some(COURSES));
    let history = b.build();
    let since = [(COURANT, d(2026, 3, 15))].into_iter().collect();
    let unusual = unusual_ops(&history, &[], &since);
    assert!(unusual.iter().any(|u| u.op_id == big));
    assert!(unusual.iter().all(|u| u.op_id != normal));
}

#[test]
fn total_de_categorie_methode_petits_echantillons() {
    let mut b = Builder::default();
    for (m, c) in [(1, 9500), (2, 11_000), (3, 10_200), (4, 8800), (5, 10_500)] {
        b.add(COURANT, d(2026, m, 12), -c, Some(20), Some(RESTAURANTS));
    }
    b.add(
        COURANT,
        d(2026, 6, 12),
        -26_000,
        Some(20),
        Some(RESTAURANTS),
    );
    b.add(COURANT, d(2026, 6, 30), -100, Some(999), None);
    let spikes = category_spikes(&b.build(), d(2026, 6, 30));
    let s = spikes
        .iter()
        .find(|s| s.category_id == RESTAURANTS)
        .expect("alerte");
    assert_eq!(s.method, SpikeMethod::SmallSample);
    assert_eq!(s.months_compared, 5);
    assert_eq!(s.total, 26_000);
    assert_eq!(s.to_day, None);
}

#[test]
fn total_de_categorie_z_score_avec_assez_de_recul() {
    let mut b = Builder::default();
    let totals: [i64; 9] = [
        9500, 11_000, 10_200, 8800, 10_500, 9900, 10_800, 9700, 10_100,
    ];
    for (i, c) in totals.iter().enumerate() {
        b.add(
            COURANT,
            d(2025, i as u32 + 1, 12),
            -c,
            Some(20),
            Some(RESTAURANTS),
        );
    }
    b.add(
        COURANT,
        d(2025, 10, 12),
        -19_000,
        Some(20),
        Some(RESTAURANTS),
    );
    b.add(COURANT, d(2025, 10, 31), -100, Some(999), None);
    let spikes = category_spikes(&b.build(), d(2025, 10, 31));
    let s = spikes
        .iter()
        .find(|s| s.category_id == RESTAURANTS)
        .expect("alerte");
    assert!(matches!(s.method, SpikeMethod::RobustZ { z } if z > 3.5));
}

#[test]
fn total_de_categorie_en_cours_de_mois_compare_au_meme_jour() {
    let mut b = Builder::default();
    // Chaque mois : 30 € le 5, 70 € le 25.
    for m in 1..=5 {
        b.add(COURANT, d(2026, m, 5), -3000, Some(20), Some(RESTAURANTS));
        b.add(COURANT, d(2026, m, 25), -7000, Some(20), Some(RESTAURANTS));
    }
    // Au 10 juin : déjà 90 €, contre 30 € d'habitude à cette date.
    b.add(COURANT, d(2026, 6, 8), -9000, Some(20), Some(RESTAURANTS));
    let spikes = category_spikes(&b.build(), d(2026, 6, 10));
    let s = spikes
        .iter()
        .find(|s| s.category_id == RESTAURANTS)
        .expect("alerte");
    assert_eq!(s.to_day, Some(10));
    assert_eq!(s.median, 3000);
}

#[test]
fn pas_d_alerte_de_categorie_sans_assez_de_recul() {
    let mut b = Builder::default();
    for (m, c) in [(1, 9500), (2, 11_000), (3, 10_200)] {
        b.add(COURANT, d(2026, m, 12), -c, Some(20), Some(RESTAURANTS));
    }
    b.add(
        COURANT,
        d(2026, 4, 12),
        -40_000,
        Some(20),
        Some(RESTAURANTS),
    );
    assert!(category_spikes(&b.build(), d(2026, 4, 30)).is_empty());
}
