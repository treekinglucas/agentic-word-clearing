//! Fixed tables, copied from the oracle (`reference/awc_ref.py`).
#![deny(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::indexing_slicing
)]

use std::collections::HashSet;
use std::sync::OnceLock;

pub const STOP_WORDS: &[&str] = &[
    "a", "an", "the", "and", "or", "but", "if", "then", "than", "so", "as", "of", "to", "in",
    "on", "at", "by", "for", "with", "from", "into", "onto", "upon", "about", "above", "below",
    "under", "over", "between", "among", "through", "during", "before", "after", "since",
    "until", "while", "because", "though", "although", "unless", "whether", "that", "this",
    "these", "those", "there", "here", "where", "when", "why", "how", "what", "which", "who",
    "whom", "whose", "i", "me", "my", "mine", "we", "us", "our", "ours", "you", "your", "yours",
    "he", "him", "his", "she", "her", "hers", "it", "its", "they", "them", "their", "theirs",
    "one", "oneself", "himself", "herself", "itself", "themselves", "myself", "yourself",
    "ourselves", "is", "are", "was", "were", "be", "been", "being", "am", "have", "has", "had",
    "having", "do", "does", "did", "done", "doing", "will", "would", "shall", "should", "can",
    "could", "may", "might", "must", "not", "no", "nor", "never", "very", "more", "most", "much",
    "many", "some", "any", "all", "each", "every", "both", "either", "neither", "such", "own",
    "same", "other", "another", "only", "just", "also", "too", "again", "still", "yet", "ever",
    "once", "now", "soon", "well", "quite", "rather", "almost", "enough", "less", "least", "few",
    "several", "up", "down", "out", "off", "away", "back", "forward",
];

pub const IRREGULAR_PLURALS: &[(&str, &str)] = &[
    ("children", "child"), ("men", "man"), ("women", "woman"), ("mice", "mouse"),
    ("feet", "foot"), ("teeth", "tooth"), ("geese", "goose"), ("oxen", "ox"),
    ("phenomena", "phenomenon"), ("criteria", "criterion"), ("indices", "index"),
    ("formulae", "formula"), ("data", "datum"),
];

pub const BE: &[&str] = &["is", "are", "was", "were", "be", "been", "being", "am"];

pub const AUX: &[&str] = &[
    "has", "have", "had", "do", "does", "did", "can", "could", "will", "would", "shall",
    "should", "may", "might", "must", "to",
];

pub const COMMON_VERBS: &[&str] = &[
    "go", "goes", "went", "gone", "make", "makes", "made", "keep", "keeps", "kept", "give",
    "gives", "gave", "given", "take", "takes", "took", "taken", "hold", "holds", "held", "bring",
    "brings", "brought", "buy", "buys", "bought", "sell", "sells", "sold", "build", "builds",
    "built", "break", "breaks", "broke", "broken", "put", "puts", "set", "sets", "cut", "cuts",
    "hit", "hits", "run", "runs", "ran", "read", "reads", "write", "writes", "wrote", "written",
    "say", "says", "said", "tell", "tells", "told", "see", "sees", "saw", "seen", "look", "looks",
    "looked", "find", "finds", "found", "know", "knows", "knew", "known", "think", "thinks",
    "thought", "understand", "understands", "understood", "work", "works", "worked", "use",
    "uses", "used", "need", "needs", "needed", "want", "wants", "wanted", "help", "helps",
    "helped", "get", "gets", "got", "gotten", "come", "comes", "came", "become", "becomes",
    "became", "leave", "leaves", "left", "open", "opens", "opened", "close", "closes", "closed",
    "carry", "carries", "carried", "show", "shows", "showed", "shown", "stand", "stands", "stood",
    "sit", "sits", "sat", "live", "lives", "lived", "die", "dies", "died", "pay", "pays", "paid",
    "meet", "meets", "met", "learn", "learns", "learned", "teach", "teaches", "taught", "clear",
    "clears", "cleared", "rest", "rests", "rested", "rely", "relies", "relied", "lost", "spent",
    "sent", "grown", "thrown", "spoken", "chosen", "forgotten", "begun", "caught", "felt",
    "meant", "heard", "laid", "let", "lets",
];

pub const ADJ_ED: &[&str] = &[
    "interested", "tired", "excited", "worried", "pleased", "scared", "surprised", "married",
    "used", "advanced", "detailed", "limited", "related", "based", "ashamed", "delighted",
    "devoted",
];

pub const ADJ_ING: &[&str] = &[
    "interesting", "boring", "exciting", "surprising", "pleasing", "tiring", "worrying",
    "amazing",
];

pub const FOLD_MAP: &[(char, &str)] = &[
    ('à', "a"),
    ('á', "a"),
    ('â', "a"),
    ('ä', "a"),
    ('ã', "a"),
    ('å', "a"),
    ('ç', "c"),
    ('è', "e"),
    ('é', "e"),
    ('ê', "e"),
    ('ë', "e"),
    ('ì', "i"),
    ('í', "i"),
    ('î', "i"),
    ('ï', "i"),
    ('ñ', "n"),
    ('ò', "o"),
    ('ó', "o"),
    ('ô', "o"),
    ('ö', "o"),
    ('õ', "o"),
    ('ù', "u"),
    ('ú', "u"),
    ('û', "u"),
    ('ü', "u"),
    ('æ', "ae"),
    ('œ', "oe"),
];

pub const DEFAULT_NEEDED: usize = 3;
pub const DEFAULT_CHAIN_THRESHOLD: usize = 3;
pub const DEFAULT_IDIOM_NEEDED: usize = 3;
pub const DEFAULT_OVERLAP: f64 = 0.60;
pub const COVERAGE: f64 = 0.80;
pub const COPY_RUN: usize = 6;
pub const MAX_DEPTH: usize = 8;

fn set_of(words: &'static [&'static str]) -> HashSet<&'static str> {
    words.iter().copied().collect()
}

fn stop_set() -> &'static HashSet<&'static str> {
    static S: OnceLock<HashSet<&'static str>> = OnceLock::new();
    S.get_or_init(|| set_of(STOP_WORDS))
}

pub fn is_stop(w: &str) -> bool {
    stop_set().contains(w)
}

macro_rules! table_set {
    ($fn_name:ident, $table:ident) => {
        pub fn $fn_name(w: &str) -> bool {
            static S: OnceLock<HashSet<&'static str>> = OnceLock::new();
            S.get_or_init(|| set_of($table)).contains(w)
        }
    };
}

table_set!(is_be, BE);
table_set!(is_aux, AUX);
table_set!(is_common_verb, COMMON_VERBS);
table_set!(is_adj_ed, ADJ_ED);
table_set!(is_adj_ing, ADJ_ING);

/// The singular of a plural the dictionary lists under the singular, when no
/// ending rule finds it. Used ONLY by base_candidates (which entry to open).
pub fn irregular_plural_of(w: &str) -> Option<&'static str> {
    IRREGULAR_PLURALS
        .iter()
        .find(|(plural, _)| *plural == w)
        .map(|(_, singular)| *singular)
}
