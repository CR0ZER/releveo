//! Lecture des relevés CSV fictifs de `tests/fixtures`.

use chrono::NaiveDate;
use releveo_core::Money;
use releveo_core::model::{Payment, StatementSource};
use releveo_import::csv::{CsvError, CsvFile};
use releveo_import::{DateOrder, Decimal};

fn d(m: u32, j: u32) -> NaiveDate {
    NaiveDate::from_ymd_opt(2026, m, j).unwrap()
}

#[test]
fn debit_credit_avec_lignes_de_titre() {
    let file = CsvFile::new(include_bytes!("fixtures/banque-a.csv"));
    let det = file.detect().unwrap();
    let m = &det.mapping;
    assert_eq!(m.delimiter, ";");
    assert_eq!(m.header, Some(3), "titres après 3 lignes d'informations");
    assert_eq!((m.date, m.label), (0, 1));
    assert_eq!((m.amount, m.debit, m.credit), (None, Some(2), Some(3)));
    assert_eq!(m.date_order, DateOrder::Dmy);
    assert_eq!(m.decimal, Decimal::Comma);
    assert_eq!(det.signature, ";|DATE|LIBELLE|DEBIT EUROS|CREDIT EUROS");

    let preview = file.preview(m);
    assert_eq!(
        preview.columns,
        ["Date", "Libellé", "Débit euros", "Crédit euros"],
        "sans la colonne vide du « ; » final"
    );
    assert_eq!(preview.sample.len(), 6);

    let read = file.statement(m, "csv:test".into()).unwrap();
    assert_eq!(read.ignored, 1, "ligne d'information à zéro");
    let s = &read.statement;
    assert_eq!(s.source, StatementSource::Csv);
    assert_eq!((s.start, s.end), (Some(d(11, 2)), Some(d(11, 5))));
    let amounts: Vec<_> = s.lines.iter().map(|l| l.amount.cents()).collect();
    assert_eq!(amounts, [-4599, 245_000, -7840, -420, -420]);
    assert_eq!(s.lines[1].label, "VIR SEPA EMPLOYEUR Salaire novembre");
    assert_eq!(s.lines[1].payment, Payment::BankTransfer);
    assert_eq!(s.lines[2].payment, Payment::DirectDebit);
    assert_ne!(s.lines[3].bank_ref, s.lines[4].bank_ref);
}

#[test]
fn colonnes_nommees_en_anglais() {
    let file = CsvFile::new(include_bytes!("fixtures/banque-b.csv"));
    let m = file.detect().unwrap().mapping;
    assert_eq!(m.header, Some(0));
    assert_eq!(
        (m.date, m.label, m.category, m.memo),
        (0, 2, Some(3), Some(7))
    );
    assert_eq!(m.amount, Some(6), "accountbalance n'est pas le montant");
    assert_eq!(m.date_order, DateOrder::Ymd);

    let s = file.statement(&m, "csv:b".into()).unwrap().statement;
    let [salaire, livre] = &s.lines[..] else {
        panic!("deux opérations attendues");
    };
    assert_eq!(salaire.amount, Money::from_cents(180_000));
    assert_eq!(livre.date, d(11, 4));
    assert_eq!(livre.category.as_deref(), Some("Livres"));
    assert_eq!(livre.payment, Payment::DebitCard);
}

#[test]
fn sans_ligne_de_titres() {
    let file = CsvFile::new(include_bytes!("fixtures/banque-c.csv"));
    let mut m = file.detect().unwrap().mapping;
    assert_eq!(m.delimiter, ",");
    assert_eq!(m.header, None);
    assert_eq!(
        (m.date, m.label, m.amount),
        (0, 1, Some(2)),
        "le solde vient après"
    );
    assert_eq!(m.decimal, Decimal::Point);
    assert_eq!(file.preview(&m).columns[0], "Colonne 1");

    let s = file.statement(&m, "csv:c".into()).unwrap().statement;
    assert_eq!(s.lines.len(), 3);
    assert_eq!(s.lines[2].label, "Marché");

    // Correspondance corrigée par l'utilisateur : une colonne de trop.
    m.amount = Some(9);
    assert!(!file.fits(&m));
    m.amount = None;
    assert!(matches!(
        file.statement(&m, String::new()),
        Err(CsvError::Mapping(_))
    ));
}
