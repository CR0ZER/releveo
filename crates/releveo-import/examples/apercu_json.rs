//! Génère `src/dev/apercu.json` : les réponses des commandes pour le
//! portefeuille FICTIF des tests (`tests/fixtures/exemple.xhb`). Sert à
//! prévisualiser l'interface dans un navigateur, sans Tauri ni vraies données.
//!
//!     cargo run -p releveo-import --example apercu_json

use std::collections::BTreeMap;

use chrono::NaiveDate;
use releveo_core::model::YearMonth;
use releveo_db::Database;
use releveo_import::import_homebank;
use serde_json::{Value, json};

fn main() {
    let xml = include_str!("../tests/fixtures/exemple.xhb");
    let today = NaiveDate::from_ymd_opt(2026, 11, 30).unwrap();
    let mut db = Database::open_in_memory().unwrap();
    let report = import_homebank(&mut db, xml, today).unwrap();

    let accounts = db.accounts(today).unwrap();
    let mut months: BTreeMap<String, Value> = BTreeMap::new();
    let mut details: BTreeMap<String, Value> = BTreeMap::new();
    let ids = std::iter::once(None).chain(accounts.iter().map(|a| Some(a.id)));
    for id in ids {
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

    // Aperçu de l'import du relevé OFX fictif : compte à choisir, puis
    // « Compte courant ».
    let ofx = releveo_import::parse_ofx(include_bytes!("../tests/fixtures/exemple.ofx")).unwrap();
    let preview = |account| {
        json!({
            "fileName": "exemple.ofx",
            "format": "OFX",
            "statements": [db.bank_import_preview(&ofx[0], account).unwrap()],
        })
    };
    let bank_import = json!({
        "auto": preview(None),
        "courant": preview(Some(accounts[0].id)),
    });

    let out = json!({
        "walletStats": db.stats().unwrap(),
        "accounts": accounts,
        "months": months,
        "monthDetail": details,
        "importReport": report,
        "categories": db.category_options().unwrap(),
        "payees": db.payee_options().unwrap(),
        "categoriesAdmin": db.categories_admin().unwrap(),
        "tagsAdmin": db.tags_admin().unwrap(),
        "accountsAdmin": db.accounts_admin().unwrap(),
        "bankImport": bank_import,
    });
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../src/dev/apercu.json");
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(&path, serde_json::to_string_pretty(&out).unwrap() + "\n").unwrap();
    println!("écrit : {}", path.display());
}
