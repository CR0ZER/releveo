//! Portefeuille VITRINE, entièrement inventé, pour les captures du README :
//! quinze mois de vie courante (septembre 2025 à novembre 2026) sur trois
//! comptes, avec des tiers et des montants crédibles. Tirage pseudo-aléatoire
//! à graine fixe : le résultat est toujours le même.
//!
//! Produit un fichier HomeBank (`.xhb`), importé comme un vrai, et le relevé
//! OFX de novembre du compte courant, pour l'écran d'import.

// Montants en centimes écrits « euros_centimes » : 2_531_40 = 2 531,40 €.
#![allow(clippy::inconsistent_digit_grouping)]

use chrono::{Datelike, NaiveDate};
use std::fmt::Write;

pub const COURANT: u32 = 1;
pub const LIVRET: u32 = 2;
pub const JOINT: u32 = 3;

/// Numéro du compte courant, repris dans le relevé OFX.
const NUMERO: &str = "00045671234";

pub fn today() -> NaiveDate {
    date(2026, 11, 30)
}

fn date(y: i32, m: u32, d: u32) -> NaiveDate {
    NaiveDate::from_ymd_opt(y, m, d).unwrap_or_else(|| {
        let next = if m == 12 {
            date(y + 1, 1, 1)
        } else {
            date(y, m + 1, 1)
        };
        next.pred_opt().unwrap()
    })
}

// Catégories : (clé, parent, nom, budget mensuel en euros, revenu).
const CATEGORIES: &[(u32, u32, &str, i64, bool)] = &[
    (1, 0, "Alimentation", 520, false),
    (2, 1, "Courses", 0, false),
    (3, 1, "Restaurants", 0, false),
    (4, 1, "Boulangerie", 0, false),
    (5, 0, "Logement", 1000, false),
    (6, 5, "Loyer", 0, false),
    (7, 5, "Électricité", 0, false),
    (8, 5, "Internet", 0, false),
    (9, 5, "Assurance habitation", 0, false),
    (10, 0, "Transports", 180, false),
    (11, 10, "Carburant", 0, false),
    (12, 10, "Transports en commun", 0, false),
    (13, 10, "Entretien", 0, false),
    (14, 0, "Santé", 0, false),
    (15, 14, "Pharmacie", 0, false),
    (16, 14, "Médecin", 0, false),
    (17, 14, "Mutuelle", 0, false),
    (18, 0, "Loisirs", 200, false),
    (19, 18, "Sorties", 0, false),
    (20, 18, "Abonnements", 0, false),
    (21, 18, "Sport", 0, false),
    (22, 18, "Voyages", 0, false),
    (23, 0, "Shopping", 150, false),
    (24, 23, "Vêtements", 0, false),
    (25, 23, "Maison", 0, false),
    (26, 0, "Banque", 0, false),
    (27, 26, "Frais bancaires", 0, false),
    (28, 0, "Revenus", 0, true),
    (29, 28, "Salaire", 0, true),
    (30, 28, "Remboursements santé", 0, true),
    (31, 28, "Intérêts", 0, true),
];

// Tiers : (nom, catégorie par défaut, paiement par défaut, libellé bancaire).
// Paiements HomeBank : 4 virement, 6 carte, 8 paiement en ligne, 10 frais, 11 prélèvement.
const PAYEES: &[(&str, u32, u32, &str)] = &[
    ("Atelier Lumen", 29, 4, "VIR SEPA ATELIER LUMEN SALAIRE"),
    (
        "Résidence Les Tilleuls",
        6,
        11,
        "PRLV SEPA RESIDENCE LES TILLEULS",
    ),
    ("Volt Énergie", 7, 11, "PRLV SEPA VOLT ENERGIE"),
    ("Fibra Box", 8, 11, "PRLV SEPA FIBRA BOX"),
    ("Assurances du Lac", 9, 11, "PRLV SEPA ASSURANCES DU LAC"),
    ("Supermarché du Centre", 2, 6, "CB SUPERMARCHE DU CENTRE"),
    ("Marché Bio", 2, 6, "CB MARCHE BIO"),
    ("Boulangerie Martin", 4, 6, "CB BOULANGERIE MARTIN"),
    ("Le Petit Bistrot", 3, 6, "CB LE PETIT BISTROT"),
    ("Pizzeria Nonna", 3, 6, "CB PIZZERIA NONNA"),
    ("Station du Rond-Point", 11, 6, "CB STATION DU ROND POINT"),
    ("Réseau Tram", 12, 11, "PRLV SEPA RESEAU TRAM"),
    ("Garage Dupuis", 13, 6, "CB GARAGE DUPUIS"),
    ("Pharmacie des Halles", 15, 6, "CB PHARMACIE DES HALLES"),
    ("Cabinet Dr Lemoine", 16, 6, "CB CABINET DR LEMOINE"),
    ("Mutuelle Horizon", 17, 11, "PRLV SEPA MUTUELLE HORIZON"),
    ("Assurance maladie", 30, 4, "VIR SEPA ASSURANCE MALADIE"),
    ("Cinéma Le Rex", 19, 6, "CB CINEMA LE REX"),
    ("StreamFlix", 20, 11, "PRLV SEPA STREAMFLIX"),
    ("Club Vitalis", 21, 11, "PRLV SEPA CLUB VITALIS"),
    ("Rail Express", 22, 8, "PAIEMENT EN LIGNE RAIL EXPRESS"),
    ("Hôtel des Dunes", 22, 6, "CB HOTEL DES DUNES"),
    ("Boutique Linéa", 24, 6, "CB BOUTIQUE LINEA"),
    ("Maison & Déco", 25, 6, "CB MAISON ET DECO"),
    ("Banque d'exemple", 27, 10, "COTISATION CARTE"),
    ("Librairie Page 9", 19, 6, "CB LIBRAIRIE PAGE 9"),
];

fn payee(name: &str) -> u32 {
    PAYEES.iter().position(|p| p.0 == name).expect(name) as u32 + 1
}

const MOIS: [&str; 12] = [
    "janvier",
    "février",
    "mars",
    "avril",
    "mai",
    "juin",
    "juillet",
    "août",
    "septembre",
    "octobre",
    "novembre",
    "décembre",
];

fn de(m: u32) -> String {
    let name = MOIS[m as usize - 1];
    if name.starts_with(['a', 'o']) {
        format!("d'{name}")
    } else {
        format!("de {name}")
    }
}

struct Op {
    date: NaiveDate,
    cents: i64,
    account: u32,
    payee: u32,
    category: u32,
    memo: String,
    paymode: u32,
    tag: bool,
    /// Virement interne : compte d'en face et clé commune.
    transfer: Option<(u32, u32)>,
}

/// Générateur congruentiel : suffisant pour des montants variés et stables.
struct Rng(u64);

impl Rng {
    fn next(&mut self) -> u64 {
        self.0 = self
            .0
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        self.0 >> 33
    }
    fn range(&mut self, lo: i64, hi: i64) -> i64 {
        lo + (self.next() % (hi - lo + 1) as u64) as i64
    }
    fn chance(&mut self, pct: u64) -> bool {
        self.next() % 100 < pct
    }
}

pub struct Vitrine {
    ops: Vec<Op>,
    transfers: u32,
}

impl Vitrine {
    pub fn new() -> Self {
        let mut v = Vitrine {
            ops: Vec::new(),
            transfers: 0,
        };
        let mut r = Rng(20_261_130);
        let (mut y, mut m) = (2025, 9);
        while (y, m) <= (2026, 11) {
            v.month(&mut r, y, m);
            (y, m) = if m == 12 { (y + 1, 1) } else { (y, m + 1) };
        }
        v.extras();
        v.ops.retain(|o| o.date <= today());
        v.ops.sort_by_key(|o| o.date);
        v
    }

    fn push(&mut self, date: NaiveDate, cents: i64, account: u32, payee_name: &str, memo: &str) {
        let p = payee(payee_name);
        let (_, category, paymode, _) = PAYEES[p as usize - 1];
        self.ops.push(Op {
            date,
            cents,
            account,
            payee: p,
            category,
            memo: memo.to_owned(),
            paymode,
            tag: false,
            transfer: None,
        });
    }

    fn transfer(&mut self, date: NaiveDate, cents: i64, from: u32, to: u32, memo: &str) {
        self.transfers += 1;
        for (account, other, amount) in [(from, to, -cents), (to, from, cents)] {
            self.ops.push(Op {
                date,
                cents: amount,
                account,
                payee: 0,
                category: 0,
                memo: memo.to_owned(),
                paymode: 5,
                tag: false,
                transfer: Some((other, self.transfers)),
            });
        }
    }

    fn month(&mut self, r: &mut Rng, y: i32, m: u32) {
        let d = |day| date(y, m, day);
        let winter = matches!(m, 11 | 12 | 1 | 2 | 3);

        // Revenus et charges fixes du compte courant.
        let salary = if (y, m) >= (2026, 1) {
            2_531_40
        } else {
            2_486_15
        };
        self.push(d(1), -34_90, COURANT, "Club Vitalis", "");
        self.push(
            d(2),
            salary,
            COURANT,
            "Atelier Lumen",
            &format!("Salaire {}", de(m)),
        );
        self.transfer(d(3), 400_00, COURANT, LIVRET, "Épargne du mois");
        self.transfer(
            d(3),
            500_00,
            COURANT,
            JOINT,
            "Participation au compte joint",
        );
        self.push(d(4), -48_20, COURANT, "Mutuelle Horizon", "");
        self.push(
            d(5),
            -780_00,
            COURANT,
            "Résidence Les Tilleuls",
            &format!("Loyer {}", de(m)),
        );
        self.push(d(6), -38_50, COURANT, "Réseau Tram", "Abonnement mensuel");
        self.push(d(8), -29_99, COURANT, "Fibra Box", "");
        let power = if winter {
            r.range(96_00, 118_00)
        } else {
            r.range(58_00, 72_00)
        };
        // Pour la Veille : une facture d'électricité inhabituelle en octobre 2026,
        // et StreamFlix qui augmente à partir d'octobre 2026.
        let power = if (y, m) == (2026, 10) { 152_40 } else { power };
        self.push(d(10), -power, COURANT, "Volt Énergie", "");
        self.push(d(12), -17_40, COURANT, "Assurances du Lac", "");
        let streaming = if (y, m) >= (2026, 10) { 13_99 } else { 13_49 };
        self.push(d(15), -streaming, COURANT, "StreamFlix", "");
        self.push(
            d(28),
            -2_50,
            COURANT,
            "Banque d'exemple",
            "Cotisation carte",
        );

        // Dépenses de tous les jours.
        for _ in 0..r.range(4, 7) {
            let day = r.range(1, 28) as u32;
            self.push(
                d(day),
                -r.range(2_60, 8_90),
                COURANT,
                "Boulangerie Martin",
                "",
            );
        }
        for day in [r.range(6, 12), r.range(18, 26)] {
            self.push(
                d(day as u32),
                -r.range(18_00, 64_00),
                COURANT,
                "Supermarché du Centre",
                "",
            );
        }
        for _ in 0..r.range(1, 3) {
            let place = if r.chance(50) {
                "Le Petit Bistrot"
            } else {
                "Pizzeria Nonna"
            };
            self.push(
                d(r.range(1, 28) as u32),
                -r.range(16_50, 58_90),
                COURANT,
                place,
                "",
            );
        }
        for day in [r.range(5, 9), r.range(19, 24)] {
            self.push(
                d(day as u32),
                -r.range(46_00, 72_00),
                COURANT,
                "Station du Rond-Point",
                "",
            );
        }
        if r.chance(50) {
            self.push(
                d(r.range(1, 28) as u32),
                -r.range(5_90, 23_80),
                COURANT,
                "Pharmacie des Halles",
                "",
            );
        }
        if r.chance(25) {
            let day = r.range(2, 20) as u32;
            self.push(
                d(day),
                -30_00,
                COURANT,
                "Cabinet Dr Lemoine",
                "Consultation",
            );
            self.push(
                d(day + 5),
                21_00,
                COURANT,
                "Assurance maladie",
                "Remboursement consultation",
            );
        }
        if r.chance(60) {
            self.push(
                d(r.range(1, 28) as u32),
                -23_00,
                COURANT,
                "Cinéma Le Rex",
                "Deux places",
            );
        }
        if r.chance(35) {
            self.push(
                d(r.range(1, 28) as u32),
                -r.range(12_90, 28_90),
                COURANT,
                "Librairie Page 9",
                "",
            );
        }
        if r.chance(40) {
            self.push(
                d(r.range(1, 28) as u32),
                -r.range(29_90, 89_00),
                COURANT,
                "Boutique Linéa",
                "",
            );
        }
        if r.chance(30) {
            self.push(
                d(r.range(1, 28) as u32),
                -r.range(14_90, 69_90),
                COURANT,
                "Maison & Déco",
                "",
            );
        }

        // Compte joint : les courses de la semaine.
        for base in [3, 10, 17, 24] {
            let day = (base + r.range(0, 3)) as u32;
            self.push(
                d(day),
                -r.range(45_00, 128_00),
                JOINT,
                "Supermarché du Centre",
                "",
            );
        }
        for day in [r.range(6, 9), r.range(20, 23)] {
            self.push(
                d(day as u32),
                -r.range(16_50, 39_80),
                JOINT,
                "Marché Bio",
                "",
            );
        }
    }

    /// Les moments particuliers de l'année.
    fn extras(&mut self) {
        self.push(
            date(2025, 12, 13),
            -186_50,
            COURANT,
            "Maison & Déco",
            "Cadeaux de Noël",
        );
        self.push(
            date(2025, 12, 16),
            -94_00,
            COURANT,
            "Boutique Linéa",
            "Cadeaux de Noël",
        );
        self.push(
            date(2025, 12, 19),
            1_240_00,
            COURANT,
            "Atelier Lumen",
            "Prime de fin d'année",
        );
        self.push(
            date(2025, 12, 31),
            97_85,
            LIVRET,
            "Banque d'exemple",
            "Intérêts 2025",
        );
        let op = self.ops.last_mut().unwrap();
        op.category = 31;
        op.paymode = 4;
        // Pour la Veille : un gros achat en octobre 2026 (Shopping au-dessus de
        // l'habitude).
        self.push(
            date(2026, 10, 18),
            -189_00,
            COURANT,
            "Maison & Déco",
            "Canapé d'appoint",
        );
        self.push(
            date(2026, 3, 14),
            -286_40,
            COURANT,
            "Garage Dupuis",
            "Révision des 60 000 km",
        );
        self.push(
            date(2026, 6, 20),
            -164_00,
            COURANT,
            "Rail Express",
            "Billets aller-retour",
        );
        self.ops.last_mut().unwrap().tag = true;
        self.push(
            date(2026, 7, 18),
            -612_00,
            COURANT,
            "Hôtel des Dunes",
            "Une semaine à la mer",
        );
        self.ops.last_mut().unwrap().tag = true;
        for (day, cents) in [(19, -48_60), (21, -36_20), (23, -62_40)] {
            self.push(date(2026, 7, day), cents, COURANT, "Le Petit Bistrot", "");
            self.ops.last_mut().unwrap().tag = true;
        }
        self.push(date(2026, 11, 14), -64_90, COURANT, "Boutique Linéa", "");
        // Une dépense de novembre pas encore classée, pour le parcours du relevé.
        self.ops.push(Op {
            date: date(2026, 11, 28),
            cents: -18_00,
            account: COURANT,
            payee: 0,
            category: 0,
            memo: "Marché de Noël".to_owned(),
            paymode: 6,
            tag: false,
            transfer: None,
        });
    }

    /// Statut d'une opération : tout est rapproché jusqu'à fin octobre ;
    /// en novembre, la fin du mois reste à pointer sur le compte courant.
    fn status(op: &Op) -> u32 {
        if op.date <= date(2026, 10, 31) {
            2
        } else if op.account == COURANT && op.date > date(2026, 11, 24) {
            0
        } else {
            1
        }
    }

    /// Le fichier HomeBank. `until` : les opérations du compte courant
    /// au-delà de cette date sont laissées de côté (état avant l'import).
    pub fn xhb(&self, until: Option<NaiveDate>) -> String {
        let mut x = String::new();
        let jd = |d: NaiveDate| d.num_days_from_ce();
        let _ = writeln!(x, r#"<?xml version="1.0"?>"#);
        let _ = writeln!(
            x,
            "<!-- Portefeuille VITRINE, entièrement inventé (captures du README). -->"
        );
        let _ = writeln!(x, r#"<homebank v="1.6000000000000001" d="051000">"#);
        let _ = writeln!(x, r#"<properties title="Portefeuille vitrine" curr="1"/>"#);
        let _ = writeln!(
            x,
            r#"<cur key="1" flags="0" iso="EUR" name="Euro" symb="€" syprf="0" dchar="," gchar=" " frac="2" rate="0" mdate="0"/>"#
        );
        let rdate = jd(date(2026, 10, 31));
        let _ = writeln!(
            x,
            r#"<account key="1" pos="1" type="6" curr="1" name="Compte courant" bankname="Banque d'exemple" number="{NUMERO}" initial="640" minimum="-300" rdate="{rdate}"/>"#
        );
        let _ = writeln!(
            x,
            r#"<account key="2" pos="2" type="7" curr="1" name="Livret A" bankname="Banque d'exemple" initial="6200" rdate="{rdate}"/>"#
        );
        let _ = writeln!(
            x,
            r#"<account key="3" pos="3" type="6" curr="1" name="Compte joint" bankname="Banque d'exemple" initial="380" rdate="{rdate}"/>"#
        );
        for (i, (name, category, paymode, _)) in PAYEES.iter().enumerate() {
            let _ = writeln!(
                x,
                r#"<pay key="{}" name="{}" category="{category}" paymode="{paymode}"/>"#,
                i + 1,
                esc(name)
            );
        }
        for (key, parent, name, budget, income) in CATEGORIES {
            let mut flags = 0;
            if *parent != 0 {
                flags |= 1;
            }
            if *income {
                flags |= 2;
            }
            if *budget != 0 {
                flags |= 8;
            }
            let _ = write!(x, r#"<cat key="{key}""#);
            if *parent != 0 {
                let _ = write!(x, r#" parent="{parent}""#);
            }
            let _ = write!(x, r#" flags="{flags}" name="{}""#, esc(name));
            if *budget != 0 {
                let _ = write!(x, r#" b0="-{budget}""#);
            }
            let _ = writeln!(x, "/>");
        }
        let _ = writeln!(x, r#"<tag key="1" name="vacances"/>"#);
        // Règles : le libellé de la banque donne le tiers et la catégorie.
        for (pos, (text, payee_name)) in [
            ("BOULANGERIE", "Boulangerie Martin"),
            ("SUPERMARCHE", "Supermarché du Centre"),
            ("VOLT", "Volt Énergie"),
            ("STREAMFLIX", "StreamFlix"),
        ]
        .iter()
        .enumerate()
        {
            let p = payee(payee_name);
            let category = PAYEES[p as usize - 1].1;
            let _ = writeln!(
                x,
                r#"<asg key="{}" pos="{}" flags="6" name="{text}" payee="{p}" category="{category}"/>"#,
                pos + 1,
                pos + 1
            );
        }
        // Échéances de décembre.
        for (key, cents, payee_name, memo, day) in [
            (1, 2_531_40, "Atelier Lumen", "Salaire", 2),
            (2, -780_00, "Résidence Les Tilleuls", "Loyer", 5),
            (3, -17_40, "Assurances du Lac", "", 12),
            (4, -13_99, "StreamFlix", "", 15),
        ] {
            let p = payee(payee_name);
            let (_, category, paymode, _) = PAYEES[p as usize - 1];
            let flags = if cents > 0 { 6 } else { 4 };
            let _ = writeln!(
                x,
                r#"<fav key="{key}" amount="{}" account="1" paymode="{paymode}" flags="{flags}" payee="{p}" category="{category}" wording="{memo}" nextdate="{}" every="1" unit="2"/>"#,
                eur(cents),
                jd(date(2026, 12, day))
            );
        }
        for op in &self.ops {
            if until.is_some_and(|u| op.account == COURANT && op.date > u) {
                continue;
            }
            let _ = write!(
                x,
                r#"<ope date="{}" amount="{}" account="{}" paymode="{}" st="{}""#,
                jd(op.date),
                eur(op.cents),
                op.account,
                op.paymode,
                Self::status(op)
            );
            let mut flags = 0;
            if op.cents > 0 {
                flags |= 2;
            }
            if flags != 0 {
                let _ = write!(x, r#" flags="{flags}""#);
            }
            if op.payee != 0 {
                let _ = write!(x, r#" payee="{}""#, op.payee);
            }
            if op.category != 0 {
                let _ = write!(x, r#" category="{}""#, op.category);
            }
            if !op.memo.is_empty() {
                let _ = write!(x, r#" wording="{}""#, esc(&op.memo));
            }
            if op.tag {
                let _ = write!(x, r#" tags="vacances""#);
            }
            if let Some((other, key)) = op.transfer {
                let _ = write!(x, r#" dst_account="{other}" kxfer="{key}""#);
            }
            let _ = writeln!(x, "/>");
        }
        x.push_str("</homebank>\n");
        x
    }

    /// Le relevé OFX de novembre du compte courant, tel que la banque le donne.
    pub fn ofx_novembre(&self) -> Vec<u8> {
        let initial = 640_00;
        let balance: i64 = initial
            + self
                .ops
                .iter()
                .filter(|o| o.account == COURANT)
                .map(|o| o.cents)
                .sum::<i64>();
        let mut x = String::from(
            "OFXHEADER:100\nDATA:OFXSGML\nVERSION:102\nSECURITY:NONE\nENCODING:USASCII\nCHARSET:1252\nCOMPRESSION:NONE\nOLDFILEUID:NONE\nNEWFILEUID:NONE\n\n<OFX>\n<SIGNONMSGSRSV1>\n<SONRS>\n<STATUS>\n<CODE>0\n<SEVERITY>INFO\n</STATUS>\n<DTSERVER>20261130120000\n<LANGUAGE>FRE\n</SONRS>\n</SIGNONMSGSRSV1>\n<BANKMSGSRSV1>\n<STMTTRNRS>\n<TRNUID>1\n<STATUS>\n<CODE>0\n<SEVERITY>INFO\n</STATUS>\n<STMTRS>\n<CURDEF>EUR\n<BANKACCTFROM>\n<BANKID>30001\n<BRANCHID>00042\n",
        );
        let _ = write!(
            x,
            "<ACCTID>{NUMERO}\n<ACCTTYPE>CHECKING\n</BANKACCTFROM>\n<BANKTRANLIST>\n<DTSTART>20261101\n<DTEND>20261130\n"
        );
        let november = self
            .ops
            .iter()
            .filter(|o| o.account == COURANT && o.date >= date(2026, 11, 1));
        for (i, op) in november.enumerate() {
            let label = match op.transfer {
                Some((LIVRET, _)) => "VIR VERS LIVRET A".to_owned(),
                Some(_) => "VIR VERS COMPTE JOINT".to_owned(),
                None if op.payee == 0 => format!("CB MARCHE DE NOEL {:02}/11", op.date.day()),
                None => {
                    let base = PAYEES[op.payee as usize - 1].3;
                    if base.starts_with("CB ") {
                        format!("{base} {:02}/11", op.date.day())
                    } else {
                        base.to_owned()
                    }
                }
            };
            let kind = match op.paymode {
                4 if op.cents > 0 => "DIRECTDEP",
                5 => "XFER",
                10 => "FEE",
                11 => "DIRECTDEBIT",
                _ => "POS",
            };
            let _ = write!(
                x,
                "<STMTTRN>\n<TRNTYPE>{kind}\n<DTPOSTED>{}\n<TRNAMT>{}\n<FITID>VIT{:05}\n<NAME>{label}\n</STMTTRN>\n",
                op.date.format("%Y%m%d"),
                eur(op.cents),
                i + 1
            );
        }
        let _ = write!(
            x,
            "</BANKTRANLIST>\n<LEDGERBAL>\n<BALAMT>{}\n<DTASOF>20261130\n</LEDGERBAL>\n</STMTRS>\n</STMTTRNRS>\n</BANKMSGSRSV1>\n</OFX>\n",
            eur(balance)
        );
        x.into_bytes()
    }
}

fn eur(cents: i64) -> String {
    let sign = if cents < 0 { "-" } else { "" };
    format!("{sign}{}.{:02}", cents.abs() / 100, cents.abs() % 100)
}

fn esc(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('"', "&quot;")
        .replace('<', "&lt;")
}
