//! Essai d'import à blanc d'un fichier HomeBank, dans une base en mémoire.
//!
//!     cargo run -p releveo-import --example essai_homebank -- chemin/vers/fichier.xhb
//!
//! N'affiche AUCUNE donnée du fichier : seulement si l'import réussit et le
//! nombre d'écarts par type. Sert à tester l'import sur un vrai portefeuille
//! sans en lire le contenu.

use std::collections::BTreeMap;

use releveo_db::Database;
use releveo_import::import_homebank;

fn main() {
    let path = std::env::args()
        .nth(1)
        .expect("chemin du fichier .xhb attendu");
    let xml = std::fs::read_to_string(&path).expect("fichier illisible");
    let mut db = Database::open_in_memory().expect("base en mémoire");
    let today = chrono::Local::now().date_naive();

    match import_homebank(&mut db, &xml, today) {
        Err(e) => {
            println!("ÉCHEC de l'import : {e}");
            std::process::exit(1);
        }
        Ok(report) => {
            println!("Import réussi.");
            let mut kinds: BTreeMap<String, usize> = BTreeMap::new();
            for a in &report.anomalies {
                *kinds.entry(format!("{:?}", a.kind)).or_default() += 1;
            }
            if kinds.is_empty() {
                println!("Aucun écart détecté.");
            }
            for (kind, n) in kinds {
                println!("Écarts {kind} : {n}");
            }
        }
    }
}
