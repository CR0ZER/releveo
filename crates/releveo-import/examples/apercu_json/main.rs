//! Génère les réponses des commandes pour l'aperçu de l'interface dans un
//! navigateur, sans Tauri ni vraies données :
//!
//! - `src/dev/apercu.json` : le portefeuille FICTIF des tests
//!   (`tests/fixtures/exemple.xhb`), avec ses cas particuliers (`?apercu`) ;
//! - `src/dev/vitrine.json` : un portefeuille inventé de quinze mois, pour les
//!   captures du README (`?apercu=vitrine`, voir `vitrine.rs`).
//!
//!     cargo run -p releveo-import --example apercu_json

mod vitrine;

use std::collections::BTreeMap;

use chrono::NaiveDate;
use releveo_core::model::YearMonth;
use releveo_db::Database;
use releveo_import::import_homebank;
use serde_json::{Value, json};

fn main() {
    // Portefeuille des tests.
    let today = NaiveDate::from_ymd_opt(2026, 11, 30).unwrap();
    let mut db = Database::open_in_memory().unwrap();
    let report = import_homebank(
        &mut db,
        include_str!("../../tests/fixtures/exemple.xhb"),
        today,
    )
    .unwrap();
    // Budget d'exemple : Alimentation et Logement chaque mois.
    {
        let cats = db.category_options().unwrap();
        let id = |name: &str| cats.iter().find(|c| c.full_name == name).map(|c| c.id);
        db.write(|w| {
            if let Some(alim) = id("Alimentation") {
                w.set_category_budget(alim, 2026, None, releveo_core::Money::from_cents(30_000))?;
            }
            if let Some(logement) = id("Logement") {
                w.set_category_budget(
                    logement,
                    2026,
                    None,
                    releveo_core::Money::from_cents(80_000),
                )?;
            }
            Ok(())
        })
        .unwrap();
    }
    let bank = bank_import(
        &db,
        (
            "exemple.ofx",
            include_bytes!("../../tests/fixtures/exemple.ofx"),
        ),
    );
    write("apercu.json", wallet(&db, today, json!(report), bank), true);

    // Portefeuille vitrine.
    let v = vitrine::Vitrine::new();
    let today = vitrine::today();
    let mut db = Database::open_in_memory().unwrap();
    let report = import_homebank(&mut db, &v.xhb(None), today).unwrap();
    // L'écran d'import montre le relevé de novembre tel qu'il arrive, avant
    // que la fin du mois soit saisie.
    let mut before = Database::open_in_memory().unwrap();
    import_homebank(
        &mut before,
        &v.xhb(NaiveDate::from_ymd_opt(2026, 11, 20)),
        today,
    )
    .unwrap();
    let ofx = v.ofx_novembre();
    let bank = bank_import(&before, ("Releve_novembre_2026.ofx", &ofx));
    let mut out = wallet(&db, today, json!(report), bank);
    let courant = &db.accounts(today).unwrap()[0];
    out["bankCheck"] = json!({
        "date": "2026-11-30",
        "bankBalance": courant.balance_today,
        "pointedBalance": courant.balance_cleared,
    });
    // Compact : le fichier sert seulement à l'aperçu, et il est gros.
    write("vitrine.json", out, false);
}

/// Aperçu de l'import des relevés (OFX donné, CSV et QIF des tests) : compte
/// à choisir (ou reconnu), puis le premier compte.
fn bank_import(db: &Database, ofx_file: (&str, &[u8])) -> Value {
    let accounts = db
        .accounts(NaiveDate::from_ymd_opt(2026, 11, 30).unwrap())
        .unwrap();
    let ofx = releveo_import::parse_ofx(ofx_file.1).unwrap();
    let qif = releveo_import::parse_qif(include_bytes!("../../tests/fixtures/money.qif")).unwrap();
    let livret =
        releveo_import::parse_qif(include_bytes!("../../tests/fixtures/money-livret.qif")).unwrap();
    let csv_file =
        releveo_import::csv::CsvFile::new(include_bytes!("../../tests/fixtures/banque-a.csv"));
    let detection = csv_file.detect().unwrap();
    let csv_read = csv_file
        .statement(&detection.mapping, format!("csv:{}", detection.signature))
        .unwrap();
    let csv_preview = csv_file.preview(&detection.mapping);
    let csv_setup = json!({
        "mapping": detection.mapping,
        "columns": csv_preview.columns,
        "sample": csv_preview.sample,
        "ignored": csv_read.ignored,
        "remembered": false,
        "error": null,
    });
    let preview = |file: &str,
                   format: &str,
                   statements: &[releveo_core::bank::BankStatement],
                   account,
                   csv: &Value| {
        json!({
            "fileName": file,
            "format": format,
            "statements": statements
                .iter()
                .map(|st| db.bank_import_preview(st, account).unwrap())
                .collect::<Vec<_>>(),
            "csv": csv,
        })
    };
    let courant = Some(accounts[0].id);
    let csv_statements = [csv_read.statement];
    json!({
        "exemple.ofx": {
            "auto": preview(ofx_file.0, "OFX", &ofx, None, &Value::Null),
            "courant": preview(ofx_file.0, "OFX", &ofx, courant, &Value::Null),
        },
        "banque-a.csv": {
            "auto": preview("banque-a.csv", "CSV", &csv_statements, None, &csv_setup),
            "courant": preview("banque-a.csv", "CSV", &csv_statements, courant, &csv_setup),
        },
        "money.qif": {
            "auto": preview("money.qif", "QIF", &qif, None, &Value::Null),
            "courant": preview("money.qif", "QIF", &qif, courant, &Value::Null),
        },
        "money-livret.qif": {
            "auto": preview("money-livret.qif", "QIF", &livret, None, &Value::Null),
            "courant": preview("money-livret.qif", "QIF", &livret, courant, &Value::Null),
        },
    })
}

/// Les réponses de toutes les commandes en lecture pour un portefeuille.
fn wallet(db: &Database, today: NaiveDate, report: Value, bank_import: Value) -> Value {
    let accounts = db.accounts(today).unwrap();
    let ids = || std::iter::once(None).chain(accounts.iter().map(|a| Some(a.id)));

    let mut months: BTreeMap<String, Value> = BTreeMap::new();
    let mut details: BTreeMap<String, Value> = BTreeMap::new();
    for id in ids() {
        let key = id.map_or("null".to_owned(), |i| i.to_string());
        let list = db.months(id).unwrap();
        for m in &list {
            let detail = db
                .month_detail(m.month.parse::<YearMonth>().unwrap(), id)
                .unwrap();
            details.insert(format!("{}|{key}", m.month), json!(detail));
        }
        months.insert(key, json!(list));
    }

    // Années de chaque compte (et de tous), et leur détail.
    let mut years: BTreeMap<String, Value> = BTreeMap::new();
    let mut year_details: BTreeMap<String, Value> = BTreeMap::new();
    for id in ids() {
        let key = id.map_or("null".to_owned(), |i| i.to_string());
        let found = db.years(id).unwrap();
        for y in &found {
            year_details.insert(
                format!("{}|{key}", y.month),
                json!(db.year_detail(y.month.parse().unwrap(), id).unwrap()),
            );
        }
        years.insert(key, json!(found));
    }

    json!({
        "today": today.to_string(),
        "budget": {
            "month": db.budget_view(2026, Some(11), today).unwrap(),
            "year": db.budget_view(2026, None, today).unwrap(),
        },
        "years": years,
        "yearDetail": year_details,
        "walletStats": db.stats().unwrap(),
        "accounts": accounts,
        "months": months,
        "monthDetail": details,
        "importReport": report,
        "categories": db.category_options().unwrap(),
        "rules": db.rules_admin().unwrap(),
        "payees": db.payee_options().unwrap(),
        "categoriesAdmin": db.categories_admin().unwrap(),
        "tagsAdmin": db.tags_admin().unwrap(),
        "accountsAdmin": db.accounts_admin().unwrap(),
        "bankImport": bank_import,
    })
}

fn write(name: &str, out: Value, pretty: bool) {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../src/dev")
        .join(name);
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    let text = if pretty {
        serde_json::to_string_pretty(&out)
    } else {
        serde_json::to_string(&out)
    };
    std::fs::write(&path, text.unwrap() + "\n").unwrap();
    println!("écrit : {}", path.display());
}
