//! Import d'un portefeuille HomeBank (`.xhb`). Format : `docs/FORMAT_XHB.md`.

mod import;
pub mod model;
mod parse;

pub use import::{ImportError, import_homebank};
pub use parse::{ParseError, julian_to_date, parse, parse_amount};
