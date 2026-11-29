//! Turning MediaWiki wiki text into the plain text a dictionary record holds.
//!
//! The two Wiktionary importers share this. It is deliberately small: links,
//! templates, bold and italic marks, references and HTML tags are what the
//! dumps put in a definition. Anything it does not recognise is dropped
//! rather than printed as markup.
#![deny(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::indexing_slicing
)]

use crate::text::collapse;

/// What one piece of wiki text says, beside the definition itself.
#[derive(Debug, Default, Clone)]
pub struct Cleaned {
    pub text: String,
    pub labels: Vec<String>,
    pub synonyms: Vec<String>,
    pub notes: Vec<String>,
}

impl Cleaned {
    pub fn is_empty(&self) -> bool {
        self.text.trim().is_empty()
    }
}

/// Templates that carry an etymology: their word-like arguments are kept as
/// text, so a derivation still reads as words rather than as a template name.
const ETYMOLOGY_TEMPLATES: &[&str] = &[
    "inh",
    "inh+",
    "der",
    "der+",
    "bor",
    "bor+",
    "from",
    "cog",
    "affix",
    "compound",
    "prefix",
    "suffix",
    "root",
    "confix",
    "blend",
    "calque",
    "doublet",
    "back-form",
    "back-formation",
    "univerbation",
    "clipping",
];

/// Language codes are never part of a definition; drop the obvious ones.
/// Besides the two- and three-letter codes, the family codes (`gem-pro`,
/// `ine-pro`) are written with a hyphen and no capitals.
fn looks_like_code(word: &str) -> bool {
    let w = word.trim();
    let lowercase_code = !w.is_empty() && w.chars().all(|c| c.is_ascii_lowercase() || c == '-');
    (lowercase_code && (w.len() == 2 || w.len() == 3 || w.len() == 5)) || (lowercase_code && w.contains('-'))
}

/// Bare templates that are one label, as the Simple English Wiktionary writes
/// `{{transitive}}` instead of `{{context|transitive}}`.
const TAG_TEMPLATES: &[&str] = &[
    "transitive",
    "intransitive",
    "countable",
    "uncountable",
    "singular",
    "plural",
    "informal",
    "slang",
    "vulgar",
    "obsolete",
    "archaic",
    "dated",
    "rare",
    "historical",
    "figurative",
    "figuratively",
    "literally",
    "literal",
    "idiomatic",
    "chiefly",
    "mainly",
    "usually",
    "dialectal",
    "military",
    "nautical",
    "legal",
    "medicine",
    "computing",
    "mathematics",
    "physics",
    "chemistry",
    "biology",
    "grammar",
    "music",
    "sports",
    "religion",
];

fn looks_like_word(word: &str) -> bool {
    let w = word.trim();
    w.chars().count() >= 2
        && w.chars().all(|c| {
            c.is_alphabetic() || c == '-' || c == '\'' || c == ' ' || c == '*'
        })
        && !looks_like_code(w)
}

/// Split on `|` at the top level (not inside `{{...}}` or `[[...]]`).
fn split_params(inner: &str) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    let mut cur = String::new();
    let chars: Vec<char> = inner.chars().collect();
    let mut depth_braces = 0i32;
    let mut depth_links = 0i32;
    let mut i = 0usize;
    while let Some(&c) = chars.get(i) {
        match c {
            '{' if chars.get(i + 1) == Some(&'{') => {
                depth_braces += 1;
                cur.push('{');
                cur.push('{');
                i += 2;
                continue;
            }
            '}' if chars.get(i + 1) == Some(&'}') => {
                depth_braces -= 1;
                cur.push('}');
                cur.push('}');
                i += 2;
                continue;
            }
            '[' if chars.get(i + 1) == Some(&'[') => {
                depth_links += 1;
                cur.push('[');
                cur.push('[');
                i += 2;
                continue;
            }
            ']' if chars.get(i + 1) == Some(&']') => {
                depth_links -= 1;
                cur.push(']');
                cur.push(']');
                i += 2;
                continue;
            }
            '|' if depth_braces <= 0 && depth_links <= 0 => {
                out.push(std::mem::take(&mut cur));
                i += 1;
                continue;
            }
            _ => {
                cur.push(c);
                i += 1;
            }
        }
    }
    out.push(cur);
    out
}

/// The positional arguments of a template: those with no `name=` part.
fn positional(params: &[String]) -> Vec<String> {
    params
        .iter()
        .filter(|p| !p.contains('='))
        .map(|p| p.trim().to_string())
        .filter(|p| !p.is_empty())
        .collect()
}

fn unescape_entities(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(pos) = rest.find('&') {
        out.push_str(rest.get(..pos).unwrap_or(""));
        let tail = rest.get(pos..).unwrap_or("");
        let end = tail.find(';').filter(|e| *e <= 12);
        let Some(end) = end else {
            out.push('&');
            rest = tail.get(1..).unwrap_or("");
            continue;
        };
        let entity = tail.get(1..end).unwrap_or("");
        let replacement: Option<char> = match entity {
            "amp" => Some('&'),
            "lt" => Some('<'),
            "gt" => Some('>'),
            "quot" => Some('"'),
            "apos" | "#39" | "#x27" => Some('\''),
            "nbsp" | "#160" => Some(' '),
            other => other.strip_prefix('#').and_then(|num| {
                let code = if let Some(hex) = num.strip_prefix('x').or_else(|| num.strip_prefix('X')) {
                    u32::from_str_radix(hex, 16).ok()
                } else {
                    num.parse::<u32>().ok()
                };
                code.and_then(char::from_u32)
            }),
        };
        match replacement {
            Some(r) => out.push(r),
            None => out.push_str(tail.get(..=end).unwrap_or("")),
        }
        rest = tail.get(end + 1..).unwrap_or("");
    }
    out.push_str(rest);
    out
}

fn handle_template(inner: &str, out: &mut Cleaned) {
    let params = split_params(inner);
    let Some(name) = params.first() else {
        return;
    };
    let name = name.trim().to_lowercase();
    let args = positional(params.get(1..).unwrap_or(&[]));
    match name.as_str() {
        "context" | "label" | "lb" | "context2" | "qualifier" | "qual" | "i" => {
            let words: Vec<String> = args
                .iter()
                .filter(|a| !looks_like_code(a))
                .map(|a| collapse(&clean_plain(a)))
                .filter(|a| !a.is_empty())
                .collect();
            if !words.is_empty() {
                out.labels.push(format!("({})", words.join(", ")));
            }
        }
        "syn" | "synonyms" | "synonym" => {
            let words: Vec<String> = args
                .iter()
                .map(|a| collapse(&clean_plain(a)))
                .filter(|a| !a.is_empty())
                .collect();
            if !words.is_empty() {
                out.synonyms.push(format!("Synonyms: {}", words.join(", ")));
            }
        }
        "ant" | "antonyms" | "antonym" => {
            let words: Vec<String> = args
                .iter()
                .map(|a| collapse(&clean_plain(a)))
                .filter(|a| !a.is_empty())
                .collect();
            if !words.is_empty() {
                out.notes.push(format!("Antonyms: {}", words.join(", ")));
            }
        }
        "l" | "m" | "mention" | "vern" | "link" | "l-self" | "m-self" => {
            // {{l|en|word}}: the word is the last positional argument.
            if let Some(word) = args.last() {
                out.text.push_str(&clean_plain(word));
            }
        }
        _ if TAG_TEMPLATES.contains(&name.as_str()) => {
            out.labels.push(format!("({name})"));
        }
        _ if ETYMOLOGY_TEMPLATES.contains(&name.as_str()) => {
            let words: Vec<String> = args
                .iter()
                .filter(|a| looks_like_word(a))
                .map(|a| clean_plain(a))
                .collect();
            if !words.is_empty() {
                out.text.push_str(&words.join(" "));
                out.text.push(' ');
            }
        }
        _ => {}
    }
}

fn handle_link(inner: &str, out: &mut Cleaned) {
    let inner = inner.trim_start_matches(':');
    let parts = split_params(inner);
    let Some(target) = parts.first() else {
        return;
    };
    let target = target.trim();
    let lowered = target.to_lowercase();
    for prefix in ["file:", "image:", "category:", "template:", "wikipedia:", "wikt:"] {
        if lowered.starts_with(prefix) {
            return;
        }
    }
    let bare_target = target.split('#').next().unwrap_or(target);
    let display = parts
        .iter()
        .skip(1)
        .rev()
        .map(|p| p.trim())
        .find(|p| !p.is_empty())
        .unwrap_or(bare_target);
    if display.is_empty() {
        return;
    }
    out.text.push_str(&clean_plain(display));
}

/// Clean wiki text, collecting the labels, synonyms and notes it carries.
pub fn clean(text: &str) -> Cleaned {
    let mut out = Cleaned::default();
    scan(text, &mut out);
    out.text = tidy(&out.text);
    out.labels = out
        .labels
        .into_iter()
        .map(|l| collapse(&l))
        .filter(|l| !l.is_empty())
        .collect();
    out.synonyms = out
        .synonyms
        .into_iter()
        .map(|s| collapse(&s))
        .filter(|s| !s.is_empty())
        .collect();
    out.notes = out
        .notes
        .into_iter()
        .map(|n| collapse(&n))
        .filter(|n| !n.is_empty())
        .collect();
    out
}

/// Just the words: for template arguments and short pieces.
pub fn clean_plain(text: &str) -> String {
    let mut out = Cleaned::default();
    scan(text, &mut out);
    tidy(&out.text)
}

fn tidy(text: &str) -> String {
    let text = unescape_entities(text);
    let text = text.replace('\u{00A0}', " ");
    let text = collapse(&text);
    // A dropped template or link can leave a space before punctuation.
    let mut out = text;
    for (from, to) in [
        (" ,", ","),
        (" .", "."),
        (" ;", ";"),
        (" :", ":"),
        (" !", "!"),
        (" ?", "?"),
        ("( ", "("),
        (" )", ")"),
    ] {
        out = out.replace(from, to);
    }
    out
}

fn scan(text: &str, out: &mut Cleaned) {
    let chars: Vec<char> = text.chars().collect();
    let n = chars.len();
    let mut i = 0usize;
    while i < n {
        let at = |k: usize| chars.get(k).copied();
        if at(i) == Some('{') && at(i + 1) == Some('{') {
            let mut depth = 1i32;
            let mut j = i + 2;
            while j < n {
                if at(j) == Some('{') && at(j + 1) == Some('{') {
                    depth += 1;
                    j += 2;
                    continue;
                }
                if at(j) == Some('}') && at(j + 1) == Some('}') {
                    depth -= 1;
                    if depth == 0 {
                        break;
                    }
                    j += 2;
                    continue;
                }
                j += 1;
            }
            let inner: String = chars.get(i + 2..j).unwrap_or(&[]).iter().collect();
            handle_template(&inner, out);
            i = j + 2;
            continue;
        }
        if at(i) == Some('[') && at(i + 1) == Some('[') {
            let mut j = i + 2;
            while j + 1 < n && !(at(j) == Some(']') && at(j + 1) == Some(']')) {
                j += 1;
            }
            let inner: String = chars.get(i + 2..j).unwrap_or(&[]).iter().collect();
            handle_link(&inner, out);
            i = j + 2;
            continue;
        }
        if at(i) == Some('<') {
            let rest: String = chars.get(i..).unwrap_or(&[]).iter().collect();
            let lowered = rest.to_lowercase();
            if lowered.starts_with("<ref") {
                if let Some(end) = lowered.find("</ref>") {
                    i += rest.get(..end + 6).map(|s| s.chars().count()).unwrap_or(0);
                    continue;
                }
            }
            if let Some(end) = rest.find('>') {
                out.text.push(' ');
                i += rest.get(..=end).map(|s| s.chars().count()).unwrap_or(0);
                continue;
            }
        }
        if at(i) == Some('\'') && at(i + 1) == Some('\'') {
            i += if at(i + 2) == Some('\'') { 3 } else { 2 };
            continue;
        }
        if let Some(c) = at(i) {
            out.text.push(c);
        }
        i += 1;
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used, clippy::panic, clippy::indexing_slicing)]
mod tests {
    use super::*;

    #[test]
    fn links_and_bold() {
        assert_eq!(
            clean_plain("If you '''run''', you go [[quickly]], with both [[foot|feet]] off."),
            "If you run, you go quickly, with both feet off."
        );
    }

    #[test]
    fn context_becomes_a_label() {
        let got = clean("{{context|baseball}} A run is a score.");
        assert_eq!(got.text, "A run is a score.");
        assert_eq!(got.labels, vec!["(baseball)"]);
    }

    #[test]
    fn synonyms_and_antonyms_are_kept_apart() {
        let got = clean("To go fast. {{syn|hurry}} {{ant|walk|stroll}}");
        assert_eq!(got.text, "To go fast.");
        assert_eq!(got.synonyms, vec!["Synonyms: hurry"]);
        assert_eq!(got.notes, vec!["Antonyms: walk, stroll"]);
    }

    #[test]
    fn files_and_categories_are_dropped() {
        assert_eq!(
            clean_plain("[[File:Woman running.jpg|225px|thumb|A woman]]"),
            ""
        );
        assert_eq!(clean_plain("A [[:Category:Words|word]]"), "A");
    }

    #[test]
    fn etymology_templates_keep_their_words() {
        assert_eq!(
            clean_plain("From {{inh|en|ang|rinnan}}, from {{der|en|gem-pro|*rinnaną}}."),
            "From rinnan, from *rinnaną."
        );
    }

    #[test]
    fn entities_and_refs_are_cleaned() {
        assert_eq!(
            clean_plain("a&nbsp;b<ref>{{cite book}}</ref> c"),
            "a b c"
        );
        assert_eq!(clean_plain("a&#8212;b"), "a\u{2014}b");
    }

    #[test]
    fn nested_templates_do_not_leak() {
        let got = clean("{{context|informal|lang=en}} A {{l|en|quick}} run.");
        assert_eq!(got.text, "A quick run.");
        assert_eq!(got.labels, vec!["(informal)"]);
    }
}
