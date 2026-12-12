//! Import et export CSV des catégories, des tiers et du budget.

use releveo_core::Money;
use releveo_core::model::{CategoryKind, Payment};
use releveo_db::{Database, PayeeEdit};
use releveo_import::lists::{
    budget_csv, categories_csv, import_budget, import_categories, import_payees, payees_csv,
};

fn source() -> Database {
    let mut db = Database::open_in_memory().unwrap();
    db.write(|w| {
        let alim = w.create_category("Alimentation", None, CategoryKind::Expense)?;
        let courses = w.create_category("Courses", Some(alim), CategoryKind::Expense)?;
        w.create_category("Salaire", None, CategoryKind::Income)?;
        let p = w.payee_by_name("Carrefour")?;
        w.update_payee(
            p,
            &PayeeEdit {
                name: "Carrefour".into(),
                hidden: false,
                default_category_id: Some(courses),
                default_payment: Some(Payment::DebitCard),
            },
        )?;
        w.payee_by_name("Employeur")?;
        w.set_category_budget(alim, 2026, Some(3), Money::from_cents(30_000))?;
        Ok(())
    })
    .unwrap();
    db
}

#[test]
fn exporter_puis_reimporter_les_listes() {
    let src = source();
    let snap = src.snapshot().unwrap();
    let cats = categories_csv(&snap);
    let payees = payees_csv(&snap);
    let budget = budget_csv(&snap);
    assert!(cats.starts_with('\u{feff}'));
    assert!(cats.contains("Alimentation;Courses;Dépense\r\n"));
    assert!(payees.contains("Carrefour;Alimentation / Courses;Carte bancaire\r\n"));
    assert!(budget.contains("2026;3;Alimentation;300,00\r\n"));

    let mut dst = Database::open_in_memory().unwrap();
    let options = dst.category_options().unwrap();
    let r = dst
        .write(|w| import_categories(w, &cats, &options))
        .unwrap();
    assert_eq!((r.added, r.existing), (3, 0));
    // Deuxième import : rien de nouveau.
    let options = dst.category_options().unwrap();
    let r = dst
        .write(|w| import_categories(w, &cats, &options))
        .unwrap();
    assert_eq!((r.added, r.existing), (0, 3));
    let options = dst.category_options().unwrap();
    assert!(
        options
            .iter()
            .any(|c| c.full_name == "Salaire" && c.kind == "income")
    );

    let existing = dst.payee_options().unwrap();
    let r = dst
        .write(|w| import_payees(w, &payees, &existing, &options))
        .unwrap();
    assert_eq!((r.added, r.existing), (2, 0));
    let carrefour = dst
        .payee_options()
        .unwrap()
        .into_iter()
        .find(|p| p.name == "Carrefour")
        .unwrap();
    let courses = options
        .iter()
        .find(|c| c.full_name == "Alimentation:Courses")
        .unwrap();
    assert_eq!(carrefour.default_category_id, Some(courses.id));
    assert_eq!(carrefour.default_payment.as_deref(), Some("debit_card"));

    let r = dst.write(|w| import_budget(w, &budget, &options)).unwrap();
    assert_eq!((r.added, r.skipped.len()), (1, 0));
    let view = dst
        .budget_view(
            2026,
            Some(3),
            chrono::NaiveDate::from_ymd_opt(2026, 3, 15).unwrap(),
        )
        .unwrap();
    assert_eq!(view.total_budget, 30_000);

    // Lignes illisibles : ignorées, avec la raison.
    let bad = "Année;Mois;Catégorie;Montant\n2026;3;Inconnue;10\nxx;1;Alimentation;5\n";
    let r = dst.write(|w| import_budget(w, bad, &options)).unwrap();
    assert_eq!(r.added, 0);
    assert_eq!(r.skipped.len(), 2);
    assert!(r.skipped[0].starts_with("ligne 2"));
}
