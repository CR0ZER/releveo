//! Exports : l'aller-retour XHB redonne les mêmes soldes, au centime ; le QIF
//! et le CSV se relisent.

use std::collections::HashMap;

use chrono::NaiveDate;
use releveo_db::Database;
use releveo_import::export::{budget_year, to_csv, to_qif, to_xhb};
use releveo_import::report::AnomalyKind;
use releveo_import::{import_homebank, parse_qif};

fn today() -> NaiveDate {
    NaiveDate::from_ymd_opt(2026, 11, 30).unwrap()
}

fn wallet() -> Database {
    wallet_and_report().0
}

fn wallet_and_report() -> (Database, releveo_import::ImportReport) {
    let mut db = Database::open_in_memory().unwrap();
    let report = import_homebank(&mut db, include_str!("fixtures/exemple.xhb"), today()).unwrap();
    (db, report)
}

/// Les 4 soldes de chaque compte, par nom.
fn balances(db: &Database) -> HashMap<String, (i64, i64, i64, i64)> {
    db.accounts(today())
        .unwrap()
        .into_iter()
        .map(|a| {
            (
                a.name,
                (
                    a.balance_reconciled,
                    a.balance_cleared,
                    a.balance_today,
                    a.balance_future,
                ),
            )
        })
        .collect()
}

#[test]
fn aller_retour_xhb_au_centime() {
    let (first, original) = wallet_and_report();
    let snapshot = first.snapshot().unwrap();
    let xhb = to_xhb(&snapshot, budget_year(&snapshot, today()));

    let mut second = Database::open_in_memory().unwrap();
    let report = import_homebank(&mut second, &xhb, today()).unwrap();
    // Aucune remarque nouvelle : seules reviennent celles du fichier d'origine
    // (sa ventilation déséquilibrée, son virement sans contrepartie).
    for a in &report.anomalies {
        assert!(
            matches!(
                a.kind,
                AnomalyKind::UnbalancedSplit | AnomalyKind::UnpairedTransfer
            ) && original.anomalies.iter().any(|o| o.kind == a.kind),
            "{a:?}"
        );
    }

    assert_eq!(
        balances(&first),
        balances(&second),
        "mêmes soldes au centime"
    );
    let (a, b) = (first.stats().unwrap(), second.stats().unwrap());
    assert_eq!(
        (
            a.accounts,
            a.transactions,
            a.categories,
            a.payees,
            a.tags,
            a.rules,
            a.templates
        ),
        (
            b.accounts,
            b.transactions,
            b.categories,
            b.payees,
            b.tags,
            b.rules,
            b.templates
        )
    );

    // Détail : virements reliés, ventilations, budget, catégories et tiers.
    let again = second.snapshot().unwrap();
    let transfers = |s: &releveo_db::WalletSnapshot| {
        s.transactions
            .iter()
            .filter(|t| t.transfer_id.is_some())
            .count()
    };
    assert_eq!(transfers(&snapshot), transfers(&again));
    let splits = |s: &releveo_db::WalletSnapshot| -> Vec<usize> {
        s.transactions.iter().map(|t| t.splits.len()).collect()
    };
    assert_eq!(splits(&snapshot), splits(&again));
    let budget = |db: &Database| {
        let v = db.budget_view(2026, Some(1), today()).unwrap();
        v.lines
            .iter()
            .map(|l| (l.name.clone(), l.budget))
            .collect::<Vec<_>>()
    };
    assert_eq!(budget(&first), budget(&second));
    let labels = |s: &releveo_db::WalletSnapshot| -> Vec<(Option<String>, Option<String>)> {
        s.transactions
            .iter()
            .map(|t| {
                (
                    s.category_path(t.category_id),
                    s.payee_name(t.payee_id).map(str::to_owned),
                )
            })
            .collect()
    };
    assert_eq!(labels(&snapshot), labels(&again));
}

#[test]
fn le_qif_se_relit() {
    let db = wallet();
    let snapshot = db.snapshot().unwrap();
    let qif = to_qif(&snapshot);
    let statements = parse_qif(qif.as_bytes()).unwrap();

    let balances = balances(&db);
    for st in &statements {
        let name = st.account_name.clone().unwrap();
        let account = snapshot.accounts.iter().find(|a| a.name == name).unwrap();
        let total: i64 = st.lines.iter().map(|l| l.amount.cents()).sum();
        assert_eq!(
            account.initial_balance.cents() + total,
            balances[&name].3,
            "{name} : solde de départ et opérations"
        );
    }
    let courant = statements
        .iter()
        .find(|s| s.account_name.as_deref() == Some("Compte courant"))
        .unwrap();
    let courses = courant
        .lines
        .iter()
        .find(|l| l.label == "Supermarché" && l.amount.cents() == -8735)
        .unwrap();
    assert_eq!(courses.category.as_deref(), Some("Alimentation:Courses"));
}

#[test]
fn csv_pour_excel() {
    let db = wallet();
    let snapshot = db.snapshot().unwrap();
    let csv = to_csv(&snapshot, None);
    assert!(csv.starts_with("\u{feff}Date;Compte;Tiers;Catégorie;"));
    let lines: Vec<&str> = csv.trim_end().split("\r\n").collect();
    let splits: usize = snapshot
        .transactions
        .iter()
        .map(|t| t.splits.len().saturating_sub(1))
        .sum();
    assert_eq!(
        lines.len() - 1,
        snapshot.transactions.len() + splits,
        "une ligne par ventilation"
    );
    assert!(
        lines
            .iter()
            .any(|l| l.contains("Supermarché;Alimentation / Courses;Courses;-87,35;Rapprochée")),
        "{csv}"
    );
    assert!(lines.iter().any(|l| l.contains("Virement vers Livret")));

    // Une seule opération.
    let id = snapshot.transactions[0].id;
    let only = to_csv(&snapshot, Some(&[id].into_iter().collect()));
    assert_eq!(only.trim_end().split("\r\n").count(), 2);
}
