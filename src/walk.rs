//! The typed walk, `awc clear WORD`. It builds the same form `submit` reads,
//! saves progress after every answer, and at the end runs `evaluate` and
//! writes the ledger exactly as `submit` does.
#![deny(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::indexing_slicing
)]

use std::collections::{BTreeMap, BTreeSet};
use std::io::{BufRead, Write};
use std::path::Path;

use serde_json::{json, Value};

use crate::checker::judge_all_values;
use crate::clearing::{evaluate_with, Rules};
use crate::derivations::DerivationFinder;
use crate::dictionaries;
use crate::dict::{lookup_records, template_from_lookup_with_sources, Record};
use crate::error::AwcResult;
use crate::ledger::{
    append_record, build_line, cleared_keys, ledger_path, read_ledger, state_path, write_state,
};
use crate::settings::Options;
use crate::text::{collapse, key_of, normalise};
use crate::time::now_utc;
use crate::ui::{emit, read_line};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WalkOutcome {
    Cleared,
    NotCleared,
    InputEnded,
}

struct SenseInfo {
    entry: usize,
    n: u64,
    text: String,
    labels: Vec<String>,
    skippable: bool,
}

struct IdiomInfo {
    key: String,
    phrase: String,
    text: String,
}

/// How many words this clearing has sent the student into definitions for.
pub struct ChainState {
    inside_cleared: usize,
    warned: bool,
    /// The word the clearing started on, for the command the notice offers.
    root: String,
    threshold: usize,
}

impl ChainState {
    pub fn new(root: &str, threshold: usize) -> ChainState {
        ChainState {
            inside_cleared: 0,
            warned: false,
            root: collapse(root),
            threshold: threshold.max(1),
        }
    }

    /// The notice, given once: the source says get a simpler dictionary.
    fn notice(&mut self, opts: &Options) -> Option<String> {
        if self.warned || self.inside_cleared < self.threshold {
            return None;
        }
        self.warned = true;
        let mut text = format!(
            "Many words inside definitions — the source says get a simpler dictionary. You have cleared {} words inside definitions in this clearing.\n",
            self.inside_cleared
        );
        let chosen = opts.senses_dict.as_deref();
        let offer = chosen
            .and_then(|c| dictionaries::next_simpler(c, &opts.dicts))
            .map(|path| {
                let alias = dictionaries::alias_of(&path);
                format!(
                    "A simpler dictionary is installed: {} ({}). To switch: awc clear {} --use {}. Your ledger keeps the words already cleared; this word's own steps start again in the simpler dictionary.\n",
                    dictionaries::describe(&path),
                    path.display(),
                    self.root,
                    alias
                )
            })
            .unwrap_or_else(|| {
                "No simpler dictionary is installed. scripts/fetch-simple-wiktionary.sh adds the simplest one (Simple English Wiktionary).\n"
                    .to_string()
            });
        text.push_str(&offer);
        Some(text)
    }
}

fn save_state(path: &Path, form: &Value, done: &BTreeSet<String>) -> AwcResult<()> {
    let list: Vec<String> = done.iter().cloned().collect();
    let value = json!({ "form": form, "done": list });
    write_state(path, &value)
}

fn load_state(path: &Path) -> Option<(Value, BTreeSet<String>)> {
    let text = std::fs::read_to_string(path).ok()?;
    let value: Value = serde_json::from_str(&text).ok()?;
    let form = value.get("form")?;
    if !form.is_object() {
        return None;
    }
    let mut done = BTreeSet::new();
    for id in value.get("done")?.as_array()? {
        done.insert(id.as_str()?.to_string());
    }
    Some((form.clone(), done))
}

fn set_sense(form: &mut Value, entry: usize, n: u64, skip: Option<bool>, sentences: Option<Vec<String>>, clear: Option<bool>) {
    let Some(list) = form.get_mut("senses").and_then(|s| s.as_array_mut()) else {
        return;
    };
    for item in list.iter_mut() {
        let same_entry = item.get("entry").and_then(|v| v.as_u64()) == Some(entry as u64);
        let same_n = item.get("n").and_then(|v| v.as_u64()) == Some(n);
        if same_entry && same_n {
            if let Some(skip) = skip {
                if let Some(obj) = item.as_object_mut() {
                    obj.insert("skip".to_string(), Value::Bool(skip));
                }
            }
            if let Some(sentences) = &sentences {
                if let Some(obj) = item.as_object_mut() {
                    obj.insert(
                        "sentences".to_string(),
                        Value::Array(sentences.iter().cloned().map(Value::String).collect()),
                    );
                }
            }
            if let Some(clear) = clear {
                if let Some(obj) = item.as_object_mut() {
                    obj.insert("concept_clear".to_string(), Value::Bool(clear));
                }
            }
        }
    }
}

fn set_idiom(form: &mut Value, key: &str, sentences: Option<Vec<String>>, clear: Option<bool>) {
    let Some(list) = form.get_mut("idioms").and_then(|s| s.as_array_mut()) else {
        return;
    };
    for item in list.iter_mut() {
        let phrase = item.get("phrase").and_then(|v| v.as_str()).unwrap_or("");
        if key_of(phrase) != key {
            continue;
        }
        if let Some(sentences) = &sentences {
            if let Some(obj) = item.as_object_mut() {
                obj.insert(
                    "sentences".to_string(),
                    Value::Array(sentences.iter().cloned().map(Value::String).collect()),
                );
            }
        }
        if let Some(clear) = clear {
            if let Some(obj) = item.as_object_mut() {
                obj.insert("concept_clear".to_string(), Value::Bool(clear));
            }
        }
    }
}

fn add_inside(form: &mut Value, word: &str) {
    let Some(list) = form.get_mut("inside_words").and_then(|v| v.as_array_mut()) else {
        return;
    };
    if !list.iter().any(|w| w.as_str() == Some(word)) {
        list.push(Value::String(word.to_string()));
    }
}

fn form_string(form: &Value, field: &str) -> String {
    form.get(field)
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .to_string()
}

fn read_answer<R: BufRead, W: Write>(
    path: &Path,
    form: &Value,
    done: &BTreeSet<String>,
    input: &mut R,
    out: &mut W,
) -> AwcResult<Option<String>> {
    match read_line(input) {
        Some(line) => Ok(Some(line)),
        None => {
            save_state(path, form, done)?;
            emit(
                out,
                "input ended; your progress is saved. Run the same command to go on.\n",
            )?;
            Ok(None)
        }
    }
}

fn used_sentences(form: &Value, current: (usize, u64)) -> BTreeMap<String, String> {
    let mut used: BTreeMap<String, String> = BTreeMap::new();
    let Some(list) = form.get("senses").and_then(|s| s.as_array()) else {
        return used;
    };
    for item in list {
        let entry = item.get("entry").and_then(|v| v.as_u64()).unwrap_or(0) as usize;
        let n = item.get("n").and_then(|v| v.as_u64()).unwrap_or(0);
        if (entry, n) == current {
            continue;
        }
        let label = format!("{entry}.{n}");
        if let Some(sentences) = item.get("sentences").and_then(|s| s.as_array()) {
            for s in sentences {
                let norm = normalise(s.as_str().unwrap_or(""));
                if !norm.is_empty() {
                    used.entry(norm).or_insert(label.clone());
                }
            }
        }
    }
    used
}

fn yes(answer: &str) -> bool {
    let a = answer.trim().to_lowercase();
    a == "y" || a == "yes"
}

/// The walk for one word. Inner words are walked one level deeper.
#[allow(clippy::too_many_arguments)]
fn walk<R: BufRead, W: Write>(
    opts: &Options,
    records: &[Record],
    dict_names: &[String],
    rules: &Rules,
    finder: &mut DerivationFinder,
    chain: &mut ChainState,
    word: &str,
    context_arg: Option<&str>,
    input: &mut R,
    out: &mut W,
    depth: usize,
    ancestors: &[String],
) -> AwcResult<WalkOutcome> {
    let dict_name = opts
        .senses_dict
        .as_ref()
        .and_then(|p| p.file_name())
        .and_then(|n| n.to_str())
        .map(|s| s.to_string())
        .unwrap_or_else(|| dict_names.first().cloned().unwrap_or_default());
    let mut found = lookup_records(word, records, &dict_name);
    finder.fill_lookup(&mut found)?;
    if found.entries.is_empty() {
        emit(
            out,
            &format!(
                "no entry for \"{}\" in: {}. Nothing is cleared. Name a dictionary that has the word: --use NAME (see awc dicts) or --dict FILE\n",
                collapse(word),
                dict_names.join(", ")
            ),
        )?;
        return Ok(WalkOutcome::NotCleared);
    }
    let state_file = state_path(opts, word);
    let key = key_of(word);
    let headword = found
        .entries
        .first()
        .map(|e| {
            e.record
                .headword
                .split(';')
                .next()
                .unwrap_or("")
                .to_string()
        })
        .unwrap_or_else(|| collapse(word));

    let mut done: BTreeSet<String> = BTreeSet::new();
    let form: Value = if state_file.exists() {
        match load_state(&state_file) {
            Some((f, d)) => {
                emit(
                    out,
                    &format!("going on with {} from where you stopped\n", collapse(word)),
                )?;
                done = d;
                f
            }
            None => {
                let bad = format!("{}.bad", state_file.display());
                let _ = std::fs::rename(&state_file, &bad);
                emit(
                    out,
                    &format!(
                        "the saved progress for {} could not be read; it was set aside as {bad} and the word starts fresh\n",
                        collapse(word)
                    ),
                )?;
                let template = template_from_lookup_with_sources(&found, &opts.user);
                match serde_json::to_value(template) {
                    Ok(v) => v,
                    Err(_) => json!({}),
                }
            }
        }
    } else {
        let template = template_from_lookup_with_sources(&found, &opts.user);
        match serde_json::to_value(template) {
            Ok(v) => v,
            Err(_) => json!({}),
        }
    };
    let mut form = form;

    // If the word is already cleared, say so and go on.
    let ledger_file = ledger_path(opts);
    if let Ok((lines, _)) = read_ledger(&ledger_file, false) {
        let mut latest: Option<String> = None;
        for line in &lines {
            if line.get("key").and_then(|k| k.as_str()) == Some(&key) {
                if let Some(at) = line.get("at").and_then(|a| a.as_str()) {
                    if latest.as_deref().is_none_or(|l| at > l) {
                        latest = Some(at.to_string());
                    }
                }
            }
        }
        if let Some(at) = latest {
            emit(
                out,
                &format!(
                    "{} was cleared on {}. Clearing it again adds a new line to your ledger.\n",
                    collapse(word),
                    at
                ),
            )?;
        }
    }

    // Step 1: the entry.
    emit(out, &crate::ui::lookup_human(&found, dict_names))?;

    // Sensed list.
    let mut sense_list: Vec<SenseInfo> = Vec::new();
    for entry in &found.entries {
        for sense in &entry.record.senses {
            sense_list.push(SenseInfo {
                entry: entry.entry,
                n: sense.n,
                text: sense.text.clone(),
                labels: sense.labels.clone(),
                skippable: sense.skippable,
            });
        }
    }
    let idiom_list: Vec<IdiomInfo> = found
        .entries
        .iter()
        .flat_map(|e| e.record.idioms.iter())
        .map(|i| IdiomInfo {
            key: key_of(&i.phrase),
            phrase: i.phrase.clone(),
            text: i.text.clone(),
        })
        .collect();

    // Step 2: context. The line is required (Handbook step 2).
    if !done.contains("context") {
        let context = match context_arg {
            Some(c) if !c.trim().is_empty() => c.to_string(),
            _ => loop {
                emit(out, "The line you met the word in: ")?;
                let Some(line) = read_answer(&state_file, &form, &done, input, out)? else {
                    return Ok(WalkOutcome::InputEnded);
                };
                if line.trim().is_empty() {
                    emit(
                        out,
                        "The steps start from where the word was met. Type the line, or the sentence you heard it in.\n",
                    )?;
                    continue;
                }
                break line;
            },
        };
        if let Some(obj) = form.as_object_mut() {
            obj.insert("context".to_string(), Value::String(context));
        }
        done.insert("context".to_string());
        save_state(&state_file, &form, &done)?;
    }
    let context = form_string(&form, "context");

    // Step 3: the definition that fits. This is asked even when the entry has
    // one definition; the student names it.
    if !done.contains("fits") && !sense_list.is_empty() {
        loop {
            emit(
                out,
                "Which definition fits that line? Type its number (for example 1.2): ",
            )?;
            let Some(answer) = read_answer(&state_file, &form, &done, input, out)? else {
                return Ok(WalkOutcome::InputEnded);
            };
            let answer = answer.trim().to_string();
            let choice = sense_list
                .iter()
                .find(|s| format!("{}.{}", s.entry, s.n) == answer);
            if let Some(chosen) = choice {
                if let Some(obj) = form.as_object_mut() {
                    obj.insert(
                        "fits".to_string(),
                        json!({"entry": chosen.entry, "n": chosen.n}),
                    );
                }
                break;
            }
            emit(out, "that is not one of the definitions listed.\n")?;
        }
        done.insert("fits".to_string());
        save_state(&state_file, &form, &done)?;
    }
    let fitting: Option<(usize, u64)> = form.get("fits").and_then(|f| {
        Some((
            f.get("entry")?.as_u64()? as usize,
            f.get("n")?.as_u64()?,
        ))
    });

    // The fitting definition is worked first, then the others in order.
    let mut order: Vec<usize> = Vec::new();
    if let Some(fit) = fitting {
        if let Some(pos) = sense_list
            .iter()
            .position(|s| (s.entry, s.n) == fit)
        {
            order.push(pos);
        }
    }
    for (i, _) in sense_list.iter().enumerate() {
        if !order.contains(&i) {
            order.push(i);
        }
    }

    // Step 4: each definition.
    for pos in order {
        let Some(info) = sense_list.get(pos) else {
            continue;
        };
        let sense_id = format!("sense:{}.{}", info.entry, info.n);
        let inside_id = format!("inside:{}.{}", info.entry, info.n);
        if done.contains(&sense_id) {
            continue;
        }
        emit(
            out,
            &format!("--- {} {}.{} ---\n{}\n", headword, info.entry, info.n, info.text),
        )?;
        if info.skippable && fitting != Some((info.entry, info.n)) {
            emit(
                out,
                &format!(
                    "This definition is labelled {}. It is not cleared, because your line does not use the word that way.\n",
                    info.labels.join(" ")
                ),
            )?;
            set_sense(&mut form, info.entry, info.n, Some(true), None, None);
            done.insert(sense_id);
            save_state(&state_file, &form, &done)?;
            continue;
        }
        // Words inside the definition, cleared at once.
        while !done.contains(&inside_id) {
            emit(
                out,
                "Any word in this definition you do not fully understand? Type it, or press Enter for none: ",
            )?;
            let Some(answer) = read_answer(&state_file, &form, &done, input, out)? else {
                return Ok(WalkOutcome::InputEnded);
            };
            let inner_word = collapse(&answer);
            if inner_word.is_empty() {
                done.insert(inside_id.clone());
                save_state(&state_file, &form, &done)?;
                break;
            }
            let inner_key = key_of(&inner_word);
            if inner_key == key || ancestors.contains(&inner_key) {
                emit(
                    out,
                    &format!("{inner_word} is already being cleared; carry on.\n"),
                )?;
                done.insert(inside_id.clone());
                save_state(&state_file, &form, &done)?;
                break;
            }
            if depth >= rules.max_depth {
                emit(
                    out,
                    &format!(
                        "You are {} words deep. If you are spending this long on words inside definitions, get a simpler dictionary (--dict FILE). Carrying on with {headword}.\n",
                        rules.max_depth
                    ),
                )?;
                done.insert(inside_id.clone());
                save_state(&state_file, &form, &done)?;
                break;
            }
            add_inside(&mut form, &inner_word);
            save_state(&state_file, &form, &done)?;
            emit(
                out,
                &format!("You met {} in this definition: {}\n", inner_word, info.text),
            )?;
            let mut inner_ancestors: Vec<String> = ancestors.to_vec();
            inner_ancestors.push(key.clone());
            let inner = walk(
                opts,
                records,
                dict_names,
                rules,
                finder,
                chain,
                &inner_word,
                Some(info.text.as_str()),
                input,
                out,
                depth + 1,
                &inner_ancestors,
            )?;
            match inner {
                WalkOutcome::Cleared => {
                    chain.inside_cleared += 1;
                    if let Some(notice) = chain.notice(opts) {
                        emit(out, "\n")?;
                        emit(out, &notice)?;
                    }
                    emit(
                        out,
                        &format!("Back to {} {}.{}:\n{}\n", headword, info.entry, info.n, info.text),
                    )?;
                    continue;
                }
                WalkOutcome::InputEnded => {
                    save_state(&state_file, &form, &done)?;
                    return Ok(WalkOutcome::InputEnded);
                }
                WalkOutcome::NotCleared => {
                    save_state(&state_file, &form, &done)?;
                    return Ok(WalkOutcome::NotCleared);
                }
            }
        }
        // Sentences and the clear-idea question.
        let mut accepted: Vec<String> = Vec::new();
        let mut number = 1usize;
        let used = used_sentences(&form, (info.entry, info.n));
        emit(
            out,
            &format!(
                "Make up sentences using {headword} with this meaning. Use the word itself, spelled as above. One per line. At least {}; a blank line when you have a clear idea of this meaning.\n",
                rules.needed
            ),
        )?;
        'definition: loop {
            loop {
                emit(out, &format!("  {number}: "))?;
                let Some(line) = read_answer(&state_file, &form, &done, input, out)? else {
                    return Ok(WalkOutcome::InputEnded);
                };
                if line.trim().is_empty() {
                    if accepted.len() < rules.needed {
                        emit(
                            out,
                            &format!(
                                "  {} accepted; {} are needed.\n",
                                accepted.len(),
                                rules.needed
                            ),
                        )?;
                        continue;
                    }
                    break;
                }
                let mut candidate: Vec<Value> = accepted
                    .iter()
                    .cloned()
                    .map(Value::String)
                    .collect();
                candidate.push(Value::String(line.clone()));
                let judged = judge_all_values(
                    &candidate,
                    &headword,
                    &info.text,
                    &context,
                    opts.overlap,
                );
                let mut reasons = judged
                    .last()
                    .map(|j| j.reasons.clone())
                    .unwrap_or_default();
                let norm = normalise(&line);
                if reasons.is_empty() && !norm.is_empty() {
                    if let Some(other) = used.get(&norm) {
                        reasons.push(format!("was already used for sense {other}"));
                    }
                }
                if reasons.is_empty() {
                    accepted.push(line);
                    number = accepted.len() + 1;
                } else {
                    for reason in reasons {
                        emit(out, &format!("  not accepted: {reason}\n"))?;
                    }
                }
            }
            emit(
                out,
                &format!(
                    "Do you have a clear idea of this meaning of {headword}? (y/n): "
                ),
            )?;
            let Some(answer) = read_answer(&state_file, &form, &done, input, out)? else {
                return Ok(WalkOutcome::InputEnded);
            };
            if yes(&answer) {
                set_sense(
                    &mut form,
                    info.entry,
                    info.n,
                    Some(false),
                    Some(accepted.clone()),
                    Some(true),
                );
                done.insert(sense_id.clone());
                save_state(&state_file, &form, &done)?;
                break 'definition;
            }
            emit(out, "Then make more sentences.\n")?;
        }
    }

    // Step 5: the derivation, from another dictionary when this one has none.
    if !done.contains("derivation") {
        let derivations: Vec<(String, Option<String>)> = found
            .entries
            .iter()
            .filter_map(|e| {
                e.record
                    .derivation
                    .clone()
                    .filter(|d| !d.is_empty())
                    .map(|d| (d, e.derivation_source.clone()))
            })
            .collect();
        if derivations.is_empty() {
            emit(
                out,
                &format!(
                    "No installed dictionary gives a derivation for {headword}. Look it up in a larger dictionary.\n"
                ),
            )?;
        } else {
            let source = derivations
                .iter()
                .find_map(|(_, source)| source.clone());
            match source {
                Some(source) => emit(out, &format!("--- derivation (from {source}) ---\n"))?,
                None => emit(out, "--- derivation ---\n")?,
            }
            for (d, _) in &derivations {
                emit(out, &format!("{d}\n"))?;
            }
            emit(
                out,
                "Read where the word came from. Press Enter when it is clear to you: ",
            )?;
            if read_answer(&state_file, &form, &done, input, out)?.is_none() {
                return Ok(WalkOutcome::InputEnded);
            }
            if let Some(obj) = form.as_object_mut() {
                obj.insert("derivation_cleared".to_string(), Value::Bool(true));
            }
        }
        done.insert("derivation".to_string());
        save_state(&state_file, &form, &done)?;
    }

    // Step 6: the idioms.
    for info in &idiom_list {
        let idiom_id = format!("idiom:{}", info.key);
        if done.contains(&idiom_id) {
            continue;
        }
        emit(
            out,
            &format!("--- idiom: {} ---\n{}\n", info.phrase, info.text),
        )?;
        let mut accepted: Vec<String> = Vec::new();
        let mut number = 1usize;
        emit(
            out,
            &format!(
                "Make up sentences using {} as printed. One per line. At least {}; a blank line when you have a clear idea of this meaning.\n",
                info.phrase, rules.idiom_needed
            ),
        )?;
        'idiom: loop {
            loop {
                emit(out, &format!("  {number}: "))?;
                let Some(line) = read_answer(&state_file, &form, &done, input, out)? else {
                    return Ok(WalkOutcome::InputEnded);
                };
                if line.trim().is_empty() {
                    if accepted.len() < rules.idiom_needed {
                        emit(
                            out,
                            &format!(
                                "  {} accepted; {} are needed.\n",
                                accepted.len(),
                                rules.idiom_needed
                            ),
                        )?;
                        continue;
                    }
                    break;
                }
                let mut candidate: Vec<Value> = accepted
                    .iter()
                    .cloned()
                    .map(Value::String)
                    .collect();
                candidate.push(Value::String(line.clone()));
                let judged = judge_all_values(
                    &candidate,
                    &info.phrase,
                    &info.text,
                    &context,
                    opts.overlap,
                );
                let reasons = judged
                    .last()
                    .map(|j| j.reasons.clone())
                    .unwrap_or_default();
                if reasons.is_empty() {
                    accepted.push(line);
                    number = accepted.len() + 1;
                } else {
                    for reason in reasons {
                        emit(out, &format!("  not accepted: {reason}\n"))?;
                    }
                }
            }
            emit(
                out,
                &format!(
                    "Do you have a clear idea of this meaning of {}? (y/n): ",
                    info.phrase
                ),
            )?;
            let Some(answer) = read_answer(&state_file, &form, &done, input, out)? else {
                return Ok(WalkOutcome::InputEnded);
            };
            if yes(&answer) {
                set_idiom(&mut form, &info.key, Some(accepted.clone()), Some(true));
                done.insert(idiom_id.clone());
                save_state(&state_file, &form, &done)?;
                break 'idiom;
            }
            emit(out, "Then make more sentences.\n")?;
        }
    }

    // Step 7: notes and synonyms.
    if !done.contains("notes") {
        let notes: Vec<String> = form
            .get("notes")
            .and_then(|n| n.as_array())
            .map(|a| a.iter().filter_map(|v| v.as_str()).map(|s| s.to_string()).collect())
            .unwrap_or_default();
        let synonyms: Vec<String> = form
            .get("synonyms")
            .and_then(|n| n.as_array())
            .map(|a| a.iter().filter_map(|v| v.as_str()).map(|s| s.to_string()).collect())
            .unwrap_or_default();
        if !notes.is_empty() || !synonyms.is_empty() {
            if !notes.is_empty() {
                emit(out, "--- notes ---\n")?;
                for note in &notes {
                    emit(out, &format!("{note}\n"))?;
                }
            }
            if !synonyms.is_empty() {
                emit(out, "--- synonyms ---\n")?;
                for syn in &synonyms {
                    emit(out, &format!("{syn}\n"))?;
                }
            }
            emit(out, "Read them. Press Enter when they are clear to you: ")?;
            if read_answer(&state_file, &form, &done, input, out)?.is_none() {
                return Ok(WalkOutcome::InputEnded);
            }
            if let Some(obj) = form.as_object_mut() {
                obj.insert("notes_cleared".to_string(), Value::Bool(true));
            }
        }
        done.insert("notes".to_string());
        save_state(&state_file, &form, &done)?;
    }

    // Finish.
    let mut cleared = cleared_keys(&ledger_file)?;
    let result = evaluate_with(
        &form,
        records,
        &dict_name,
        &mut cleared,
        rules,
        depth,
        ancestors,
    );
    if result.cleared {
        let at = now_utc();
        let path = ledger_file.clone();
        match append_record(&path, |seq| {
            build_line(opts, &form, &result, records, dict_names, seq, &at)
        }) {
            Ok(_) => {
                let _ = std::fs::remove_file(&state_file);
                emit(
                    out,
                    &format!(
                        "CLEARED: {}. Recorded in {}.\n",
                        result.word,
                        ledger_file.display()
                    ),
                )?;
                if !context.trim().is_empty() {
                    emit(out, &format!("Now go back to: {context}\n"))?;
                }
                Ok(WalkOutcome::Cleared)
            }
            Err(e) => Err(e),
        }
    } else {
        emit(out, &crate::ui::result_human(&result, &ledger_file.display().to_string()))?;
        save_state(&state_file, &form, &done)?;
        Ok(WalkOutcome::NotCleared)
    }
}

/// The entry point of `awc clear`.
pub fn run_clear<R: BufRead, W: Write>(
    opts: &Options,
    records: &[Record],
    dict_names: &[String],
    word: &str,
    context: Option<&str>,
    input: &mut R,
    out: &mut W,
) -> AwcResult<WalkOutcome> {
    let rules = Rules::from(opts);
    let mut finder = DerivationFinder::new(opts.fallback_dicts.clone());
    let mut chain = ChainState::new(word, opts.chain_threshold);
    walk(
        opts,
        records,
        dict_names,
        &rules,
        &mut finder,
        &mut chain,
        word,
        context,
        input,
        out,
        1,
        &[],
    )
}
