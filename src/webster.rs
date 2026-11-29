//! The Webster 1913 importer (Project Gutenberg ebook 29765 text format).
//! Ported from the oracle's `import_webster`, `parse_entry` and helpers.
#![deny(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::indexing_slicing
)]

use regex::Regex;

use crate::dict::{Idiom, Record, Sense};
use crate::error::{AwcError, AwcResult};
use crate::text::{collapse, key_of, letters};

const ALLOWED_HEAD: &str = " '-;.,&/";

fn is_headline(line: &str) -> bool {
    let s = line.trim_end();
    if s.is_empty() || s.chars().count() > 80 {
        return false;
    }
    let Some(first) = s.chars().next() else {
        return false;
    };
    if !first.is_alphabetic() || !first.is_uppercase() {
        return false;
    }
    if s.chars().any(|c| c.is_lowercase()) {
        return false;
    }
    s.chars()
        .all(|c| c.is_alphanumeric() || ALLOWED_HEAD.contains(c))
}

fn head_forms(headline: &str) -> Vec<String> {
    headline
        .split(';')
        .map(collapse)
        .filter(|s| !s.is_empty())
        .collect()
}

/// True when the text is nothing but a part-of-speech mark (`n.`, `a.`,
/// `adv.`), with an optional usage label after it.
fn pos_only(text: &str) -> bool {
    let before_bracket = text.split('[').next().unwrap_or(text);
    let bare = before_bracket.trim().trim_end_matches('.').trim();
    matches!(
        bare,
        "n" | "v" | "a" | "adv" | "adj" | "p" | "pp" | "conj" | "prep" | "interj" | "pron"
    )
}

/// Webster prints a word's derived forms after `--` with the printer's
/// stress marks, as `Fluff"i*ness, n.` or `A`ble-bod"ied*ness, n.`. A
/// derived form is another word, not a phrase of this one, so it is not an
/// idiom. A single printed word followed only by a part of speech is the
/// same shape and is refused too.
fn derived_form_note(phrase: &str, text: &str) -> bool {
    if phrase.contains('"') || phrase.contains('*') || phrase.contains('`') {
        return true;
    }
    phrase.split_whitespace().nth(1).is_none() && pos_only(text)
}

/// (labels, skippable) for a sense or idiom text.
fn label_of(text: &str) -> (Vec<String>, bool) {
    let mut labels: Vec<String> = Vec::new();
    if let Ok(subject) = Regex::new(r"^\(([A-Z][A-Za-z\u{00C0}-\u{00FF}.& ]{1,23})\)") {
        if let Some(caps) = subject.captures(text.trim()) {
            if let Some(group) = caps.get(1) {
                labels.push(format!("({})", group.as_str()));
            }
        }
    }
    if let Ok(usage) = Regex::new(r"\[((?:Obs|Archaic)[^\]]{0,30})\]") {
        for caps in usage.captures_iter(text) {
            if let Some(group) = caps.get(1) {
                labels.push(format!("[{}]", group.as_str()));
            }
        }
    }
    let skippable = !labels.is_empty();
    (labels, skippable)
}

/// (phrase, text) when the segment reads as "Phrase, meaning".
fn idiom_split(seg: &str) -> Option<(String, String)> {
    let first = seg.chars().next()?;
    if !first.is_uppercase() {
        return None;
    }
    let mut best: Option<(usize, usize, &str)> = None; // (char index, byte index, delimiter)
    for delim in [", ", " (", ". "] {
        if let Some(byte) = seg.find(delim) {
            if byte == 0 {
                continue;
            }
            let char_index = seg.get(..byte).map(|p| p.chars().count()).unwrap_or(0);
            if char_index > 60 {
                continue;
            }
            if best.is_none() || char_index < best.map(|(c, _, _)| c).unwrap_or(usize::MAX) {
                best = Some((char_index, byte, delim));
            }
        }
    }
    let (_, byte, delim) = best?;
    let phrase = seg.get(..byte).unwrap_or("").trim().to_string();
    if phrase.is_empty() || phrase.split_whitespace().count() > 8 {
        return None;
    }
    let text = if delim == " (" {
        seg.get(byte + 1..).unwrap_or("").trim().to_string()
    } else {
        seg.get(byte + delim.len()..).unwrap_or("").trim().to_string()
    };
    Some((phrase, text))
}

/// (inside, rest) of the text after "Etym:".
fn bracket(text: &str) -> (String, String) {
    let d = text.trim();
    if !d.starts_with('[') {
        return (collapse(d), String::new());
    }
    let mut depth = 0i32;
    for (k, c) in d.char_indices() {
        if c == '[' {
            depth += 1;
        } else if c == ']' {
            depth -= 1;
            if depth == 0 {
                return (
                    collapse(d.get(1..k).unwrap_or("")),
                    d.get(k + 1..).unwrap_or("").trim().to_string(),
                );
            }
        }
    }
    (collapse(d.get(1..).unwrap_or("")), String::new())
}

/// Take every leading `Etym: [...]` segment off `main`, adding each to the
/// derivation. What is left is the definition text. A `Etym:` with no
/// bracket after it is a transcription artifact (ALIAS, n.); the text after
/// it is the definition.
fn strip_etym(main: &mut String, derivation: &mut Option<String>) {
    loop {
        let Some(after) = main.strip_prefix("Etym:") else {
            return;
        };
        let after = after.trim_start();
        if !after.starts_with('[') {
            *main = after.trim().to_string();
            return;
        }
        let (inside, remainder) = bracket(after);
        if !inside.is_empty() {
            *derivation = Some(match derivation.take() {
                Some(d) => format!("{d} | {inside}"),
                None => inside,
            });
        }
        let rest = remainder.trim().to_string();
        if rest.is_empty() {
            main.clear();
            return;
        }
        *main = rest;
        if !main.starts_with("Etym:") {
            return;
        }
    }
}

/// How many `[` are still open at the end of the text.
fn open_brackets(text: &str) -> i32 {
    let mut depth = 0i32;
    for c in text.chars() {
        if c == '[' {
            depth += 1;
        } else if c == ']' {
            depth -= 1;
        }
    }
    depth
}

/// True when a line is printed the way a definition starts (a label, "(a)",
/// a number, `Defn:`). An etymology continuation (`OHG. wintar, G.
/// winter...`) and a stray bracket fragment (`(.] Etym:`, `(aften
/// evening), ...`) are not.
fn is_definition_start(line: &str) -> bool {
    let t = line.trim_start();
    if t.starts_with("Defn:") {
        return true;
    }
    if let Some(rest) = t.strip_prefix('[') {
        // A usage label such as "[Obs.]". A stray bracket fragment
        // ("] [Written also...") starts with "]", not "[".
        return rest
            .find(']')
            .is_some_and(|close| rest.get(..close).is_some_and(|l| l.chars().count() <= 30));
    }
    if let Some(rest) = t.strip_prefix('(') {
        // A label or an "(a)" mark: after its close comes the definition,
        // another label, or the end of the line. "(aften evening), Sw."
        // and "(.] Etym:" fail this.
        let Some(close) = rest.find(')') else {
            return false;
        };
        let after = rest.get(close + 1..).unwrap_or("").trim_start();
        return after.is_empty()
            || after.starts_with('(')
            || after.chars().next().is_some_and(|c| c.is_uppercase());
    }
    let mut chars = t.chars();
    if chars.next().is_some_and(|c| c.is_ascii_digit()) {
        return t.contains('.') || t.contains(')');
    }
    false
}

/// The byte index of the `]` that closes the first `[` in the text.
fn first_bracket_close(text: &str) -> Option<usize> {
    let mut depth = 0i32;
    let mut seen = false;
    for (k, c) in text.char_indices() {
        if c == '[' {
            depth += 1;
            seen = true;
        } else if c == ']' {
            depth -= 1;
            if seen && depth == 0 {
                return Some(k);
            }
        }
    }
    None
}

/// True when the first `[` in the text has a matching `]`.
fn bracket_closed(text: &str) -> bool {
    let mut depth = 0i32;
    for c in text.chars() {
        if c == '[' {
            depth += 1;
        } else if c == ']' {
            depth -= 1;
            if depth == 0 {
                return true;
            }
        }
    }
    false
}

#[derive(Clone, Copy)]
enum Last {
    Sense(usize),
    Idiom(usize),
    Note(usize),
    Syn(usize),
    /// A printed derived form that is not kept. It still ends the run
    /// above it, so text after it is not read back into that sense.
    Derived,
}

fn pos_of(display: &str) -> Option<String> {
    let (_, mut cand) = display.split_once(", ")?;
    for cut in [" [", ";"] {
        if let Some((before, _)) = cand.split_once(cut) {
            cand = before;
        }
    }
    let cand = cand.trim();
    let re = Regex::new(r"^(?:[a-z]{1,7}\.\s?(?:&\s)?){1,4}$").ok()?;
    if re.is_match(cand) {
        Some(cand.to_string())
    } else {
        None
    }
}

fn title_of(forms: &[String]) -> String {
    let Some(first) = forms.first() else {
        return String::new();
    };
    let mut chars = first.chars();
    let Some(head) = chars.next() else {
        return String::new();
    };
    let mut out = String::new();
    out.extend(head.to_uppercase());
    out.push_str(&chars.as_str().to_lowercase());
    out
}

/// Parse one headword block into one record per spelling.
fn parse_entry(headline: &str, lines: &[&str]) -> Vec<Record> {
    let forms = head_forms(headline);
    let mut j = 0usize;
    while lines.get(j).is_some_and(|l| !l.trim().is_empty()) {
        j += 1;
    }
    let header_lines: Vec<&str> = lines
        .get(..j)
        .unwrap_or(&[])
        .iter()
        .map(|l| l.trim())
        .collect();
    let header = header_lines.join(" ");
    let mut derivation: Option<String> = None;
    // Text printed in the unbroken block after the head is the first
    // definition. Gutenberg leaves no blank line between them in many
    // entries (VINE, AVIATOR, BLUEBELL), so without this the whole
    // definition is taken for header and lost.
    let mut header_rest = String::new();
    let display = if let Some((before, after)) = header.split_once("Etym:") {
        if !bracket_closed(after) && header_lines.len() > 1 {
            // The transcriber dropped the close of the etymology bracket
            // (GEODE, ACTINIA, AGRIMONY, WINTER). The etymology continues
            // until a line printed like a definition starts; that line and
            // the rest are the definition. If no such line is found
            // (WINTER), the whole block is etymology and the definition is
            // in the body below the blank line.
            if let Some(k) = (1..header_lines.len())
                .find(|&i| header_lines.get(i).is_some_and(|l| is_definition_start(l)))
            {
                let head = header_lines.get(..k).unwrap_or(&[]).join(" ");
                let after_head = head.split_once("Etym:").map(|(_, a)| a).unwrap_or("");
                let (inside, _) = bracket(after_head);
                if !inside.is_empty() {
                    derivation = Some(inside);
                }
                header_rest = collapse(&header_lines.get(k..).unwrap_or(&[]).join(" "));
            } else {
                let (inside, remainder) = bracket(after);
                if !inside.is_empty() {
                    derivation = Some(inside);
                }
                header_rest = collapse(&remainder);
            }
        } else {
            let (inside, remainder) = bracket(after);
            if !inside.is_empty() {
                derivation = Some(inside);
            }
            let mut rest = collapse(&remainder);
            rest = rest
                .trim_start_matches([',', ';', '.'])
                .trim_start()
                .to_string();
            strip_etym(&mut rest, &mut derivation);
            // A long bracket note before the definition ("[Sometimes
            // abbreviated to proen.] (Anat.) ...") is not the definition;
            // look past it. A short label such as "[Obs.]" is kept.
            if rest.starts_with('[') {
                if let Some(close) = rest.find(']') {
                    let note_len = rest.get(1..close).map(|n| n.chars().count()).unwrap_or(0);
                    let after = rest.get(close + 1..).unwrap_or("").trim_start().to_string();
                    if note_len > 30 && !after.is_empty() && is_definition_start(&after) {
                        rest = after;
                    }
                }
            }
            if !rest.is_empty() {
                // Text after a closed etymology bracket is the definition
                // only when it is printed like one (VINE: "(Bot.) (a)...",
                // ALIAS: "Etym: (Law) (a)..."); an early stray "]" leaves
                // an etymology fragment (BAT, BOWER, SCRIMMAGE), which
                // belongs with the derivation.
                if is_definition_start(&rest) {
                    header_rest = rest;
                } else if let Some(d) = derivation.take() {
                    derivation = Some(format!("{d} | {rest}"));
                } else {
                    derivation = Some(rest);
                }
            }
        }
        before.to_string()
    } else if header_lines.len() > 1 {
        // No etymology. The head runs to the end of the first line, or,
        // when that line leaves a bracket open (an inflection list), through
        // the line that closes it (BRIGHTEN, BIVOUAC, GARRISON). Whatever
        // follows is the first definition (AVIATOR, BLUEBELL).
        let first = header_lines.first().copied().unwrap_or("");
        if open_brackets(first) > 0 {
            match first_bracket_close(&header) {
                Some(k) => {
                    header_rest = collapse(header.get(k + 1..).unwrap_or(""));
                    header.get(..=k).unwrap_or("").trim().to_string()
                }
                None => header.clone(),
            }
        } else {
            header_rest = collapse(&header_lines.get(1..).unwrap_or(&[]).join(" "));
            first.to_string()
        }
    } else {
        header.clone()
    };
    let pos = pos_of(&display);

    let mut senses: Vec<Sense> = Vec::new();
    let mut idioms: Vec<Idiom> = Vec::new();
    let mut notes: Vec<String> = Vec::new();
    let mut synonyms: Vec<String> = Vec::new();
    let mut last: Option<Last> = None;
    let mut last_n: u64 = 0;
    let title = title_of(&forms);

    let mut paras: Vec<String> = Vec::new();
    let mut cur: Vec<&str> = Vec::new();
    for raw in lines.get(j..).unwrap_or(&[]) {
        if !raw.trim().is_empty() {
            cur.push(raw.trim());
        } else if !cur.is_empty() {
            paras.push(cur.join(" "));
            cur.clear();
        }
    }
    if !cur.is_empty() {
        paras.push(cur.join(" "));
    }
    if !header_rest.is_empty() {
        paras.insert(0, header_rest);
    }

    let split_re = Regex::new(r"(?:^|\s)--\s").ok();
    let number_re = Regex::new(r"(?s)^(\d{1,3})\.\s+(.*)$").ok();

    for para in paras {
        if let Some(rest) = para.strip_prefix("Syn.") {
            synonyms.push(collapse(rest.trim_start_matches([' ', '-'])));
            last = Some(Last::Syn(synonyms.len().saturating_sub(1)));
            continue;
        }
        let pieces: Vec<String> = match &split_re {
            Some(re) => re.split(&para).map(|s| s.to_string()).collect(),
            None => vec![para.clone()],
        };
        let mut main = pieces.first().map(|s| s.trim().to_string()).unwrap_or_default();
        let mut found: Vec<(String, String)> = Vec::new();
        for seg in pieces.iter().skip(1) {
            let seg = seg.trim();
            if let Some((phrase, text)) = idiom_split(seg) {
                found.push((phrase, text));
            } else if let Some(last_found) = found.last_mut() {
                last_found.1.push_str(" -- ");
                last_found.1.push_str(seg);
            } else {
                main.push_str(" -- ");
                main.push_str(seg);
                main = main.trim().to_string();
            }
        }
        if !found.is_empty() && !title.is_empty() {
            let mut cut: Option<usize> = None;
            for lead in [format!(". {title} "), format!(". To {} ", title.to_lowercase())] {
                if let Some(idx) = main.rfind(&lead) {
                    cut = Some(cut.map_or(idx, |c| c.max(idx)));
                }
            }
            if let Some(cut) = cut {
                if let Some((phrase, text)) = idiom_split(main.get(cut + 2..).unwrap_or("")) {
                    found.insert(0, (phrase, text));
                    main = main.get(..cut + 1).unwrap_or("").trim().to_string();
                }
            }
        }
        if !main.is_empty() {
            strip_etym(&mut main, &mut derivation);
        }
        if !main.is_empty() {
            let numbered = number_re.as_ref().and_then(|re| {
                re.captures(&main).and_then(|caps| {
                    let n = caps.get(1)?.as_str().parse::<u64>().ok()?;
                    let rest = caps.get(2)?.as_str().to_string();
                    Some((n, rest))
                })
            });
            let numbered_next = numbered
                .as_ref()
                .is_some_and(|(n, _)| *n == last_n + 1);
            if numbered_next {
                if let Some((_, rest)) = numbered {
                    last_n += 1;
                    let mut rest = rest.trim().to_string();
                    if let Some(after) = rest.strip_prefix("Etym:") {
                        let (inside, remainder) = bracket(after);
                        if !inside.is_empty() {
                            let part = format!("(sense {last_n}) {inside}");
                            derivation = Some(match derivation {
                                Some(d) => format!("{d} | {part}"),
                                None => part,
                            });
                        }
                        rest = remainder;
                    }
                    senses.push(Sense {
                        n: last_n,
                        text: rest,
                        labels: Vec::new(),
                        skippable: false,
                    });
                    last = Some(Last::Sense(senses.len().saturating_sub(1)));
                }
            } else if let Some(after) = main.strip_prefix("Etym:") {
                let inside = bracket(after).0;
                if !inside.is_empty() {
                    derivation = Some(match derivation {
                        Some(d) => format!("{d} | {inside}"),
                        None => inside,
                    });
                }
            } else if let Some(body) = main.strip_prefix("Defn:") {
                let body = body.trim();
                match last {
                    Some(Last::Sense(idx)) => {
                        if let Some(sense) = senses.get_mut(idx) {
                            sense.text = format!("{} {}", sense.text, body).trim().to_string();
                        }
                    }
                    _ => {
                        last_n += 1;
                        senses.push(Sense {
                            n: last_n,
                            text: body.to_string(),
                            labels: Vec::new(),
                            skippable: false,
                        });
                        last = Some(Last::Sense(senses.len().saturating_sub(1)));
                    }
                }
            } else if let Some(note) = main.strip_prefix("Note:") {
                notes.push(note.trim().to_string());
                last = Some(Last::Note(notes.len().saturating_sub(1)));
            } else if last.is_none() {
                last_n += 1;
                senses.push(Sense {
                    n: last_n,
                    text: main.clone(),
                    labels: Vec::new(),
                    skippable: false,
                });
                last = Some(Last::Sense(senses.len().saturating_sub(1)));
            } else if let Some(Last::Sense(idx)) = last {
                if let Some(sense) = senses.get_mut(idx) {
                    sense.text.push(' ');
                    sense.text.push_str(&main);
                }
            } else if let Some(Last::Note(idx)) = last {
                if let Some(note) = notes.get_mut(idx) {
                    note.push(' ');
                    note.push_str(&main);
                }
            } else if let Some(Last::Idiom(idx)) = last {
                if let Some(idiom) = idioms.get_mut(idx) {
                    idiom.text.push(' ');
                    idiom.text.push_str(&main);
                }
            } else if let Some(Last::Syn(idx)) = last {
                if let Some(syn) = synonyms.get_mut(idx) {
                    syn.push(' ');
                    syn.push_str(&main);
                }
            }
        }
        for (phrase, text) in found {
            if derived_form_note(&phrase, &text) {
                last = Some(Last::Derived);
                continue;
            }
            idioms.push(Idiom {
                phrase,
                text,
                labels: Vec::new(),
                skippable: false,
            });
            last = Some(Last::Idiom(idioms.len().saturating_sub(1)));
        }
    }

    senses.retain(|s| !collapse(&s.text).is_empty());
    for sense in &mut senses {
        sense.text = collapse(&sense.text);
        let (labels, skippable) = label_of(&sense.text);
        sense.labels = labels;
        sense.skippable = skippable;
    }
    let mut seen: Vec<String> = Vec::new();
    let mut kept: Vec<Idiom> = Vec::new();
    for mut idiom in idioms {
        idiom.text = collapse(&idiom.text)
            .trim_end_matches(',')
            .trim()
            .to_string();
        let k = key_of(&idiom.phrase);
        if seen.contains(&k) {
            continue;
        }
        seen.push(k);
        let (labels, skippable) = label_of(&idiom.text);
        idiom.labels = labels;
        idiom.skippable = skippable;
        kept.push(idiom);
    }
    let notes_out: Vec<String> = notes
        .iter()
        .map(|n| collapse(n))
        .filter(|n| !n.is_empty())
        .collect();
    let synonyms_out: Vec<String> = synonyms.into_iter().filter(|s| !s.is_empty()).collect();
    let mut out: Vec<Record> = Vec::new();
    for form in &forms {
        out.push(Record {
            key: key_of(form),
            headword: collapse(headline),
            pos: pos.clone(),
            derivation: derivation.clone(),
            senses: senses.clone(),
            idioms: kept.clone(),
            notes: notes_out.clone(),
            synonyms: synonyms_out.clone(),
        });
    }
    out
}

/// Turn the Gutenberg text into dictionary records.
pub fn import_webster(text: &str) -> AwcResult<Vec<Record>> {
    let text = text.replace('\r', "");
    let lines: Vec<&str> = text.split('\n').collect();
    let start = lines
        .iter()
        .position(|l| l.starts_with("*** START OF"))
        .ok_or_else(|| {
            AwcError::new(
                "E35",
                "this is not the Project Gutenberg Webster file (no \"*** START OF\" line)",
            )
        })?;
    let end = lines
        .iter()
        .position(|l| l.starts_with("*** END OF"))
        .unwrap_or(lines.len());
    let lines: Vec<&str> = lines
        .get(start + 1..end)
        .unwrap_or(&[])
        .to_vec();
    let mut heads: Vec<usize> = Vec::new();
    for (i, line) in lines.iter().enumerate() {
        if !is_headline(line) {
            continue;
        }
        if i > 0 && lines.get(i.saturating_sub(1)).is_some_and(|l| !l.trim().is_empty()) {
            continue;
        }
        let Some(next) = lines.get(i + 1) else {
            continue;
        };
        if next.trim().is_empty() {
            continue;
        }
        let forms = head_forms(line);
        let Some(first) = forms.first() else {
            continue;
        };
        if letters(first).is_empty() {
            continue;
        }
        if !letters(next).starts_with(&letters(first)) {
            continue;
        }
        heads.push(i);
    }
    let mut records: Vec<Record> = Vec::new();
    for (n, i) in heads.iter().enumerate() {
        let stop = heads.get(n + 1).copied().unwrap_or(lines.len());
        let headline = lines.get(*i).copied().unwrap_or("");
        let body = lines.get(i + 1..stop).unwrap_or(&[]);
        records.extend(parse_entry(headline, body));
    }
    Ok(records)
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used, clippy::panic, clippy::indexing_slicing)]
mod tests {
    use super::*;

    #[test]
    fn no_marker_is_e35() {
        match import_webster("no marker here") {
            Err(e) => assert_eq!(e.code, "E35"),
            Ok(_) => panic!("expected E35"),
        }
    }

    #[test]
    fn empty_body_has_no_records() {
        let records = import_webster("*** START OF X\n\n").unwrap_or_default();
        assert!(records.is_empty());
    }
}
