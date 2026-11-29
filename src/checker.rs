//! The sentence rules. Ported from the oracle's `content_words`,
//! `longest_common_run`, `lcs_len`, `frame_kind`, `check_sentence` and
//! `judge_all`.
#![deny(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::indexing_slicing
)]

use std::collections::BTreeSet;

use regex::Regex;
use serde::Serialize;
use serde_json::Value;

use crate::forms::{head_parts, uses_word};
use crate::tables::{is_adj_ed, is_adj_ing, is_aux, is_be, is_common_verb, is_stop, COVERAGE, COPY_RUN, DEFAULT_OVERLAP};
use crate::text::{clip, collapse, fold, tokens};

pub fn content_words(text: &str, headword: Option<&str>) -> BTreeSet<String> {
    let parts: BTreeSet<String> = match headword {
        Some(h) => head_parts(h).into_iter().collect(),
        None => BTreeSet::new(),
    };
    tokens(text)
        .into_iter()
        .filter(|t| !is_stop(t) && !parts.contains(t))
        .collect()
}

/// The longest run of word tokens shared by `a` and `b`, when it is at least
/// `minimum` tokens long.
pub fn longest_common_run(a: &str, b: &str, minimum: usize) -> Vec<String> {
    let left = tokens(a);
    let right = tokens(b);
    let mut best: Vec<String> = Vec::new();
    if left.is_empty() || right.is_empty() {
        return best;
    }
    let mut prev = vec![0usize; right.len() + 1];
    for i in 1..=left.len() {
        let mut cur = vec![0usize; right.len() + 1];
        for j in 1..=right.len() {
            if left.get(i - 1) == right.get(j - 1) {
                let length = prev.get(j - 1).copied().unwrap_or(0) + 1;
                if let Some(cell) = cur.get_mut(j) {
                    *cell = length;
                }
                if length >= minimum && length > best.len() {
                    best = left.get(i - length..i).unwrap_or(&[]).to_vec();
                }
            }
        }
        prev = cur;
    }
    best
}

pub fn lcs_len(a: &[String], b: &[String]) -> usize {
    let mut prev = vec![0usize; b.len() + 1];
    for x in a {
        let mut cur = vec![0usize];
        for (j, y) in b.iter().enumerate() {
            let up_left = prev.get(j).copied().unwrap_or(0) + 1;
            let up = prev.get(j + 1).copied().unwrap_or(0);
            let left = cur.get(j).copied().unwrap_or(0);
            cur.push(if x == y { up_left } else { up.max(left) });
        }
        prev = cur;
    }
    prev.last().copied().unwrap_or(0)
}

fn head_pattern(headword: &str) -> Option<String> {
    let parts = head_parts(headword);
    if parts.is_empty() {
        return None;
    }
    if parts.len() == 1 {
        return parts.first().map(|p| format!("(?:{})", regex::escape(p)));
    }
    Some(
        parts
            .iter()
            .map(|p| regex::escape(p))
            .collect::<Vec<String>>()
            .join("[ -]"),
    )
}

fn has_verb(words: &[String]) -> bool {
    for w in words {
        if is_be(w) || is_aux(w) || is_common_verb(w) {
            return true;
        }
        if w.chars().count() > 3 && w.ends_with("ed") && !is_adj_ed(w) {
            return true;
        }
        if w.chars().count() > 4 && w.ends_with("ing") && !is_adj_ing(w) {
            return true;
        }
    }
    false
}

fn matches(pattern: &str, text: &str) -> bool {
    // A pattern that does not compile counts as no match and never panics.
    Regex::new(pattern)
        .map(|re| re.is_match(text))
        .unwrap_or(false)
}

fn captures1(pattern: &str, text: &str) -> Option<String> {
    let re = Regex::new(pattern).ok()?;
    let caps = re.captures(text)?;
    caps.get(1).map(|m| m.as_str().to_string())
}

/// None, "frame" (a definition frame) or "mention" (talks about the word).
pub fn frame_kind(sentence: &str, headword: &str) -> Option<&'static str> {
    let head = head_pattern(headword)?;
    let low = tokens(sentence).join(" ");
    let raw = collapse(&fold(sentence));
    let start = format!(r"^(?:(?:a|an|the) )?{head}");
    if matches(&format!(r"^\s*(?:(?:a|an|the)\s+)?{head}\s*:"), &raw) {
        return Some("frame");
    }
    if matches(&format!(r"^to {head} is to \S"), &low) {
        return Some("frame");
    }
    let mention_patterns = [
        format!(r"\bthe word {head}\b"),
        format!(r"\bthe term {head}\b"),
        format!(r"\bby {head} we mean\b"),
        format!(r"\b(?:definition|meaning) of (?:(?:a|an|the) )?{head}\b"),
        format!(r"\b{head} (?:is|are|can be) defined\b"),
    ];
    for pat in &mention_patterns {
        if matches(pat, &low) {
            return Some("mention");
        }
    }
    if matches(
        &format!(r"{start} (?:means|mean|refers to|refer to|stands for|signifies|denotes)\b"),
        &low,
    ) {
        return Some("frame");
    }
    if matches(
        &format!(r"{start} (?:is|are) (?:when|where|what|a word|the word|a term|the name)\b"),
        &low,
    ) {
        return Some("frame");
    }
    if let Some(tail) = captures1(&format!(r"{start} (?:is|are) (.+)$"), &low) {
        let tail_words: Vec<String> = tail.split_whitespace().map(|s| s.to_string()).collect();
        if !tail_words.is_empty()
            && tail_words.len() <= 8
            && low.split_whitespace().count() <= 14
            && !has_verb(&tail_words)
        {
            return Some("frame");
        }
    }
    None
}

/// Reasons for rejecting one sentence; empty when it is accepted.
pub fn check_sentence_with(
    text: &str,
    headword: &str,
    sense_text: &str,
    context: &str,
    threshold: f64,
) -> Vec<String> {
    let toks = tokens(text);
    if toks.len() < 4 {
        return vec!["is too short to show the word in use".to_string()];
    }
    let mut reasons: Vec<String> = Vec::new();
    let used = uses_word(text, headword);
    if !used {
        reasons.push(format!(
            "does not use the word \"{}\" itself (another form of it is another word)",
            collapse(headword)
        ));
    }
    let words = content_words(text, Some(headword));
    if used && words.len() < 2 {
        reasons.push(
            "says almost nothing besides the word; put the word to work in a real statement"
                .to_string(),
        );
    }
    let defn = content_words(sense_text, Some(headword));
    if words.len() >= 3 && !defn.is_empty() {
        let shared = words.intersection(&defn).count();
        let ratio = shared as f64 / words.len() as f64;
        if ratio > threshold {
            reasons.push(format!(
                "restates the definition (word overlap {ratio:.2} > {threshold:.2})"
            ));
        } else if defn.len() >= 3 && shared as f64 / defn.len() as f64 >= COVERAGE {
            reasons.push(format!(
                "restates the definition (it uses {shared} of the definition's {})",
                defn.len()
            ));
        }
    }
    let run = longest_common_run(text, sense_text, COPY_RUN);
    if !run.is_empty() {
        reasons.push(format!(
            "copies the definition text (\"{}\")",
            run.iter().take(10).cloned().collect::<Vec<String>>().join(" ")
        ));
    } else {
        let run = longest_common_run(text, context, COPY_RUN);
        if !run.is_empty() {
            reasons.push(format!(
                "copies the line the word came from (\"{}\")",
                run.iter().take(10).cloned().collect::<Vec<String>>().join(" ")
            ));
        }
    }
    match frame_kind(text, headword) {
        Some("frame") => reasons.push(format!(
            "is a definition frame (\"{} ...\"), not a use of the word",
            toks.iter().take(3).cloned().collect::<Vec<String>>().join(" ")
        )),
        Some("mention") => reasons.push("talks about the word instead of using it".to_string()),
        _ => {}
    }
    reasons
}

pub fn check_sentence(text: &str, headword: &str, sense_text: &str, context: &str) -> Vec<String> {
    check_sentence_with(text, headword, sense_text, context, DEFAULT_OVERLAP)
}

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct Judged {
    pub i: usize,
    pub ok: bool,
    pub reasons: Vec<String>,
}

/// Judge every sentence of a set, applying the repeat rules against the
/// sentences before it. Non-string items are read as empty sentences.
pub fn judge_all_values(
    sentences: &[Value],
    headword: &str,
    sense_text: &str,
    context: &str,
    threshold: f64,
) -> Vec<Judged> {
    let mut judged: Vec<Judged> = Vec::new();
    let mut seen: Vec<(Vec<String>, BTreeSet<String>)> = Vec::new();
    for (index, item) in sentences.iter().enumerate() {
        let text = item.as_str().unwrap_or("");
        let mut reasons = check_sentence_with(text, headword, sense_text, context, threshold);
        let toks = tokens(text);
        let words: BTreeSet<String> = toks.iter().filter(|t| !is_stop(t)).cloned().collect();
        for (earlier, (otoks, owords)) in seen.iter().enumerate() {
            let earlier = earlier + 1;
            if !toks.is_empty() && toks == *otoks {
                reasons.push(format!("repeats sentence {earlier}"));
                break;
            }
            let union: BTreeSet<String> = words.union(owords).cloned().collect();
            if !union.is_empty() {
                let shared = words.intersection(owords).count() as f64;
                if shared / union.len() as f64 >= 0.85 {
                    reasons.push(format!("repeats sentence {earlier}"));
                    break;
                }
            }
            let longest = toks.len().max(otoks.len());
            if longest >= 4 && lcs_len(&toks, otoks) >= longest - 1 {
                reasons.push(format!("is sentence {earlier} with one word changed"));
                break;
            }
        }
        let clipped: Vec<String> = reasons.iter().map(|r| clip(r, 199)).collect();
        judged.push(Judged {
            i: index + 1,
            ok: clipped.is_empty(),
            reasons: clipped,
        });
        seen.push((toks, words));
    }
    judged
}

pub fn judge_all(
    sentences: &[String],
    headword: &str,
    sense_text: &str,
    context: &str,
) -> Vec<Judged> {
    let values: Vec<Value> = sentences.iter().map(|s| Value::String(s.clone())).collect();
    judge_all_values(&values, headword, sense_text, context, DEFAULT_OVERLAP)
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used, clippy::panic, clippy::indexing_slicing)]
mod tests {
    use super::*;

    const DEF: &str = "A passage that carries the smoke of a fire up and out of a building.";

    #[test]
    fn definition_frames_are_refused() {
        for s in [
            "The word lantern means a case that holds a light.",
            "Lantern is when a light is kept in a glass case.",
            "By lantern we mean the thing that holds the light.",
            "I like the lantern.",
        ] {
            assert!(!check_sentence(s, "lantern", DEF, "").is_empty(), "{s}");
        }
    }

    #[test]
    fn repeats_and_one_word_changed() {
        let j = judge_all(
            &[
                "I saw a lantern today in town.".to_string(),
                "I saw a lantern yesterday in town.".to_string(),
                "I saw a lantern tonight in town.".to_string(),
            ],
            "lantern",
            DEF,
            "",
        );
        assert_eq!(
            j.iter().map(|x| x.ok).collect::<Vec<bool>>(),
            vec![true, false, false]
        );
    }

    #[test]
    fn a_use_passes() {
        assert!(check_sentence(
            "She hung the lantern by the barn door before dark.",
            "lantern",
            DEF,
            ""
        )
        .is_empty());
    }

    #[test]
    fn another_form_is_refused() {
        assert!(!check_sentence(
            "Two lanterns glowed on the porch all through the storm.",
            "lantern",
            DEF,
            ""
        )
        .is_empty());
        assert!(!check_sentence(
            "It is likely to rain before the hike ends.",
            "like",
            "To be pleased with; to enjoy.",
            ""
        )
        .is_empty());
    }

    #[test]
    fn one_million_character_sentence_does_not_panic() {
        let long = "a lantern ".repeat(111_112);
        let _ = check_sentence(&long, "lantern", "", "");
    }
}
