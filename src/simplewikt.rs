//! The Simple English Wiktionary importer.
//!
//! Input: the MediaWiki XML dump
//! `simplewiktionary-latest-pages-articles.xml` (decompressed; the install
//! script fetches it once and runs `bunzip2`). Output: the AWC-DICT 1 format
//! of `docs/DICTIONARY-FORMAT.md`, one record for each part of speech of each
//! page.
//!
//! A page's `== Verb ==`, `== Noun ==` and like sections become records;
//! `#` lines are the numbered senses, `#:` lines the examples, `{{context|..}}`
//! the labels, and the `=== Related words ===` lines notes. The Simple
//! English Wiktionary gives no etymology for most words, so a derivation is
//! usually taken from another dictionary by the derivation step.
#![deny(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::indexing_slicing
)]

use crate::dict::{Record, Sense};
use crate::text::{collapse, key_of};
use crate::wikitext;

/// Namespaces and housekeeping pages that are not dictionary words.
fn is_word_page(title: &str) -> bool {
    let t = title.trim();
    !t.is_empty()
        && !t.contains(':')
        && !t.contains('/')
        && !t.starts_with('-')
        && !t.starts_with('.')
}

/// The part of speech as the record prints it, from a section heading.
fn pos_of(heading: &str) -> Option<&'static str> {
    let h = heading.trim().to_lowercase();
    let pos = match h.as_str() {
        "verb" => "v.",
        "noun" => "n.",
        "adjective" => "adj.",
        "adverb" => "adv.",
        "preposition" => "prep.",
        "conjunction" => "conj.",
        "pronoun" => "pron.",
        "determiner" => "det.",
        "interjection" => "interj.",
        "numeral" | "number" => "num.",
        "article" => "art.",
        "phrase" | "prepositional phrase" | "idiom" | "proverb" => "phr.",
        "proper noun" => "prop. n.",
        "abbreviation" => "abbr.",
        "contraction" => "contr.",
        "prefix" => "pref.",
        "suffix" => "suff.",
        _ => return None,
    };
    Some(pos)
}

struct Heading<'a> {
    level: usize,
    text: &'a str,
}

fn heading_of(line: &str) -> Option<Heading<'_>> {
    let trimmed = line.trim();
    let level = trimmed.chars().take_while(|c| *c == '=').count();
    if level < 2 {
        return None;
    }
    let without = trimmed.trim_matches('=').trim();
    if without.is_empty() || without.contains('=') {
        return None;
    }
    Some(Heading {
        level,
        text: without,
    })
}

fn skippable_labels(labels: &[String]) -> bool {
    labels.iter().any(|l| {
        let lowered = l.to_lowercase();
        lowered.contains("obsolete") || lowered.contains("archaic")
    })
}

fn push_unique(list: &mut Vec<String>, item: String) {
    if !item.is_empty() && !list.contains(&item) {
        list.push(item);
    }
}

/// An etymology section belongs to the record it was read under; one read
/// before any part-of-speech heading is carried to the record made next.
fn flush_etymology(
    etymology: &mut String,
    current: Option<usize>,
    records: &mut [Record],
    pending: &mut Option<String>,
) {
    let words = collapse(etymology);
    etymology.clear();
    if words.is_empty() {
        return;
    }
    match current.and_then(|i| records.get_mut(i)) {
        Some(record) => {
            if record.derivation.as_ref().is_none_or(|d| d.is_empty()) {
                record.derivation = Some(words);
            }
        }
        None => *pending = Some(words),
    }
}

fn parse_page(title: &str, text: &str) -> Vec<Record> {
    let mut records: Vec<Record> = Vec::new();
    let mut current: Option<usize> = None;
    let mut pending_derivation: Option<String> = None;
    let mut in_etymology = false;
    let mut in_related = false;
    let mut etymology = String::new();
    let mut examples: usize = 0;

    for line in text.lines() {
        if let Some(heading) = heading_of(line) {
            if heading.level == 2 {
                flush_etymology(
                    &mut etymology,
                    current,
                    &mut records,
                    &mut pending_derivation,
                );
                in_etymology = false;
                in_related = false;
                match pos_of(heading.text) {
                    Some(pos) => {
                        records.push(Record {
                            key: key_of(title),
                            headword: collapse(title),
                            pos: Some(pos.to_string()),
                            derivation: pending_derivation.take(),
                            senses: Vec::new(),
                            idioms: Vec::new(),
                            notes: Vec::new(),
                            synonyms: Vec::new(),
                        });
                        current = Some(records.len().saturating_sub(1));
                        examples = 0;
                    }
                    None => current = None,
                }
                continue;
            }
            if in_etymology {
                flush_etymology(
                    &mut etymology,
                    current,
                    &mut records,
                    &mut pending_derivation,
                );
            }
            let lowered = heading.text.to_lowercase();
            in_etymology = lowered.contains("etymology");
            in_related = lowered.contains("related word")
                || lowered.contains("related term")
                || lowered.contains("derived term");
            etymology.clear();
            continue;
        }

        let line = line.trim_start();
        if line.is_empty() {
            continue;
        }

        if in_etymology {
            if line.starts_with('*') || line.starts_with('#') {
                continue;
            }
            let words = wikitext::clean_plain(line);
            if !words.is_empty() {
                if !etymology.is_empty() {
                    etymology.push(' ');
                }
                etymology.push_str(&words);
            }
            continue;
        }

        if in_related {
            if let Some(rest) = line.strip_prefix('*') {
                let word = wikitext::clean_plain(rest);
                if !word.is_empty() {
                    if let Some(record) = current.and_then(|i| records.get_mut(i)) {
                        push_unique(&mut record.notes, format!("Related word: {word}"));
                    }
                }
            }
            continue;
        }

        let Some(index) = current else {
            continue;
        };

        if let Some(rest) = line.strip_prefix("#:") {
            let words = wikitext::clean_plain(rest);
            if !words.is_empty() && examples < 5 {
                examples += 1;
                if let Some(record) = records.get_mut(index) {
                    push_unique(&mut record.notes, format!("example: {words}"));
                }
            }
            continue;
        }

        if let Some(rest) = line.strip_prefix("##") {
            let cleaned = wikitext::clean(rest);
            if cleaned.is_empty() {
                continue;
            }
            if let Some(record) = records.get_mut(index) {
                if let Some(last) = record.senses.last_mut() {
                    last.text = collapse(&format!("{} {}", last.text, cleaned.text));
                    for label in cleaned.labels {
                        if !last.labels.contains(&label) {
                            last.labels.push(label);
                        }
                    }
                    last.skippable = skippable_labels(&last.labels);
                }
            }
            continue;
        }

        if let Some(rest) = line.strip_prefix('#') {
            let cleaned = wikitext::clean(rest);
            if cleaned.is_empty() {
                continue;
            }
            if let Some(record) = records.get_mut(index) {
                let n = record.senses.len() as u64 + 1;
                let skippable = skippable_labels(&cleaned.labels);
                record.senses.push(Sense {
                    n,
                    text: cleaned.text,
                    labels: cleaned.labels,
                    skippable,
                });
                for synonym in cleaned.synonyms {
                    push_unique(&mut record.synonyms, synonym);
                }
                for note in cleaned.notes {
                    push_unique(&mut record.notes, note);
                }
            }
        }
    }

    flush_etymology(
        &mut etymology,
        current,
        &mut records,
        &mut pending_derivation,
    );

    for record in &mut records {
        if let Some(notes) = record.derivation.as_ref() {
            if notes.trim().is_empty() {
                record.derivation = None;
            }
        }
    }
    records.retain(|r| !r.senses.is_empty());
    records
}

fn xml_unescape(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(pos) = rest.find('&') {
        out.push_str(rest.get(..pos).unwrap_or(""));
        let tail = rest.get(pos..).unwrap_or("");
        let end = tail.find(';').filter(|e| *e <= 12);
        let Some(end) = end else {
            out.push('&');
            rest = tail.get(1..).unwrap_or("");
            continue;
        };
        let entity = tail.get(1..end).unwrap_or("");
        let replacement = match entity {
            "amp" => Some('&'),
            "lt" => Some('<'),
            "gt" => Some('>'),
            "quot" => Some('"'),
            "apos" | "#39" => Some('\''),
            "nbsp" | "#160" => Some(' '),
            other => other.strip_prefix('#').and_then(|num| {
                let code = if let Some(hex) = num.strip_prefix('x').or_else(|| num.strip_prefix('X')) {
                    u32::from_str_radix(hex, 16).ok()
                } else {
                    num.parse::<u32>().ok()
                };
                code.and_then(char::from_u32)
            }),
        };
        match replacement {
            Some(r) => out.push(r),
            None => out.push_str(tail.get(..=end).unwrap_or("")),
        }
        rest = tail.get(end + 1..).unwrap_or("");
    }
    out.push_str(rest);
    out
}

fn between<'a>(haystack: &'a str, open: &str, close: &str) -> Option<&'a str> {
    let start = haystack.find(open)? + open.len();
    let tail = haystack.get(start..)?;
    let end = tail.find(close)?;
    tail.get(..end)
}

/// Import every page of the dump text. Pages that are not words, and
/// redirects, are skipped.
pub fn import_simple_wiktionary(xml: &str) -> Vec<Record> {
    let mut records: Vec<Record> = Vec::new();
    let mut rest = xml;
    while let Some(page_start) = rest.find("<page>") {
        let after = rest.get(page_start..).unwrap_or("");
        let Some(page_end) = after.find("</page>") else {
            break;
        };
        let page = after.get(..page_end).unwrap_or("");
        rest = after.get(page_end..).unwrap_or("");
        let Some(title) = between(page, "<title>", "</title>") else {
            continue;
        };
        let title = collapse(&xml_unescape(title));
        if !is_word_page(&title) {
            continue;
        }
        let Some(text) = between(page, "<text", "</text>") else {
            continue;
        };
        let Some(body) = text.find('>').and_then(|p| text.get(p + 1..)) else {
            continue;
        };
        let body = xml_unescape(body);
        if body.trim_start().to_uppercase().starts_with("#REDIRECT") {
            continue;
        }
        records.extend(parse_page(&title, &body));
    }
    records
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used, clippy::panic, clippy::indexing_slicing)]
mod tests {
    use super::*;

    const PAGE: &str = "<page>\n<title>run</title>\n<text xml:space=\"preserve\">== Verb ==\n# If you '''run''', you go [[quickly]], with both [[foot|feet]] off the ground. {{syn|hurry}} {{ant|walk}}\n#: ''I must '''run'''.''\n# {{transitive}} If you '''run''' a place, you [[manage]] it.\n=== Related words ===\n* [[runner]]\n</text>\n</page>";

    #[test]
    fn one_record_for_each_part_of_speech() {
        let records = import_simple_wiktionary(PAGE);
        assert_eq!(records.len(), 1);
        let verb = &records[0];
        assert_eq!(verb.key, "run");
        assert_eq!(verb.headword, "run");
        assert_eq!(verb.pos.as_deref(), Some("v."));
        assert_eq!(verb.senses.len(), 2);
        assert_eq!(
            verb.senses[0].text,
            "If you run, you go quickly, with both feet off the ground."
        );
        assert_eq!(verb.senses[1].labels, vec!["(transitive)"]);
        assert!(verb.notes.iter().any(|n| n.starts_with("example: I must run.")));
        assert!(verb.notes.iter().any(|n| n == "Related word: runner"));
        assert_eq!(verb.synonyms, vec!["Synonyms: hurry"]);
        assert!(verb.notes.iter().any(|n| n == "Antonyms: walk"));
    }

    #[test]
    fn unusable_pages_are_skipped() {
        let xml = "<page><title>Category:Verbs</title><text>== Verb ==\n# x</text></page>";
        assert!(import_simple_wiktionary(xml).is_empty());
    }
}
