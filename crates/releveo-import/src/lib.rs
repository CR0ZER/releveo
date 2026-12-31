//! Imports de fichiers dans Releveo.
//!
//! - portefeuille HomeBank (`.xhb`) : module [`homebank`] ;
//! - relevés bancaires OFX/QFX : module [`ofx`] ;
//! - relevés et exports QIF (banques, Quicken, Microsoft Money) : module [`qif`] ;
//! - relevés CSV, avec la correspondance des colonnes : module [`csv`] ;
//! - exports XHB, QIF et CSV : module [`export`].

pub mod csv;
pub mod default_categories;
pub mod export;
pub mod homebank;
pub mod lists;
pub mod ofx;
pub mod qif;
pub mod report;
mod text;

pub use homebank::{ImportError, import_homebank};
pub use ofx::{OfxError, parse_ofx};
pub use qif::{QifError, parse_qif};
pub use report::{Anomaly, AnomalyKind, ImportReport};
pub use text::{DateOrder, Decimal};

/// Formats de fichiers que Releveo saura importer.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FileFormat {
    HomeBank,
    Ofx,
    Qif,
    Csv,
}

impl FileFormat {
    /// Devine le format à partir de l'extension du fichier.
    pub fn from_extension(ext: &str) -> Option<Self> {
        match ext.to_ascii_lowercase().as_str() {
            "xhb" => Some(Self::HomeBank),
            "ofx" | "qfx" => Some(Self::Ofx),
            "qif" => Some(Self::Qif),
            "csv" => Some(Self::Csv),
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reconnait_les_extensions() {
        assert_eq!(
            FileFormat::from_extension("XHB"),
            Some(FileFormat::HomeBank)
        );
        assert_eq!(FileFormat::from_extension("qfx"), Some(FileFormat::Ofx));
        assert_eq!(FileFormat::from_extension("pdf"), None);
    }
}
