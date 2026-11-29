//! Text: folding, tokens, normalisation, clipping and keys. Ported from the
//! oracle's `fold`, `tokens`, `normalise`, `collapse`, `clip`, `key_of` and
//! `letters`.
#![deny(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::indexing_slicing
)]

use crate::tables::FOLD_MAP;

/// Lowercase, then map the accented letters the oracle maps.
pub fn fold(text: &str) -> String {
    let lowered = text.to_lowercase();
    let mut out = String::with_capacity(lowered.len());
    for c in lowered.chars() {
        let mut mapped = false;
        for (from, to) in FOLD_MAP.iter() {
            if *from == c {
                out.push_str(to);
                mapped = true;
                break;
            }
        }
        if !mapped {
            out.push(c);
        }
    }
    out
}

/// Lowercase, accent-folded word tokens. A token is a run of alphabetic
/// characters; an apostrophe (' or U+2019) between two alphabetic characters
/// stays inside the token. A final 's is dropped.
pub fn tokens(text: &str) -> Vec<String> {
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
    let mut res: Vec<String> = Vec::new();
    for t in out {
        let t = t.strip_suffix("'s").unwrap_or(&t).to_string();
        if !t.is_empty() {
            res.push(t);
        }
    }
    res
}

pub fn normalise(text: &str) -> String {
    tokens(text).join(" ")
}

pub fn collapse(text: &str) -> String {
    text.split_whitespace().collect::<Vec<&str>>().join(" ")
}

/// Clip to `limit` characters, ending in `...` when clipped. Counts
/// characters, not bytes.
pub fn clip(text: &str, limit: usize) -> String {
    let line = collapse(text);
    if line.chars().count() > limit {
        let head: String = line.chars().take(limit.saturating_sub(3)).collect();
        let mut out = head.trim_end().to_string();
        out.push_str("...");
        out
    } else {
        line
    }
}

/// Accent-fold and lowercase; every character that is not alphanumeric,
/// space, hyphen or apostrophe becomes a space; runs of whitespace collapse.
pub fn key_of(text: &str) -> String {
    let folded = fold(text);
    let mut mapped = String::with_capacity(folded.len());
    for c in folded.chars() {
        if c.is_alphanumeric() || c == ' ' || c == '-' || c == '\'' {
            mapped.push(c);
        } else {
            mapped.push(' ');
        }
    }
    mapped.split_whitespace().collect::<Vec<&str>>().join(" ")
}

/// Only the letters a to z, after folding.
pub fn letters(text: &str) -> String {
    fold(text)
        .chars()
        .filter(|c: &char| c.is_ascii_lowercase())
        .collect()
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used, clippy::panic, clippy::indexing_slicing)]
mod tests {
    use super::*;

    #[test]
    fn tokens_example() {
        assert_eq!(
            tokens("The dog's bowl, it\u{2019}s FULL\u{2014}don't"),
            vec!["the", "dog", "bowl", "it", "full", "don't"]
        );
    }

    #[test]
    fn tokens_accents_and_empty() {
        assert_eq!(tokens("Caf\u{e9} na\u{ef}ve"), vec!["cafe", "naive"]);
        assert!(tokens("").is_empty());
        assert!(tokens("123 !!").is_empty());
    }

    #[test]
    fn key_of_example() {
        assert_eq!(key_of("  Abb\u{e9}-Royal's  X/Y "), "abbe-royal's x y");
    }

    #[test]
    fn clip_example() {
        let line = "a".repeat(300);
        let got = clip(&line, 199);
        assert_eq!(got.chars().count(), 199);
        assert!(got.ends_with("..."));
    }

    #[test]
    fn letters_example() {
        assert_eq!(letters("Abc \u{e9} 1-2"), "abce");
    }
}
