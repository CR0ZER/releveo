//! Banc d'essai des analyses automatiques, sur tes vraies données, sans que
//! personne d'autre ne les lise : il n'affiche que des statistiques agrégées
//! (aucun nom, aucun libellé, aucun montant), que tu peux partager telles
//! quelles.
//!
//!     cargo run --release -p releveo-ai --example banc -- "<sauvegarde>.db"
//!
//! Donne-lui une sauvegarde (Réglages → Sauvegardes → « Sauvegarder
//! maintenant »). Le fichier donné n'est jamais ouvert : le banc travaille
//! sur une copie temporaire, supprimée à la fin.

use std::path::{Path, PathBuf};
use std::time::Instant;

use releveo_ai::{DatasetStats, History, VeilleMetrics};
use releveo_db::Database;

fn main() {
    let Some(source) = std::env::args_os().nth(1).map(PathBuf::from) else {
        eprintln!(
            "Usage : cargo run --release -p releveo-ai --example banc -- \"<sauvegarde>.db\""
        );
        std::process::exit(2);
    };
    if !source.is_file() {
        eprintln!("Fichier introuvable : {}", source.display());
        std::process::exit(2);
    }
    let copy = std::env::temp_dir().join(format!("releveo-banc-{}.db", std::process::id()));
    let result = run(&source, &copy);
    for suffix in ["", "-wal", "-shm"] {
        let _ = std::fs::remove_file(with_suffix(&copy, suffix));
    }
    if let Err(e) = result {
        eprintln!("Échec : {e}");
        std::process::exit(1);
    }
}

fn with_suffix(path: &Path, suffix: &str) -> PathBuf {
    let mut s = path.as_os_str().to_owned();
    s.push(suffix);
    PathBuf::from(s)
}

fn run(source: &Path, copy: &Path) -> Result<(), Box<dyn std::error::Error>> {
    // Copie du fichier et de son journal éventuel : la base d'origine n'est
    // jamais ouverte, même en lecture.
    std::fs::copy(source, copy)?;
    let wal = with_suffix(source, "-wal");
    if wal.is_file() {
        std::fs::copy(&wal, with_suffix(copy, "-wal"))?;
    }

    let start = Instant::now();
    let db = Database::open(copy)?;
    let history = History::load(&db)?;
    let loaded = start.elapsed();
    let start = Instant::now();
    let stats = DatasetStats::compute(&history);
    let computed = start.elapsed();
    let today = chrono::Local::now().date_naive();
    let start = Instant::now();
    let veille = releveo_ai::veille::analyse(&history, &[], today, &[]);
    let analysed = start.elapsed();
    let metrics = VeilleMetrics::compute(&history, today);

    println!("Banc d'essai Releveo — statistiques agrégées, aucune opération affichée");
    println!();
    print!("{stats}");
    println!();
    print!("{metrics}");
    println!(
        "  {:<38} {}",
        "Signalements récents (aujourd'hui)",
        veille.signals.len()
    );
    println!();
    println!("Temps");
    println!(
        "  {:<38} {:.1} ms",
        "Chargement de l'historique",
        ms(loaded)
    );
    println!("  {:<38} {:.1} ms", "Calcul des statistiques", ms(computed));
    println!("  {:<38} {:.1} ms", "Calcul de la Veille", ms(analysed));
    Ok(())
}

fn ms(d: std::time::Duration) -> f64 {
    d.as_secs_f64() * 1000.0
}
