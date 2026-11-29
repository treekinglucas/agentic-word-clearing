//! Which dictionary is which, and which one the student picked.
//!
//! The source says to use a simple, good dictionary, and, when the clearing
//! sends you into many other words, to get a simpler one (The Scientology
//! Handbook, "Clearing Words", step 7: "if you find yourself spending a lot of
//! time clearing words within definitions of words, you should get a simpler
//! dictionary.").
//!
//! Dictionaries are ranked simplest first, as Lucas Cavazos ranked them:
//!
//! 1. Simple English Wiktionary (simplest)
//! 2. your own dictionary files, e.g. an Oxford Student's Dictionary
//!    (the happy medium; copyrighted, the user's own file only)
//! 3. English Wiktionary (full, and the source of derivations)
//! 4. Webster's 1913 (fullest and oldest)
//!
//! The file names set the kind. A file that is not one of the three known
//! names is the user's own dictionary.
#![deny(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::indexing_slicing
)]

use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Kind {
    Simple,
    User,
    Wiktionary,
    Webster,
}

impl Kind {
    /// 1 is simplest, 4 is fullest.
    pub fn rank(self) -> u8 {
        match self {
            Kind::Simple => 1,
            Kind::User => 2,
            Kind::Wiktionary => 3,
            Kind::Webster => 4,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Kind::Simple => "Simple English Wiktionary",
            Kind::User => "your own dictionary",
            Kind::Wiktionary => "English Wiktionary",
            Kind::Webster => "Webster 1913",
        }
    }

    /// The derivation rank decides which dictionary a missing derivation is
    /// taken from: the full etymologies first (Wiktionary, then Webster), the
    /// user's file after them, the simple dictionary last. This is the order
    /// in the brief, ours, not the source's.
    fn derivation_rank(self) -> u8 {
        match self {
            Kind::Wiktionary => 0,
            Kind::Webster => 1,
            Kind::User => 2,
            Kind::Simple => 3,
        }
    }
}

fn stem_lower(path: &Path) -> String {
    path.file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("")
        .to_lowercase()
}

pub fn kind_of(path: &Path) -> Kind {
    let stem = stem_lower(path);
    match stem.as_str() {
        "simple-wiktionary" | "simplewiktionary" | "simple_wiktionary" => Kind::Simple,
        "wiktionary" | "en-wiktionary" | "enwiktionary" | "en_wiktionary" => Kind::Wiktionary,
        "webster1913" | "webster-1913" | "webster_1913" => Kind::Webster,
        _ => Kind::User,
    }
}

/// The short name a student types after `--use`.
pub fn alias_of(path: &Path) -> String {
    match kind_of(path) {
        Kind::Simple => "simple".to_string(),
        Kind::Wiktionary => "wiktionary".to_string(),
        Kind::Webster => "webster".to_string(),
        Kind::User => stem_lower(path),
    }
}

/// Every installed dictionary in the ranked order, simplest first. Ties
/// (two of the user's own files) keep the file-name order.
pub fn ranked(paths: &[PathBuf]) -> Vec<PathBuf> {
    let mut out: Vec<PathBuf> = paths.to_vec();
    out.sort_by(|a, b| {
        let ka = (kind_of(a).rank(), file_key(a));
        let kb = (kind_of(b).rank(), file_key(b));
        ka.cmp(&kb)
    });
    out
}

fn file_key(path: &Path) -> String {
    path.file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("")
        .to_lowercase()
}

/// Every dictionary the derivation step may look in, in the order it looks.
pub fn derivation_order(paths: &[PathBuf], chosen: Option<&Path>) -> Vec<PathBuf> {
    let mut out: Vec<PathBuf> = paths
        .iter()
        .filter(|p| chosen.is_none_or(|c| p.as_path() != c))
        .cloned()
        .collect();
    out.sort_by(|a, b| {
        let ka = (kind_of(a).derivation_rank(), file_key(a));
        let kb = (kind_of(b).derivation_rank(), file_key(b));
        ka.cmp(&kb)
    });
    out
}

/// Resolve what a student typed after `--use`: "simple", "wiktionary",
/// "webster", or the file name of any installed dictionary.
pub fn resolve(name: &str, installed: &[PathBuf]) -> Option<PathBuf> {
    let wanted = name.trim().to_lowercase();
    if wanted.is_empty() {
        return None;
    }
    let alias_kind = match wanted.as_str() {
        "simple" | "simple-wiktionary" | "simplewiktionary" | "simple_english_wiktionary" => {
            Some(Kind::Simple)
        }
        "wiktionary" | "en-wiktionary" | "full-wiktionary" => Some(Kind::Wiktionary),
        "webster" | "webster1913" | "webster-1913" | "webster_1913" => Some(Kind::Webster),
        _ => None,
    };
    if let Some(kind) = alias_kind {
        let ranked_list = ranked(installed);
        return ranked_list.into_iter().find(|p| kind_of(p) == kind);
    }
    let ranked_list = ranked(installed);
    ranked_list.into_iter().find(|p| {
        let stem = stem_lower(p);
        let file = file_key(p);
        let with_ext = with_extension_lower(p);
        stem == wanted || file == wanted || with_ext == wanted
    })
}

fn with_extension_lower(path: &Path) -> String {
    path.file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("")
        .to_lowercase()
}

/// The installed dictionary one step simpler than the chosen one. The step
/// tries each rank below the chosen one, closest first.
pub fn next_simpler(chosen: &Path, installed: &[PathBuf]) -> Option<PathBuf> {
    let chosen_rank = kind_of(chosen).rank();
    let ranked_list = ranked(installed);
    for rank in (1..chosen_rank).rev() {
        if let Some(found) = ranked_list.iter().find(|p| kind_of(p).rank() == rank) {
            return Some(found.clone());
        }
    }
    None
}

/// One line for a listing: how the dictionary is ranked.
pub fn describe(path: &Path) -> String {
    let kind = kind_of(path);
    format!("{} ({})", kind.label(), alias_of(path))
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used, clippy::panic, clippy::indexing_slicing)]
mod tests {
    use super::*;

    fn p(name: &str) -> PathBuf {
        PathBuf::from("/dict").join(name)
    }

    #[test]
    fn kinds_by_file_name() {
        assert_eq!(kind_of(&p("simple-wiktionary.jsonl")), Kind::Simple);
        assert_eq!(kind_of(&p("wiktionary.jsonl")), Kind::Wiktionary);
        assert_eq!(kind_of(&p("webster1913.jsonl")), Kind::Webster);
        assert_eq!(kind_of(&p("oxford-students.jsonl")), Kind::User);
    }

    #[test]
    fn ranking_is_simple_to_full() {
        let list = vec![
            p("webster1913.jsonl"),
            p("oxford-students.jsonl"),
            p("wiktionary.jsonl"),
            p("simple-wiktionary.jsonl"),
        ];
        let names: Vec<String> = ranked(&list)
            .iter()
            .map(|x| x.file_name().unwrap().to_string_lossy().to_string())
            .collect();
        assert_eq!(
            names,
            vec![
                "simple-wiktionary.jsonl",
                "oxford-students.jsonl",
                "wiktionary.jsonl",
                "webster1913.jsonl"
            ]
        );
    }

    #[test]
    fn resolve_aliases() {
        let list = vec![p("simple-wiktionary.jsonl"), p("webster1913.jsonl")];
        assert_eq!(resolve("simple", &list), Some(p("simple-wiktionary.jsonl")));
        assert_eq!(
            resolve("webster", &list),
            Some(p("webster1913.jsonl"))
        );
        assert_eq!(resolve("nope", &list), None);
    }

    #[test]
    fn simpler_steps_down() {
        let list = vec![
            p("simple-wiktionary.jsonl"),
            p("oxford-students.jsonl"),
            p("wiktionary.jsonl"),
            p("webster1913.jsonl"),
        ];
        assert_eq!(
            next_simpler(&p("webster1913.jsonl"), &list),
            Some(p("wiktionary.jsonl"))
        );
        assert_eq!(
            next_simpler(&p("wiktionary.jsonl"), &list),
            Some(p("oxford-students.jsonl"))
        );
        assert_eq!(
            next_simpler(&p("oxford-students.jsonl"), &list),
            Some(p("simple-wiktionary.jsonl"))
        );
        assert_eq!(next_simpler(&p("simple-wiktionary.jsonl"), &list), None);
    }

    #[test]
    fn derivations_prefer_the_full_etymologies() {
        let list = vec![
            p("simple-wiktionary.jsonl"),
            p("oxford-students.jsonl"),
            p("wiktionary.jsonl"),
            p("webster1913.jsonl"),
        ];
        let order = derivation_order(&list, Some(&p("simple-wiktionary.jsonl")));
        let names: Vec<String> = order
            .iter()
            .map(|x| x.file_name().unwrap().to_string_lossy().to_string())
            .collect();
        assert_eq!(
            names,
            vec![
                "wiktionary.jsonl",
                "webster1913.jsonl",
                "oxford-students.jsonl"
            ]
        );
    }
}
