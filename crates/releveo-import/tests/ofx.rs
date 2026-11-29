//! Lecture des relevés OFX fictifs de `tests/fixtures`.

use chrono::NaiveDate;
use releveo_core::Money;
use releveo_core::model::{AccountKind, Payment};
use releveo_import::parse_ofx;

fn d(m: u32, j: u32) -> NaiveDate {
    NaiveDate::from_ymd_opt(2026, m, j).unwrap()
}

#[test]
fn releve_sgml_windows_1252() {
    let bytes = include_bytes!("fixtures/exemple.ofx");
    let st = parse_ofx(bytes).unwrap();
    assert_eq!(st.len(), 1);
    let s = &st[0];
    assert_eq!(s.account_ref, "ofx:99999:00001:00012345678");
    assert_eq!(s.account_hint, "5678");
    assert_eq!(s.kind, Some(AccountKind::Checking));
    assert_eq!(s.currency.as_deref(), Some("EUR"));
    assert_eq!((s.start, s.end), (Some(d(11, 1)), Some(d(11, 30))));
    assert_eq!(s.closing, Some((Money::from_cents(320_933), d(11, 30))));

    assert_eq!(s.lines.len(), 7);
    assert!(
        s.lines.windows(2).all(|w| w[0].date <= w[1].date),
        "triées par date"
    );
    let first = &s.lines[0];
    assert_eq!(first.date, d(11, 2));
    assert_eq!(first.amount, Money::from_cents(-4599));
    assert_eq!(first.label, "CB SUPER U 01/11");
    assert_eq!(first.bank_ref.as_deref(), Some("FIT0000001"));
    assert_eq!(first.payment, Payment::DebitCard);

    let salary = &s.lines[1];
    assert_eq!(salary.amount, Money::from_cents(245_000));
    assert_eq!(salary.payment, Payment::BankTransfer);

    let fee = s.lines.last().unwrap();
    assert_eq!(
        fee.label, "Frais de tenue de compte – été",
        "accents en Windows-1252"
    );
    assert_eq!(fee.payment, Payment::Fee);
}

#[test]
fn releve_xml_de_carte() {
    let st = parse_ofx(include_bytes!("fixtures/carte.ofx")).unwrap();
    assert_eq!(st.len(), 1);
    let s = &st[0];
    assert_eq!(s.kind, Some(AccountKind::CreditCard));
    assert_eq!(s.account_hint, "9876");
    assert_eq!(s.closing, Some((Money::from_cents(-2750), d(11, 30))));

    let [refund, book] = &s.lines[..] else {
        panic!("deux opérations attendues");
    };
    assert_eq!(refund.label, "Remboursement", "nom dans <PAYEE>");
    assert_eq!(refund.amount, Money::from_cents(1500));
    assert_eq!(refund.memo, None, "mémo vide ignoré");
    assert_eq!(book.label, "LIBRAIRIE B&D");
    assert_eq!(book.memo.as_deref(), Some("Achat en ligne"));
    assert_eq!(book.amount, Money::from_cents(-4250), "virgule décimale");
    assert_eq!(book.full_label(), "LIBRAIRIE B&D Achat en ligne");
}
