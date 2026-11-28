//! Imports de fichiers dans Releveo.
//!
//! Prévu (voir `docs/PLAN.md`) :
//! - étape 2 : portefeuille HomeBank (`.xhb`) ;
//! - étape 4 : relevés bancaires OFX/QFX, QIF et CSV (avec mappeur de colonnes).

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
