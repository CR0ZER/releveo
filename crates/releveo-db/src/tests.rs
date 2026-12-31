use chrono::NaiveDate;
use releveo_core::Money;
use releveo_core::model::{
    AccountKind, CategoryKind, Id, Payment, StatementSource, Status, YearMonth,
};

use super::*;

fn d(m: u32, day: u32) -> NaiveDate {
    NaiveDate::from_ymd_opt(2026, m, day).unwrap()
}

fn ym(m: u32) -> YearMonth {
    YearMonth::new(2026, m).unwrap()
}

fn account(currency_id: Id, name: &str, initial: i64) -> NewAccount {
    NewAccount {
        name: name.into(),
        kind: AccountKind::Bank,
        group_name: None,
        institution: None,
        number: None,
        currency_id,
        initial_balance: Money::from_cents(initial),
        overdraft_limit: None,
        max_balance: None,
        closed: false,
        exclude_summary: false,
        exclude_budget: false,
        exclude_reports: false,
        last_reconciled_on: None,
        website: None,
        notes: None,
        position: 0,
        external_id: None,
    }
}

fn txn(account_id: Id, date: NaiveDate, cents: i64, status: Status) -> NewTransaction {
    NewTransaction {
        account_id,
        date,
        amount: Money::from_cents(cents),
        status,
        pending: false,
        payment: Payment::None,
        number: None,
        payee_id: None,
        category_id: None,
        memo: None,
        raw_label: None,
        flag: None,
        bank_ref: None,
        external_id: None,
        splits: Vec::new(),
        tag_ids: Vec::new(),
    }
}

fn category(name: &str, parent: Option<Id>, kind: CategoryKind) -> NewCategory {
    NewCategory {
        parent_id: parent,
        name: name.into(),
        kind,
        hidden: false,
        budget_forced: false,
        external_id: None,
    }
}

/// Portefeuille de test : un compte courant et un livret, un virement entre
/// les deux, une ventilation, un salaire, une opération annulée.
struct Fixture {
    db: Database,
    courant: Id,
    livret: Id,
    alimentation: Id,
}

fn fixture() -> Fixture {
    let mut db = Database::open_in_memory().unwrap();
    let ids = db
        .write(|w| {
            let eur = w.insert_currency(&NewCurrency {
                iso_code: "EUR".into(),
                name: "Euro".into(),
                symbol: "€".into(),
                rate: 1.0,
                frac_digits: 2,
                is_base: true,
                ..Default::default()
            })?;
            let courant = w.insert_account(&account(eur, "Courant", 100_000))?;
            let livret = w.insert_account(&account(eur, "Livret", 500_000))?;
            let alimentation =
                w.insert_category(&category("Alimentation", None, CategoryKind::Expense))?;
            let courses = w.insert_category(&category(
                "Courses",
                Some(alimentation),
                CategoryKind::Expense,
            ))?;
            let logement = w.insert_category(&category("Logement", None, CategoryKind::Expense))?;
            let salaire = w.insert_category(&category("Salaire", None, CategoryKind::Income))?;
            let payee = w.insert_payee(&NewPayee {
                name: "Supermarché".into(),
                ..Default::default()
            })?;

            // Octobre : courses rapprochées.
            let mut t = txn(courant, d(10, 10), -9_000, Status::Reconciled);
            t.category_id = Some(courses);
            w.insert_transaction(&t)?;

            // Novembre.
            let mut t = txn(courant, d(11, 1), 245_000, Status::Reconciled);
            t.category_id = Some(salaire);
            w.insert_transaction(&t)?;
            let mut t = txn(courant, d(11, 2), -78_000, Status::Cleared);
            t.category_id = Some(logement);
            w.insert_transaction(&t)?;
            let mut t = txn(courant, d(11, 4), -10_000, Status::None);
            t.payee_id = Some(payee);
            t.splits = vec![
                NewSplit {
                    category_id: Some(courses),
                    amount: Money::from_cents(-6_000),
                    memo: None,
                },
                NewSplit {
                    category_id: Some(logement),
                    amount: Money::from_cents(-4_000),
                    memo: Some("ampoules".into()),
                },
            ];
            w.insert_transaction(&t)?;
            w.insert_transaction(&txn(courant, d(11, 6), -999, Status::Void))?;
            let a = w.insert_transaction(&txn(courant, d(11, 20), -20_000, Status::None))?;
            let b = w.insert_transaction(&txn(livret, d(11, 20), 20_000, Status::None))?;
            w.link_transfer(a, b)?;
            w.upsert_statement(courant, ym(11), StatementSource::HomeBank, false, None)?;
            Ok((courant, livret, alimentation))
        })
        .unwrap();
    Fixture {
        db,
        courant: ids.0,
        livret: ids.1,
        alimentation: ids.2,
    }
}

#[test]
fn les_migrations_sont_valides() {
    assert!(MIGRATIONS.validate().is_ok());
}

#[test]
fn base_en_memoire_a_jour() {
    let db = Database::open_in_memory().unwrap();
    assert_eq!(db.schema_version().unwrap(), 4);
    assert!(db.created_at().unwrap().ends_with('Z'));
    assert!(db.is_empty().unwrap());
}

#[test]
fn cree_le_fichier_et_ses_dossiers_puis_le_rouvre() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("sous-dossier").join("releveo.db");

    let created_at = {
        let db = Database::open(&path).unwrap();
        assert_eq!(db.path(), Some(path.as_path()));
        db.created_at().unwrap()
    };
    assert!(path.exists());

    let db = Database::open(&path).unwrap();
    assert_eq!(db.schema_version().unwrap(), 4);
    assert_eq!(db.created_at().unwrap(), created_at);
}

#[test]
fn une_ecriture_qui_echoue_n_ecrit_rien() {
    let mut db = Database::open_in_memory().unwrap();
    let result: Result<()> = db.write(|w| {
        w.insert_tag("vacances", None)?;
        Err(DbError::Invalid("échec volontaire".into()))
    });
    assert!(result.is_err());
    assert_eq!(db.stats().unwrap().tags, 0);
}

#[test]
fn les_contraintes_refusent_les_valeurs_invalides() {
    let mut db = Database::open_in_memory().unwrap();
    let result = db.write(|w| {
        // Compte sans devise existante : clé étrangère violée.
        w.insert_account(&account(999, "Orphelin", 0))
    });
    assert!(result.is_err());
}

#[test]
fn soldes_des_comptes() {
    let f = fixture();
    let accounts = f.db.accounts(d(11, 15)).unwrap();
    let courant = accounts.iter().find(|a| a.id == f.courant).unwrap();
    // 100 000 − 9 000 + 245 000 − 78 000 − 10 000 (annulée exclue)
    assert_eq!(courant.balance_today, 248_000);
    // + virement du 20 novembre
    assert_eq!(courant.balance_future, 228_000);
    assert_eq!(courant.balance_reconciled, 100_000 - 9_000 + 245_000);
    assert_eq!(courant.balance_cleared, 100_000 - 9_000 + 245_000 - 78_000);
    assert_eq!(courant.currency, "EUR");

    let livret = accounts.iter().find(|a| a.id == f.livret).unwrap();
    assert_eq!(livret.balance_future, 520_000);
}

#[test]
fn mois_tous_comptes_et_par_compte() {
    let f = fixture();
    let all = f.db.months(None).unwrap();
    assert_eq!(
        all.iter().map(|m| m.month.as_str()).collect::<Vec<_>>(),
        ["2026-10", "2026-11"]
    );
    let nov = &all[1];
    // Le virement interne n'est ni une entrée ni une sortie.
    assert_eq!(nov.income, 245_000);
    assert_eq!(nov.expense, 88_000);
    assert_eq!(nov.net, 157_000);
    assert_eq!(nov.state, MonthStateDto::InProgress);
    assert_eq!(all[0].state, MonthStateDto::Reconciled);

    let livret = f.db.months(Some(f.livret)).unwrap();
    assert_eq!(livret.len(), 1);
    assert_eq!(livret[0].income, 0);
}

#[test]
fn detail_d_un_mois() {
    let f = fixture();
    let detail = f.db.month_detail(ym(11), Some(f.courant)).unwrap();
    let t = &detail.transactions;
    assert_eq!(t.len(), 5, "toutes les opérations, annulée comprise");
    // Du plus récent au plus ancien.
    assert_eq!(t[0].date, "2026-11-20");
    assert!(t[0].is_transfer);
    // Solde courant après chaque opération ; l'annulée ne le change pas.
    assert_eq!(t[0].running_balance, 228_000);
    assert_eq!(t[1].status, "void");
    assert_eq!(t[1].running_balance, 248_000);
    let split = t.iter().find(|x| x.split_count == 2).unwrap();
    assert_eq!(split.payee.as_deref(), Some("Supermarché"));
    assert_eq!(split.category, None);

    // Ventilation et virement n'ont pas à être catégorisés ; l'opération
    // annulée non plus.
    assert_eq!(detail.to_categorize, 0);
    // La ventilation et le virement ; pas l'opération annulée.
    assert_eq!(detail.to_check, 2);

    // Dépenses par catégorie principale, ventilation comprise.
    let alim = detail
        .categories
        .iter()
        .find(|c| c.category_id == Some(f.alimentation))
        .unwrap();
    assert_eq!(alim.name.as_deref(), Some("Alimentation"));
    assert_eq!(alim.spent, 6_000);
    // Octobre : 9 000 sur 12 mois de référence.
    assert_eq!(alim.average, 750);
    assert_eq!(detail.categories[0].name.as_deref(), Some("Logement"));
    assert_eq!(detail.categories[0].spent, 82_000);
}

fn nov_rows(f: &Fixture) -> Vec<TransactionRow> {
    f.db.month_detail(ym(11), Some(f.courant))
        .unwrap()
        .transactions
}

#[test]
fn pointer_et_categoriser() {
    let mut f = fixture();
    let rows = nov_rows(&f);
    let split = rows.iter().find(|t| t.split_count == 2).unwrap().id;
    let transfer = rows.iter().find(|t| t.is_transfer).unwrap().id;

    f.db.write(|w| w.set_status(&[split, transfer], Status::Cleared))
        .unwrap();
    let rows = nov_rows(&f);
    assert!(
        rows.iter()
            .filter(|t| t.id == split || t.id == transfer)
            .all(|t| t.status == "cleared")
    );

    // Une ventilation ne prend pas de catégorie globale.
    assert!(
        f.db.write(|w| w.set_category(split, Some(f.alimentation)))
            .is_err()
    );
    f.db.write(|w| w.set_category(transfer, Some(f.alimentation)))
        .unwrap();
    let row = nov_rows(&f).into_iter().find(|t| t.id == transfer).unwrap();
    assert_eq!(row.category.as_deref(), Some("Alimentation"));
}

#[test]
fn rapprocher_une_selection() {
    let mut f = fixture();
    let rows = nov_rows(&f);
    let ids: Vec<Id> = rows
        .iter()
        .filter(|t| t.status != "void")
        .map(|t| t.id)
        .collect();
    let void = rows.iter().find(|t| t.status == "void").unwrap().id;

    // Le salaire est déjà rapproché : 3 opérations changent (loyer, ventilation, virement).
    let mut with_void = ids.clone();
    with_void.push(void);
    let n =
        f.db.write(|w| w.reconcile_transactions(&with_void))
            .unwrap();
    assert_eq!(n, 3, "l'opération annulée est ignorée");
    assert!(
        nov_rows(&f)
            .iter()
            .filter(|t| t.status != "void")
            .all(|t| t.status == "reconciled")
    );

    let months = f.db.months(Some(f.courant)).unwrap();
    assert_eq!(months.last().unwrap().state, MonthStateDto::Reconciled);
    let accounts = f.db.accounts(d(11, 30)).unwrap();
    let courant = accounts.iter().find(|a| a.id == f.courant).unwrap();
    assert_eq!(courant.balance_reconciled, courant.balance_future);
    assert_eq!(courant.last_reconciled_on.as_deref(), Some("2026-11-20"));
}

#[test]
fn ajouter_une_operation_rouvre_le_mois() {
    let mut f = fixture();
    let ids: Vec<Id> = nov_rows(&f).iter().map(|t| t.id).collect();
    f.db.write(|w| w.reconcile_transactions(&ids)).unwrap();
    assert_eq!(
        f.db.months(Some(f.courant)).unwrap().last().unwrap().state,
        MonthStateDto::Reconciled
    );

    f.db.write(|w| w.create_transaction(&edit(f.courant, 30, -599, Some("Test"))))
        .unwrap();
    assert_eq!(
        f.db.months(Some(f.courant)).unwrap().last().unwrap().state,
        MonthStateDto::InProgress,
        "une opération non rapprochée rouvre le mois"
    );
}

#[test]
fn supprimer_plusieurs_operations() {
    let mut f = fixture();
    let before = f.db.stats().unwrap().transactions;
    let a =
        f.db.write(|w| w.create_transaction(&edit(f.courant, 26, -100, None)))
            .unwrap();
    let b =
        f.db.write(|w| w.create_transaction(&edit(f.courant, 27, -200, None)))
            .unwrap();
    let transfer = nov_rows(&f).into_iter().find(|t| t.is_transfer).unwrap().id;
    let n =
        f.db.write(|w| w.delete_transactions(&[a, b, transfer]))
            .unwrap();
    assert_eq!(n, 3);
    // Les deux ajoutées, et les deux moitiés du virement.
    assert_eq!(f.db.stats().unwrap().transactions, before - 2);

    // Une opération rapprochée bloque toute la suppression.
    let salary = nov_rows(&f)
        .into_iter()
        .find(|t| t.status == "reconciled")
        .unwrap()
        .id;
    let c =
        f.db.write(|w| w.create_transaction(&edit(f.courant, 28, -300, None)))
            .unwrap();
    assert!(f.db.write(|w| w.delete_transactions(&[c, salary])).is_err());
    assert!(
        nov_rows(&f).iter().any(|t| t.id == c),
        "rien n'a été supprimé"
    );
}

fn edit(account_id: Id, day: u32, cents: i64, payee: Option<&str>) -> EditTransaction {
    EditTransaction {
        account_id,
        date: d(11, day),
        amount: Money::from_cents(cents),
        payee: payee.map(str::to_owned),
        category_id: None,
        memo: Some("saisie".into()),
        number: None,
        status: Status::None,
        payment: Payment::DebitCard,
        splits: Vec::new(),
        transfer_account_id: None,
        link_to: None,
    }
}

#[test]
fn ajouter_une_operation_et_retrouver_le_tiers() {
    let mut f = fixture();
    let id =
        f.db.write(|w| w.create_transaction(&edit(f.courant, 26, -1_250, Some("  supermarché "))))
            .unwrap();
    let new_payee =
        f.db.write(|w| w.create_transaction(&edit(f.courant, 27, -800, Some("Boulangerie"))))
            .unwrap();

    let rows = nov_rows(&f);
    let row = rows.iter().find(|t| t.id == id).unwrap();
    assert_eq!(
        row.payee.as_deref(),
        Some("Supermarché"),
        "tiers existant retrouvé"
    );
    assert_eq!(row.payment, "debit_card");
    assert_eq!(row.status, "none");
    let row = rows.iter().find(|t| t.id == new_payee).unwrap();
    assert_eq!(row.payee.as_deref(), Some("Boulangerie"), "tiers créé");

    let payees = f.db.payee_options().unwrap();
    assert_eq!(payees.len(), 2);
    assert_eq!(payees[0].name, "Supermarché", "le plus utilisé d'abord");
    assert_eq!(payees[0].usage, 2);
}

#[test]
fn modifier_une_operation() {
    let mut f = fixture();
    let id =
        f.db.write(|w| w.create_transaction(&edit(f.courant, 26, -1_250, None)))
            .unwrap();
    let mut changed = edit(f.courant, 25, -1_350, Some("Pharmacie"));
    changed.category_id = Some(f.alimentation);
    changed.status = Status::Cleared;
    f.db.write(|w| w.update_transaction(id, &changed)).unwrap();

    let row = nov_rows(&f).into_iter().find(|t| t.id == id).unwrap();
    assert_eq!(row.date, "2026-11-25");
    assert_eq!(row.amount, -1_350);
    assert_eq!(row.payee.as_deref(), Some("Pharmacie"));
    assert_eq!(row.category.as_deref(), Some("Alimentation"));
    assert_eq!(row.status, "cleared");
}

#[test]
fn proteger_les_operations_rapprochees() {
    let mut f = fixture();
    let reconciled = nov_rows(&f)
        .iter()
        .find(|t| t.status == "reconciled")
        .unwrap()
        .id;
    let e = edit(f.courant, 1, -1, None);
    assert!(
        f.db.write(|w| w.update_transaction(reconciled, &e))
            .is_err()
    );
    assert!(f.db.write(|w| w.delete_transaction(reconciled)).is_err());
}

fn split(category: Option<Id>, cents: i64, memo: &str) -> NewSplit {
    NewSplit {
        category_id: category,
        amount: Money::from_cents(cents),
        memo: Some(memo.into()),
    }
}

#[test]
fn saisir_et_modifier_une_ventilation() {
    let mut f = fixture();
    let courses = category_named(&f, "Alimentation:Courses").id;
    let logement = category_named(&f, "Logement").id;
    let mut e = edit(f.courant, 26, -12_000, Some("Hypermarché"));
    e.category_id = Some(courses);
    e.splits = vec![
        split(Some(courses), -9_000, "nourriture"),
        split(Some(logement), -2_000, "lampe"),
    ];
    let err =
        f.db.write(|w| w.create_transaction(&e))
            .unwrap_err()
            .to_string();
    assert!(err.contains("il reste -10,00 € à répartir"), "{err}");

    e.splits[1].amount = Money::from_cents(-3_000);
    let id = f.db.write(|w| w.create_transaction(&e)).unwrap();
    let detail = f.db.transaction_detail(id).unwrap();
    assert_eq!(
        detail.category_id, None,
        "la catégorie est celle des lignes"
    );
    assert_eq!(detail.splits.len(), 2);
    assert_eq!(detail.splits[1].category.as_deref(), Some("Logement"));
    assert_eq!(detail.splits[1].memo.as_deref(), Some("lampe"));
    let row = nov_rows(&f).into_iter().find(|t| t.id == id).unwrap();
    assert_eq!(row.split_count, 2);

    // Une seule ligne n'est pas une ventilation.
    let mut one = e.clone();
    one.splits = vec![split(Some(courses), -12_000, "tout")];
    assert!(f.db.write(|w| w.update_transaction(id, &one)).is_err());

    // Revenir à une opération simple.
    let mut simple = e.clone();
    simple.splits = Vec::new();
    f.db.write(|w| w.update_transaction(id, &simple)).unwrap();
    let detail = f.db.transaction_detail(id).unwrap();
    assert!(detail.splits.is_empty());
    assert_eq!(detail.category_id, Some(courses));
}

#[test]
fn saisir_et_modifier_un_virement() {
    let mut f = fixture();
    let before = f.db.stats().unwrap().transactions;
    let mut e = edit(f.courant, 26, -30_000, None);
    e.memo = Some("Épargne".into());
    e.transfer_account_id = Some(f.livret);
    let id = f.db.write(|w| w.create_transaction(&e)).unwrap();
    assert_eq!(
        f.db.stats().unwrap().transactions,
        before + 2,
        "les deux moitiés"
    );

    let detail = f.db.transaction_detail(id).unwrap();
    assert_eq!(detail.transfer_account_id, Some(f.livret));
    assert_eq!(detail.payment, "internal_transfer");
    let other = |f: &Fixture| -> (Id, i64, String) {
        f.db.conn
            .query_row(
                "SELECT account_id, amount, date FROM transactions
                 WHERE transfer_id = ?1",
                [id],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
            )
            .unwrap()
    };
    assert_eq!(other(&f), (f.livret, 30_000, "2026-11-26".into()));

    // Montant et date suivis par l'autre moitié.
    e.amount = Money::from_cents(-45_000);
    e.date = d(11, 27);
    f.db.write(|w| w.update_transaction(id, &e)).unwrap();
    assert_eq!(other(&f), (f.livret, 45_000, "2026-11-27".into()));

    // L'autre moitié rapprochée : le virement ne bouge plus.
    let pair = other(&f);
    let pair_id: Id =
        f.db.conn
            .query_row(
                "SELECT id FROM transactions WHERE transfer_id = ?1",
                [id],
                |r| r.get(0),
            )
            .unwrap();
    f.db.write(|w| w.reconcile_transactions(&[pair_id]))
        .unwrap();
    assert!(f.db.transaction_detail(id).unwrap().transfer_reconciled);
    assert!(f.db.write(|w| w.update_transaction(id, &e)).is_err());
    f.db.write(|w| w.set_status(&[pair_id], Status::Cleared))
        .unwrap();
    assert_eq!(pair.1, 45_000);

    // Ce n'était pas un virement : l'autre moitié disparaît.
    let mut simple = e.clone();
    simple.transfer_account_id = None;
    f.db.write(|w| w.update_transaction(id, &simple)).unwrap();
    assert_eq!(f.db.stats().unwrap().transactions, before + 1);
    assert_eq!(
        f.db.transaction_detail(id).unwrap().transfer_account_id,
        None
    );

    // Saisies refusées.
    let mut same = e.clone();
    same.transfer_account_id = Some(f.courant);
    assert!(f.db.write(|w| w.create_transaction(&same)).is_err());
    let mut both = e.clone();
    both.splits = vec![split(None, -40_000, "a"), split(None, -5_000, "b")];
    assert!(f.db.write(|w| w.create_transaction(&both)).is_err());
}

#[test]
fn modifier_plusieurs_operations() {
    let mut f = fixture();
    let courses = category_named(&f, "Alimentation:Courses").id;
    let a =
        f.db.write(|w| w.create_transaction(&edit(f.courant, 26, -500, None)))
            .unwrap();
    let b =
        f.db.write(|w| w.create_transaction(&edit(f.courant, 27, -700, Some("X"))))
            .unwrap();
    let rows = nov_rows(&f);
    let split_id = rows.iter().find(|t| t.split_count == 2).unwrap().id;

    let out =
        f.db.write(|w| {
            w.edit_transactions(
                &[a, b, split_id],
                &BulkEdit {
                    payee: Some(Some("Marché".into())),
                    category_id: Some(Some(courses)),
                    ..BulkEdit::default()
                },
            )
        })
        .unwrap();
    assert_eq!((out.changed, out.kept_category), (3, 1));
    let rows = nov_rows(&f);
    let row = |id: Id| rows.iter().find(|t| t.id == id).unwrap();
    assert_eq!(row(a).payee.as_deref(), Some("Marché"));
    assert_eq!(row(b).category.as_deref(), Some("Alimentation:Courses"));
    assert_eq!(
        row(split_id).category,
        None,
        "la ventilation garde ses lignes"
    );
    assert_eq!(row(split_id).payee.as_deref(), Some("Marché"));

    // Rien à changer : rien n'est compté.
    let again = f.db.write(|w| {
        w.edit_transactions(
            &[a],
            &BulkEdit {
                payee: Some(Some("marché".into())),
                ..BulkEdit::default()
            },
        )
    });
    assert_eq!(again.unwrap().changed, 0);
}

#[test]
fn chercher_dans_toutes_les_operations() {
    let mut f = fixture();
    let mut e = edit(f.courant, 26, -3_999, Some("Orange"));
    e.memo = Some("Box internet".into());
    f.db.write(|w| w.create_transaction(&e)).unwrap();
    let mut e = edit(f.courant, 27, -1_599, Some("Orange"));
    e.memo = Some("Téléphone".into());
    f.db.write(|w| w.create_transaction(&e)).unwrap();

    assert_eq!(f.db.search("orange").unwrap().total, 2);
    assert_eq!(
        f.db.search("ORANGE telephone").unwrap().total,
        1,
        "accents et majuscules"
    );
    assert_eq!(f.db.search("39,99").unwrap().total, 1, "par montant");
    assert_eq!(
        f.db.search("ampoules").unwrap().total,
        1,
        "description d'une ventilation"
    );
    assert_eq!(
        f.db.search("logement").unwrap().total,
        2,
        "catégorie, et ligne de ventilation"
    );
    assert_eq!(f.db.search("livret").unwrap().total, 1, "nom du compte");
    assert_eq!(f.db.search("   ").unwrap().total, 0);
    let rows = f.db.search("orange").unwrap().rows;
    assert_eq!(rows[0].date, "2026-11-27", "les plus récentes d'abord");
}

#[test]
fn supprimer_une_operation_et_son_virement() {
    let mut f = fixture();
    let before = f.db.stats().unwrap().transactions;
    let transfer = nov_rows(&f).into_iter().find(|t| t.is_transfer).unwrap().id;
    f.db.write(|w| w.delete_transaction(transfer)).unwrap();
    assert_eq!(
        f.db.stats().unwrap().transactions,
        before - 2,
        "les deux moitiés"
    );
    assert_eq!(f.db.months(Some(f.livret)).unwrap().len(), 0);
}

#[test]
fn liste_des_categories() {
    let f = fixture();
    let names: Vec<String> =
        f.db.category_options()
            .unwrap()
            .into_iter()
            .map(|c| c.full_name)
            .collect();
    assert_eq!(
        names,
        [
            "Alimentation",
            "Alimentation:Courses",
            "Logement",
            "Salaire"
        ]
    );
}

#[test]
fn sauvegarde_puis_reinitialisation() {
    let mut f = fixture();
    let dir = tempfile::tempdir().unwrap();
    let backup = dir.path().join("sauvegardes").join("avant.db");

    f.db.backup_to(&backup).unwrap();
    assert!(f.db.backup_to(&backup).is_err(), "jamais d'écrasement");

    f.db.clear_wallet().unwrap();
    assert!(f.db.is_empty().unwrap());
    assert_eq!(f.db.stats().unwrap(), WalletStats::default());
    assert!(
        f.db.created_at().is_ok(),
        "les métadonnées de la base restent"
    );

    // La sauvegarde contient toujours tout.
    let restored = Database::open(&backup).unwrap();
    assert_eq!(restored.stats().unwrap().transactions, 7);
}

#[test]
fn statistiques() {
    let f = fixture();
    let s = f.db.stats().unwrap();
    assert_eq!(s.accounts, 2);
    assert_eq!(s.transactions, 7);
    assert_eq!(s.categories, 4);
    assert_eq!(s.payees, 1);
    assert_eq!(s.first_date.as_deref(), Some("2026-10-10"));
    assert_eq!(s.last_date.as_deref(), Some("2026-11-20"));
}

// --- Référentiels : catégories, tiers, tags --------------------------------

fn category_named(f: &Fixture, full_name: &str) -> CategoryAdmin {
    f.db.categories_admin()
        .unwrap()
        .into_iter()
        .find(|c| c.full_name == full_name)
        .unwrap()
}

#[test]
fn creer_renommer_et_masquer_une_categorie() {
    let mut f = fixture();
    let salaire = category_named(&f, "Salaire").id;
    let prime =
        f.db.write(|w| w.create_category("Prime", Some(salaire), CategoryKind::Expense))
            .unwrap();
    let c = category_named(&f, "Salaire:Prime");
    assert_eq!(c.id, prime);
    assert_eq!(
        c.kind, "income",
        "une sous-catégorie prend le sens de sa parente"
    );

    // Doublon refusé, deux-points refusé.
    assert!(
        f.db.write(|w| w.create_category(" logement ", None, CategoryKind::Expense))
            .is_err()
    );
    assert!(
        f.db.write(|w| w.create_category("A:B", None, CategoryKind::Expense))
            .is_err()
    );

    f.db.write(|w| w.update_category(prime, "Primes", true, CategoryKind::Income))
        .unwrap();
    let c = category_named(&f, "Salaire:Primes");
    assert!(c.hidden);
    // Masquée : plus proposée dans les listes de choix.
    assert!(
        f.db.category_options()
            .unwrap()
            .iter()
            .any(|o| o.id == prime && o.hidden)
    );
}

#[test]
fn changer_le_sens_d_une_categorie_change_ses_sous_categories() {
    let mut f = fixture();
    f.db.write(|w| w.update_category(f.alimentation, "Alimentation", false, CategoryKind::Income))
        .unwrap();
    assert_eq!(category_named(&f, "Alimentation:Courses").kind, "income");
}

#[test]
fn fusionner_deux_categories() {
    let mut f = fixture();
    let logement = category_named(&f, "Logement").id;
    let courses = category_named(&f, "Alimentation:Courses").id;
    f.db.write(|w| {
        w.set_budget(logement, 2026, 1, Money::from_cents(-80_000))?;
        w.set_budget(f.alimentation, 2026, 1, Money::from_cents(-30_000))?;
        w.set_budget(f.alimentation, 2026, 2, Money::from_cents(-30_000))
    })
    .unwrap();

    // Impossible : dans sa propre sous-catégorie, ou une catégorie avec enfants vers une sous-catégorie.
    assert!(
        f.db.write(|w| w.merge_categories(f.alimentation, courses))
            .is_err()
    );
    assert!(
        f.db.write(|w| w.merge_categories(f.alimentation, f.alimentation))
            .is_err()
    );

    f.db.write(|w| w.merge_categories(f.alimentation, logement))
        .unwrap();
    let names: Vec<String> =
        f.db.categories_admin()
            .unwrap()
            .into_iter()
            .map(|c| c.full_name)
            .collect();
    assert_eq!(names, ["Logement", "Logement:Courses", "Salaire"]);

    // Les opérations et ventilations d'Alimentation sont passées sur Logement.
    let nov = f.db.month_detail(ym(11), Some(f.courant)).unwrap();
    let logement_spending = nov
        .categories
        .iter()
        .find(|c| c.category_id == Some(logement))
        .unwrap();
    assert_eq!(logement_spending.spent, 78_000 + 6_000 + 4_000);
    // Budget : celui de Logement en janvier est gardé, celui de février est repris.
    let budget = category_named(&f, "Logement");
    assert_eq!(budget.other_usage, 2);
}

#[test]
fn supprimer_une_categorie_seulement_si_inutilisee() {
    let mut f = fixture();
    let courses = category_named(&f, "Alimentation:Courses").id;
    assert!(
        f.db.write(|w| w.delete_category(courses)).is_err(),
        "utilisée"
    );
    assert!(
        f.db.write(|w| w.delete_category(f.alimentation)).is_err(),
        "a des enfants"
    );
    let vide =
        f.db.write(|w| w.create_category("Vide", None, CategoryKind::Expense))
            .unwrap();
    f.db.write(|w| w.delete_category(vide)).unwrap();
    assert!(
        f.db.categories_admin()
            .unwrap()
            .iter()
            .all(|c| c.id != vide)
    );
}

#[test]
fn gerer_les_tiers() {
    let mut f = fixture();
    let super_id = f.db.payee_options().unwrap()[0].id;
    let doublon = f.db.write(|w| w.create_payee("SUPERMARCHE EU")).unwrap();
    assert!(
        f.db.write(|w| w.create_payee("supermarché")).is_err(),
        "doublon"
    );

    let edit = PayeeEdit {
        name: "Supermarché".into(),
        hidden: false,
        default_category_id: Some(f.alimentation),
        default_payment: Some(Payment::DebitCard),
    };
    assert!(
        f.db.write(|w| w.update_payee(doublon, &edit)).is_err(),
        "nom déjà pris"
    );
    f.db.write(|w| w.update_payee(super_id, &edit)).unwrap();

    let t =
        f.db.write(|w| w.create_transaction(&edit_payee(f.courant, doublon)))
            .unwrap();
    f.db.write(|w| w.merge_payees(doublon, super_id)).unwrap();
    let row = nov_rows(&f).into_iter().find(|r| r.id == t).unwrap();
    assert_eq!(row.payee.as_deref(), Some("Supermarché"));

    let unused = f.db.write(|w| w.create_payee("Ancien")).unwrap();
    let n =
        f.db.write(|w| w.delete_unused_payees(&[unused, super_id]))
            .unwrap();
    assert_eq!(n, 1, "le tiers utilisé est gardé");
    let payees = f.db.payee_options().unwrap();
    assert_eq!(payees.len(), 1);
    assert_eq!(payees[0].default_payment.as_deref(), Some("debit_card"));
}

fn edit_payee(account_id: Id, payee: Id) -> EditTransaction {
    // Le tiers est retrouvé par son nom : on reprend celui du doublon.
    let _ = payee;
    let mut e = edit(account_id, 26, -999, Some("SUPERMARCHE EU"));
    e.memo = None;
    e
}

#[test]
fn gerer_les_tags() {
    let mut f = fixture();
    let a = f.db.write(|w| w.create_tag("vacances")).unwrap();
    let b = f.db.write(|w| w.create_tag("été-2026")).unwrap();
    assert!(f.db.write(|w| w.create_tag("deux mots")).is_err());
    assert!(f.db.write(|w| w.create_tag("Vacances")).is_err());

    f.db.write(|w| w.rename_tag(b, "ete-2026")).unwrap();
    f.db.write(|w| w.merge_tags(b, a)).unwrap();
    let tags = f.db.tags_admin().unwrap();
    assert_eq!(tags.len(), 1);
    assert_eq!(tags[0].name, "vacances");

    f.db.write(|w| w.delete_tag(a)).unwrap();
    assert!(f.db.tags_admin().unwrap().is_empty());
}

fn account_edit(name: &str) -> AccountEdit {
    AccountEdit {
        name: name.into(),
        kind: AccountKind::Savings,
        group_name: Some("Épargne".into()),
        institution: Some("Banque".into()),
        number: None,
        initial_balance: Money::from_cents(10_000),
        overdraft_limit: None,
        exclude_reports: false,
        notes: None,
    }
}

fn account_named(f: &Fixture, name: &str) -> AccountAdmin {
    f.db.accounts_admin()
        .unwrap()
        .into_iter()
        .find(|a| a.name == name)
        .unwrap()
}

#[test]
fn creer_et_modifier_un_compte() {
    let mut f = fixture();
    let id =
        f.db.write(|w| w.create_account(&account_edit("LEP")))
            .unwrap();
    let lep = account_named(&f, "LEP");
    assert_eq!(lep.id, id);
    assert_eq!(lep.currency, "EUR", "devise de base du portefeuille");
    assert_eq!(lep.position, 1, "placé après les autres (positions à 0)");
    assert_eq!(lep.group_name.as_deref(), Some("Épargne"));
    assert_eq!(lep.usage, 0);

    // Nom vide ou déjà pris (sans tenir compte de la casse) : refusé.
    assert!(
        f.db.write(|w| w.create_account(&account_edit("  ")))
            .is_err()
    );
    assert!(
        f.db.write(|w| w.create_account(&account_edit("courant")))
            .is_err()
    );

    let mut e = account_edit("Livret d'épargne populaire");
    e.initial_balance = Money::from_cents(25_000);
    e.overdraft_limit = Some(Money::from_cents(-10_000));
    f.db.write(|w| w.update_account(id, &e)).unwrap();
    let lep = account_named(&f, "Livret d'épargne populaire");
    assert_eq!(lep.initial_balance, 25_000);
    assert_eq!(lep.overdraft_limit, Some(-10_000));
    // Garder son propre nom est permis.
    f.db.write(|w| w.update_account(id, &e)).unwrap();

    let summary = f.db.accounts(d(11, 30)).unwrap();
    let s = summary.iter().find(|a| a.id == id).unwrap();
    assert_eq!(s.balance_today, 25_000, "le solde initial compte");
}

#[test]
fn le_premier_compte_cree_l_euro() {
    let mut db = Database::open_in_memory().unwrap();
    db.write(|w| w.create_account(&account_edit("Courant")))
        .unwrap();
    let accounts = db.accounts_admin().unwrap();
    assert_eq!(accounts.len(), 1);
    assert_eq!(accounts[0].currency, "EUR");
}

#[test]
fn cloturer_reordonner_et_supprimer_un_compte() {
    let mut f = fixture();
    let (courant, livret) = (f.courant, f.livret);

    f.db.write(|w| w.set_account_closed(livret, true)).unwrap();
    assert!(account_named(&f, "Livret").closed);
    f.db.write(|w| w.set_account_closed(livret, false)).unwrap();
    assert!(!account_named(&f, "Livret").closed);

    f.db.write(|w| w.reorder_accounts(&[livret, courant]))
        .unwrap();
    let order: Vec<Id> =
        f.db.accounts_admin()
            .unwrap()
            .iter()
            .map(|a| a.id)
            .collect();
    assert_eq!(order, vec![livret, courant]);
    assert!(
        f.db.write(|w| w.reorder_accounts(&[livret])).is_err(),
        "il manque un compte"
    );
    assert!(
        f.db.write(|w| w.reorder_accounts(&[livret, livret]))
            .is_err()
    );

    // Un compte avec des opérations ne se supprime pas.
    assert!(f.db.write(|w| w.delete_account(courant)).is_err());
    let vide =
        f.db.write(|w| w.create_account(&account_edit("Vide")))
            .unwrap();
    f.db.write(|w| w.delete_account(vide)).unwrap();
    assert_eq!(f.db.accounts_admin().unwrap().len(), 2);
}

#[test]
fn sauvegarde_automatique_quotidienne() {
    let f = fixture();
    let dir = tempfile::tempdir().unwrap();
    let day = |n: u32| NaiveDate::from_ymd_opt(2026, 11, n).unwrap();

    let first = f.db.daily_backup(dir.path(), day(1), 3).unwrap();
    assert!(first.is_some());
    assert!(
        f.db.daily_backup(dir.path(), day(1), 3).unwrap().is_none(),
        "une seule par jour"
    );
    for n in 2..=5 {
        f.db.daily_backup(dir.path(), day(n), 3).unwrap();
    }
    // Une sauvegarde manuelle n'est jamais supprimée par la rotation.
    f.db.backup_to(dir.path().join("manuelle_2026-11-01_10h00m00s.db"))
        .unwrap();
    f.db.daily_backup(dir.path(), day(6), 3).unwrap();

    let list = list_backups(dir.path()).unwrap();
    let mut autos: Vec<&str> = list
        .iter()
        .filter(|b| b.kind == "auto")
        .map(|b| b.file_name.as_str())
        .collect();
    autos.sort_unstable();
    assert_eq!(
        autos,
        [
            "auto_2026-11-04.db",
            "auto_2026-11-05.db",
            "auto_2026-11-06.db"
        ]
    );
    assert!(list.iter().any(|b| b.kind == "manuelle"));
    assert!(list.iter().all(|b| b.size > 0));

    // Portefeuille vide : rien à sauvegarder.
    let empty = Database::open_in_memory().unwrap();
    assert!(empty.daily_backup(dir.path(), day(7), 3).unwrap().is_none());
    assert!(list_backups(&dir.path().join("absent")).unwrap().is_empty());
}

#[test]
fn sauvegarde_a_la_fermeture() {
    let mut f = fixture();
    let dir = tempfile::tempdir().unwrap();
    let day = |n: u32| NaiveDate::from_ymd_opt(2026, 11, n).unwrap();
    let saved = |n: u32| {
        let path = dir.path().join(format!("auto_2026-11-{n:02}.db"));
        Database::open(&path).unwrap().meta("note").unwrap()
    };

    // Ouverture : la copie du jour, puis du travail, puis la fermeture.
    f.db.daily_backup(dir.path(), day(1), 3).unwrap();
    f.db.write(|w| w.set_meta("note", "matin")).unwrap();
    f.db.closing_backup(dir.path(), day(1), 3).unwrap();
    assert_eq!(
        saved(1).as_deref(),
        Some("matin"),
        "le travail est dans la copie"
    );

    // Réouverture le même jour : la copie de fermeture n'est pas remplacée.
    f.db.write(|w| w.set_meta("note", "après-midi")).unwrap();
    assert!(f.db.daily_backup(dir.path(), day(1), 3).unwrap().is_none());
    assert_eq!(saved(1).as_deref(), Some("matin"));
    // Une écriture interrompue la veille ne gêne pas.
    std::fs::write(dir.path().join("auto_2026-11-01.en-cours"), "abîmé").unwrap();
    f.db.closing_backup(dir.path(), day(1), 3).unwrap();
    assert_eq!(saved(1).as_deref(), Some("après-midi"));

    // Une seule copie par jour, les plus récentes gardées.
    for n in 2..=5 {
        f.db.closing_backup(dir.path(), day(n), 3).unwrap();
    }
    let mut names: Vec<String> = list_backups(dir.path())
        .unwrap()
        .into_iter()
        .map(|b| b.file_name)
        .collect();
    names.sort_unstable();
    assert_eq!(
        names,
        [
            "auto_2026-11-03.db",
            "auto_2026-11-04.db",
            "auto_2026-11-05.db"
        ]
    );

    let empty = Database::open_in_memory().unwrap();
    assert!(
        empty
            .closing_backup(dir.path(), day(6), 3)
            .unwrap()
            .is_none()
    );
}

#[test]
fn restaurer_une_sauvegarde() {
    let mut f = fixture();
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("manuelle_test.db");
    f.db.backup_to(&path).unwrap();

    f.db.clear_wallet().unwrap();
    assert!(f.db.is_empty().unwrap());
    f.db.restore_from(&path).unwrap();
    assert_eq!(f.db.stats().unwrap().transactions, 7);
    assert_eq!(f.db.stats().unwrap().accounts, 2);

    // Un fichier qui n'est pas une base Releveo est refusé sans rien toucher.
    let bad = dir.path().join("autre.db");
    std::fs::write(&bad, b"pas une base").unwrap();
    assert!(f.db.restore_from(&bad).is_err());
    let foreign = dir.path().join("etrangere.db");
    Connection::open(&foreign)
        .unwrap()
        .execute("CREATE TABLE x (y)", [])
        .unwrap();
    assert!(f.db.restore_from(&foreign).is_err());
    assert_eq!(f.db.stats().unwrap().transactions, 7);

    // Seuls les noms de fichiers du dossier sont acceptés.
    assert!(backup_path(dir.path(), "manuelle_test.db").is_ok());
    assert!(backup_path(dir.path(), "../manuelle_test.db").is_err());
    assert!(backup_path(dir.path(), "absente.db").is_err());
}

#[test]
fn restaurer_dans_une_base_sur_disque() {
    let f = fixture();
    let dir = tempfile::tempdir().unwrap();
    let backup = dir.path().join("auto_2026-11-01.db");
    f.db.backup_to(&backup).unwrap();

    // Comme dans l'app : un fichier en WAL, avec des données à remplacer.
    let path = dir.path().join("releveo.db");
    let mut db = Database::open(&path).unwrap();
    db.write(|w| w.create_account(&account_edit("Autre")))
        .unwrap();
    db.restore_from(&backup).unwrap();
    assert_eq!(db.stats().unwrap().transactions, 7);
    drop(db);

    let reopened = Database::open(&path).unwrap();
    let names: Vec<String> = reopened
        .accounts_admin()
        .unwrap()
        .into_iter()
        .map(|a| a.name)
        .collect();
    assert_eq!(names, ["Courant", "Livret"]);
}

// --- Import de relevés bancaires ----------------------------------------------

fn bank_line(day: u32, cents: i64, label: &str, bank_ref: &str) -> releveo_core::bank::BankLine {
    releveo_core::bank::BankLine {
        bank_ref: Some(bank_ref.into()),
        date: d(11, day),
        amount: Money::from_cents(cents),
        label: label.into(),
        memo: None,
        number: None,
        payment: Payment::DebitCard,
        category: None,
        extra: Default::default(),
    }
}

fn bank_statement(lines: Vec<releveo_core::bank::BankLine>) -> releveo_core::bank::BankStatement {
    releveo_core::bank::BankStatement {
        account_ref: "ofx:1:2:000123".into(),
        account_hint: "0123".into(),
        account_name: None,
        source: StatementSource::Ofx,
        kind: Some(AccountKind::Checking),
        currency: Some("EUR".into()),
        start: Some(d(11, 1)),
        end: Some(d(11, 30)),
        closing: Some((Money::from_cents(123_456), d(11, 30))),
        software: None,
        lines,
    }
}

/// Salaire et courses déjà saisis, une ligne en face d'une opération annulée,
/// deux nouvelles, et un doublon dans le fichier.
fn novembre() -> releveo_core::bank::BankStatement {
    bank_statement(vec![
        bank_line(1, 245_000, "VIR SALAIRE", "R1"),
        bank_line(5, -10_000, "CB SUPERMARCHE 04/11", "R2"),
        bank_line(7, -999, "CB BOULANGERIE 07/11", "R3"),
        bank_line(8, -2_500, "CB SUPERMARCHE 07/11", "R4"),
        bank_line(9, -4_200, "PRLV SEPA EDF", "R5"),
        bank_line(9, -4_200, "PRLV SEPA EDF", "R5"),
    ])
}

fn add_rule(f: &mut Fixture, pattern: &str, category: &str) {
    use releveo_core::model::{AssignMode, RuleField};
    let category_id = category_named(f, category).id;
    f.db.write(|w| {
        w.insert_rule(&NewRule {
            position: 1,
            pattern: pattern.into(),
            field: RuleField::Memo,
            is_regex: false,
            case_sensitive: false,
            amount: None,
            payee_id: None,
            payee_mode: AssignMode::Off,
            category_id: Some(category_id),
            category_mode: AssignMode::Overwrite,
            payment: None,
            payment_mode: AssignMode::Off,
            transfer_account_id: None,
            notes: None,
            external_id: None,
            tag_ids: Vec::new(),
        })
    })
    .unwrap();
}

#[test]
fn apercu_d_un_releve() {
    let mut f = fixture();
    add_rule(&mut f, "edf", "Logement");
    let p =
        f.db.bank_import_preview(&novembre(), Some(f.courant))
            .unwrap();
    let actions: Vec<LineAction> = p.lines.iter().map(|l| l.action).collect();
    assert_eq!(
        actions,
        [
            LineAction::Matched,
            LineAction::Matched,
            LineAction::New,
            LineAction::New,
            LineAction::New,
            LineAction::Duplicate,
        ]
    );
    assert_eq!((p.new_count, p.matched_count, p.duplicate_count), (3, 2, 1));
    assert!(!p.account_known);

    // Les courses saisies le 4 sont retrouvées le 5 (ventilées, avec leur tiers).
    let courses = p.lines[1].existing.as_ref().unwrap();
    assert_eq!(courses.date, "2026-11-04");
    assert_eq!(courses.payee.as_deref(), Some("Supermarché"));
    // L'opération annulée du 6 n'est pas une correspondance.
    assert!(p.lines[2].existing.is_none());

    // Tiers reconnu dans le libellé ; catégorie donnée par la règle.
    assert_eq!(p.lines[3].payee.as_deref(), Some("Supermarché"));
    assert_eq!(p.lines[3].guess, Some(GuessSource::Payee));
    assert_eq!(p.lines[4].category.as_deref(), Some("Logement"));
    assert_eq!(p.lines[4].guess, Some(GuessSource::Rule));
    assert_eq!(p.lines[2].guess, None);
    assert_eq!(p.closing_balance, Some(123_456));
}

#[test]
fn importer_un_releve_puis_le_reimporter() {
    let mut f = fixture();
    add_rule(&mut f, "edf", "Logement");
    let st = novembre();
    let plan = ImportPlan {
        account_id: f.courant,
        remember: true,
        ..ImportPlan::default()
    };
    let out = f.db.write(|w| w.import_bank_statement(&st, &plan)).unwrap();
    assert_eq!(
        (out.created, out.linked, out.duplicates, out.skipped),
        (3, 2, 1, 0)
    );
    assert_eq!(out.months, ["2026-11"]);

    let rows = nov_rows(&f);
    let edf = rows.iter().find(|r| r.amount == -4_200).unwrap();
    assert_eq!(edf.status, "none", "à pointer");
    assert_eq!(edf.category.as_deref(), Some("Logement"));
    assert_eq!(edf.memo.as_deref(), Some("PRLV SEPA EDF"));
    let (source, raw): (String, String) =
        f.db.conn
            .query_row(
                "SELECT category_source, raw_label FROM transactions WHERE bank_ref = 'R5'",
                [],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .unwrap();
    assert_eq!((source.as_str(), raw.as_str()), ("rule", "PRLV SEPA EDF"));

    // Le salaire saisi reste tel quel, relié à la ligne de la banque.
    let (status, bank_ref): (String, String) =
        f.db.conn
            .query_row(
                "SELECT status, bank_ref FROM transactions WHERE amount = 245000",
                [],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .unwrap();
    assert_eq!((status.as_str(), bank_ref.as_str()), ("reconciled", "R1"));

    // Solde de la banque gardé pour le mois de sa date.
    let (balance, on): (i64, String) =
        f.db.conn
            .query_row(
                "SELECT closing_balance, closing_on FROM statements
             WHERE account_id = ?1 AND month = '2026-11'",
                [f.courant],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .unwrap();
    assert_eq!((balance, on.as_str()), (123_456, "2026-11-30"));
    let check =
        f.db.month_detail(ym(11), Some(f.courant))
            .unwrap()
            .bank_check
            .unwrap();
    assert_eq!(check.bank_balance, 123_456);
    // 1 000 € initiaux, -90 € (octobre), +2 450 € et -780 € pointés.
    assert_eq!(check.pointed_balance, 258_000);
    assert!(
        f.db.month_detail(ym(11), None)
            .unwrap()
            .bank_check
            .is_none(),
        "pas pour tous les comptes"
    );

    // Réimporter le même fichier : le compte est reconnu, tout est en double.
    let again = f.db.bank_import_preview(&st, None).unwrap();
    assert_eq!(again.account_id, Some(f.courant));
    assert!(again.account_known);
    assert_eq!(again.duplicate_count, 6);
    let out = f.db.write(|w| w.import_bank_statement(&st, &plan)).unwrap();
    assert_eq!((out.created, out.linked), (0, 0));

    // La banque a changé ses identifiants : même date, montant et libellé.
    let renamed = bank_statement(vec![bank_line(
        8,
        -2_500,
        "CB SUPERMARCHE 07/11",
        "NOUVEAU",
    )]);
    let p = f.db.bank_import_preview(&renamed, None).unwrap();
    assert_eq!(p.lines[0].action, LineAction::Duplicate);
}

#[test]
fn choix_de_l_utilisateur_et_historique() {
    let mut f = fixture();
    let st = novembre();
    let plan = ImportPlan {
        account_id: f.courant,
        remember: false,
        skip: vec![2],
        force_new: vec![1],
        create_missing: false,
    };
    let out = f.db.write(|w| w.import_bank_statement(&st, &plan)).unwrap();
    assert_eq!((out.created, out.linked, out.skipped), (3, 1, 1));
    assert!(
        !f.db.bank_import_preview(&st, None).unwrap().account_known,
        "compte non mémorisé"
    );

    // Une catégorie donnée à la main sert pour les prochains libellés semblables.
    let id: Id =
        f.db.conn
            .query_row(
                "SELECT id FROM transactions WHERE bank_ref = 'R4'",
                [],
                |r| r.get(0),
            )
            .unwrap();
    let courses = category_named(&f, "Alimentation:Courses").id;
    f.db.write(|w| w.set_category(id, Some(courses))).unwrap();
    let later = bank_statement(vec![bank_line(21, -1_234, "CB SUPERMARCHE 20/11", "R9")]);
    let p = f.db.bank_import_preview(&later, Some(f.courant)).unwrap();
    assert_eq!(p.lines[0].guess, Some(GuessSource::History));
    assert_eq!(p.lines[0].category.as_deref(), Some("Alimentation:Courses"));
}

#[test]
fn import_refuse_compte_cloture_ou_autre_devise() {
    let mut f = fixture();
    let before = nov_rows(&f).len();
    let st = novembre();
    let plan = |account_id| ImportPlan {
        account_id,
        ..ImportPlan::default()
    };
    let livret = f.livret;
    f.db.write(|w| w.set_account_closed(livret, true)).unwrap();
    assert!(
        f.db.write(|w| w.import_bank_statement(&st, &plan(livret)))
            .is_err()
    );

    let mut usd = novembre();
    usd.currency = Some("USD".into());
    let courant = f.courant;
    assert!(
        f.db.write(|w| w.import_bank_statement(&usd, &plan(courant)))
            .is_err()
    );
    assert_eq!(nov_rows(&f).len(), before, "rien n'a été importé");
}

#[test]
fn compte_reconnu_par_son_numero() {
    let mut f = fixture();
    let livret = f.livret;
    f.db.write(|w| {
        w.tx.execute(
            "UPDATE accounts SET number = 'FR76 0000 000123' WHERE id = ?1",
            [livret],
        )?;
        Ok(())
    })
    .unwrap();
    let p = f.db.bank_import_preview(&novembre(), None).unwrap();
    assert_eq!(p.account_id, Some(livret));
    assert!(!p.account_known, "proposé, pas encore associé");
}

#[test]
fn une_operation_rapprochee_ne_correspond_qu_au_meme_jour() {
    let f = fixture();
    // Le salaire du 1er novembre est rapproché : une ligne du 3 au même
    // montant est une autre opération.
    let st = bank_statement(vec![bank_line(3, 245_000, "VIR SALAIRE", "S1")]);
    let p = f.db.bank_import_preview(&st, Some(f.courant)).unwrap();
    assert_eq!(p.lines[0].action, LineAction::New);
    // Le même jour, c'est bien elle.
    let st = bank_statement(vec![bank_line(1, 245_000, "VIR SALAIRE", "S1")]);
    let p = f.db.bank_import_preview(&st, Some(f.courant)).unwrap();
    assert_eq!(p.lines[0].action, LineAction::Matched);
}

/// Relevé sans identifiants de banque (QIF, CSV), comme le produisent les
/// lecteurs : identifiants construits à partir de la date, du montant et du
/// libellé.
fn qif_statement(lines: Vec<releveo_core::bank::BankLine>) -> releveo_core::bank::BankStatement {
    let mut st = bank_statement(
        lines
            .into_iter()
            .map(|l| releveo_core::bank::BankLine {
                bank_ref: None,
                ..l
            })
            .collect(),
    );
    st.account_ref = "qif:compte chèques".into();
    st.account_hint = String::new();
    st.account_name = Some("Compte chèques".into());
    st.source = StatementSource::Qif;
    st.currency = None;
    st.closing = None;
    st.fill_missing_refs();
    st
}

#[test]
fn releve_sans_identifiants_reimporte_sans_doublon() {
    let mut f = fixture();
    let st = qif_statement(vec![
        bank_line(12, -1_500, "Cinéma", ""),
        bank_line(12, -1_500, "Cinéma", ""),
        bank_line(13, -3_000, "Restaurant", ""),
    ]);
    let plan = ImportPlan {
        account_id: f.courant,
        remember: true,
        ..ImportPlan::default()
    };
    let out = f.db.write(|w| w.import_bank_statement(&st, &plan)).unwrap();
    assert_eq!(out.created, 3, "deux séances identiques le même jour");
    let source: String =
        f.db.conn
            .query_row(
                "SELECT source FROM statements WHERE account_id = ?1 AND month = '2026-11'",
                [f.courant],
                |r| r.get(0),
            )
            .unwrap();
    assert_eq!(source, "qif");

    // Le même fichier, ou un fichier qui le chevauche : rien en double.
    let again = qif_statement(vec![
        bank_line(12, -1_500, "Cinéma", ""),
        bank_line(12, -1_500, "Cinéma", ""),
        bank_line(13, -3_000, "Restaurant", ""),
        bank_line(14, -800, "Boulangerie", ""),
    ]);
    let p = f.db.bank_import_preview(&again, None).unwrap();
    assert_eq!(p.account_id, Some(f.courant), "compte reconnu par son nom");
    assert!(p.account_known);
    assert_eq!(p.account_name.as_deref(), Some("Compte chèques"));
    assert_eq!((p.duplicate_count, p.new_count), (3, 1));
}

#[test]
fn categorie_donnee_par_le_fichier() {
    let mut f = fixture();
    add_rule(&mut f, "edf", "Logement");
    let mut known = bank_line(9, -4_200, "PRLV SEPA EDF", "");
    known.category = Some("alimentation:courses".into());
    let mut short = bank_line(10, -900, "Épicerie", "");
    short.category = Some("Courses".into());
    let mut unknown = bank_line(11, -500, "Kiosque", "");
    unknown.category = Some("Presse".into());
    let st = qif_statement(vec![known, short, unknown]);

    let p = f.db.bank_import_preview(&st, Some(f.courant)).unwrap();
    assert_eq!(p.lines[0].category.as_deref(), Some("Alimentation:Courses"));
    assert_eq!(
        p.lines[0].guess,
        Some(GuessSource::File),
        "le fichier l'emporte sur la règle"
    );
    assert_eq!(
        p.lines[1].category.as_deref(),
        Some("Alimentation:Courses"),
        "nom seul"
    );
    assert_eq!(p.lines[2].category, None, "catégorie inconnue de Releveo");

    let plan = ImportPlan {
        account_id: f.courant,
        ..ImportPlan::default()
    };
    f.db.write(|w| w.import_bank_statement(&st, &plan)).unwrap();
    let source: String =
        f.db.conn
            .query_row(
                "SELECT category_source FROM transactions WHERE raw_label = 'PRLV SEPA EDF'",
                [],
                |r| r.get(0),
            )
            .unwrap();
    assert_eq!(source, "import");
}

// --- Règles d'affectation -----------------------------------------------------

fn rule_edit(pattern: &str, category: Option<Id>) -> RuleEdit {
    use releveo_core::model::{AssignMode, RuleField};
    RuleEdit {
        pattern: pattern.into(),
        field: RuleField::Memo,
        is_regex: false,
        case_sensitive: false,
        amount: None,
        payee_id: None,
        payee_mode: AssignMode::Off,
        category_id: category,
        category_mode: AssignMode::IfEmpty,
        payment: None,
        payment_mode: AssignMode::Off,
        transfer_account_id: None,
        notes: None,
    }
}

/// Trois achats de novembre avec leur libellé de banque ; le deuxième est
/// déjà catégorisé à la main.
fn achats(f: &mut Fixture) -> (Id, Id, Id) {
    let courant = f.courant;
    let courses = category_named(f, "Alimentation:Courses").id;
    f.db.write(|w| {
        let mut t = txn(courant, d(11, 3), -450, Status::None);
        t.memo = Some("CB BOULANGERIE 03/11".into());
        t.raw_label = t.memo.clone();
        let a = w.insert_transaction(&t)?;
        let mut t = txn(courant, d(11, 5), -380, Status::None);
        t.memo = Some("Pain et croissants".into());
        t.raw_label = Some("CB BOULANGERIE 05/11".into());
        t.category_id = Some(courses);
        let b = w.insert_transaction(&t)?;
        let mut t = txn(courant, d(11, 7), -1_250, Status::None);
        t.memo = Some("CB PHARMACIE".into());
        let c = w.insert_transaction(&t)?;
        Ok((a, b, c))
    })
    .unwrap()
}

#[test]
fn gerer_les_regles() {
    let mut f = fixture();
    let logement = category_named(&f, "Logement").id;
    let courses = category_named(&f, "Alimentation:Courses").id;
    let edf =
        f.db.write(|w| w.create_rule(&rule_edit("edf", Some(logement))))
            .unwrap();
    let shop =
        f.db.write(|w| w.create_rule(&rule_edit("shop", Some(courses))))
            .unwrap();
    let patterns = |f: &Fixture| -> Vec<String> {
        f.db.rules_admin()
            .unwrap()
            .into_iter()
            .map(|r| r.pattern)
            .collect()
    };
    assert_eq!(
        patterns(&f),
        ["shop", "edf"],
        "la nouvelle règle passe en tête"
    );
    let first = &f.db.rules_admin().unwrap()[0];
    assert_eq!(first.category.as_deref(), Some("Alimentation:Courses"));
    assert_eq!(
        (first.category_mode.as_str(), first.payee_mode.as_str()),
        ("if_empty", "off")
    );

    f.db.write(|w| w.reorder_rules(&[edf, shop])).unwrap();
    assert_eq!(patterns(&f), ["edf", "shop"]);
    assert!(
        f.db.write(|w| w.reorder_rules(&[edf])).is_err(),
        "liste incomplète"
    );

    let mut edit = rule_edit("^PRLV .*EDF", Some(logement));
    edit.is_regex = true;
    f.db.write(|w| w.update_rule(edf, &edit)).unwrap();
    assert!(f.db.rules_admin().unwrap()[0].is_regex);

    // Saisies refusées.
    let mut bad = rule_edit("(", Some(logement));
    bad.is_regex = true;
    let err = f.db.write(|w| w.create_rule(&bad)).unwrap_err().to_string();
    assert!(err.starts_with("expression régulière invalide"), "{err}");
    assert!(
        f.db.write(|w| w.create_rule(&rule_edit("  ", Some(logement))))
            .is_err()
    );
    assert!(
        f.db.write(|w| w.create_rule(&rule_edit("x", None)))
            .is_err(),
        "une règle qui ne fait rien"
    );

    f.db.write(|w| w.delete_rule(shop)).unwrap();
    assert_eq!(patterns(&f), ["^PRLV .*EDF"]);
}

#[test]
fn apercu_et_application_d_une_regle() {
    use releveo_core::model::AssignMode;
    let mut f = fixture();
    let (a, b, c) = achats(&mut f);
    let courses = category_named(&f, "Alimentation:Courses").id;
    let logement = category_named(&f, "Logement").id;

    // Le libellé de la banque compte, même quand la description a changé.
    let edit = rule_edit("boulangerie", Some(logement));
    let p = f.db.rule_preview(&edit).unwrap();
    assert_eq!(
        (p.matched, p.changed),
        (2, 1),
        "« si vide » : la catégorie choisie reste"
    );
    assert_eq!(p.lines[0].id, a, "celles qui changent d'abord");
    assert_eq!(p.lines[0].new_category.as_deref(), Some("Logement"));
    assert!(!p.lines[1].changes);
    assert_eq!(p.lines[1].category.as_deref(), Some("Alimentation:Courses"));

    let mut overwrite = edit.clone();
    overwrite.category_mode = AssignMode::Overwrite;
    assert_eq!(f.db.rule_preview(&overwrite).unwrap().changed, 2);

    assert_eq!(f.db.write(|w| w.apply_rule(&edit)).unwrap(), 1);
    let category_of = |f: &Fixture, id: Id| -> (Option<Id>, Option<String>) {
        f.db.conn
            .query_row(
                "SELECT category_id, category_source FROM transactions WHERE id = ?1",
                [id],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .unwrap()
    };
    assert_eq!(category_of(&f, a), (Some(logement), Some("rule".into())));
    assert_eq!(category_of(&f, b).0, Some(courses));
    assert_eq!(category_of(&f, c).0, None);
    assert_eq!(f.db.write(|w| w.apply_rule(&edit)).unwrap(), 0, "déjà fait");
}

#[test]
fn appliquer_les_regles_a_une_selection() {
    use releveo_core::model::AssignMode;
    let mut f = fixture();
    let (a, _, c) = achats(&mut f);
    let courses = category_named(&f, "Alimentation:Courses").id;
    let logement = category_named(&f, "Logement").id;
    // Ordre : « CB » (générale) en dernier, « pharmacie » (précise) en tête.
    f.db.write(|w| w.create_rule(&rule_edit("CB", Some(courses))))
        .unwrap();
    let mut pharmacie = rule_edit("pharmacie", Some(logement));
    pharmacie.payment = Some(Payment::DebitCard);
    pharmacie.payment_mode = AssignMode::Overwrite;
    f.db.write(|w| w.create_rule(&pharmacie)).unwrap();

    // La ventilation du 4 novembre (tiers « Supermarché ») ne change pas de catégorie.
    let split: Id =
        f.db.conn
            .query_row("SELECT transaction_id FROM splits LIMIT 1", [], |r| {
                r.get(0)
            })
            .unwrap();
    let changed = f.db.write(|w| w.apply_rules_to(&[a, c, split])).unwrap();
    assert_eq!(changed, 2);
    let row = |id: Id| -> (Option<Id>, String) {
        f.db.conn
            .query_row(
                "SELECT category_id, payment FROM transactions WHERE id = ?1",
                [id],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .unwrap()
    };
    assert_eq!(row(a).0, Some(courses));
    assert_eq!(
        row(c),
        (Some(logement), "debit_card".into()),
        "1re règle seule"
    );
    assert_eq!(row(split).0, None);
}

#[test]
fn regle_proposee_depuis_une_operation() {
    let mut f = fixture();
    let (_, b, c) = achats(&mut f);
    let draft = f.db.rule_draft(b).unwrap();
    assert_eq!(
        draft.label, "CB BOULANGERIE 05/11",
        "libellé de la banque d'abord"
    );
    assert_eq!(draft.pattern, "BOULANGERIE");
    assert_eq!(
        draft.category_id,
        Some(category_named(&f, "Alimentation:Courses").id)
    );
    assert_eq!(f.db.rule_draft(c).unwrap().pattern, "PHARMACIE");
    assert!(f.db.rule_draft(9_999).is_err());
}

// --- Échéances --------------------------------------------------------------------

fn schedule_edit(account_id: Id, cents: i64, payee: &str, next: NaiveDate) -> ScheduleEdit {
    use releveo_core::model::{RecurrenceUnit, WeekendRule};
    ScheduleEdit {
        account_id,
        amount: Money::from_cents(cents),
        payee: Some(payee.into()),
        category_id: None,
        memo: None,
        payment: Payment::DirectDebit,
        next_date: next,
        every: 1,
        unit: RecurrenceUnit::Month,
        ordinal: None,
        weekday: None,
        weekend: WeekendRule::Possible,
        remaining: None,
    }
}

fn amounts_on(f: &Fixture, cents: i64) -> Vec<(String, String)> {
    let mut stmt =
        f.db.conn
            .prepare("SELECT date, status FROM transactions WHERE amount = ?1 ORDER BY date")
            .unwrap();
    stmt.query_map([cents], |r| Ok((r.get(0)?, r.get(1)?)))
        .unwrap()
        .map(|r| r.unwrap())
        .collect()
}

#[test]
fn inserer_les_echeances_arrivees() {
    use releveo_core::model::WeekendRule;
    let mut f = fixture();
    let logement = category_named(&f, "Logement").id;
    let mut loyer = schedule_edit(f.courant, -65_000, "Agence", d(11, 5));
    loyer.category_id = Some(logement);
    // Le 5 décembre 2026 est un samedi : reporté au lundi 7.
    loyer.weekend = WeekendRule::After;
    let id = f.db.write(|w| w.create_schedule(&loyer)).unwrap();

    let list = f.db.schedules(d(11, 1)).unwrap();
    assert_eq!(list.len(), 1);
    assert_eq!(list[0].payee.as_deref(), Some("Agence"), "tiers créé");
    assert_eq!(list[0].category.as_deref(), Some("Logement"));
    assert_eq!(list[0].upcoming_count, 1, "une fois dans les 30 jours");

    let out = f.db.write(|w| w.insert_due_schedules(d(12, 10))).unwrap();
    assert_eq!(out.count, 2);
    assert_eq!(out.labels, ["Agence"]);
    assert_eq!(
        amounts_on(&f, -65_000),
        [
            ("2026-11-05".to_owned(), "none".to_owned()),
            ("2026-12-07".to_owned(), "none".to_owned()),
        ],
        "à pointer, week-end reporté"
    );
    let row = &f.db.schedules(d(12, 10)).unwrap()[0];
    assert_eq!(
        row.next_date.as_deref(),
        Some("2027-01-05"),
        "date prévue, pas reportée"
    );
    assert_eq!(
        f.db.write(|w| w.insert_due_schedules(d(12, 10)))
            .unwrap()
            .count,
        0,
        "rien en double"
    );

    // Passer une fois, puis insérer tout de suite la suivante.
    f.db.write(|w| w.skip_schedule(id)).unwrap();
    assert_eq!(
        f.db.schedules(d(12, 10)).unwrap()[0].next_date.as_deref(),
        Some("2027-02-05")
    );
    f.db.write(|w| w.insert_schedule_now(id)).unwrap();
    assert_eq!(amounts_on(&f, -65_000).len(), 3);
    assert_eq!(amounts_on(&f, -65_000)[2].0, "2027-02-05");
}

#[test]
fn echeance_limitee_et_saisies_refusees() {
    use releveo_core::model::RecurrenceUnit;
    let mut f = fixture();
    let mut credit = schedule_edit(f.courant, -10_000, "Banque", d(10, 1));
    credit.remaining = Some(2);
    f.db.write(|w| w.create_schedule(&credit)).unwrap();
    let out = f.db.write(|w| w.insert_due_schedules(d(12, 31))).unwrap();
    assert_eq!(out.count, 2, "limité à 2 fois");
    assert!(f.db.schedules(d(12, 31)).unwrap().is_empty(), "terminée");

    let refuse = |f: &mut Fixture, e: ScheduleEdit| f.db.write(|w| w.create_schedule(&e)).is_err();
    let courant = f.courant;
    assert!(refuse(&mut f, schedule_edit(courant, 0, "X", d(12, 1))));
    let mut weekly = schedule_edit(courant, -100, "X", d(12, 1));
    weekly.unit = RecurrenceUnit::Week;
    weekly.ordinal = Some(-1);
    weekly.weekday = Some(5);
    assert!(
        refuse(&mut f, weekly),
        "« le dernier vendredi » est mensuel"
    );

    // « Le dernier vendredi du mois » : la date est alignée.
    let mut paie = schedule_edit(courant, 200_000, "Employeur", d(12, 1));
    paie.ordinal = Some(-1);
    paie.weekday = Some(5);
    f.db.write(|w| w.create_schedule(&paie)).unwrap();
    assert_eq!(
        f.db.schedules(d(12, 1)).unwrap()[0].next_date.as_deref(),
        Some("2026-12-25")
    );
}

#[test]
fn le_releve_remplace_l_echeance_attendue() {
    let mut f = fixture();
    let free = schedule_edit(f.courant, -2_999, "Free", d(12, 5));
    f.db.write(|w| w.create_schedule(&free)).unwrap();

    // Prélevée le 3, deux jours avant la date prévue : pas encore insérée.
    let mut st = bank_statement(vec![bank_line(30, -2_999, "PRLV FREE MOBILE", "F1")]);
    st.lines[0].date = d(12, 3);
    let p = f.db.bank_import_preview(&st, Some(f.courant)).unwrap();
    assert_eq!(p.lines[0].action, LineAction::New);
    let expected = p.lines[0].expected.as_ref().unwrap();
    assert_eq!(
        (expected.date.as_str(), expected.label.as_str()),
        ("2026-12-05", "Free")
    );

    let plan = ImportPlan {
        account_id: f.courant,
        ..ImportPlan::default()
    };
    let out = f.db.write(|w| w.import_bank_statement(&st, &plan)).unwrap();
    assert_eq!((out.created, out.schedules), (1, 1));
    assert_eq!(
        f.db.schedules(d(12, 10)).unwrap()[0].next_date.as_deref(),
        Some("2027-01-05"),
        "l'échéance passe au mois suivant"
    );
    assert_eq!(
        f.db.write(|w| w.insert_due_schedules(d(12, 10)))
            .unwrap()
            .count,
        0
    );
    assert_eq!(amounts_on(&f, -2_999).len(), 1, "pas de doublon");

    // Le mois suivant, l'échéance est insérée d'abord : le relevé s'y relie.
    let jan = NaiveDate::from_ymd_opt(2027, 1, 5).unwrap();
    f.db.write(|w| w.insert_due_schedules(jan)).unwrap();
    let mut st = bank_statement(vec![bank_line(1, -2_999, "PRLV FREE MOBILE", "F2")]);
    st.lines[0].date = NaiveDate::from_ymd_opt(2027, 1, 6).unwrap();
    let p = f.db.bank_import_preview(&st, Some(f.courant)).unwrap();
    assert_eq!(p.lines[0].action, LineAction::Matched);
    assert!(p.lines[0].expected.is_none());
}

// --- Vue par année -----------------------------------------------------------------

#[test]
fn releve_d_une_annee() {
    let mut f = fixture();
    let logement = category_named(&f, "Logement").id;
    let courant = f.courant;
    f.db.write(|w| {
        let mut t = txn(
            courant,
            NaiveDate::from_ymd_opt(2025, 12, 15).unwrap(),
            -5_000,
            Status::Reconciled,
        );
        t.category_id = Some(logement);
        w.insert_transaction(&t)
    })
    .unwrap();

    let years = f.db.years(Some(courant)).unwrap();
    assert_eq!(
        years.iter().map(|y| y.month.as_str()).collect::<Vec<_>>(),
        ["2025", "2026"]
    );
    let y = &years[1];
    // Sans le virement ni l'opération annulée.
    assert_eq!((y.income, y.expense, y.count), (245_000, 97_000, 4));
    assert_eq!(y.state, MonthStateDto::InProgress);
    assert_eq!(years[0].state, MonthStateDto::Reconciled);

    let detail = f.db.year_detail(2026, Some(courant)).unwrap();
    assert_eq!(detail.summary.month, "2026");
    assert_eq!(
        detail.transactions.len(),
        6,
        "toutes les opérations de l'année"
    );
    assert_eq!(
        detail.transactions[0].date, "2026-11-20",
        "la plus récente d'abord"
    );
    assert_eq!(
        detail.transactions.last().unwrap().running_balance,
        95_000 - 9_000
    );
    assert!(detail.bank_check.is_none());
    // Logement : 780 + 40 de la ventilation, comparé aux 50 de l'année d'avant.
    let logement_row = detail
        .categories
        .iter()
        .find(|c| c.name.as_deref() == Some("Logement"))
        .unwrap();
    assert_eq!((logement_row.spent, logement_row.average), (82_000, 5_000));

    // Tous les comptes : le virement entre deux comptes suivis ne compte pas.
    let all = f.db.year_detail(2026, None).unwrap();
    assert_eq!((all.summary.income, all.summary.expense), (245_000, 97_000));
}

// --- Filtre avancé ----------------------------------------------------------------

#[test]
fn filtrer_les_operations() {
    let f = fixture();
    let run = |filter: TransactionFilter| f.db.filter_transactions(&filter).unwrap();
    let all = run(TransactionFilter::default());
    assert_eq!(
        (all.count, all.income, all.expense),
        (4, 245_000, 97_000),
        "sans virements ni opération annulée"
    );
    assert_eq!(all.rows[0].date, "2026-11-04", "les plus récentes d'abord");
    let ids = f.db.filtered_ids(&TransactionFilter::default()).unwrap();
    assert_eq!(ids.len(), all.count as usize, "toutes, pour l'export");

    // Répartition : la ventilation dans chacune de ses catégories.
    let cat = |name: &str| {
        all.categories
            .iter()
            .find(|b| b.name.as_deref() == Some(name))
            .unwrap()
            .clone()
    };
    let names: Vec<Option<&str>> = all.categories.iter().map(|b| b.name.as_deref()).collect();
    assert_eq!(
        names,
        [
            Some("Salaire"),
            Some("Logement"),
            Some("Alimentation"),
            Some("Courses")
        ],
        "par montant, chaque catégorie suivie de ses sous-catégories"
    );
    assert_eq!(
        (cat("Logement").expense, cat("Logement").count),
        (82_000, 2)
    );
    assert_eq!(cat("Alimentation").expense, 15_000);
    assert_eq!(cat("Courses").parent_id, Some(f.alimentation));
    assert_eq!(all.payees.len(), 2, "Supermarché et sans tiers");
    assert_eq!(
        all.payees[0].name, None,
        "sans tiers : le salaire, le plus gros"
    );
    let months: Vec<(&str, i64, i64)> = all
        .months
        .iter()
        .map(|m| (m.month.as_str(), m.income, m.expense))
        .collect();
    assert_eq!(
        months,
        [("2026-10", 0, 9_000), ("2026-11", 245_000, 88_000)]
    );

    // Une catégorie : ses opérations et ses lignes de ventilation.
    let logement = category_named(&f, "Logement").id;
    let r = run(TransactionFilter {
        categories: vec![logement],
        ..TransactionFilter::default()
    });
    assert_eq!((r.count, r.expense), (2, 82_000));
    // Une catégorie principale comprend ses sous-catégories.
    let r = run(TransactionFilter {
        categories: vec![f.alimentation],
        ..TransactionFilter::default()
    });
    assert_eq!((r.count, r.expense), (2, 15_000));

    let r = run(TransactionFilter {
        from: Some(d(11, 1)),
        to: Some(d(11, 30)),
        kind: FlowKind::Expense,
        ..TransactionFilter::default()
    });
    assert_eq!((r.count, r.income, r.expense), (2, 0, 88_000));

    let supermarche: Id =
        f.db.conn
            .query_row(
                "SELECT id FROM payees WHERE name = 'Supermarché'",
                [],
                |r| r.get(0),
            )
            .unwrap();
    let by = |filter: TransactionFilter| run(filter).count;
    assert_eq!(
        by(TransactionFilter {
            payees: vec![supermarche],
            ..TransactionFilter::default()
        }),
        1
    );
    assert_eq!(
        by(TransactionFilter {
            text: "AMPOULES".into(),
            ..TransactionFilter::default()
        }),
        1,
        "description d'une ligne de ventilation"
    );
    assert_eq!(
        by(TransactionFilter {
            min_amount: Some(Money::from_cents(50_000)),
            ..TransactionFilter::default()
        }),
        2
    );
    assert_eq!(
        by(TransactionFilter {
            include_transfers: true,
            ..TransactionFilter::default()
        }),
        6,
        "les deux moitiés du virement"
    );
    assert_eq!(
        by(TransactionFilter {
            statuses: vec![Status::Reconciled],
            ..TransactionFilter::default()
        }),
        2
    );
    assert_eq!(
        by(TransactionFilter {
            uncategorized: true,
            ..TransactionFilter::default()
        }),
        0
    );
    assert_eq!(
        by(TransactionFilter {
            accounts: vec![f.livret],
            ..TransactionFilter::default()
        }),
        0,
        "le livret n'a qu'un virement"
    );
}

// --- Budget -------------------------------------------------------------------------

#[test]
fn budget_du_mois_et_de_l_annee() {
    let mut f = fixture();
    let alim = f.alimentation;
    let logement = category_named(&f, "Logement").id;
    let today = d(11, 30);
    f.db.write(|w| w.set_category_budget(alim, 2026, None, Money::from_cents(10_000)))
        .unwrap();

    let nov = f.db.budget_view(2026, Some(11), today).unwrap();
    assert_eq!(nov.lines.len(), 1);
    let l = &nov.lines[0];
    assert_eq!(
        (l.name.as_str(), l.budget, l.spent),
        ("Alimentation", 10_000, 6_000)
    );
    assert!(l.same_every_month);
    // Hors budget : le logement (ventilation comprise).
    assert_eq!(nov.unbudgeted.len(), 1);
    assert_eq!(nov.unbudgeted[0].name.as_deref(), Some("Logement"));
    assert_eq!(nov.unbudgeted_spent, 82_000);
    let alim_cat = nov.categories.iter().find(|c| c.id == alim).unwrap();
    assert!(alim_cat.budgeted);
    assert_eq!(
        alim_cat.monthly_average, 750,
        "9 000 en octobre, sur 12 mois"
    );
    assert!(
        !nov.categories
            .iter()
            .any(|c| c.name == "Salaire" || c.name == "Courses"),
        "catégories principales de dépense seulement"
    );

    let year = f.db.budget_view(2026, None, today).unwrap();
    let l = &year.lines[0];
    assert_eq!(
        (l.budget, l.spent, l.budget_to_date),
        (120_000, 15_000, 110_000)
    );

    // Un mois différent des autres.
    f.db.write(|w| w.set_category_budget(alim, 2026, Some(11), Money::from_cents(20_000)))
        .unwrap();
    let nov = f.db.budget_view(2026, Some(11), today).unwrap();
    assert_eq!(nov.lines[0].budget, 20_000);
    assert!(!nov.lines[0].same_every_month);

    // Budget annuel réparti sur 12 mois, au centime.
    f.db.write(|w| w.set_yearly_budget(logement, 2026, Money::from_cents(120_005)))
        .unwrap();
    let year = f.db.budget_view(2026, None, today).unwrap();
    let l = year
        .lines
        .iter()
        .find(|l| l.category_id == logement)
        .unwrap();
    assert_eq!(l.budget, 120_005);
    assert_eq!(
        f.db.budget_view(2026, Some(1), today).unwrap().lines[0].budget,
        10_000
    );

    // Refus : sous-catégorie, revenu, montant négatif.
    let courses = category_named(&f, "Alimentation:Courses").id;
    let salaire = category_named(&f, "Salaire").id;
    let refuse = |f: &mut Fixture, id: Id, cents: i64| {
        f.db.write(|w| w.set_category_budget(id, 2026, None, Money::from_cents(cents)))
            .is_err()
    };
    assert!(refuse(&mut f, courses, 100));
    assert!(refuse(&mut f, salaire, 100));
    assert!(refuse(&mut f, alim, -100));

    // Zéro pour un mois le retire ; « retirer » vide l'année.
    f.db.write(|w| w.set_category_budget(alim, 2026, Some(11), Money::ZERO))
        .unwrap();
    let nov = f.db.budget_view(2026, Some(11), today).unwrap();
    assert!(nov.lines.iter().all(|l| l.category_id != alim));
    f.db.write(|w| w.remove_category_budget(alim, 2026))
        .unwrap();
    let year = f.db.budget_view(2026, None, today).unwrap();
    assert!(year.lines.iter().all(|l| l.category_id != alim));
}

// --- Règles de virement ------------------------------------------------------------

/// Une opération avec son libellé de banque.
fn labelled(account: Id, date: NaiveDate, cents: i64, label: &str) -> NewTransaction {
    let mut t = txn(account, date, cents, Status::None);
    t.memo = Some(label.into());
    t.raw_label = t.memo.clone();
    t
}

fn ops_of(f: &Fixture, account: Id) -> Vec<crate::SnapTransaction> {
    f.db.snapshot()
        .unwrap()
        .transactions
        .into_iter()
        .filter(|t| t.account_id == account)
        .collect()
}

#[test]
fn regle_de_virement_appliquee() {
    let mut f = fixture();
    let (courant, livret) = (f.courant, f.livret);
    // Octobre : la contrepartie est déjà dans le livret, deux jours plus tard.
    let (oct, nov, already) =
        f.db.write(|w| {
            let oct = w.insert_transaction(&labelled(
                courant,
                d(10, 12),
                -15_000,
                "VIR EPARGNE MENSUELLE",
            ))?;
            let nov = w.insert_transaction(&labelled(
                courant,
                d(11, 12),
                -15_000,
                "VIR EPARGNE MENSUELLE",
            ))?;
            let already = w.insert_transaction(&labelled(livret, d(10, 14), 15_000, "VIR RECU"))?;
            Ok((oct, nov, already))
        })
        .unwrap();
    let before = ops_of(&f, livret).len();

    let mut edit = rule_edit("epargne mensuelle", None);
    edit.transfer_account_id = Some(livret);
    let preview = f.db.rule_preview(&edit).unwrap();
    assert_eq!((preview.matched, preview.changed), (2, 2));
    assert!(
        preview
            .lines
            .iter()
            .all(|l| l.new_transfer.as_deref() == Some("Livret"))
    );

    assert_eq!(f.db.write(|w| w.apply_rule(&edit)).unwrap(), 2);
    let ops = ops_of(&f, livret);
    assert_eq!(ops.len(), before + 1, "une seule contrepartie créée");
    let pair = |id: Id| {
        ops_of(&f, courant)
            .into_iter()
            .find(|t| t.id == id)
            .unwrap()
    };
    assert_eq!(
        pair(oct).transfer_id,
        Some(already),
        "relié à l'opération existante"
    );
    let created = ops
        .iter()
        .find(|t| Some(t.id) == pair(nov).transfer_id)
        .unwrap();
    assert_eq!((created.date, created.amount.cents()), (d(11, 12), 15_000));
    assert_eq!(
        pair(nov).category_id,
        None,
        "un virement n'a pas de catégorie"
    );
    assert_eq!(pair(nov).payment, Payment::InternalTransfer);

    // Appliquée une deuxième fois : rien ne change.
    assert_eq!(f.db.write(|w| w.apply_rule(&edit)).unwrap(), 0);
    assert_eq!(ops_of(&f, livret).len(), before + 1);

    // Une règle vers le compte de l'opération elle-même ne fait rien.
    let mut own = rule_edit("epargne mensuelle", None);
    own.transfer_account_id = Some(courant);
    let mut t = labelled(courant, d(11, 15), -500, "EPARGNE MENSUELLE BIS");
    t.category_id = None;
    f.db.write(|w| w.insert_transaction(&t)).unwrap();
    assert_eq!(f.db.rule_preview(&own).unwrap().changed, 0);
}

#[test]
fn regle_de_virement_a_l_import_des_deux_comptes() {
    let mut f = fixture();
    let (courant, livret) = (f.courant, f.livret);
    let mut edit = rule_edit("vir epargne", None);
    edit.transfer_account_id = Some(livret);
    f.db.write(|w| w.create_rule(&edit)).unwrap();

    // Relevé du compte courant : la ligne devient un virement vers le livret.
    let st = bank_statement(vec![bank_line(12, -15_000, "VIR EPARGNE", "E1")]);
    let p = f.db.bank_import_preview(&st, Some(courant)).unwrap();
    assert_eq!(p.lines[0].transfer_account.as_deref(), Some("Livret"));
    assert_eq!(p.lines[0].category, None);
    let plan = ImportPlan {
        account_id: courant,
        ..ImportPlan::default()
    };
    let out = f.db.write(|w| w.import_bank_statement(&st, &plan)).unwrap();
    assert_eq!((out.created, out.transfers), (1, 1));
    let counterpart = ops_of(&f, livret)
        .into_iter()
        .find(|t| t.date == d(11, 12) && t.amount.cents() == 15_000)
        .expect("contrepartie créée dans le livret");
    assert!(counterpart.transfer_id.is_some());

    // Relevé du livret : la ligne reconnaît la contrepartie, pas de doublon.
    let mut livret_st = bank_statement(vec![bank_line(12, 15_000, "VIR RECU EPARGNE", "L1")]);
    livret_st.account_ref = "ofx:1:2:000999".into();
    let p = f.db.bank_import_preview(&livret_st, Some(livret)).unwrap();
    assert_eq!(p.lines[0].action, LineAction::Matched);
    assert_eq!(p.lines[0].existing.as_ref().unwrap().id, counterpart.id);
    let before = ops_of(&f, livret).len();
    let plan = ImportPlan {
        account_id: livret,
        ..ImportPlan::default()
    };
    f.db.write(|w| w.import_bank_statement(&livret_st, &plan))
        .unwrap();
    assert_eq!(ops_of(&f, livret).len(), before, "aucun doublon");
}

#[test]
fn regle_proposee_depuis_un_virement() {
    let f = fixture();
    let transfer = ops_of(&f, f.courant)
        .into_iter()
        .find(|t| t.transfer_id.is_some())
        .unwrap();
    let draft = f.db.rule_draft(transfer.id).unwrap();
    assert_eq!(draft.transfer_account_id, Some(f.livret));
}

// --- Base d'une version plus récente ----------------------------------------------

#[test]
fn base_d_une_version_plus_recente() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("releveo.db");
    drop(Database::open(&path).unwrap());
    {
        let conn = rusqlite::Connection::open(&path).unwrap();
        conn.pragma_update(None, "user_version", SCHEMA_VERSION + 1)
            .unwrap();
    }
    match Database::open(&path) {
        Err(DbError::TooNew { found, supported }) => {
            assert_eq!((found, supported), (SCHEMA_VERSION + 1, SCHEMA_VERSION));
        }
        other => panic!("attendu TooNew, obtenu {:?}", other.map(|_| ())),
    }
    // Rien n'a été modifié.
    let conn = rusqlite::Connection::open(&path).unwrap();
    let v: u32 = conn
        .pragma_query_value(None, "user_version", |r| r.get(0))
        .unwrap();
    assert_eq!(v, SCHEMA_VERSION + 1);
}

// --- Rapprochement par relevé ------------------------------------------------------

fn releve(f: &Fixture, start_balance: i64, end_balance: i64) -> StatementBalances {
    StatementBalances {
        account_id: f.courant,
        // Ancien solde au 11 octobre : le relevé couvre le 12 octobre au 11 novembre.
        start_on: d(10, 11),
        start_balance,
        end_on: d(11, 11),
        end_balance,
    }
}

#[test]
fn rapprocher_un_releve_juste() {
    let mut f = fixture();
    // Au 11 octobre : 1 000 − 90 ; puis salaire, loyer, courses ventilées.
    let s = releve(&f, 91_000, 248_000);
    let c = f.db.statement_check(&s).unwrap();
    assert_eq!((c.start_balance, c.end_balance), (91_000, 248_000));
    assert_eq!((c.credits, c.debits), (245_000, 88_000));
    assert_eq!((c.count, c.to_reconcile), (3, 2), "l'annulée ne compte pas");
    assert!(c.matches() && c.hints.is_empty());

    assert_eq!(f.db.write(|w| w.reconcile_statement(&s)).unwrap(), 2);
    let c = f.db.statement_check(&s).unwrap();
    assert_eq!(c.to_reconcile, 0);
    let novembre = f.db.month_detail(ym(11), Some(f.courant)).unwrap();
    let virement = novembre
        .transactions
        .iter()
        .find(|t| t.date == "2026-11-20")
        .unwrap();
    assert_eq!(virement.status, "none", "hors du relevé : pas rapprochée");

    // Le relevé suivant part du nouveau solde, à sa date.
    let next = f.db.statement_start(f.courant).unwrap();
    assert_eq!(next.start_on.as_deref(), Some("2026-11-11"));
    assert_eq!(next.start_balance, Some(248_000));
}

#[test]
fn releve_avec_un_ecart() {
    let mut f = fixture();
    // La banque a 15,00 de moins à la fin : une sortie manque dans Releveo.
    let s = releve(&f, 91_000, 248_000 - 1_500);
    let c = f.db.statement_check(&s).unwrap();
    assert!(!c.matches());
    assert_eq!((c.start_gap, c.end_gap, c.period_gap), (0, -1_500, -1_500));
    assert_eq!(c.hints.len(), 1);
    assert_eq!(
        (c.hints[0].kind, c.hints[0].amount),
        (HintKind::Missing, -1_500)
    );
    assert!(f.db.write(|w| w.reconcile_statement(&s)).is_err());

    // La banque a crédité 780 que Releveo a en sortie : 1 560 de plus à la banque.
    let c =
        f.db.statement_check(&releve(&f, 91_000, 248_000 + 156_000))
            .unwrap();
    assert_eq!(c.hints[0].kind, HintKind::WrongSign);
    assert_eq!(c.hints[0].ops[0].amount, -78_000);

    // Écart au début seulement : rien à chercher dans la période.
    let c = f.db.statement_check(&releve(&f, 90_000, 247_000)).unwrap();
    assert_eq!((c.start_gap, c.period_gap), (-1_000, 0));
    assert!(c.hints.is_empty() && !c.matches());

    // L'ancien solde inclut les opérations de son jour : le salaire du 1er
    // novembre n'est pas dans le relevé qui commence le 2.
    let mut s = releve(&f, 91_000 + 245_000, 248_000);
    s.start_on = d(11, 1);
    let c = f.db.statement_check(&s).unwrap();
    assert!(c.matches());
    assert_eq!((c.count, c.credits), (2, 0));

    let mut s = releve(&f, 91_000, 248_000);
    s.end_on = d(10, 1);
    assert!(f.db.statement_check(&s).is_err(), "fin avant le début");
}

// --- Courbe du solde ----------------------------------------------------------------

#[test]
fn courbe_du_solde() {
    let mut f = fixture();
    let courant = f.courant;
    f.db.conn
        .execute(
            "UPDATE accounts SET overdraft_limit = -100000 WHERE id = ?1",
            [courant],
        )
        .unwrap();
    f.db.write(|w| w.insert_transaction(&txn(courant, d(11, 25), -400_000, Status::None)))
        .unwrap();
    f.db.write(|w| w.create_schedule(&schedule_edit(courant, -78_000, "Loyer", d(12, 2))))
        .unwrap();
    let today = d(11, 30);
    let points = |h: &BalanceHistory, forecast: bool| -> Vec<(String, i64)> {
        h.points
            .iter()
            .filter(|p| p.forecast == forecast)
            .map(|p| (p.date.clone(), p.balance))
            .collect()
    };
    let p = |date: &str, cents: i64| (date.to_owned(), cents);

    let q = BalanceQuery {
        account: Some(courant),
        from: Some(d(10, 1)),
        to: None,
        forecast_months: 0,
    };
    let h = f.db.balance_history(&q, today).unwrap();
    // L'opération annulée du 6 novembre ne compte pas.
    assert_eq!(
        points(&h, false),
        [
            p("2026-10-01", 100_000),
            p("2026-10-10", 91_000),
            p("2026-11-01", 336_000),
            p("2026-11-02", 258_000),
            p("2026-11-04", 248_000),
            p("2026-11-20", 228_000),
            p("2026-11-25", -172_000),
        ]
    );
    assert!(points(&h, true).is_empty());
    assert_eq!(h.overdraft, Some(-100_000));
    assert_eq!(
        h.days_below, 1,
        "la courbe s'arrête à la dernière opération, le 25 novembre"
    );
    assert_eq!(h.lowest.as_ref().unwrap().balance, -172_000);

    // Deux mois de prévision : le loyer du 2 décembre et du 2 janvier.
    let h =
        f.db.balance_history(
            &BalanceQuery {
                forecast_months: 2,
                ..q
            },
            today,
        )
        .unwrap();
    assert_eq!(
        points(&h, true),
        [
            p("2026-12-01", -172_000),
            p("2026-12-02", -250_000),
            p("2027-01-02", -328_000),
            p("2027-01-30", -328_000),
        ]
    );
    assert_eq!(h.forecast_days_below, 61);
    assert_eq!(h.forecast_lowest.as_ref().unwrap().balance, -328_000);

    // Une période passée : pas de prévision.
    let h =
        f.db.balance_history(
            &BalanceQuery {
                to: Some(d(10, 31)),
                forecast_months: 2,
                ..q
            },
            today,
        )
        .unwrap();
    assert!(points(&h, true).is_empty());
    assert_eq!(h.points.last().unwrap().date, "2026-10-31");

    // Tous les comptes suivis : le virement du 20 novembre s'annule.
    let h =
        f.db.balance_history(
            &BalanceQuery {
                account: None,
                from: Some(d(11, 19)),
                to: None,
                forecast_months: 0,
            },
            today,
        )
        .unwrap();
    assert_eq!(
        points(&h, false),
        [p("2026-11-19", 748_000), p("2026-11-25", 348_000),]
    );
    assert_eq!(h.overdraft, None);
}

// --- Registre : drapeaux, en attente, vérifications ----------------------------------

#[test]
fn drapeaux_et_operations_en_attente() {
    use releveo_core::model::Flag;
    let mut f = fixture();
    let courant = f.courant;
    let detail = f.db.month_detail(ym(11), Some(courant)).unwrap();
    let loyer = detail
        .transactions
        .iter()
        .find(|t| t.amount == -78_000)
        .unwrap()
        .id;

    assert_eq!(
        f.db.write(|w| w.set_flag(&[loyer], Some(Flag::Orange)))
            .unwrap(),
        1
    );
    let flagged =
        f.db.filter_transactions(&TransactionFilter {
            flagged: true,
            ..TransactionFilter::default()
        })
        .unwrap();
    assert_eq!(
        flagged.rows.iter().map(|t| t.id).collect::<Vec<_>>(),
        [loyer]
    );
    assert_eq!(flagged.rows[0].flag.as_deref(), Some("orange"));
    f.db.write(|w| w.set_flag(&[loyer], None)).unwrap();
    let row = f.db.month_detail(ym(11), Some(courant)).unwrap();
    assert!(row.transactions.iter().all(|t| t.flag.is_none()));

    // Une opération en attente ne compte pas, jusqu'à son approbation.
    let before = f.db.accounts(d(11, 30)).unwrap()[0].balance_today;
    let mut t = txn(courant, d(11, 10), -1_000, Status::None);
    t.pending = true;
    let id = f.db.write(|w| w.insert_transaction(&t)).unwrap();
    assert_eq!(f.db.accounts(d(11, 30)).unwrap()[0].balance_today, before);
    assert_eq!(f.db.write(|w| w.approve_pending(&[id])).unwrap(), 1);
    assert_eq!(
        f.db.accounts(d(11, 30)).unwrap()[0].balance_today,
        before - 1_000
    );
    assert_eq!(
        f.db.write(|w| w.approve_pending(&[id])).unwrap(),
        0,
        "déjà approuvée"
    );
}

#[test]
fn verifier_un_compte() {
    let mut f = fixture();
    let courant = f.courant;
    let logement = category_named(&f, "Logement").id;
    let salaire = category_named(&f, "Salaire").id;
    let ids =
        f.db.write(|w| {
            // Le loyer du 2 novembre, saisi une deuxième fois le 3.
            let double = w.insert_transaction(&txn(courant, d(11, 3), -78_000, Status::None))?;
            // Deux cafés le même jour, importés avec des références différentes.
            let mut a = txn(courant, d(11, 12), -250, Status::None);
            a.bank_ref = Some("X1".into());
            let mut b = a.clone();
            b.bank_ref = Some("X2".into());
            w.insert_transaction(&a)?;
            w.insert_transaction(&b)?;
            // Une entrée rangée en Logement, une sortie rangée en Salaire.
            let mut refund = txn(courant, d(11, 15), 3_000, Status::None);
            refund.category_id = Some(logement);
            let refund = w.insert_transaction(&refund)?;
            let mut wrong = txn(courant, d(11, 16), -2_000, Status::None);
            wrong.category_id = Some(salaire);
            let wrong = w.insert_transaction(&wrong)?;
            Ok((double, refund, wrong))
        })
        .unwrap();
    let (double, refund, wrong) = ids;

    let c = f.db.account_checks(courant).unwrap();
    assert_eq!(
        c.duplicates.len(),
        1,
        "les cafés aux références différentes ne comptent pas"
    );
    let pair = &c.duplicates[0];
    assert_eq!(
        (pair.first.id, pair.second.amount, pair.days_apart),
        (double, -78_000, 1)
    );
    let mut signs: Vec<Id> = c.wrong_sign.iter().map(|o| o.id).collect();
    signs.sort_unstable();
    assert_eq!(signs, [refund, wrong]);

    f.db.write(|w| w.ignore_duplicate(pair.second.id, pair.first.id))
        .unwrap();
    f.db.write(|w| w.ignore_wrong_sign(refund)).unwrap();
    let c = f.db.account_checks(courant).unwrap();
    assert!(c.duplicates.is_empty());
    assert_eq!(
        c.wrong_sign.iter().map(|o| o.id).collect::<Vec<_>>(),
        [wrong]
    );
}

// --- Virements : contrepartie existante, vérification ------------------------------

#[test]
fn virement_relie_a_l_operation_existante() {
    let mut f = fixture();
    let (courant, livret) = (f.courant, f.livret);
    // Le versement est déjà dans le livret (relevé importé), le 12.
    let deposit =
        f.db.write(|w| w.insert_transaction(&txn(livret, d(11, 12), 15_000, Status::Cleared)))
            .unwrap();
    let candidates =
        f.db.transfer_candidates(livret, -15_000, "2026-11-11", None)
            .unwrap();
    assert_eq!(
        candidates.iter().map(|c| c.id).collect::<Vec<_>>(),
        [deposit]
    );
    assert!(
        f.db.transfer_candidates(livret, -15_000, "2026-10-01", None)
            .unwrap()
            .is_empty(),
        "trop loin en date"
    );

    let before = ops_of(&f, livret).len();
    let mut e = edit(courant, 11, -15_000, Some("Épargne"));
    e.transfer_account_id = Some(livret);
    e.link_to = Some(deposit);
    let id = f.db.write(|w| w.create_transaction(&e)).unwrap();
    assert_eq!(
        ops_of(&f, livret).len(),
        before,
        "rien de créé dans le livret"
    );
    let linked = ops_of(&f, livret)
        .into_iter()
        .find(|t| t.id == deposit)
        .unwrap();
    assert_eq!(linked.transfer_id, Some(id));
    assert_eq!(linked.payment, Payment::InternalTransfer);

    // Montants non opposés : refusé, et rien n'est écrit.
    let other =
        f.db.write(|w| w.insert_transaction(&txn(livret, d(11, 12), 9_000, Status::None)))
            .unwrap();
    let mut e = edit(courant, 11, -15_000, None);
    e.transfer_account_id = Some(livret);
    e.link_to = Some(other);
    assert!(f.db.write(|w| w.create_transaction(&e)).is_err());
}

#[test]
fn verifier_les_virements() {
    let mut f = fixture();
    let (courant, livret) = (f.courant, f.livret);
    let half = |f: &Fixture, account: Id| {
        ops_of(f, account)
            .into_iter()
            .find(|t| t.transfer_id.is_some())
            .unwrap()
    };
    let (out, inn) = (half(&f, courant), half(&f, livret));
    assert!(
        f.db.transfer_issues(None).unwrap().is_empty(),
        "le portefeuille de test est sain"
    );

    // Une moitié seule, avec sa contrepartie possible dans le livret.
    let (orphan, candidate, stray) =
        f.db.write(|w| {
            let mut t = txn(courant, d(11, 22), -5_000, Status::None);
            t.payment = Payment::InternalTransfer;
            let orphan = w.insert_transaction(&t)?;
            let candidate = w.insert_transaction(&txn(livret, d(11, 23), 5_000, Status::None))?;
            // Une opération qui pointe vers une moitié déjà reliée ailleurs.
            let stray = w.insert_transaction(&txn(livret, d(11, 24), 1_000, Status::None))?;
            w.tx.execute(
                "UPDATE transactions SET transfer_id = ?2 WHERE id = ?1",
                [stray, out.id],
            )?;
            // Le montant d'une moitié modifié à la main.
            w.tx.execute(
                "UPDATE transactions SET amount = 19000 WHERE id = ?1",
                [inn.id],
            )?;
            Ok((orphan, candidate, stray))
        })
        .unwrap();

    let issues = f.db.transfer_issues(Some(courant)).unwrap();
    let kinds: Vec<(TransferIssueKind, Id)> = issues.iter().map(|i| (i.kind, i.op.id)).collect();
    assert!(kinds.contains(&(TransferIssueKind::Orphan, orphan)));
    assert!(kinds.contains(&(TransferIssueKind::Amount, out.id)));
    assert!(kinds.contains(&(TransferIssueKind::Broken, stray)));
    let o = issues.iter().find(|i| i.op.id == orphan).unwrap();
    assert_eq!(o.candidate.as_ref().map(|c| c.id), Some(candidate));

    f.db.write(|w| w.link_as_transfer(orphan, candidate))
        .unwrap();
    f.db.write(|w| w.align_transfer_amount(out.id)).unwrap();
    f.db.write(|w| w.unlink_transfer(stray)).unwrap();
    assert!(f.db.transfer_issues(None).unwrap().is_empty());
    let inn = ops_of(&f, livret)
        .into_iter()
        .find(|t| t.id == inn.id)
        .unwrap();
    assert_eq!(inn.amount.cents(), 20_000);
}
