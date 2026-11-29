//! The word itself: the exact tokens a sentence must hold, the head parts of a
//! headword or phrase, and the base candidates tried when a word has no entry.
//! Ported from the oracle's `exact_tokens`, `is_the_word`, `head_parts`,
//! `uses_word` and `base_candidates`.
//!
//! A sentence must use the word itself. There is no table of endings here.
//! A plural, a possessive, a verb ending or a derived word is another word.
#![deny(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::indexing_slicing
)]

use crate::tables::irregular_plural_of;
use crate::text::fold;

/// Like `tokens()`, but a final `'s` is KEPT: "lantern's" is not "lantern".
pub fn exact_tokens(text: &str) -> Vec<String> {
    let s = fold(text).replace('\u{2019}', "'");
    let chars: Vec<char> = s.chars().collect();
    let n = chars.len();
    let mut out: Vec<String> = Vec::new();
    let mut cur = String::new();
    for (i, &c) in chars.iter().enumerate() {
        let apostrophe_inside = c == '\''
            && !cur.is_empty()
            && i + 1 < n
            && chars.get(i + 1).map(|x| x.is_alphabetic()).unwrap_or(false);
        if c.is_alphabetic() || apostrophe_inside {
            cur.push(c);
        } else if !cur.is_empty() {
            out.push(std::mem::take(&mut cur));
        }
    }
    if !cur.is_empty() {
        out.push(cur);
    }
    out
}

/// True only when the token IS the word: same letters after lowercasing and
/// accent-folding. Nothing else is the word.
pub fn is_the_word(token: &str, word: &str) -> bool {
    let w = fold(word).trim().to_string();
    !w.is_empty() && fold(token).trim() == w
}

/// The words of a headword or phrase, as the dictionary prints them. The "to"
/// that opens a verb phrase ("To carry the lantern") is the dictionary's mark
/// of a verb and is not part of the test (OURS). The rest must stand in the
/// sentence as printed: the same words, in the same order, side by side.
pub fn head_parts(headword: &str) -> Vec<String> {
    let mut parts = exact_tokens(headword);
    if parts.len() > 1 && parts.first().map(|s| s.as_str()) == Some("to") {
        parts.remove(0);
    }
    parts
}

/// True only when the head parts stand in the sentence, side by side, in the
/// printed order.
pub fn uses_word(sentence: &str, headword: &str) -> bool {
    let parts = head_parts(headword);
    if parts.is_empty() {
        return false;
    }
    let toks = exact_tokens(sentence);
    let n = parts.len();
    if toks.len() < n {
        return false;
    }
    (0..=toks.len() - n).any(|i| toks.get(i..i + n) == Some(parts.as_slice()))
}

fn is_plain_letters(w: &str) -> bool {
    !w.is_empty() && w.chars().all(|c| c.is_ascii_lowercase())
}

fn take(w: &str, n: usize) -> String {
    w.chars().take(n).collect()
}

fn add_candidate(out: &mut Vec<String>, w: &str, x: String) {
    if !x.is_empty() && x != *w && !out.contains(&x) && x.chars().count() >= 2 {
        out.push(x);
    }
}

/// Keys to try, in order, when the word itself has no entry: the singular of a
/// plural, and nothing else. (Source example: the word met is "chimneys"; the
/// entry cleared is "chimney".) A derived word is a different word and is never
/// traced back: "likely" is not looked up as "like".
pub fn base_candidates(word: &str) -> Vec<String> {
    let w = fold(word).trim().to_string();
    let mut out: Vec<String> = Vec::new();
    let n = w.chars().count();
    if let Some(singular) = irregular_plural_of(&w) {
        add_candidate(&mut out, &w, singular.to_string());
    }
    if is_plain_letters(&w) {
        if w.ends_with("ies") {
            add_candidate(&mut out, &w, format!("{}y", take(&w, n.saturating_sub(3))));
        }
        if w.ends_with("ves") {
            add_candidate(&mut out, &w, format!("{}f", take(&w, n.saturating_sub(3))));
            add_candidate(&mut out, &w, format!("{}fe", take(&w, n.saturating_sub(3))));
        }
        if w.ends_with("es") {
            add_candidate(&mut out, &w, take(&w, n.saturating_sub(2)));
        }
        if w.ends_with('s') {
            add_candidate(&mut out, &w, take(&w, n.saturating_sub(1)));
        }
    }
    out
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used, clippy::panic, clippy::indexing_slicing)]
mod tests {
    use super::*;

    #[test]
    fn uses_word_cyrillic() {
        assert!(uses_word(
            "\u{421}\u{442}\u{43e} \u{441}\u{43b}\u{43e}\u{432}\u{43e} \u{44f} \u{437}\u{43d}\u{430}\u{44e} \u{43e}\u{447}\u{435}\u{43d}\u{44c} \u{445}\u{43e}\u{440}\u{43e}\u{448}\u{43e}",
            "\u{441}\u{43b}\u{43e}\u{432}\u{43e}"
        ));
    }

    #[test]
    fn base_candidates_examples() {
        assert_eq!(base_candidates("lanterns").first().map(|s| s.as_str()), Some("lantern"));
        assert_eq!(base_candidates("children").first().map(|s| s.as_str()), Some("child"));
        assert!(base_candidates("likely").is_empty());
        assert!(base_candidates("trimmed").is_empty());
        assert!(base_candidates("wick's").is_empty());
    }

    #[test]
    fn selftest_exact_word() {
        let same = [
            ("lantern", "lantern"),
            ("Lantern", "lantern"),
            ("abb\u{e9}", "abbe"),
            ("a", "a"),
            ("like", "like"),
        ];
        for (w, t) in same {
            assert!(is_the_word(t, w), "{w} should be {t}");
        }
        let other = [
            ("like", "likely"),
            ("like", "likeness"),
            ("like", "likes"),
            ("like", "liked"),
            ("act", "action"),
            ("happy", "happily"),
            ("happy", "happiness"),
            ("lantern", "lanterns"),
            ("lantern", "lantern's"),
            ("chimney", "chimneys"),
            ("trim", "trimmed"),
            ("withhold", "withheld"),
            ("have", "has"),
            ("be", "being"),
            ("on", "only"),
            ("but", "butter"),
            ("a", "as"),
            ("wick", "wicked"),
        ];
        for (w, t) in other {
            assert!(!is_the_word(t, w), "{w} must not accept {t}");
        }
        assert!(uses_word("I like the smell of rain on dry ground.", "like"));
        assert!(!uses_word("It is likely to rain before the hike ends.", "like"));
        assert!(!uses_word("Two lanterns glowed on the porch.", "lantern"));
        assert!(!uses_word("The lantern's glass was cracked.", "lantern"));
        assert!(uses_word("Maria will carry the lantern tonight.", "To carry the lantern"));
        assert!(!uses_word("Maria carried the lantern tonight.", "To carry the lantern"));
        assert!(uses_word(
            "Somebody has to carry the lantern on a new trail.",
            "To carry the lantern"
        ));
        assert!(!uses_word("Maria will carry the old lantern tonight.", "To carry the lantern"));
    }
}
