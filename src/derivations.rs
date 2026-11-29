//! The derivation step, from another dictionary.
//!
//! The Simple English Wiktionary gives no etymology for most words. The
//! chosen dictionary supplies the senses; when it has no derivation, this
//! reads the word's derivation from the next dictionary that has one
//! (English Wiktionary first, then Webster 1913), in the order the brief
//! gives, and says which dictionary it came from.
//!
//! The Wiktionary importer writes a small companion file next to the
//! dictionary, `wiktionary.derivations.jsonl`, so this does not scan two
//! gigabytes for a single word. A dictionary without the companion file is
//! read directly.
#![deny(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::indexing_slicing
)]

use std::collections::HashMap;
use std::io::{BufRead, BufReader};
use std::path::{Path, PathBuf};

use serde_json::Value;

use crate::dict::{Lookup, MAX_RECORD_BYTES};
use crate::error::{AwcError, AwcResult};
use crate::settings::file_name_of;

/// The companion file the Wiktionary importer writes beside the dictionary.
pub fn index_path(dictionary: &Path) -> PathBuf {
    let stem = dictionary
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("dictionary");
    dictionary.with_file_name(format!("{stem}.derivations.jsonl"))
}

fn quoted(key: &str) -> String {
    serde_json::to_string(key).unwrap_or_else(|_| "\"\"".to_string())
}

fn line_names_key(line: &str, quoted_key: &str) -> bool {
    line.starts_with(&format!("{{\"key\":{quoted_key}"))
        || line.starts_with(&format!("{{\"key\": {quoted_key}"))
}

fn derivation_of(value: &Value) -> Option<String> {
    value
        .get("derivation")
        .and_then(|d| d.as_str())
        .map(|d| d.trim().to_string())
        .filter(|d| !d.is_empty())
}

/// Find `key`'s derivation in one file. Used for both the companion index
/// and a dictionary file; both are one JSON object per line with `key`.
fn scan_file(path: &Path, key: &str) -> AwcResult<Option<String>> {
    let file = std::fs::File::open(path).map_err(|e| {
        AwcError::new(
            "E11",
            format!("the dictionary {} cannot be read: {e}", path.display()),
        )
    })?;
    let mut reader = BufReader::new(file);
    let quoted_key = quoted(key);
    let mut buf: Vec<u8> = Vec::new();
    loop {
        buf.clear();
        let read = reader
            .read_until(b'\n', &mut buf)
            .map_err(|e| AwcError::new("E11", format!("the dictionary {} cannot be read: {e}", path.display())))?;
        if read == 0 {
            return Ok(None);
        }
        if buf.len() > MAX_RECORD_BYTES {
            continue;
        }
        let line = String::from_utf8_lossy(&buf);
        if !line_names_key(line.trim_start(), &quoted_key) {
            continue;
        }
        let Ok(value) = serde_json::from_str::<Value>(&line) else {
            continue;
        };
        if let Some(derivation) = derivation_of(&value) {
            return Ok(Some(derivation));
        }
    }
}

/// Where a missing derivation is read from, and a cache for one run.
pub struct DerivationFinder {
    books: Vec<PathBuf>,
    cache: HashMap<String, Option<(String, String)>>,
}

impl DerivationFinder {
    pub fn new(books: Vec<PathBuf>) -> Self {
        DerivationFinder {
            books,
            cache: HashMap::new(),
        }
    }

    pub fn is_empty(&self) -> bool {
        self.books.is_empty()
    }

    /// (the derivation, the dictionary it came from), or None.
    pub fn find(&mut self, key: &str) -> AwcResult<Option<(String, String)>> {
        if key.is_empty() || self.books.is_empty() {
            return Ok(None);
        }
        if let Some(cached) = self.cache.get(key) {
            return Ok(cached.clone());
        }
        let mut answer: Option<(String, String)> = None;
        for book in &self.books {
            let name = file_name_of(book);
            let index = index_path(book);
            let found = if index.exists() {
                scan_file(&index, key).or_else(|_| scan_file(book, key))?
            } else {
                scan_file(book, key)?
            };
            if let Some(derivation) = found {
                answer = Some((derivation, name));
                break;
            }
        }
        self.cache.insert(key.to_string(), answer.clone());
        Ok(answer)
    }

    /// Fill the entries that have no derivation of their own. Returns the
    /// dictionary the derivation came from, when one was filled.
    pub fn fill_lookup(&mut self, found: &mut Lookup) -> AwcResult<Option<String>> {
        if found.entries.is_empty() {
            return Ok(None);
        }
        let any_own = found.entries.iter().any(|e| {
            e.record
                .derivation
                .as_ref()
                .is_some_and(|d| !d.trim().is_empty())
        });
        if any_own {
            return Ok(None);
        }
        // The key of the record, not of the word as typed: a plural opened
        // its singular's entry, and the derivation belongs to that entry.
        let record_key = found
            .entries
            .first()
            .map(|e| e.record.key.clone())
            .unwrap_or_else(|| found.key.clone());
        let Some((derivation, source)) = self.find(&record_key)? else {
            return Ok(None);
        };
        // One entry carries it: several parts of speech of one word may have
        // different etymologies, and the chosen dictionary gives none, so the
        // first entry's is not copied onto the others as if it were theirs.
        if let Some(entry) = found.entries.first_mut() {
            entry.record.derivation = Some(derivation);
            entry.derivation_source = Some(source.clone());
        }
        Ok(Some(source))
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used, clippy::panic, clippy::indexing_slicing)]
mod tests {
    use super::*;

    fn temp_dir(tag: &str) -> PathBuf {
        let mut dir = std::env::temp_dir();
        dir.push(format!("awc-deriv-{}-{tag}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn reads_the_companion_index_first() {
        let dir = temp_dir("index");
        let dict = dir.join("wiktionary.jsonl");
        std::fs::write(&dict, "").unwrap();
        std::fs::write(
            index_path(&dict),
            "{\"key\":\"run\",\"derivation\":\"From Middle English rinnen.\"}\n",
        )
        .unwrap();
        let mut finder = DerivationFinder::new(vec![dict.clone()]);
        let got = finder.find("run").unwrap();
        assert_eq!(
            got,
            Some((
                "From Middle English rinnen.".to_string(),
                "wiktionary.jsonl".to_string()
            ))
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn reads_a_plain_dictionary_too() {
        let dir = temp_dir("plain");
        let dict = dir.join("webster1913.jsonl");
        std::fs::write(
            &dict,
            "{\"key\":\"run\",\"headword\":\"RUN\",\"senses\":[],\"derivation\":\"AS. rinnan.\"}\n",
        )
        .unwrap();
        let mut finder = DerivationFinder::new(vec![dict]);
        assert_eq!(
            finder.find("run").unwrap(),
            Some(("AS. rinnan.".to_string(), "webster1913.jsonl".to_string()))
        );
        let _ = std::fs::remove_dir_all(&dir);
    }
}
