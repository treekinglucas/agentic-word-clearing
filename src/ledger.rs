//! The append-only ledger, one JSON object per line.
#![deny(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::indexing_slicing
)]

use std::collections::BTreeSet;
use std::fs::OpenOptions;
use std::io::{BufRead, BufReader, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};

use serde_json::{json, Value};

use crate::clearing::{counts, EvalResult};
use crate::dict::{lookup_records, Record};
use crate::error::{AwcError, AwcResult};
use crate::settings::Options;
use crate::text::{collapse, key_of};

pub fn ledger_path(opts: &Options) -> PathBuf {
    opts.data_dir
        .join("ledger")
        .join(format!("{}.jsonl", opts.user))
}

pub fn state_path(opts: &Options, word: &str) -> PathBuf {
    let name = key_of(word).replace(' ', "_");
    // The dictionary is part of the name: if the student switches to a
    // simpler dictionary mid-clearing, the saved answers belong to the old
    // dictionary and are not read against the new one's senses.
    let dictionary = opts
        .senses_dict
        .as_ref()
        .and_then(|p| p.file_stem())
        .and_then(|s| s.to_str())
        .map(|s| s.to_lowercase())
        .unwrap_or_else(|| "dictionary".to_string());
    opts.data_dir
        .join("state")
        .join(&opts.user)
        .join(format!("{dictionary}-{name}.json"))
}

/// Create a folder and its parents. A new folder is mode 0700 on Unix.
pub fn ensure_dir(path: &Path) -> AwcResult<()> {
    let existed = path.exists();
    std::fs::create_dir_all(path).map_err(|e| {
        AwcError::new(
            "E23",
            format!("the folder {} cannot be made: {e}", path.display()),
        )
    })?;
    #[cfg(unix)]
    if !existed {
        use std::os::unix::fs::PermissionsExt;
        let _ = std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o700));
    }
    Ok(())
}

/// Read the ledger. Invalid lines are skipped and counted. The ledger file
/// missing is an empty ledger.
pub fn read_ledger(path: &Path, warn: bool) -> AwcResult<(Vec<Value>, usize)> {
    let mut lines: Vec<Value> = Vec::new();
    let mut invalid = 0usize;
    let file = match std::fs::File::open(path) {
        Ok(f) => f,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok((lines, invalid)),
        Err(e) => {
            return Err(AwcError::new(
                "E39",
                format!("the file cannot be read: {e}"),
            ))
        }
    };
    let reader = BufReader::new(file);
    for line in reader.lines() {
        let Ok(line) = line else {
            invalid += 1;
            continue;
        };
        if line.trim().is_empty() {
            continue;
        }
        match serde_json::from_str::<Value>(&line) {
            Ok(v) if v.is_object() => lines.push(v),
            _ => invalid += 1,
        }
    }
    if warn && invalid > 0 {
        eprintln!(
            "awc: warning: {invalid} line(s) of {} are not valid and were skipped",
            path.display()
        );
    }
    Ok((lines, invalid))
}

/// The set of word keys already recorded for the user.
pub fn cleared_keys(path: &Path) -> AwcResult<BTreeSet<String>> {
    let (lines, _) = read_ledger(path, false)?;
    Ok(lines
        .iter()
        .filter_map(|v| v.get("key").and_then(|k| k.as_str()))
        .map(|s| s.to_string())
        .collect())
}

/// One word in the ledger listing: its word, its latest time and its count.
pub struct LedgerWord {
    pub word: String,
    pub key: String,
    pub at: String,
    pub times: usize,
}

pub fn list_ledger(path: &Path) -> AwcResult<Vec<LedgerWord>> {
    let (lines, _) = read_ledger(path, true)?;
    let mut by_key: std::collections::BTreeMap<String, LedgerWord> = std::collections::BTreeMap::new();
    for line in lines {
        let Some(key) = line.get("key").and_then(|k| k.as_str()) else {
            continue;
        };
        let word = line
            .get("word")
            .and_then(|w| w.as_str())
            .unwrap_or(key)
            .to_string();
        let at = line
            .get("at")
            .and_then(|a| a.as_str())
            .unwrap_or("")
            .to_string();
        match by_key.get_mut(key) {
            Some(entry) => {
                entry.times += 1;
                if at > entry.at {
                    entry.at = at;
                    entry.word = word;
                }
            }
            None => {
                by_key.insert(
                    key.to_string(),
                    LedgerWord {
                        word,
                        key: key.to_string(),
                        at,
                        times: 1,
                    },
                );
            }
        }
    }
    Ok(by_key.into_values().collect())
}

fn e50(path: &Path, e: &std::io::Error) -> AwcError {
    AwcError::new(
        "E50",
        format!(
            "the ledger {} could not be written: {e}. The word is NOT recorded",
            path.display()
        ),
    )
}

/// Append one line, computing `seq` under a lock as one more than the number
/// of valid lines already in the file. The line is written and synced in one
/// call; the caller is told a word is recorded only when this returns Ok.
pub fn append_record<F>(path: &Path, make_line: F) -> AwcResult<usize>
where
    F: FnOnce(usize) -> String,
{
    if let Some(parent) = path.parent() {
        ensure_dir(parent)?;
    }
    let mut options = OpenOptions::new();
    options.read(true).write(true).create(true).append(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600);
    }
    let mut file = options.open(path).map_err(|e| e50(path, &e))?;
    file.lock().map_err(|e| e50(path, &e))?;
    let count = {
        file.seek(SeekFrom::Start(0))
            .map_err(|e| e50(path, &e))?;
        let reader = BufReader::new(&file);
        let mut count = 0usize;
        for line in reader.lines() {
            let Ok(line) = line else { continue };
            if line.trim().is_empty() {
                continue;
            }
            if serde_json::from_str::<Value>(&line).is_ok() {
                count += 1;
            }
        }
        count
    };
    let seq = count + 1;
    let text = make_line(seq);
    file.write_all(text.as_bytes()).map_err(|e| e50(path, &e))?;
    file.write_all(b"\n").map_err(|e| e50(path, &e))?;
    file.sync_all().map_err(|e| e50(path, &e))?;
    let _ = file.unlock();
    Ok(seq)
}

/// Build the ledger line for one recorded word.
pub fn build_line(
    opts: &Options,
    form: &Value,
    result: &EvalResult,
    records: &[Record],
    dict_names: &[String],
    seq: usize,
    at: &str,
) -> String {
    let (senses_cleared, senses_skipped, sentences, idioms_cleared) = counts(result);
    let found = lookup_records(&result.word, records, "");
    let has_derivation = found
        .entries
        .iter()
        .any(|e| e.record.derivation.as_ref().is_some_and(|d| !d.is_empty()))
        || form
            .get("derivation")
            .and_then(|d| d.as_array())
            .is_some_and(|list| !list.is_empty());
    let derivation_cleared = form.get("derivation_cleared") == Some(&Value::Bool(true));
    let derivation = if has_derivation && derivation_cleared {
        "cleared"
    } else {
        "not_given"
    };
    let context = form
        .get("context")
        .and_then(|c| c.as_str())
        .map(collapse)
        .unwrap_or_default();
    let inside_words: Vec<String> = form
        .get("inside_words")
        .and_then(|i| i.as_array())
        .map(|list| {
            list.iter()
                .filter_map(|w| w.as_str())
                .map(collapse)
                .filter(|w| !w.is_empty())
                .collect()
        })
        .unwrap_or_default();
    let empty = json!([]);
    let answers = json!({
        "senses": form.get("senses").cloned().unwrap_or_else(|| empty.clone()),
        "idioms": form.get("idioms").cloned().unwrap_or(empty),
    });
    let line = json!({
        "awc": 1,
        "seq": seq,
        "at": at,
        "user": opts.user,
        "word": collapse(&result.word),
        "key": key_of(&result.word),
        "dictionaries": dict_names,
        "context": context,
        "senses_cleared": senses_cleared,
        "senses_skipped": senses_skipped,
        "sentences": sentences,
        "derivation": derivation,
        "idioms_cleared": idioms_cleared,
        "notes_cleared": form.get("notes_cleared") == Some(&Value::Bool(true)),
        "inside_words": inside_words,
        "answers": answers,
    });
    serde_json::to_string(&line).unwrap_or_else(|_| "{}".to_string())
}

/// Write the state file for the typed walk (mode 0600).
pub fn write_state(path: &Path, value: &Value) -> AwcResult<()> {
    if let Some(parent) = path.parent() {
        ensure_dir(parent)?;
    }
    let mut options = OpenOptions::new();
    options.write(true).create(true).truncate(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600);
    }
    let mut file = options.open(path).map_err(|e| {
        AwcError::new(
            "E51",
            format!("your progress could not be saved to {}: {e}", path.display()),
        )
    })?;
    let text = serde_json::to_string(value).unwrap_or_else(|_| "{}".to_string());
    file.write_all(text.as_bytes()).map_err(|e| {
        AwcError::new(
            "E51",
            format!("your progress could not be saved to {}: {e}", path.display()),
        )
    })?;
    file.write_all(b"\n").map_err(|e| {
        AwcError::new(
            "E51",
            format!("your progress could not be saved to {}: {e}", path.display()),
        )
    })?;
    file.sync_all().map_err(|e| {
        AwcError::new(
            "E51",
            format!("your progress could not be saved to {}: {e}", path.display()),
        )
    })?;
    Ok(())
}
