//! The English Wiktionary importer, from the kaikki.org JSONL file.
//!
//! Input: `kaikki.org-dictionary-English.jsonl` (https://kaikki.org),
//! streamed one line at a time; it is larger than 2 GB, so it is never held
//! in memory. Output: the AWC-DICT 1 format of `docs/DICTIONARY-FORMAT.md`.
//!
//! Each entry becomes a record: its glosses are the senses, its tags the
//! labels, its `etymology_text` the derivation, and its examples the notes.
//! Entries whose part of speech is `phrase` are records of their own (the
//! phrase is the headword), which is how Wiktionary lists its idioms.
//!
//! A small companion file, `wiktionary.derivations.jsonl`, is written beside
//! the dictionary: one `{"key":..,"derivation":..}` line per entry that has
//! an etymology. The derivation step reads it instead of scanning the whole
//! dictionary for one word. It is auxiliary; the dictionary itself is the
//! full record file.
#![deny(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::indexing_slicing
)]

use std::io::{BufRead, Write};

use serde::Deserialize;

use crate::dict::{Record, Sense};
use crate::error::{AwcError, AwcResult};
use crate::text::{collapse, key_of};
use crate::wikitext;

/// The longest JSONL line read; a longer line is skipped.
pub const MAX_LINE_BYTES: usize = 4_000_000;

#[derive(Debug, Default, Clone, Copy)]
pub struct ImportCounts {
    pub entries: usize,
    pub definitions: usize,
    pub with_derivation: usize,
    pub phrases: usize,
    pub bad_lines: usize,
}

#[derive(Deserialize)]
struct RawEntry {
    #[serde(default)]
    word: Option<String>,
    #[serde(default)]
    lang_code: Option<String>,
    #[serde(default)]
    lang: Option<String>,
    #[serde(default)]
    pos: Option<String>,
    #[serde(default)]
    etymology_text: Option<String>,
    #[serde(default)]
    senses: Vec<RawSense>,
}

#[derive(Deserialize, Default)]
struct RawSense {
    #[serde(default)]
    glosses: Vec<String>,
    #[serde(default)]
    tags: Vec<String>,
    #[serde(default)]
    examples: Vec<RawExample>,
}

#[derive(Deserialize, Default)]
struct RawExample {
    #[serde(default)]
    english: Option<String>,
    #[serde(default)]
    text: Option<String>,
}

/// Tags that say something to a reader of the definition. The rest are
/// housekeeping and are left out of the labels.
const USEFUL_TAGS: &[&str] = &[
    "transitive",
    "intransitive",
    "countable",
    "uncountable",
    "singular",
    "plural",
    "informal",
    "slang",
    "vulgar",
    "obsolete",
    "archaic",
    "dated",
    "rare",
    "historical",
    "figurative",
    "figuratively",
    "literally",
    "literal",
    "idiomatic",
    "idiomatically",
    "chiefly",
    "mainly",
    "usually",
    "US",
    "UK",
    "AU",
    "NZ",
    "Canada",
    "Scotland",
    "Ireland",
    "India",
    "dialectal",
    "military",
    "nautical",
    "legal",
    "medicine",
    "computing",
    "mathematics",
    "physics",
    "chemistry",
    "biology",
    "grammar",
    "typography",
    "printing",
    "baseball",
    "cricket",
    "sports",
    "religion",
    "music",
    "obsolete",
];

fn useful_tag(tag: &str) -> bool {
    USEFUL_TAGS
        .iter()
        .any(|t| t.eq_ignore_ascii_case(tag.trim()))
}

fn pos_of(raw: &str) -> String {
    let p = raw.trim().to_lowercase();
    let mapped = match p.as_str() {
        "verb" => "v.",
        "noun" => "n.",
        "adj" | "adjective" => "adj.",
        "adv" | "adverb" => "adv.",
        "prep" | "preposition" => "prep.",
        "prep_phrase" | "prepositional phrase" => "phr.",
        "conj" | "conjunction" => "conj.",
        "pron" | "pronoun" => "pron.",
        "det" | "determiner" => "det.",
        "interj" | "interjection" => "interj.",
        "num" | "numeral" | "number" => "num.",
        "article" => "art.",
        "phrase" => "phr.",
        "proverb" => "prov.",
        "prop" | "name" | "proper noun" => "prop. n.",
        "abbrev" | "abbreviation" => "abbr.",
        "contraction" => "contr.",
        "prefix" => "pref.",
        "suffix" => "suff.",
        "postp" | "postposition" => "postp.",
        "particle" => "part.",
        other => other,
    };
    mapped.to_string()
}

fn english(entry: &RawEntry) -> bool {
    if let Some(code) = &entry.lang_code {
        return code.eq_ignore_ascii_case("en");
    }
    match &entry.lang {
        Some(lang) => lang.eq_ignore_ascii_case("english"),
        None => false,
    }
}

fn build_record(entry: &RawEntry) -> Option<Record> {
    let word = collapse(entry.word.as_deref().unwrap_or(""));
    if word.is_empty() {
        return None;
    }
    let pos_raw = entry.pos.as_deref().unwrap_or("");
    let mut record = Record {
        key: key_of(&word),
        headword: word,
        pos: if pos_raw.is_empty() {
            None
        } else {
            Some(pos_of(pos_raw))
        },
        derivation: entry
            .etymology_text
            .as_deref()
            .map(|t| collapse(&wikitext::clean_plain(t)))
            .filter(|t| !t.is_empty()),
        senses: Vec::new(),
        idioms: Vec::new(),
        notes: Vec::new(),
        synonyms: Vec::new(),
    };
    if record.key.is_empty() {
        return None;
    }
    for raw in &entry.senses {
        let gloss = raw
            .glosses
            .iter()
            .map(|g| collapse(&wikitext::clean_plain(g)))
            .find(|g| !g.is_empty());
        let Some(gloss) = gloss else {
            continue;
        };
        let mut labels: Vec<String> = Vec::new();
        for tag in &raw.tags {
            if useful_tag(tag) && !labels.iter().any(|l| l.eq_ignore_ascii_case(&format!("({})", tag.trim()))) {
                labels.push(format!("({})", tag.trim()));
            }
        }
        let skippable = labels.iter().any(|l| {
            let lowered = l.to_lowercase();
            lowered.contains("obsolete") || lowered.contains("archaic")
        });
        let n = record.senses.len() as u64 + 1;
        record.senses.push(Sense {
            n,
            text: gloss,
            labels,
            skippable,
        });
        for example in raw.examples.iter().take(5) {
            let text = example
                .english
                .as_deref()
                .or(example.text.as_deref())
                .map(|t| collapse(&wikitext::clean_plain(t)))
                .filter(|t| !t.is_empty());
            if let Some(text) = text {
                let note = format!("example: {text}");
                if !record.notes.contains(&note) && record.notes.len() < 5 {
                    record.notes.push(note);
                }
            }
        }
    }
    if record.senses.is_empty() {
        return None;
    }
    Some(record)
}

fn write_record<W: Write>(out: &mut W, record: &Record) -> AwcResult<()> {
    let line = serde_json::to_string(record)
        .map_err(|e| AwcError::new("E99", format!("cannot write the record: {e}")))?;
    out.write_all(line.as_bytes())
        .and_then(|_| out.write_all(b"\n"))
        .map_err(|e| AwcError::new("E39", format!("the file cannot be written: {e}")))
}

fn write_index(index: &mut dyn Write, record: &Record, derivation: &str) -> AwcResult<()> {
    // `key` is the first field, as in the dictionary format, so a scan can
    // find a line without parsing every one.
    let key = serde_json::to_string(&record.key)
        .map_err(|e| AwcError::new("E99", format!("cannot write the record: {e}")))?;
    let derivation = serde_json::to_string(derivation)
        .map_err(|e| AwcError::new("E99", format!("cannot write the record: {e}")))?;
    let line = format!("{{\"key\":{key},\"derivation\":{derivation}}}");
    index
        .write_all(line.as_bytes())
        .and_then(|_| index.write_all(b"\n"))
        .map_err(|e| AwcError::new("E39", format!("the file cannot be written: {e}")))
}

/// Stream one kaikki JSONL file into the dictionary format. `index`, when
/// given, receives the derivation companion file.
pub fn import_wiktionary<R: BufRead, W: Write>(
    input: R,
    out: &mut W,
    mut index: Option<&mut dyn Write>,
) -> AwcResult<ImportCounts> {
    let mut counts = ImportCounts::default();
    let mut reader = input;
    let mut buf: Vec<u8> = Vec::new();
    loop {
        buf.clear();
        let read = reader
            .read_until(b'\n', &mut buf)
            .map_err(|e| AwcError::new("E11", format!("the file cannot be read: {e}")))?;
        if read == 0 {
            break;
        }
        if buf.len() > MAX_LINE_BYTES {
            counts.bad_lines += 1;
            continue;
        }
        let line = trim_ascii_space(&buf);
        if line.is_empty() {
            continue;
        }
        let entry: RawEntry = match serde_json::from_slice(line) {
            Ok(e) => e,
            Err(_) => {
                counts.bad_lines += 1;
                continue;
            }
        };
        if !english(&entry) {
            continue;
        }
        let Some(record) = build_record(&entry) else {
            continue;
        };
        counts.entries += 1;
        counts.definitions += record.senses.len();
        if record.pos.as_deref() == Some("phr.") || record.pos.as_deref() == Some("prov.") {
            counts.phrases += 1;
        }
        if let Some(derivation) = record.derivation.clone() {
            counts.with_derivation += 1;
            if let Some(writer) = index.as_deref_mut() {
                write_index(writer, &record, &derivation)?;
            }
        }
        write_record(out, &record)?;
    }
    Ok(counts)
}

fn trim_ascii_space(mut bytes: &[u8]) -> &[u8] {
    while let Some((first, rest)) = bytes.split_first() {
        if first.is_ascii_whitespace() {
            bytes = rest;
        } else {
            break;
        }
    }
    while let Some((last, rest)) = bytes.split_last() {
        if last.is_ascii_whitespace() {
            bytes = rest;
        } else {
            break;
        }
    }
    bytes
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used, clippy::panic, clippy::indexing_slicing)]
mod tests {
    use super::*;

    const LINES: &str = concat!(
        r#"{"word":"run","lang_code":"en","pos":"verb","etymology_text":"From {{inh|en|ang|rinnan}}.","senses":[{"glosses":["To move quickly on foot."],"tags":["intransitive"],"examples":[{"english":"She runs every morning."}]},{"glosses":["To manage or operate."],"tags":["transitive"]}]}"#,
        "\n",
        r#"{"word":"run","lang_code":"en","pos":"noun","senses":[{"glosses":["An act of running."]}]}"#,
        "\n",
        r#"{"word":"run out","lang_code":"en","pos":"phrase","senses":[{"glosses":["To use up."]}]}"#,
        "\n",
        r#"{"word":"courir","lang_code":"fr","pos":"verb","senses":[{"glosses":["to run"]}]}"#,
        "\n",
        "{not json}\n"
    );

    #[test]
    fn streams_the_entries() {
        let mut out: Vec<u8> = Vec::new();
        let mut index: Vec<u8> = Vec::new();
        let counts = import_wiktionary(
            std::io::Cursor::new(LINES.as_bytes()),
            &mut out,
            Some(&mut index),
        )
        .unwrap();
        assert_eq!(counts.entries, 3);
        assert_eq!(counts.definitions, 4);
        assert_eq!(counts.with_derivation, 1);
        assert_eq!(counts.phrases, 1);
        assert_eq!(counts.bad_lines, 1);
        let text = String::from_utf8(out).unwrap();
        let records: Vec<Record> = text
            .lines()
            .map(|l| serde_json::from_str(l).unwrap())
            .collect();
        assert_eq!(records.len(), 3);
        assert_eq!(records[0].key, "run");
        assert_eq!(records[0].senses.len(), 2);
        assert_eq!(records[0].senses[0].labels, vec!["(intransitive)"]);
        assert_eq!(records[0].derivation.as_deref(), Some("From rinnan."));
        assert!(records[0].notes.iter().any(|n| n == "example: She runs every morning."));
        assert_eq!(records[2].key, "run out");
        let index_text = String::from_utf8(index).unwrap();
        assert!(index_text.contains("\"key\":\"run\""));
        assert!(!text.contains("courir"));
    }

    #[test]
    fn obsolete_tags_make_a_sense_skippable() {
        let line = r#"{"word":"glim","lang_code":"en","pos":"noun","senses":[{"glosses":["A light."],"tags":["obsolete"]}]}"#;
        let mut out: Vec<u8> = Vec::new();
        import_wiktionary(std::io::Cursor::new(line.as_bytes()), &mut out, None).unwrap();
        let text = String::from_utf8(out).unwrap();
        assert!(text.contains("\"skippable\":true"));
    }
}
