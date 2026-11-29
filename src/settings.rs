//! Command line, settings and paths. Precedence everywhere: command-line
//! flag, then environment variable, then the config file, then the default.
//!
//! The config file is `<data>/awc-config.json`, optional. It holds three
//! settings that can be changed without a rebuild:
//!
//! ```json
//! {
//!   "min_sentences": 3,
//!   "min_idiom_sentences": 3,
//!   "overlap": 0.60
//! }
//! ```
//!
//! There is no setting for the word itself, for skipping an idiom, or for
//! leaving out the context. Those are the procedure (The Scientology Handbook,
//! "Clearing Words", steps 2, 3 and 5), not preferences.
#![deny(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::indexing_slicing
)]

use std::path::{Path, PathBuf};

use serde_json::Value;

use crate::dictionaries;
use crate::error::{AwcError, AwcResult};
use crate::tables::{DEFAULT_CHAIN_THRESHOLD, DEFAULT_IDIOM_NEEDED, DEFAULT_NEEDED, DEFAULT_OVERLAP};

pub const COMMANDS: &[&str] = &[
    "import-webster",
    "import-simple-wiktionary",
    "import-wiktionary",
    "dicts",
    "lookup",
    "clear",
    "template",
    "submit",
    "check",
    "ledger",
    "find",
    "version",
    "help",
];

#[derive(Debug, Default, Clone)]
pub struct Cli {
    pub json: bool,
    pub command: Option<String>,
    pub positional: Vec<String>,
    pub data_dir: Option<String>,
    pub user: Option<String>,
    pub dicts: Vec<String>,
    pub min_sentences: Option<String>,
    pub min_idiom_sentences: Option<String>,
    pub overlap: Option<String>,
    pub context: Option<String>,
    pub out: Option<String>,
    pub word: Option<String>,
    pub use_name: Option<String>,
}

pub enum ParseOutcome {
    Parsed(Box<Cli>),
    Failed {
        error: AwcError,
        command: Option<String>,
        json: bool,
    },
}

fn first_known_command(positional: &[String]) -> Option<String> {
    let first = positional.first()?;
    if COMMANDS.contains(&first.as_str()) {
        Some(first.clone())
    } else {
        None
    }
}

/// Read the whole line of arguments. Flags may appear before or after the
/// command and its arguments.
pub fn parse_args(args: &[String]) -> ParseOutcome {
    let mut cli = Cli::default();
    let mut positional: Vec<String> = Vec::new();
    let mut i = 0usize;
    while let Some(arg) = args.get(i) {
        if arg == "--json" {
            cli.json = true;
            i += 1;
            continue;
        }
        if arg == "-" {
            positional.push(arg.clone());
            i += 1;
            continue;
        }
        if let Some(name) = arg.strip_prefix("--") {
            let takes_value = matches!(
                name,
                "data-dir"
                    | "user"
                    | "dict"
                    | "min-sentences"
                    | "min-idiom-sentences"
                    | "overlap"
                    | "context"
                    | "out"
                    | "word"
                    | "use"
            );
            if !takes_value {
                return ParseOutcome::Failed {
                    error: AwcError::new("E01", format!("unknown option {arg}")),
                    command: first_known_command(&positional),
                    json: cli.json,
                };
            }
            let Some(value) = args.get(i + 1) else {
                return ParseOutcome::Failed {
                    error: AwcError::new("E05", format!("{arg} needs a value")),
                    command: first_known_command(&positional),
                    json: cli.json,
                };
            };
            match name {
                "data-dir" => cli.data_dir = Some(value.clone()),
                "user" => cli.user = Some(value.clone()),
                "dict" => cli.dicts.push(value.clone()),
                "min-sentences" => cli.min_sentences = Some(value.clone()),
                "min-idiom-sentences" => cli.min_idiom_sentences = Some(value.clone()),
                "overlap" => cli.overlap = Some(value.clone()),
                "context" => cli.context = Some(value.clone()),
                "out" => cli.out = Some(value.clone()),
                "word" => cli.word = Some(value.clone()),
                "use" => cli.use_name = Some(value.clone()),
                _ => {}
            }
            i += 2;
            continue;
        }
        if arg.starts_with('-') {
            return ParseOutcome::Failed {
                error: AwcError::new("E01", format!("unknown option {arg}")),
                command: first_known_command(&positional),
                json: cli.json,
            };
        }
        positional.push(arg.clone());
        i += 1;
    }

    let Some(command) = positional.first().cloned() else {
        return ParseOutcome::Failed {
            error: AwcError::new("E04", "no command was given"),
            command: None,
            json: cli.json,
        };
    };
    if !COMMANDS.contains(&command.as_str()) {
        return ParseOutcome::Failed {
            error: AwcError::new("E03", format!("unknown command \"{command}\"")),
            command: None,
            json: cli.json,
        };
    }
    cli.positional = positional.into_iter().skip(1).collect();
    cli.command = Some(command);
    ParseOutcome::Parsed(Box::new(cli))
}

fn env(name: &str) -> Option<String> {
    std::env::var(name).ok().filter(|v| !v.is_empty())
}

fn pick(flag: &Option<String>, env_name: &str, config: Option<String>) -> Option<String> {
    flag.clone()
        .or_else(|| env(env_name))
        .or(config)
        .filter(|v| !v.is_empty())
}

#[derive(Debug, Default)]
struct Config {
    min_sentences: Option<String>,
    min_idiom_sentences: Option<String>,
    overlap: Option<String>,
    dictionary: Option<String>,
    word_chain_threshold: Option<String>,
}

fn read_config(path: &Path) -> Config {
    let mut cfg = Config::default();
    let text = match std::fs::read_to_string(path) {
        Ok(t) => t,
        Err(_) => return cfg,
    };
    let value: Value = match serde_json::from_str(&text) {
        Ok(v) => v,
        Err(e) => {
            eprintln!(
                "awc: warning: the config file {} could not be read as JSON ({}); using defaults",
                path.display(),
                e
            );
            return cfg;
        }
    };
    let Some(obj) = value.as_object() else {
        eprintln!(
            "awc: warning: the config file {} is not a JSON object; using defaults",
            path.display()
        );
        return cfg;
    };
    {
        let take_num = |name: &str| -> Option<String> {
            match obj.get(name) {
                None => None,
                Some(Value::Number(n)) => Some(n.to_string()),
                Some(_) => {
                    eprintln!("awc: warning: config field \"{name}\" is not a number; ignored");
                    None
                }
            }
        };
        cfg.min_sentences = take_num("min_sentences");
        cfg.min_idiom_sentences = take_num("min_idiom_sentences");
        cfg.overlap = take_num("overlap");
        cfg.word_chain_threshold = take_num("word_chain_threshold");
    }
    match obj.get("dictionary") {
        None => {}
        Some(Value::String(s)) if !s.trim().is_empty() => cfg.dictionary = Some(s.clone()),
        Some(_) => eprintln!("awc: warning: config field \"dictionary\" is not a name; ignored"),
    }
    cfg
}

fn data_dir_from(cli: &Cli) -> AwcResult<PathBuf> {
    if let Some(d) = cli.data_dir.clone().filter(|v| !v.is_empty()) {
        return Ok(PathBuf::from(d));
    }
    if let Some(d) = env("AWC_DATA_DIR") {
        return Ok(PathBuf::from(d));
    }
    if let Some(x) = env("XDG_DATA_HOME") {
        return Ok(PathBuf::from(x).join("agentic-word-clearing"));
    }
    if let Some(home) = env("HOME") {
        return Ok(PathBuf::from(home)
            .join(".local")
            .join("share")
            .join("agentic-word-clearing"));
    }
    if let Some(app) = env("APPDATA") {
        return Ok(PathBuf::from(app).join("agentic-word-clearing"));
    }
    Err(AwcError::new(
        "E20",
        "cannot work out where to keep your files; set AWC_DATA_DIR or use --data-dir DIR",
    ))
}

/// Lowercase, then require letters, digits, dot, underscore or hyphen.
pub fn validate_user(name: &str) -> AwcResult<String> {
    let lowered = name.to_lowercase();
    let mut chars = lowered.chars();
    let ok_len = lowered.chars().count() >= 1 && lowered.chars().count() <= 64;
    let first_ok = matches!(chars.next(), Some(c) if c.is_ascii_lowercase() || c.is_ascii_digit());
    let rest_ok = lowered
        .chars()
        .skip(1)
        .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '.' || c == '_' || c == '-');
    if ok_len && first_ok && rest_ok {
        Ok(lowered)
    } else {
        Err(AwcError::new(
            "E22",
            format!(
                "the user name \"{name}\" is not allowed: use letters, digits, dot, underscore or hyphen, up to 64"
            ),
        ))
    }
}

#[derive(Debug, Clone)]
pub struct Options {
    pub data_dir: PathBuf,
    pub user: String,
    /// Every installed dictionary, ranked simplest first.
    pub dicts: Vec<PathBuf>,
    /// The dictionary whose senses are cleared, chosen up front.
    pub senses_dict: Option<PathBuf>,
    /// The dictionaries the derivation step reads when the chosen one has
    /// none: Wiktionary first, then Webster 1913.
    pub fallback_dicts: Vec<PathBuf>,
    /// Set when a dictionary was named that is not installed. Commands that
    /// clear report it; an import does not stop for it.
    pub choice_error: Option<String>,
    pub min_sentences: usize,
    pub min_idiom_sentences: usize,
    pub overlap: f64,
    /// Words cleared inside definitions before the simpler-dictionary
    /// notice is given once.
    pub chain_threshold: usize,
}

fn number_setting(
    setting: &str,
    rule: &str,
    value: Option<String>,
    default: usize,
    min: usize,
) -> AwcResult<usize> {
    match value {
        None => Ok(default),
        Some(v) => match v.parse::<usize>() {
            Ok(n) if n >= min => Ok(n),
            _ => Err(AwcError::new(
                "E21",
                format!("{setting} must be {rule}, not \"{v}\""),
            )),
        },
    }
}

impl Options {
    pub fn resolve(cli: &Cli, form_user: Option<&str>) -> AwcResult<Options> {
        let data_dir = data_dir_from(cli)?;
        let config = read_config(&data_dir.join("awc-config.json"));
        let raw_user = cli
            .user
            .clone()
            .or_else(|| form_user.map(|s| s.to_string()))
            .or_else(|| env("AWC_USER"))
            .filter(|v| !v.is_empty())
            .unwrap_or_else(|| "default".to_string());
        let user = validate_user(&raw_user)?;

        let min_sentences = number_setting(
            "min sentences",
            "a whole number, 3 or more",
            pick(&cli.min_sentences, "AWC_MIN_SENTENCES", config.min_sentences),
            DEFAULT_NEEDED,
            3,
        )?;
        let min_idiom_sentences = number_setting(
            "min idiom sentences",
            "a whole number, 3 or more",
            pick(
                &cli.min_idiom_sentences,
                "AWC_MIN_IDIOM_SENTENCES",
                config.min_idiom_sentences,
            ),
            DEFAULT_IDIOM_NEEDED,
            3,
        )?;
        let overlap_raw = pick(&cli.overlap, "AWC_OVERLAP", config.overlap);
        let overlap = match overlap_raw {
            None => DEFAULT_OVERLAP,
            Some(v) => match v.parse::<f64>() {
                Ok(x) if x.is_finite() && (0.30..=0.90).contains(&x) => x,
                _ => {
                    return Err(AwcError::new(
                        "E21",
                        format!("overlap must be a number from 0.30 to 0.90, not \"{v}\""),
                    ))
                }
            },
        };
        let chain_threshold = number_setting(
            "word chain threshold",
            "a whole number, 1 or more",
            env("AWC_WORD_CHAIN").or(config.word_chain_threshold),
            DEFAULT_CHAIN_THRESHOLD,
            1,
        )?;
        let given: Vec<PathBuf> = if !cli.dicts.is_empty() {
            cli.dicts.iter().map(PathBuf::from).collect()
        } else if let Some(list) = env("AWC_DICT") {
            let sep = if cfg!(windows) { ';' } else { ':' };
            list.split(sep)
                .filter(|p| !p.is_empty())
                .map(PathBuf::from)
                .collect()
        } else {
            list_dictionary_folder(&data_dir)
        };
        let dicts = dictionaries::ranked(&given);
        let requested = cli
            .use_name
            .clone()
            .or_else(|| env("AWC_USE"))
            .or(config.dictionary)
            .filter(|v| !v.trim().is_empty());
        let mut choice_error: Option<String> = None;
        let senses_dict = match requested {
            Some(name) => {
                let by_path = PathBuf::from(&name);
                if by_path.is_file() {
                    Some(by_path)
                } else {
                    match dictionaries::resolve(&name, &dicts) {
                        Some(path) => Some(path),
                        None => {
                            let installed: Vec<String> =
                                dicts.iter().map(|p| dictionaries::alias_of(p)).collect();
                            choice_error = Some(format!(
                                "no installed dictionary is called \"{name}\"; installed: {}. Run awc dicts",
                                if installed.is_empty() {
                                    "none".to_string()
                                } else {
                                    installed.join(", ")
                                }
                            ));
                            None
                        }
                    }
                }
            }
            None => {
                if !cli.dicts.is_empty() {
                    cli.dicts.first().map(PathBuf::from)
                } else {
                    dicts.first().cloned()
                }
            }
        };
        let fallback_dicts = dictionaries::derivation_order(&dicts, senses_dict.as_deref());

        Ok(Options {
            data_dir,
            user,
            dicts,
            senses_dict,
            fallback_dicts,
            choice_error,
            min_sentences,
            min_idiom_sentences,
            overlap,
            chain_threshold,
        })
    }
}

/// Every `*.jsonl` file in `<data>/dict/`, sorted by file name.
pub fn list_dictionary_folder(data_dir: &Path) -> Vec<PathBuf> {
    let dir = data_dir.join("dict");
    let mut paths: Vec<PathBuf> = Vec::new();
    if let Ok(entries) = std::fs::read_dir(&dir) {
        for entry in entries.flatten() {
            let path = entry.path();
            let name = path.file_name().and_then(|n| n.to_str()).unwrap_or("");
            if path.extension().and_then(|e| e.to_str()) == Some("jsonl")
                && !name.to_lowercase().ends_with(".derivations.jsonl")
            {
                paths.push(path);
            }
        }
    }
    paths.sort_by(|a, b| a.file_name().cmp(&b.file_name()));
    paths
}

pub fn file_name_of(path: &Path) -> String {
    path.file_name()
        .and_then(|n| n.to_str())
        .map(|s| s.to_string())
        .unwrap_or_else(|| path.display().to_string())
}

/// Print the usage block. Written to stdout by `awc help`, to stderr after a
/// usage error.
pub fn usage_text() -> String {
    let mut out = String::new();
    out.push_str("awc: clear a word by the steps (dictionary, sentences, derivation, idioms, notes)\n\n");
    out.push_str("  awc import-webster FILE          turn the Project Gutenberg Webster 1913 text into a dictionary\n");
    out.push_str("  awc import-simple-wiktionary FILE  turn the Simple English Wiktionary dump into a dictionary\n");
    out.push_str("  awc import-wiktionary FILE       turn the kaikki.org English Wiktionary JSONL into a dictionary\n");
    out.push_str("  awc dicts                        list the installed dictionaries, simplest first\n");
    out.push_str("  awc lookup WORD                  show every definition, the derivation, idioms and notes\n");
    out.push_str("  awc clear WORD                   walk through the steps at the keyboard\n");
    out.push_str("  awc template WORD                print a clearing form for WORD to fill in (for agents)\n");
    out.push_str("  awc submit FILE                  check a filled-in form; record the word if every step is done\n");
    out.push_str("  awc check FILE                   judge sentences only; records nothing\n");
    out.push_str("  awc ledger                       list the words you have cleared\n");
    out.push_str("  awc find FILE                    list the words in a text you have not cleared\n");
    out.push_str("  awc version\n\n");
    out.push_str("  options: --json  --user NAME  --data-dir DIR  --dict FILE  --use NAME\n");
    out.push_str("           --min-sentences N  --min-idiom-sentences N  --overlap X\n");
    out
}
