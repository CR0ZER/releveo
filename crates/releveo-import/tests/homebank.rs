//! Import complet du fichier HomeBank fictif `tests/fixtures/exemple.xhb`.

use std::collections::BTreeMap;

use chrono::NaiveDate;
use releveo_core::model::YearMonth;
use releveo_db::{Database, MonthStateDto};
use releveo_import::{AnomalyKind, ImportError, import_homebank};

const FIXTURE: &str = include_str!("fixtures/exemple.xhb");

fn today() -> NaiveDate {
    NaiveDate::from_ymd_opt(2026, 11, 30).unwrap()
}

fn imported() -> (Database, releveo_import::ImportReport) {
    let mut db = Database::open_in_memory().unwrap();
    let report = import_homebank(&mut db, FIXTURE, today()).unwrap();
    (db, report)
}

#[test]
fn importe_tous_les_elements() {
    let (_, report) = imported();
    assert_eq!(report.file_version, "1.6000000000000001");
    let s = &report.stats;
    assert_eq!(s.accounts, 4);
    assert_eq!(
        s.transactions, 15,
        "le rappel et l'annulée sont importés aussi"
    );
    assert_eq!(s.categories, 5);
    assert_eq!(s.payees, 2);
    assert_eq!(s.tags, 1);
    assert_eq!(s.templates, 1);
    assert_eq!(s.rules, 2);
    assert_eq!(s.first_date.as_deref(), Some("2026-09-30"));
    assert_eq!(s.last_date.as_deref(), Some("2026-11-29"));
}

#[test]
fn soldes_identiques_au_centime() {
    let (_, report) = imported();
    let by_name: BTreeMap<&str, _> = report
        .accounts
        .iter()
        .map(|a| (a.name.as_str(), a))
        .collect();

    let courant = by_name["Compte courant"];
    // Octobre entièrement rapproché : 1 000 + 2 450 − 87,35 − 780 − 200 − 100
    assert_eq!(courant.balance_reconciled, 228_265);
    // + novembre pointé (− 45,99, montant « bruité » arrondi au centime)
    assert_eq!(courant.balance_cleared, 223_666);
    // + le reste (rappel et annulée exclus)
    assert_eq!(courant.balance_future, 212_166);
    assert_eq!(courant.balance_today, 212_166);
    assert_eq!(courant.overdraft_limit, Some(-50_000));
    assert_eq!(courant.last_reconciled_on.as_deref(), Some("2026-10-28"));
    assert_eq!(courant.kind, "bank");

    let livret = by_name["Livret"];
    assert_eq!(livret.kind, "savings");
    assert_eq!(livret.balance_future, 520_000);

    assert_eq!(by_name["Compte en dollars"].currency, "USD");
    assert_eq!(by_name["Compte en dollars"].balance_future, 8_000);

    let ancien = by_name["Ancien compte"];
    assert!(ancien.closed);
    assert_eq!(ancien.balance_future, 0);
}

#[test]
fn chaque_ecart_est_signale() {
    let (_, report) = imported();
    let mut kinds: BTreeMap<AnomalyKind, usize> = BTreeMap::new();
    for a in &report.anomalies {
        *kinds.entry(a.kind).or_default() += 1;
    }
    assert_eq!(
        kinds,
        BTreeMap::from([
            (AnomalyKind::UnknownCode, 1),      // statut 9
            (AnomalyKind::MissingReference, 1), // catégorie 99
            (AnomalyKind::UnbalancedSplit, 1),  // −60 ventilés pour −70
            (AnomalyKind::UnpairedTransfer, 1), // kxfer 2 sans contrepartie
            (AnomalyKind::Ignored, 1),          // <group>
        ])
    );
}

#[test]
fn mois_virements_et_ventilations() {
    let (db, report) = imported();
    let courant = report
        .accounts
        .iter()
        .find(|a| a.name == "Compte courant")
        .unwrap()
        .id;

    let months = db.months(Some(courant)).unwrap();
    assert_eq!(
        months
            .iter()
            .map(|m| (m.month.as_str(), m.state))
            .collect::<Vec<_>>(),
        [
            ("2026-10", MonthStateDto::Reconciled),
            ("2026-11", MonthStateDto::InProgress)
        ]
    );
    // Octobre : le virement vers le livret n'est pas une dépense.
    assert_eq!(months[0].income, 245_000);
    assert_eq!(months[0].expense, 8_735 + 78_000 + 10_000);

    let nov = db
        .month_detail(YearMonth::new(2026, 11).unwrap(), Some(courant))
        .unwrap();
    let split = nov
        .transactions
        .iter()
        .find(|t| t.split_count == 2)
        .unwrap();
    assert_eq!(split.amount, -7_000);
    let tagged = nov
        .transactions
        .iter()
        .find(|t| t.amount == -4_599)
        .unwrap();
    assert_eq!(tagged.payee.as_deref(), Some("Supermarché"));
    assert_eq!(tagged.category.as_deref(), Some("Alimentation:Courses"));
    assert_eq!(tagged.status, "cleared");

    let oct = db
        .month_detail(YearMonth::new(2026, 10).unwrap(), Some(courant))
        .unwrap();
    let transfer = oct
        .transactions
        .iter()
        .find(|t| t.amount == -20_000)
        .unwrap();
    assert!(transfer.is_transfer);
    assert_eq!(transfer.payment, "internal_transfer");
}

#[test]
fn refuse_un_portefeuille_deja_rempli() {
    let (mut db, _) = imported();
    let err = import_homebank(&mut db, FIXTURE, today()).unwrap_err();
    assert!(matches!(err, ImportError::NotEmpty));
}

#[test]
fn un_fichier_invalide_n_ecrit_rien() {
    let mut db = Database::open_in_memory().unwrap();
    assert!(import_homebank(&mut db, "<pas-homebank/>", today()).is_err());
    assert!(db.is_empty().unwrap());
}
