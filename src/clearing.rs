//! The whole-word check: `evaluate`. Ported from the oracle's `evaluate`.
#![deny(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::indexing_slicing
)]

use std::collections::{BTreeSet, HashMap};

use serde::Serialize;
use serde_json::{Map, Value};

use crate::checker::{judge_all_values, Judged};
use crate::dict::{lookup_records, Record};
use crate::settings::Options;
use crate::tables::{
    DEFAULT_IDIOM_NEEDED, DEFAULT_NEEDED, DEFAULT_OVERLAP, MAX_DEPTH,
};
use crate::text::{clip, collapse, key_of, normalise, tokens};

/// A form's `senses` answers: the (entry, n) key and the submitted object.
type AnswerMap<'a> = Vec<((Option<i64>, Option<i64>), &'a Map<String, Value>)>;

#[derive(Debug, Clone)]
pub struct Rules {
    pub needed: usize,
    pub idiom_needed: usize,
    pub threshold: f64,
    pub max_depth: usize,
}

impl Default for Rules {
    fn default() -> Self {
        Rules {
            needed: DEFAULT_NEEDED,
            idiom_needed: DEFAULT_IDIOM_NEEDED,
            threshold: DEFAULT_OVERLAP,
            max_depth: MAX_DEPTH,
        }
    }
}

impl From<&Options> for Rules {
    fn from(o: &Options) -> Self {
        Rules {
            needed: o.min_sentences,
            idiom_needed: o.min_idiom_sentences,
            threshold: o.overlap,
            max_depth: MAX_DEPTH,
        }
    }
}

#[derive(Debug, Clone, Serialize)]
pub struct SenseRow {
    pub entry: usize,
    pub n: u64,
    pub verdict: String,
    pub accepted: usize,
    pub needed: usize,
    pub reasons: Vec<String>,
    pub sentences: Vec<Judged>,
}

#[derive(Debug, Clone, Serialize)]
pub struct IdiomRow {
    pub phrase: String,
    pub verdict: String,
    pub accepted: usize,
    pub needed: usize,
    pub reasons: Vec<String>,
    pub sentences: Vec<Judged>,
}

#[derive(Debug, Clone, Serialize)]
pub struct EvalResult {
    pub word: String,
    pub cleared: bool,
    pub reasons: Vec<String>,
    pub notes: Vec<String>,
    pub senses: Vec<SenseRow>,
    pub idioms: Vec<IdiomRow>,
    pub children: Vec<EvalResult>,
    pub not_in_ledger: Vec<String>,
}

fn value_string(value: Option<&Value>) -> String {
    match value {
        None | Some(Value::Null) => String::new(),
        Some(Value::String(s)) => s.clone(),
        Some(Value::Bool(b)) => {
            if *b {
                "True".to_string()
            } else {
                "False".to_string()
            }
        }
        Some(Value::Number(n)) => n.to_string(),
        Some(_) => String::new(),
    }
}

fn opt_number_display(value: Option<i64>) -> String {
    match value {
        Some(n) => n.to_string(),
        None => "None".to_string(),
    }
}

fn key_pair(value: &Value) -> (Option<i64>, Option<i64>) {
    let entry = value.get("entry").and_then(|v| v.as_i64());
    let n = value.get("n").and_then(|v| v.as_i64());
    (entry, n)
}

/// Evaluate one form. `cleared` is the set of already-cleared keys and is
/// extended by every node of this call that passes.
pub fn evaluate_with(
    form: &Value,
    records: &[Record],
    dict_name: &str,
    cleared: &mut BTreeSet<String>,
    rules: &Rules,
    depth: usize,
    stack: &[String],
) -> EvalResult {
    let word = collapse(&value_string(form.get("word")));
    let mut res = EvalResult {
        word: word.clone(),
        cleared: false,
        reasons: Vec::new(),
        notes: Vec::new(),
        senses: Vec::new(),
        idioms: Vec::new(),
        children: Vec::new(),
        not_in_ledger: Vec::new(),
    };
    if word.is_empty() {
        res.reasons.push("the object has no word".to_string());
        return res;
    }
    let k = key_of(&word);
    if depth > rules.max_depth {
        res.reasons.push(format!(
            "more than {} words deep; get a simpler dictionary (step 7)",
            rules.max_depth
        ));
        return res;
    }
    if stack.contains(&k) {
        res.reasons.push(format!(
            "\"{word}\" is already being cleared above it; a word cannot wait on itself"
        ));
        return res;
    }
    if let Some(children) = form.get("children").and_then(|c| c.as_array()) {
        let mut next_stack: Vec<String> = stack.to_vec();
        next_stack.push(k.clone());
        for child in children {
            if child.is_object() {
                res.children.push(evaluate_with(
                    child,
                    records,
                    dict_name,
                    cleared,
                    rules,
                    depth + 1,
                    &next_stack,
                ));
            }
        }
    }
    let found = lookup_records(&word, records, dict_name);
    let entries = found.entries;
    if entries.is_empty() {
        res.reasons.push(format!(
            "no entry for \"{word}\" in the loaded dictionaries; nothing is cleared"
        ));
        return res;
    }
    let context = form
        .get("context")
        .and_then(|c| c.as_str())
        .unwrap_or("")
        .to_string();
    let fits_key = form
        .get("fits")
        .and_then(|f| if f.is_object() { Some(key_pair(f)) } else { None });
    let mut answers: AnswerMap = Vec::new();
    if let Some(list) = form.get("senses").and_then(|s| s.as_array()) {
        for a in list {
            if let Some(obj) = a.as_object() {
                let key = key_pair(a);
                if let Some(pos) = answers.iter().position(|(existing, _)| *existing == key) {
                    if let Some(slot) = answers.get_mut(pos) {
                        slot.1 = obj;
                    }
                } else {
                    answers.push((key, obj));
                }
            }
        }
    }
    let known: BTreeSet<(i64, i64)> = entries
        .iter()
        .flat_map(|e| {
            e.record
                .senses
                .iter()
                .map(move |s| (e.entry as i64, s.n as i64))
        })
        .collect();
    for (key, _) in &answers {
        let known_key = matches!(*key, (Some(e), Some(n)) if known.contains(&(e, n)));
        if !known_key {
            res.reasons.push(format!(
                "sense {}.{} is not in the dictionary entry",
                opt_number_display(key.0),
                opt_number_display(key.1)
            ));
        }
    }
    let fits_in_known = matches!(fits_key, Some((Some(e), Some(n))) if known.contains(&(e, n)));
    if context.trim().is_empty() {
        res.reasons
            .push("no context is given: give the line the word was met in (step 2)".to_string());
    }
    if !fits_in_known {
        res.reasons.push(
            "\"fits\" does not name the definition that fits the context (step 2)".to_string(),
        );
    }
    let mut done = 0usize;
    let mut used: HashMap<String, String> = HashMap::new();
    for e in &entries {
        let head = e.record.headword.split(';').next().unwrap_or("");
        for s in &e.record.senses {
            let key = (e.entry as i64, s.n as i64);
            let label = format!("{}.{}", e.entry, s.n);
            let mut row = SenseRow {
                entry: e.entry,
                n: s.n,
                verdict: "REJECT".to_string(),
                accepted: 0,
                needed: rules.needed,
                reasons: Vec::new(),
                sentences: Vec::new(),
            };
            let answer = answers
                .iter()
                .find(|(k, _)| k.0 == Some(key.0) && k.1 == Some(key.1))
                .map(|(_, obj)| *obj);
            match answer {
                None => row.reasons.push(format!(
                    "sense {label} is not answered: give sentences, or skip it if it is labelled technical, obsolete or archaic"
                )),
                Some(a) if a.get("skip") == Some(&Value::Bool(true)) => {
                    if fits_key == Some((Some(key.0), Some(key.1))) {
                        row.reasons
                            .push(format!("sense {label} fits the context; it cannot be skipped"));
                    } else if !s.skippable {
                        row.reasons.push(format!(
                            "sense {label} is not labelled technical, obsolete or archaic; it must be cleared"
                        ));
                    } else {
                        row.verdict = "SKIP".to_string();
                        res.notes.push(format!(
                            "sense {label} skipped: labelled {} (step 3)",
                            s.labels.join(" ")
                        ));
                    }
                }
                Some(a) => {
                    let sentences = a
                        .get("sentences")
                        .and_then(|s| s.as_array())
                        .cloned()
                        .unwrap_or_default();
                    let mut judged = judge_all_values(
                        &sentences,
                        head,
                        &s.text,
                        &context,
                        rules.threshold,
                    );
                    for item in &mut judged {
                        let sent = sentences.get(item.i.saturating_sub(1));
                        let norm = normalise(&value_string(sent));
                        if !norm.is_empty() {
                            if let Some(other) = used.get(&norm) {
                                if item.ok {
                                    item.ok = false;
                                    item.reasons
                                        .push(format!("was already used for sense {other}"));
                                }
                            } else {
                                used.insert(norm, label.clone());
                            }
                        }
                        for r in &item.reasons {
                            row.reasons.push(format!("sentence {} {}", item.i, r));
                        }
                    }
                    row.accepted = judged.iter().filter(|x| x.ok).count();
                    row.sentences = judged;
                    if row.accepted < rules.needed {
                        row.reasons.push(format!(
                            "sense {label} needs at least {} accepted sentences (has {})",
                            rules.needed, row.accepted
                        ));
                    }
                    if a.get("concept_clear") != Some(&Value::Bool(true)) {
                        row.reasons.push(format!(
                            "sense {label}: concept_clear is not true; make more sentences until the meaning is clear (step 2)"
                        ));
                    }
                    if row.reasons.is_empty() {
                        row.verdict = "PASS".to_string();
                        done += 1;
                    }
                }
            }
            row.reasons = row.reasons.iter().map(|r| clip(r, 199)).collect();
            res.reasons.extend(row.reasons.clone());
            res.senses.push(row);
        }
    }
    if !known.is_empty()
        && done == 0
        && !res.senses.iter().any(|r| !r.reasons.is_empty())
    {
        res.reasons
            .push("every sense was skipped; clear at least the one that fits".to_string());
    }
    // A derivation may have come from another dictionary and be carried on
    // the form; the step is done only when it was read.
    let has_derivation = entries
        .iter()
        .any(|e| e.record.derivation.as_ref().is_some_and(|d| !d.is_empty()))
        || form
            .get("derivation")
            .and_then(|d| d.as_array())
            .is_some_and(|list| !list.is_empty());
    if has_derivation {
        if form.get("derivation_cleared") != Some(&Value::Bool(true)) {
            res.reasons
                .push("the derivation is not marked cleared (step 4)".to_string());
        }
    } else {
        res.notes.push(
            "no derivation is given by the loaded dictionaries; look it up in a larger dictionary"
                .to_string(),
        );
    }
    let mut ianswers: Vec<(String, &Map<String, Value>)> = Vec::new();
    if let Some(list) = form.get("idioms").and_then(|s| s.as_array()) {
        for a in list {
            if let Some(obj) = a.as_object() {
                let key = key_of(&value_string(a.get("phrase")));
                if let Some(pos) = ianswers.iter().position(|(k, _)| *k == key) {
                    if let Some(slot) = ianswers.get_mut(pos) {
                        slot.1 = obj;
                    }
                } else {
                    ianswers.push((key, obj));
                }
            }
        }
    }
    for e in &entries {
        for it in &e.record.idioms {
            let mut row = IdiomRow {
                phrase: it.phrase.clone(),
                verdict: "REJECT".to_string(),
                accepted: 0,
                needed: rules.idiom_needed,
                reasons: Vec::new(),
                sentences: Vec::new(),
            };
            let key = key_of(&it.phrase);
            let answer = ianswers.iter().find(|(k, _)| *k == key).map(|(_, o)| *o);
            match answer {
                None => row
                    .reasons
                    .push(format!("idiom \"{}\" is not answered (step 5)", it.phrase)),
                Some(a) if a.get("skip") == Some(&Value::Bool(true)) => {
                    row.reasons.push(format!(
                        "idiom \"{}\" cannot be skipped; the idioms of the word are cleared as well (step 5)",
                        it.phrase
                    ));
                }
                Some(a) => {
                    let sentences = a
                        .get("sentences")
                        .and_then(|s| s.as_array())
                        .cloned()
                        .unwrap_or_default();
                    let judged = judge_all_values(
                        &sentences,
                        &it.phrase,
                        &it.text,
                        &context,
                        rules.threshold,
                    );
                    for item in &judged {
                        for r in &item.reasons {
                            row.reasons.push(format!(
                                "idiom \"{}\" sentence {} {}",
                                it.phrase, item.i, r
                            ));
                        }
                    }
                    row.accepted = judged.iter().filter(|x| x.ok).count();
                    row.sentences = judged;
                    if row.accepted < rules.idiom_needed {
                        row.reasons.push(format!(
                            "idiom \"{}\" needs at least {} accepted sentences (has {})",
                            it.phrase, rules.idiom_needed, row.accepted
                        ));
                    }
                    if a.get("concept_clear") != Some(&Value::Bool(true)) {
                        row.reasons
                            .push(format!("idiom \"{}\": concept_clear is not true (step 5)", it.phrase));
                    }
                    if row.reasons.is_empty() {
                        row.verdict = "PASS".to_string();
                    }
                }
            }
            row.reasons = row.reasons.iter().map(|r| clip(r, 199)).collect();
            res.reasons.extend(row.reasons.clone());
            res.idioms.push(row);
        }
    }
    let has_notes = entries
        .iter()
        .any(|e| !e.record.notes.is_empty() || !e.record.synonyms.is_empty());
    if has_notes && form.get("notes_cleared") != Some(&Value::Bool(true)) {
        res.reasons
            .push("the usage notes and synonyms are not marked cleared (step 6)".to_string());
    }
    if let Some(inside) = form.get("inside_words").and_then(|s| s.as_array()) {
        for w in inside {
            if let Some(text) = w.as_str() {
                let collapsed = collapse(text);
                if !collapsed.is_empty() && !cleared.contains(&key_of(&collapsed)) {
                    res.reasons.push(format!(
                        "the word \"{collapsed}\", found inside a definition, is not cleared (step 7)"
                    ));
                }
            }
        }
    }
    let flat_senses: Vec<&crate::dict::Sense> = entries
        .iter()
        .flat_map(|e| e.record.senses.iter())
        .collect();
    for (row, sense) in res.senses.iter().zip(flat_senses.iter()) {
        if row.verdict == "SKIP" {
            continue;
        }
        for t in tokens(&sense.text) {
            if !cleared.contains(&t)
                && t != k
                && !res.not_in_ledger.contains(&t)
                && res.not_in_ledger.len() < 200
            {
                res.not_in_ledger.push(t);
            }
        }
    }
    res.not_in_ledger.sort();
    res.cleared = res.reasons.is_empty();
    if res.cleared {
        cleared.insert(k);
    }
    res
}

/// The default rules.
pub fn evaluate(form: &Value, records: &[Record], cleared: &mut BTreeSet<String>) -> EvalResult {
    evaluate_with(
        form,
        records,
        "webster1913.jsonl",
        cleared,
        &Rules::default(),
        1,
        &[],
    )
}

/// Every word this result tree cleared, children first.
pub fn recorded_words(result: &EvalResult) -> Vec<String> {
    let mut out = Vec::new();
    fn walk(node: &EvalResult, out: &mut Vec<String>) {
        for child in &node.children {
            walk(child, out);
        }
        if node.cleared {
            out.push(node.word.clone());
        }
    }
    walk(result, &mut out);
    out
}

/// The count fields a ledger line carries.
pub fn counts(result: &EvalResult) -> (usize, usize, usize, usize) {
    let senses_cleared = result.senses.iter().filter(|r| r.verdict == "PASS").count();
    let senses_skipped = result.senses.iter().filter(|r| r.verdict == "SKIP").count();
    let sentences: usize = result.senses.iter().map(|r| r.accepted).sum();
    let idioms_cleared = result.idioms.iter().filter(|r| r.verdict == "PASS").count();
    (senses_cleared, senses_skipped, sentences, idioms_cleared)
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used, clippy::panic, clippy::indexing_slicing)]
mod tests {
    use super::*;

    #[test]
    fn empty_object_has_no_word() {
        let mut cleared = BTreeSet::new();
        let r = evaluate(&serde_json::json!({}), &[], &mut cleared);
        assert_eq!(r.reasons, vec!["the object has no word"]);
    }
}
