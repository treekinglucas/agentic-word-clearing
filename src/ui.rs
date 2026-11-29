//! Human output: the lookup page, the submit result, the reasons. Prompts are
//! written and flushed so a person at the keyboard sees them.
#![deny(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::indexing_slicing
)]

use std::io::{BufRead, Write};

use crate::clearing::EvalResult;
use crate::dict::Lookup;
use crate::error::{AwcError, AwcResult};

/// Write and flush. A closed stdout ends the program quietly (exit 0).
pub fn emit<W: Write>(out: &mut W, text: &str) -> AwcResult<()> {
    out.write_all(text.as_bytes()).map_err(io_error)?;
    out.flush().map_err(io_error)
}

pub fn io_error(e: std::io::Error) -> AwcError {
    if e.kind() == std::io::ErrorKind::BrokenPipe {
        AwcError::broken_pipe()
    } else {
        AwcError::new("E99", format!("cannot write to the output: {e}"))
    }
}

/// One line from the keyboard. None when the input has ended.
pub fn read_line<R: BufRead>(input: &mut R) -> Option<String> {
    let mut line = String::new();
    match input.read_line(&mut line) {
        Ok(0) => None,
        Ok(_) => {
            while line.ends_with('\n') || line.ends_with('\r') {
                line.pop();
            }
            Some(line)
        }
        Err(_) => None,
    }
}

const WIDTH: usize = 78;

/// Wrap a complete line at 78 columns; continuation lines start with
/// `continuation`.
fn wrap_line(line: &str, continuation: &str) -> String {
    let words: Vec<&str> = line.split_whitespace().collect();
    if words.is_empty() {
        return String::new();
    }
    let mut lines: Vec<String> = Vec::new();
    let mut current = String::new();
    for word in words {
        if current.is_empty() {
            current.push_str(word);
        } else if current.chars().count() + 1 + word.chars().count() <= WIDTH {
            current.push(' ');
            current.push_str(word);
        } else {
            lines.push(current.clone());
            current = format!("{continuation}{word}");
        }
    }
    if !current.is_empty() {
        lines.push(current);
    }
    lines.join("\n")
}

/// The entry as a person reads it.
pub fn lookup_human(found: &Lookup, dictionary_names: &[String]) -> String {
    if found.entries.is_empty() {
        return format!(
            "no entry for \"{}\" in: {}\n",
            found.word,
            dictionary_names.join(", ")
        );
    }
    let mut out = String::new();
    for entry in &found.entries {
        let pos = entry
            .record
            .pos
            .as_ref()
            .map(|p| format!("  {p}"))
            .unwrap_or_default();
        out.push_str(&format!(
            "{}{}  [{}]\n",
            entry.record.headword, pos, entry.dictionary
        ));
        for sense in &entry.record.senses {
            let mut line = format!("  {}.{}  {}", entry.entry, sense.n, sense.text);
            if sense.skippable {
                line.push_str(&format!(
                    "    skip unless used this way: {}",
                    sense.labels.join(" ")
                ));
            }
            out.push_str(&wrap_line(&line, "  "));
            out.push('\n');
        }
        match (&entry.record.derivation, &entry.derivation_source) {
            (Some(d), Some(source)) => {
                out.push_str(&wrap_line(
                    &format!("  derivation (from {source}): {d}"),
                    "  ",
                ));
                out.push('\n');
            }
            (Some(d), None) => {
                out.push_str(&wrap_line(&format!("  derivation: {d}"), "  "));
                out.push('\n');
            }
            (None, _) => out.push_str("  derivation: none given in this dictionary\n"),
        }
        if !entry.record.idioms.is_empty() {
            out.push_str("  idioms:\n");
            for idiom in &entry.record.idioms {
                let line = format!("    {}: {}", idiom.phrase, idiom.text);
                out.push_str(&wrap_line(&line, "    "));
                out.push('\n');
            }
        }
        if !entry.record.notes.is_empty() {
            out.push_str("  notes:\n");
            for note in &entry.record.notes {
                out.push_str(&wrap_line(&format!("    {note}"), "    "));
                out.push('\n');
            }
        }
        if !entry.record.synonyms.is_empty() {
            out.push_str("  synonyms:\n");
            for syn in &entry.record.synonyms {
                out.push_str(&wrap_line(&format!("    {syn}"), "    "));
                out.push('\n');
            }
        }
    }
    out
}

/// The submit/clear result as a person reads it, ending with CLEARED or
/// NOT CLEARED.
pub fn result_human(result: &EvalResult, ledger_path: &str) -> String {
    let mut out = String::new();
    for row in &result.senses {
        if row.verdict == "SKIP" {
            out.push_str(&format!("sense {}.{}: SKIP\n", row.entry, row.n));
        } else {
            out.push_str(&format!(
                "sense {}.{}: {} ({} of {})\n",
                row.entry, row.n, row.verdict, row.accepted, row.needed
            ));
        }
        for reason in &row.reasons {
            out.push_str(&format!("  {reason}\n"));
        }
    }
    for row in &result.idioms {
        out.push_str(&format!(
            "idiom \"{}\": {} ({} of {})\n",
            row.phrase, row.verdict, row.accepted, row.needed
        ));
        for reason in &row.reasons {
            out.push_str(&format!("  {reason}\n"));
        }
    }
    for note in &result.notes {
        out.push_str(&format!("note: {note}\n"));
    }
    if result.cleared {
        out.push_str(&format!(
            "CLEARED: {}. Recorded in {ledger_path}.\n",
            result.word
        ));
    } else {
        out.push_str(&format!(
            "NOT CLEARED: {}. {} thing(s) to finish:\n",
            result.word,
            result.reasons.len()
        ));
        for (i, reason) in result.reasons.iter().enumerate() {
            out.push_str(&format!("{}. {reason}\n", i + 1));
        }
    }
    out
}

/// The reasons only, as the typed walk prints them when a file changed
/// underneath (section 9, step 8).
pub fn reasons_human(result: &EvalResult) -> String {
    let mut out = String::new();
    for row in &result.senses {
        if row.verdict == "SKIP" {
            out.push_str(&format!("sense {}.{}: SKIP\n", row.entry, row.n));
        } else {
            out.push_str(&format!(
                "sense {}.{}: {} ({} of {})\n",
                row.entry, row.n, row.verdict, row.accepted, row.needed
            ));
        }
        for reason in &row.reasons {
            out.push_str(&format!("  {reason}\n"));
        }
    }
    for row in &result.idioms {
        out.push_str(&format!(
            "idiom \"{}\": {} ({} of {})\n",
            row.phrase, row.verdict, row.accepted, row.needed
        ));
        for reason in &row.reasons {
            out.push_str(&format!("  {reason}\n"));
        }
    }
    out
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used, clippy::panic, clippy::indexing_slicing)]
mod tests {
    use super::*;

    #[test]
    fn wrapping_keeps_words() {
        let line = "a ".repeat(100);
        let got = wrap_line(&line, "  ");
        assert!(got.lines().all(|l| l.chars().count() <= WIDTH));
    }
}
