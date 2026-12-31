//! Reprise d'un historique Microsoft Money, un fichier QIF par compte, dans
//! un portefeuille vide. Fichiers fictifs, au format d'un vrai export.

use chrono::NaiveDate;
use releveo_core::Money;
use releveo_core::bank::BankStatement;
use releveo_core::model::{AccountKind, Id, Status};
use releveo_db::{AccountEdit, Database, ImportOutcome, ImportPlan};
use releveo_import::parse_qif;

const LIVRET: &[u8] = include_bytes!("fixtures/money-livret.qif");
const COURANT: &[u8] = include_bytes!("fixtures/money-courant.qif");

fn today() -> NaiveDate {
    NaiveDate::from_ymd_opt(2026, 12, 31).unwrap()
}

fn read(bytes: &[u8]) -> BankStatement {
    let mut st = parse_qif(bytes).unwrap();
    assert_eq!(st.len(), 1);
    st.remove(0)
}

fn account(db: &mut Database, name: &str) -> Id {
    db.write(|w| {
        w.create_account(&AccountEdit {
            name: name.into(),
            kind: AccountKind::Bank,
            group_name: None,
            institution: None,
            number: None,
            initial_balance: Money::ZERO,
            overdraft_limit: None,
            exclude_reports: false,
            notes: None,
        })
    })
    .unwrap()
}

fn import(db: &mut Database, st: &BankStatement, account_id: Id, create: bool) -> ImportOutcome {
    let plan = ImportPlan {
        account_id,
        remember: true,
        create_missing: create,
        ..ImportPlan::default()
    };
    db.write(|w| w.import_bank_statement(st, &plan)).unwrap()
}

fn balance(db: &Database, id: Id) -> i64 {
    let accounts = db.accounts(today()).unwrap();
    accounts.iter().find(|a| a.id == id).unwrap().balance_today
}

#[test]
fn lire_un_compte_sans_bloc_account() {
    let st = read(LIVRET);
    assert_eq!(st.account_name.as_deref(), Some("Livret Bleu"));
    assert_eq!(st.account_ref, "qif:livret bleu");
    assert_eq!(
        st.software.as_ref().unwrap().opening,
        Some(Money::from_cents(15_000))
    );
    assert_eq!(
        st.lines.len(),
        5,
        "le solde initial n'est pas une opération"
    );
    assert_eq!(
        st.lines[0].date,
        NaiveDate::from_ymd_opt(1999, 8, 28).unwrap()
    );
    assert_eq!(st.lines[0].extra.status, Some(Status::Reconciled));
    assert_eq!(
        st.lines[0].extra.transfer.as_deref(),
        Some("Compte Principal")
    );
    assert_eq!(st.lines[2].amount, Money::from_cents(100_000));
    assert_eq!(
        st.lines[2].category.as_deref(),
        Some("Autres revenus:Cadeaux reçus")
    );
    assert_eq!(st.lines[4].extra.status, None);
}

#[test]
fn un_releve_de_banque_n_est_pas_un_logiciel() {
    let st = parse_qif(include_bytes!("fixtures/banque.qif")).unwrap();
    assert!(st[0].software.is_none());
}

#[test]
fn reprendre_deux_comptes_l_un_apres_l_autre() {
    let mut db = Database::open_in_memory().unwrap();
    let livret_st = read(LIVRET);
    let courant_st = read(COURANT);

    let livret = account(&mut db, "Livret Bleu");
    let p = db.bank_import_preview(&livret_st, None).unwrap();
    assert_eq!(p.account_id, Some(livret), "proposé d'après son nom");
    assert!(p.software);
    assert_eq!(p.opening_balance, Some(15_000));
    assert_eq!(
        p.new_categories,
        [
            "Revenus d'investissement:Intérêts",
            "Autres revenus:Cadeaux reçus"
        ]
    );
    assert_eq!(p.new_payees, ["Camille", "Banque du Lac", "Tante Jeanne"]);

    let out = import(&mut db, &livret_st, livret, true);
    assert_eq!((out.created, out.transfers), (5, 0));
    assert_eq!(out.to_check, 1, "les autres étaient rapprochées dans Money");
    let expected = 15_000 + 15_245 + 266 + 100_000 + 1_210 - 4_000;
    assert_eq!(balance(&db, livret), expected, "solde initial compris");

    let cats = db.category_options().unwrap();
    let interets = cats
        .iter()
        .find(|c| c.full_name == "Revenus d'investissement:Intérêts")
        .unwrap();
    assert_eq!(interets.kind, "income");
    let snap = db.snapshot().unwrap();
    let gift = snap
        .transactions
        .iter()
        .find(|t| t.amount == Money::from_cents(100_000))
        .unwrap();
    assert_eq!(gift.memo.as_deref(), Some("cadeau de Noël"));
    assert!(gift.payee_id.is_some() && gift.category_id.is_some());
    assert_eq!(gift.status, Status::Reconciled);
    let lost = snap
        .transactions
        .iter()
        .find(|t| t.amount == Money::from_cents(-4_000))
        .unwrap();
    assert_eq!(lost.memo.as_deref(), Some("Virement : Ancien compte"));

    // Le deuxième fichier n'est pas pris pour le premier compte.
    assert_eq!(
        db.bank_import_preview(&courant_st, None)
            .unwrap()
            .account_id,
        None
    );
    let courant = account(&mut db, "Compte joint");
    let out = import(&mut db, &courant_st, courant, true);
    assert_eq!((out.created, out.transfers), (3, 1), "virement relié");
    assert_eq!(balance(&db, livret), expected, "rien en double");
    assert_eq!(balance(&db, courant), -15_245 - 8_000 - 112_050);

    let snap = db.snapshot().unwrap();
    let split = snap
        .transactions
        .iter()
        .find(|t| t.amount == Money::from_cents(-8_000))
        .unwrap();
    assert_eq!(split.status, Status::Cleared);
    assert_eq!(split.splits.len(), 2);
    assert!(split.splits.iter().all(|s| s.category_id.is_some()));
    assert!(
        db.category_options()
            .unwrap()
            .iter()
            .any(|c| c.full_name == "Auto:Entretien - Pneus" && c.kind == "expense")
    );

    // Les mêmes fichiers une deuxième fois : rien ne bouge.
    for (st, id) in [(&livret_st, livret), (&courant_st, courant)] {
        assert_eq!(
            db.bank_import_preview(st, None).unwrap().account_id,
            Some(id)
        );
        let out = import(&mut db, st, id, true);
        assert_eq!((out.created, out.linked), (0, 0));
    }
    assert_eq!(balance(&db, livret), expected);
}

#[test]
fn les_comptes_deja_crees_recoivent_leur_moitie_de_virement() {
    let mut db = Database::open_in_memory().unwrap();
    let livret = account(&mut db, "Livret Bleu");
    let courant = account(&mut db, "Compte Principal");
    let courant_st = read(COURANT);
    let out = import(&mut db, &courant_st, courant, true);
    assert_eq!(out.transfers, 1);
    // La moitié créée sur le livret est reconnue, et son solde initial repris.
    let out = import(&mut db, &read(LIVRET), livret, true);
    assert_eq!((out.created, out.linked), (4, 1));
    assert_eq!(
        balance(&db, livret),
        15_000 + 15_245 + 266 + 100_000 + 1_210 - 4_000
    );
    let snap = db.snapshot().unwrap();
    assert!(
        snap.transactions
            .iter()
            .filter(|t| t.amount.cents().abs() == 15_245)
            .all(|t| t.status == Status::Reconciled)
    );
}

#[test]
fn sans_creer_ce_qui_manque() {
    let mut db = Database::open_in_memory().unwrap();
    let livret = account(&mut db, "Livret Bleu");
    let out = import(&mut db, &read(LIVRET), livret, false);
    assert_eq!(out.created, 5);
    assert!(db.category_options().unwrap().is_empty());
    assert!(db.payee_options().unwrap().is_empty());
    let snap = db.snapshot().unwrap();
    assert!(
        snap.transactions
            .iter()
            .any(|t| t.memo.as_deref() == Some("Tante Jeanne cadeau de Noël"))
    );
}

#[test]
fn categories_de_depart() {
    use releveo_import::default_categories::add_default_categories;
    let mut db = Database::open_in_memory().unwrap();
    let r = db.write(|w| add_default_categories(w, &[])).unwrap();
    assert!(r.skipped.is_empty(), "{:?}", r.skipped);
    let cats = db.category_options().unwrap();
    assert_eq!(cats.len(), 138);
    let kind = |name: &str| {
        let c = cats.iter().find(|c| c.full_name == name);
        c.map(|c| c.kind.clone())
    };
    assert_eq!(kind("Alimentation:Épicerie").as_deref(), Some("expense"));
    assert_eq!(
        kind("Traitements et salaires:Salaire net").as_deref(),
        Some("income")
    );
    // Une deuxième fois : rien en double.
    let r = db.write(|w| add_default_categories(w, &cats)).unwrap();
    assert_eq!(r.added, 0);
}
