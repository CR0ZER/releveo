//! Contenu d'un fichier HomeBank, tel que lu, avant écriture en base.
//! Les clés sont celles du fichier (`key`) ; `0` = aucun.

use chrono::NaiveDate;
use releveo_core::Money;

#[derive(Debug, Clone, Default, PartialEq)]
pub struct XhbFile {
    pub version: String,
    pub title: Option<String>,
    pub base_currency: u32,
    pub currencies: Vec<XhbCurrency>,
    pub accounts: Vec<XhbAccount>,
    pub payees: Vec<XhbPayee>,
    pub categories: Vec<XhbCategory>,
    pub tags: Vec<XhbTag>,
    pub rules: Vec<XhbRule>,
    pub templates: Vec<XhbTemplate>,
    pub operations: Vec<XhbOperation>,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct XhbCurrency {
    pub key: u32,
    pub iso: String,
    pub name: String,
    pub symbol: String,
    pub symbol_prefix: bool,
    pub decimal_char: String,
    pub group_char: String,
    pub frac: u8,
    pub rate: f64,
    pub rate_date: Option<NaiveDate>,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct XhbAccount {
    pub key: u32,
    pub position: i64,
    pub name: String,
    pub kind: u32,
    pub currency: u32,
    pub flags: u32,
    pub number: Option<String>,
    pub bank_name: Option<String>,
    pub group: Option<String>,
    pub notes: Option<String>,
    pub initial: Money,
    pub minimum: Money,
    pub maximum: Money,
    pub reconciled_on: Option<NaiveDate>,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct XhbPayee {
    pub key: u32,
    pub name: String,
    pub category: u32,
    pub paymode: u32,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct XhbCategory {
    pub key: u32,
    pub parent: u32,
    pub flags: u32,
    pub name: String,
    /// `b0` : budget identique chaque mois.
    pub budget_every_month: Option<Money>,
    /// `b1` … `b12` : budget de chaque mois (index 0 = janvier).
    pub budget_by_month: [Option<Money>; 12],
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct XhbTag {
    pub key: u32,
    pub name: String,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct XhbRule {
    pub key: u32,
    pub position: i64,
    pub flags: u32,
    pub field: u32,
    pub pattern: String,
    pub payee: u32,
    pub category: u32,
    pub paymode: u32,
    pub amount: Money,
    pub tags: Vec<String>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct XhbSplit {
    pub category: u32,
    pub amount: Money,
    pub memo: Option<String>,
}

/// Champs communs à une opération et à un modèle.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct XhbTxnFields {
    pub amount: Money,
    pub account: u32,
    pub dst_account: u32,
    pub paymode: u32,
    pub status: u32,
    pub flags: u32,
    pub payee: u32,
    pub category: u32,
    pub memo: Option<String>,
    pub info: Option<String>,
    pub tags: Vec<String>,
    pub splits: Vec<XhbSplit>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct XhbOperation {
    /// Position dans le fichier (pour les messages du rapport).
    pub index: usize,
    pub date: NaiveDate,
    pub kxfer: u32,
    pub fields: XhbTxnFields,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct XhbTemplate {
    pub key: u32,
    pub fields: XhbTxnFields,
    pub next_date: Option<NaiveDate>,
    pub every: u32,
    pub unit: u32,
    pub limit: u32,
    pub weekend: u32,
}

/// Bits utiles des options (`flags`).
pub mod flags {
    pub const ACC_CLOSED: u32 = 1 << 1;
    pub const ACC_NO_SUMMARY: u32 = 1 << 4;
    pub const ACC_NO_BUDGET: u32 = 1 << 5;
    pub const ACC_NO_REPORT: u32 = 1 << 6;

    pub const CAT_INCOME: u32 = 1 << 1;
    pub const CAT_FORCED: u32 = 1 << 4;

    pub const TXN_AUTO: u32 = 1 << 2;
    pub const TXN_LIMIT: u32 = 1 << 7;

    pub const ASG_EXACT: u32 = 1 << 0;
    pub const ASG_DO_PAYEE: u32 = 1 << 1;
    pub const ASG_DO_CATEGORY: u32 = 1 << 2;
    pub const ASG_DO_PAYMENT: u32 = 1 << 3;
    pub const ASG_REGEX: u32 = 1 << 8;
    pub const ASG_OVW_PAYEE: u32 = 1 << 9;
    pub const ASG_OVW_CATEGORY: u32 = 1 << 10;
    pub const ASG_OVW_PAYMENT: u32 = 1 << 11;
}
