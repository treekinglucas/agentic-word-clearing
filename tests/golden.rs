//! The golden tests: the Rust must give the same parsed JSON as the oracle
//! (BUILD-SPEC.md version 2). The fixtures and golden files are byte-for-byte
//! copies of `reference/fixtures/` and `reference/golden/`.

use std::collections::BTreeSet;
use std::fs;

use serde_json::Value;

use agentic_word_clearing::checker::judge_all_values;
use agentic_word_clearing::clearing::evaluate;
use agentic_word_clearing::dict::{lookup_records, template, Record};
use agentic_word_clearing::forms::is_the_word;
use agentic_word_clearing::text::key_of;
use agentic_word_clearing::webster::import_webster;

fn read_text(path: &str) -> String {
    fs::read_to_string(path).unwrap_or_else(|e| panic!("cannot read {path}: {e}"))
}

fn read_json(path: &str) -> Value {
    serde_json::from_str(&read_text(path)).unwrap_or_else(|e| panic!("{path} is not JSON: {e}"))
}

fn mini_records() -> Vec<Record> {
    import_webster(&read_text("tests/fixtures/mini-webster.txt")).unwrap()
}

#[test]
fn forms() {
    let cases = read_json("tests/fixtures/form-cases.json");
    let golden = read_json("tests/golden/form-cases.json");
    let cases = cases.as_array().expect("cases");
    let golden = golden.as_array().expect("golden");
    assert_eq!(cases.len(), 56, "56 form cases");
    assert_eq!(golden.len(), cases.len());
    for (case, want) in cases.iter().zip(golden.iter()) {
        let word = case.get("word").and_then(|v| v.as_str()).expect("word");
        let token = case.get("token").and_then(|v| v.as_str()).expect("token");
        let got = serde_json::json!({
            "word": word,
            "token": token,
            "is_the_word": is_the_word(token, word),
        });
        assert_eq!(&got, want, "form case {word}/{token}");
    }
}

#[test]
fn sentences() {
    let cases = read_json("tests/fixtures/sentence-cases.json");
    let golden = read_json("tests/golden/sentence-cases.json");
    let cases = cases.as_array().expect("cases");
    let golden = golden.as_array().expect("golden");
    assert_eq!(cases.len(), 19, "19 sentence cases");
    assert_eq!(golden.len(), cases.len());
    for (case, want) in cases.iter().zip(golden.iter()) {
        let name = case.get("name").and_then(|v| v.as_str()).expect("name");
        let word = case.get("word").and_then(|v| v.as_str()).expect("word");
        let sense_text = case.get("sense_text").and_then(|v| v.as_str()).unwrap_or("");
        let context = case.get("context").and_then(|v| v.as_str()).unwrap_or("");
        let sentences = case
            .get("sentences")
            .and_then(|v| v.as_array())
            .cloned()
            .unwrap_or_default();
        let judged = judge_all_values(&sentences, word, sense_text, context, 0.60);
        let got = serde_json::json!({
            "name": name,
            "word": word,
            "judged": judged,
        });
        assert_eq!(&got, want, "sentence case {name}");
    }
}

#[test]
fn import() {
    let records = mini_records();
    let golden = read_text("tests/golden/mini-webster.jsonl");
    let lines: Vec<&str> = golden.lines().filter(|l| !l.trim().is_empty()).collect();
    assert_eq!(records.len(), 10, "10 records");
    assert_eq!(records.len(), lines.len());
    for (record, line) in records.iter().zip(lines.iter()) {
        let got = serde_json::to_value(record).unwrap();
        let want: Value = serde_json::from_str(line).unwrap();
        assert_eq!(&got, &want, "import record {}", record.key);
    }
}

#[test]
fn lookup() {
    let records = mini_records();
    let cases = read_json("tests/fixtures/lookup-cases.json");
    let golden = read_json("tests/golden/lookup-cases.json");
    let cases = cases.as_array().expect("cases");
    let golden = golden.as_array().expect("golden");
    assert_eq!(golden.len(), 14, "14 lookup cases");
    for (case, want) in cases.iter().zip(golden.iter()) {
        let word = case.as_str().expect("word");
        let mut got =
            serde_json::to_value(lookup_records(word, &records, "webster1913.jsonl")).unwrap();
        if let Some(entries) = got.get_mut("entries").and_then(|e| e.as_array_mut()) {
            for entry in entries {
                if let Some(obj) = entry.as_object_mut() {
                    obj.remove("dictionary");
                }
            }
        }
        let want = want.get("result").expect("result").clone();
        assert_eq!(got, want, "lookup case {word}");
    }
}

#[test]
fn template_lantern() {
    let records = mini_records();
    let got = serde_json::to_value(template(
        "lantern",
        &records,
        "tester",
        "webster1913.jsonl",
    ))
    .unwrap();
    let want = read_json("tests/golden/template-lantern.json");
    assert_eq!(got, want);
}

#[test]
fn submit() {
    let records = mini_records();
    let cases = read_json("tests/fixtures/submit-cases.json");
    let golden = read_json("tests/golden/submit-cases.json");
    let cases = cases.as_array().expect("cases");
    let golden = golden.as_array().expect("golden");
    assert_eq!(cases.len(), 24, "24 submit cases");
    assert_eq!(golden.len(), cases.len());
    let mut cleared_count = 0;
    for (case, want) in cases.iter().zip(golden.iter()) {
        let name = case.get("name").and_then(|v| v.as_str()).expect("name");
        let object = case.get("object").expect("object");
        let mut cleared: BTreeSet<String> = BTreeSet::new();
        if let Some(list) = case.get("ledger").and_then(|l| l.as_array()) {
            for item in list {
                if let Some(word) = item.as_str() {
                    cleared.insert(key_of(word));
                }
            }
        }
        let result = evaluate(object, &records, &mut cleared);
        if result.cleared {
            cleared_count += 1;
        }
        let got_result = serde_json::to_value(&result).unwrap();
        let want_result = want.get("result").expect("result");
        assert_eq!(&got_result, want_result, "submit case {name}: result");
        let got_ledger: Vec<String> = cleared.iter().cloned().collect();
        let want_ledger: Vec<String> = want
            .get("ledger_after")
            .and_then(|l| l.as_array())
            .map(|a| {
                a.iter()
                    .filter_map(|v| v.as_str())
                    .map(|s| s.to_string())
                    .collect()
            })
            .unwrap_or_default();
        assert_eq!(got_ledger, want_ledger, "submit case {name}: ledger_after");
    }
    assert_eq!(cleared_count, 6, "6 submit cases clear");
}
