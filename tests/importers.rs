//! The two new importers, on the small fixture extracts that hold RUN.
//! No network: the fixtures are files under tests/fixtures.

use std::fs;
use std::io::Cursor;

use agentic_word_clearing::dict::Record;
use agentic_word_clearing::simplewikt::import_simple_wiktionary;
use agentic_word_clearing::wiktionary::import_wiktionary;

fn fixture(name: &str) -> String {
    fs::read_to_string(format!(
        "{}/tests/fixtures/{name}",
        env!("CARGO_MANIFEST_DIR")
    ))
    .unwrap_or_else(|e| panic!("cannot read {name}: {e}"))
}

#[test]
fn simple_wiktionary_extract() {
    let records = import_simple_wiktionary(&fixture("mini-simplewiktionary.xml"));
    // run (verb and noun) and cat; the template page and the redirect are
    // skipped.
    assert_eq!(records.len(), 3);
    let run: Vec<&Record> = records.iter().filter(|r| r.key == "run").collect();
    assert_eq!(run.len(), 2);
    assert_eq!(run[0].pos.as_deref(), Some("v."));
    assert_eq!(run[0].senses.len(), 4);
    assert_eq!(run[1].pos.as_deref(), Some("n."));
    assert_eq!(run[1].senses.len(), 4);
    assert_eq!(
        run[1].senses[1].labels,
        vec!["(baseball)"],
        "the context template is a label"
    );
    assert!(run[0]
        .senses
        .iter()
        .all(|s| !s.text.contains("'''") && !s.text.contains("[[")));
    assert!(run[0]
        .notes
        .iter()
        .any(|n| n.starts_with("example: I must run.")));
    assert!(run[0].notes.iter().any(|n| n == "Related word: runner"));
    assert!(run[0].derivation.is_none(), "Simple English Wiktionary gives no etymology here");
    assert!(records.iter().all(|r| r.key != "walk"));
}

#[test]
fn kaikki_extract_streams_and_counts() {
    let text = fixture("mini-kaikki.jsonl");
    let mut out: Vec<u8> = Vec::new();
    let mut index: Vec<u8> = Vec::new();
    let writer: &mut dyn std::io::Write = &mut index;
    let counts = import_wiktionary(Cursor::new(text.as_bytes()), &mut out, Some(writer)).unwrap();
    assert_eq!(counts.entries, 4, "run verb, run noun, run out, glim");
    assert_eq!(counts.phrases, 1);
    assert_eq!(counts.bad_lines, 1);
    let records: Vec<Record> = String::from_utf8(out)
        .unwrap()
        .lines()
        .map(|line| serde_json::from_str(line).unwrap())
        .collect();
    let verb = records.iter().find(|r| r.key == "run" && r.pos.as_deref() == Some("v.")).unwrap();
    assert_eq!(verb.senses.len(), 2);
    assert_eq!(verb.senses[0].labels, vec!["(intransitive)"]);
    assert_eq!(
        verb.derivation.as_deref(),
        Some("From Middle English rinnen, from rinnan.")
    );
    let phrase = records.iter().find(|r| r.key == "run out").unwrap();
    assert_eq!(phrase.pos.as_deref(), Some("phr."));
    let glim = records.iter().find(|r| r.key == "glim").unwrap();
    assert!(glim.senses[0].skippable);
    assert!(records.iter().all(|r| r.key != "courir"), "only English");
    let index_text = String::from_utf8(index).unwrap();
    assert!(index_text.contains("\"key\":\"run\""));
}
