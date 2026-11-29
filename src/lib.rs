//! Agentic Word Clearing: the library the `awc` program is built from.
//!
//! The program walks a person or a software agent through clearing a word.
//! It uses no network at run time and no AI model. The procedure is L. Ron
//! Hubbard's; see README.md and NOTICE.
#![deny(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::indexing_slicing
)]

pub mod checker;
pub mod clearing;
pub mod derivations;
pub mod dictionaries;
pub mod dict;
pub mod error;
pub mod forms;
pub mod ledger;
pub mod settings;
pub mod simplewikt;
pub mod tables;
pub mod text;
pub mod time;
pub mod ui;
pub mod walk;
pub mod webster;
pub mod wikitext;
pub mod wiktionary;
