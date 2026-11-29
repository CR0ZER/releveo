//! Lecture des fichiers QIF fictifs de `tests/fixtures`.

use chrono::NaiveDate;
use releveo_core::Money;
use releveo_core::model::{AccountKind, Payment, StatementSource};
use releveo_import::parse_qif;

fn d(m: u32, j: u32) -> NaiveDate {
    NaiveDate::from_ymd_opt(2026, m, j).unwrap()
}

#[test]
fn export_money_plusieurs_comptes() {
    let st = parse_qif(include_bytes!("fixtures/money.qif")).unwrap();
    assert_eq!(st.len(), 2, "un relevé par compte");

    let courant = &st[0];
    assert_eq!(courant.account_name.as_deref(), Some("Compte chèques"));
    assert_eq!(courant.account_ref, "qif:compte chèques");
    assert_eq!(courant.kind, Some(AccountKind::Bank));
    assert_eq!(courant.source, StatementSource::Qif);
    assert_eq!(
        (courant.start, courant.end),
        (Some(d(10, 3)), Some(d(10, 28)))
    );

    let labels: Vec<_> = courant.lines.iter().map(|l| l.label.as_str()).collect();
    assert_eq!(
        labels,
        [
            "Supermarché du Centre",
            "Garage Martin",
            "Virement épargne",
            "Hypermarché",
            "Employeur SA",
        ],
        "solde d'ouverture écarté, accents en Windows-1252"
    );
    let courses = &courant.lines[0];
    assert_eq!(courses.amount, Money::from_cents(-4590));
    assert_eq!(courses.memo.as_deref(), Some("Courses de la semaine"));
    assert_eq!(courses.category.as_deref(), Some("Alimentation:Courses"));

    let garage = &courant.lines[1];
    assert_eq!(garage.number.as_deref(), Some("1042"));
    assert_eq!(garage.payment, Payment::Check);

    assert_eq!(
        courant.lines[2].category, None,
        "un virement n'est pas une catégorie"
    );
    assert_eq!(
        courant.lines[3].amount,
        Money::from_cents(-8000),
        "ventilation : total"
    );
    assert_eq!(
        courant.lines[4].amount,
        Money::from_cents(210_050),
        "milliers séparés"
    );
    assert!(courant.lines.iter().all(|l| l.bank_ref.is_some()));

    let livret = &st[1];
    assert_eq!(livret.account_name.as_deref(), Some("Livret A"));
    assert_eq!(livret.lines.len(), 1, "Opening Balance écarté");
    assert_eq!(livret.lines[0].amount, Money::from_cents(20_000));
}

#[test]
fn export_bancaire_a_l_americaine() {
    let st = parse_qif(include_bytes!("fixtures/banque.qif")).unwrap();
    let [s] = &st[..] else {
        panic!("un seul relevé attendu");
    };
    assert_eq!(s.account_name, None);
    assert_eq!(s.account_ref, "qif:");
    let dates: Vec<_> = s.lines.iter().map(|l| l.date).collect();
    assert_eq!(dates, [d(11, 3), d(11, 3), d(11, 14)], "mois/jour'année");
    assert_eq!(s.lines[2].amount, Money::from_cents(150_000));
    assert_eq!(s.lines[2].full_label(), "VIR SALAIRE REF 2026-11");
    assert_ne!(
        s.lines[0].bank_ref, s.lines[1].bank_ref,
        "deux achats identiques le même jour restent distincts"
    );
}
