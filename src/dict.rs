//! The dictionary record types, reading dictionary files, `lookup` and
//! `template`. The record layout is AWC-DICT 1 (BUILD-SPEC section 4).
#![deny(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::indexing_slicing
)]

use std::collections::BTreeMap;
use std::io::{BufRead, BufReader};
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::error::{AwcError, AwcResult};
use crate::forms::base_candidates;
use crate::settings::file_name_of;
use crate::text::{collapse, key_of};

pub const MAX_RECORD_BYTES: usize = 1_000_000;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Sense {
    pub n: u64,
    pub text: String,
    #[serde(default)]
    pub labels: Vec<String>,
    #[serde(default)]
    pub skippable: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Idiom {
    pub phrase: String,
    pub text: String,
    #[serde(default)]
    pub labels: Vec<String>,
    #[serde(default)]
    pub skippable: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Record {
    pub key: String,
    pub headword: String,
    #[serde(default)]
    pub pos: Option<String>,
    #[serde(default)]
    pub derivation: Option<String>,
    pub senses: Vec<Sense>,
    #[serde(default)]
    pub idioms: Vec<Idiom>,
    #[serde(default)]
    pub notes: Vec<String>,
    #[serde(default)]
    pub synonyms: Vec<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct EntryOut {
    #[serde(flatten)]
    pub record: Record,
    pub entry: usize,
    pub dictionary: String,
    /// The dictionary a derivation was taken from, when the chosen one had
    /// none. Left out of the JSON when the entry's own dictionary has one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub derivation_source: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct Lookup {
    pub word: String,
    pub key: String,
    pub matched_as: Option<String>,
    pub entries: Vec<EntryOut>,
}

/// Validate one parsed line against the record table. `wanted` is the key the
/// line was found under.
pub fn record_from_value(value: &Value, wanted: &str) -> Option<Record> {
    let record: Record = serde_json::from_value(value.clone()).ok()?;
    if record.key != wanted || key_of(&record.key) != record.key {
        return None;
    }
    if record.senses.iter().any(|s| s.n < 1 || s.text.is_empty()) {
        return None;
    }
    if record.idioms.iter().any(|i| i.phrase.is_empty()) {
        return None;
    }
    Some(record)
}

fn json_quote(s: &str) -> String {
    let mut out = String::from("\"");
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            c if (c as u32) < 0x20 => out.push_str(&format!("\\u{:04x}", c as u32)),
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

fn line_matches_key(line: &str, quoted_key: &str) -> bool {
    line.starts_with(&format!("{{\"key\":{quoted_key}"))
        || line.starts_with(&format!("{{\"key\": {quoted_key}"))
}

fn malformed_warning(count: usize, file: &str, key: &str) {
    if count > 0 {
        eprintln!(
            "awc: warning: {count} record(s) of {file} for \"{key}\" are malformed and were skipped"
        );
    }
}

/// Load every record of every dictionary file into memory, in file order and
/// line order. Malformed lines are skipped and counted per key.
pub fn load_records(paths: &[PathBuf]) -> AwcResult<Vec<Record>> {
    let mut records = Vec::new();
    for path in paths {
        let name = file_name_of(path);
        let file = std::fs::File::open(path).map_err(|e| {
            AwcError::new(
                "E11",
                format!("the dictionary {} cannot be read: {e}", path.display()),
            )
        })?;
        let reader = BufReader::new(file);
        let mut bad: BTreeMap<String, usize> = BTreeMap::new();
        for line in reader.lines() {
            let line = match line {
                Ok(l) => l,
                Err(_) => {
                    bad.entry("?".to_string()).and_modify(|c| *c += 1).or_insert(1);
                    continue;
                }
            };
            if line.trim().is_empty() {
                continue;
            }
            if line.len() > MAX_RECORD_BYTES {
                let key = value_key(&line).unwrap_or_else(|| "?".to_string());
                bad.entry(key).and_modify(|c| *c += 1).or_insert(1);
                continue;
            }
            let value: Value = match serde_json::from_str(&line) {
                Ok(v) => v,
                Err(_) => {
                    // Try to name the key for the warning.
                    let key = value_key(&line).unwrap_or_else(|| "?".to_string());
                    bad.entry(key).and_modify(|c| *c += 1).or_insert(1);
                    continue;
                }
            };
            let key = value
                .get("key")
                .and_then(|k| k.as_str())
                .unwrap_or("?")
                .to_string();
            match record_from_value(&value, &key) {
                Some(record) => records.push(record),
                None => {
                    bad.entry(key).and_modify(|c| *c += 1).or_insert(1);
                }
            }
        }
        for (key, count) in bad {
            malformed_warning(count, &name, &key);
        }
    }
    Ok(records)
}

fn value_key(line: &str) -> Option<String> {
    let value: Value = serde_json::from_str(line).ok()?;
    value
        .get("key")
        .and_then(|k| k.as_str())
        .map(|s| s.to_string())
}

/// One pass over every dictionary file, examining only lines whose first
/// field is one of the wanted keys. The wanted keys are the word itself, then
/// its base candidates.
pub fn lookup_streaming(word: &str, paths: &[PathBuf]) -> AwcResult<Lookup> {
    let k = key_of(word);
    let mut wanted: Vec<String> = vec![k.clone()];
    for cand in base_candidates(&k) {
        if !cand.is_empty() && !wanted.contains(&cand) {
            wanted.push(cand);
        }
    }
    let prefixes: Vec<String> = wanted.iter().map(|w| json_quote(w)).collect();
    let mut buckets: Vec<Vec<(Record, String)>> = vec![Vec::new(); wanted.len()];
    let mut warnings: BTreeMap<(String, usize), usize> = BTreeMap::new();

    for path in paths {
        let name = file_name_of(path);
        let file = std::fs::File::open(path).map_err(|e| {
            AwcError::new(
                "E11",
                format!("the dictionary {} cannot be read: {e}", path.display()),
            )
        })?;
        let mut reader = BufReader::new(file);
        let mut buf: Vec<u8> = Vec::new();
        loop {
            buf.clear();
            let read = match reader.read_until(b'\n', &mut buf) {
                Ok(n) => n,
                Err(e) => {
                    return Err(AwcError::new(
                        "E11",
                        format!("the dictionary {} cannot be read: {e}", path.display()),
                    ))
                }
            };
            if read == 0 {
                break;
            }
            if buf.len() > MAX_RECORD_BYTES {
                let line = String::from_utf8_lossy(&buf);
                if let Some(idx) = prefixes.iter().position(|p| line_matches_key(&line, p)) {
                    *warnings.entry((name.clone(), idx)).or_insert(0) += 1;
                }
                continue;
            }
            let line = String::from_utf8_lossy(&buf);
            let Some(idx) = prefixes.iter().position(|p| line_matches_key(&line, p)) else {
                continue;
            };
            let Ok(value) = serde_json::from_str::<Value>(&line) else {
                *warnings.entry((name.clone(), idx)).or_insert(0) += 1;
                continue;
            };
            match record_from_value(&value, wanted.get(idx).map(|s| s.as_str()).unwrap_or("")) {
                Some(record) => {
                    if let Some(bucket) = buckets.get_mut(idx) {
                        bucket.push((record, name.clone()));
                    }
                }
                None => {
                    *warnings.entry((name.clone(), idx)).or_insert(0) += 1;
                }
            }
        }
    }

    for ((name, idx), count) in warnings {
        if let Some(key) = wanted.get(idx) {
            malformed_warning(count, &name, key);
        }
    }

    let mut entries: Vec<EntryOut> = Vec::new();
    let mut matched_as: Option<String> = None;
    for (idx, bucket) in buckets.into_iter().enumerate() {
        if bucket.is_empty() {
            continue;
        }
        matched_as = Some(if idx == 0 {
            "headword".to_string()
        } else {
            format!(
                "base form: {}",
                wanted.get(idx).map(|s| s.as_str()).unwrap_or("")
            )
        });
        for (record, dictionary) in bucket {
            let entry = entries.len() + 1;
            entries.push(EntryOut {
                record,
                entry,
                dictionary,
                derivation_source: None,
            });
        }
        break;
    }
    Ok(Lookup {
        word: collapse(word),
        key: k,
        matched_as,
        entries,
    })
}

/// In-memory lookup, matching the oracle exactly. Every entry is tagged with
/// `dict_name`.
pub fn lookup_records(word: &str, records: &[Record], dict_name: &str) -> Lookup {
    let k = key_of(word);
    let mut hits: Vec<&Record> = records.iter().filter(|r| r.key == k).collect();
    let mut matched_as: Option<String> = if hits.is_empty() {
        None
    } else {
        Some("headword".to_string())
    };
    if hits.is_empty() {
        for cand in base_candidates(&k) {
            let found: Vec<&Record> = records.iter().filter(|r| r.key == cand).collect();
            if !found.is_empty() {
                hits = found;
                matched_as = Some(format!("base form: {cand}"));
                break;
            }
        }
    }
    let entries = hits
        .into_iter()
        .enumerate()
        .map(|(i, r)| EntryOut {
            record: r.clone(),
            entry: i + 1,
            dictionary: dict_name.to_string(),
            derivation_source: None,
        })
        .collect();
    Lookup {
        word: collapse(word),
        key: k,
        matched_as,
        entries,
    }
}

#[derive(Debug, Serialize)]
pub struct TemplateSense {
    pub entry: usize,
    pub n: u64,
    pub text: String,
    pub skippable: bool,
    pub skip: bool,
    pub sentences: Vec<String>,
    pub concept_clear: bool,
}

#[derive(Debug, Serialize)]
pub struct TemplateIdiom {
    pub phrase: String,
    pub text: String,
    pub sentences: Vec<String>,
    pub concept_clear: bool,
}

#[derive(Debug, Serialize)]
pub struct Template {
    pub awc: u8,
    pub user: String,
    pub word: String,
    pub context: String,
    pub fits: Option<Value>,
    pub senses: Vec<TemplateSense>,
    pub derivation: Vec<String>,
    /// Set only when the derivation came from another dictionary. Left out of
    /// the JSON otherwise, so an entry that has its own derivation keeps the
    /// form unchanged.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub derivation_source: Option<String>,
    pub derivation_cleared: bool,
    pub idioms: Vec<TemplateIdiom>,
    pub notes: Vec<String>,
    pub synonyms: Vec<String>,
    pub notes_cleared: bool,
    pub inside_words: Vec<String>,
    pub children: Vec<Value>,
}

pub fn template(word: &str, records: &[Record], user: &str, dict_name: &str) -> Template {
    let found = lookup_records(word, records, dict_name);
    template_from_lookup(&found, user)
}

pub fn template_from_lookup(found: &Lookup, user: &str) -> Template {
    template_from_lookup_with_sources(found, user)
}

/// The same form, carrying the dictionary a derivation was taken from when
/// the chosen dictionary has none.
pub fn template_from_lookup_with_sources(found: &Lookup, user: &str) -> Template {
    let mut senses = Vec::new();
    let mut idioms = Vec::new();
    let mut derivation = Vec::new();
    let mut notes = Vec::new();
    let mut synonyms = Vec::new();
    let derivation_source = found
        .entries
        .iter()
        .find_map(|e| e.derivation_source.clone());
    for e in &found.entries {
        for s in &e.record.senses {
            senses.push(TemplateSense {
                entry: e.entry,
                n: s.n,
                text: s.text.clone(),
                skippable: s.skippable,
                skip: false,
                sentences: Vec::new(),
                concept_clear: false,
            });
        }
        for i in &e.record.idioms {
            idioms.push(TemplateIdiom {
                phrase: i.phrase.clone(),
                text: i.text.clone(),
                sentences: Vec::new(),
                concept_clear: false,
            });
        }
        if let Some(d) = &e.record.derivation {
            derivation.push(d.clone());
        }
        notes.extend(e.record.notes.clone());
        synonyms.extend(e.record.synonyms.clone());
    }
    Template {
        awc: 1,
        user: user.to_string(),
        word: found.word.clone(),
        context: String::new(),
        fits: None,
        senses,
        derivation,
        derivation_source,
        derivation_cleared: false,
        idioms,
        notes,
        synonyms,
        notes_cleared: false,
        inside_words: Vec::new(),
        children: Vec::new(),
    }
}

/// The dictionary files, as named in JSON output.
pub fn dictionary_names(paths: &[PathBuf]) -> Vec<String> {
    paths.iter().map(|p| file_name_of(p)).collect()
}

/// True when a path names a readable dictionary file. Used by commands that
/// must report E11 before doing anything else.
pub fn check_readable(path: &Path) -> AwcResult<()> {
    let meta = std::fs::metadata(path).map_err(|e| {
        AwcError::new(
            "E11",
            format!("the dictionary {} cannot be read: {e}", path.display()),
        )
    })?;
    if meta.is_dir() {
        return Err(AwcError::new(
            "E11",
            format!("the dictionary {} cannot be read: is a folder", path.display()),
        ));
    }
    Ok(())
}
