#![forbid(unsafe_code)]

use std::io::{Read, Write};
use std::path::{Path, PathBuf};

use serde_json::{json, Map, Value};

use agentic_word_clearing::checker::judge_all_values;
use agentic_word_clearing::clearing::{
    evaluate_with, recorded_words, EvalResult, Rules,
};
use agentic_word_clearing::derivations::{self, DerivationFinder};
use agentic_word_clearing::dictionaries;
use agentic_word_clearing::dict::{
    dictionary_names, load_records, lookup_streaming, template_from_lookup_with_sources, Record,
};
use agentic_word_clearing::error::{AwcError, AwcResult};
use agentic_word_clearing::simplewikt::import_simple_wiktionary;
use agentic_word_clearing::wiktionary::import_wiktionary;
use agentic_word_clearing::ledger::{
    append_record, build_line, cleared_keys, ensure_dir, ledger_path, list_ledger,
};
use agentic_word_clearing::settings::{parse_args, usage_text, Cli, Options, ParseOutcome};
use agentic_word_clearing::text::{key_of, tokens};
use agentic_word_clearing::time::now_utc;
use agentic_word_clearing::ui::{emit, lookup_human, result_human};
use agentic_word_clearing::walk::{run_clear, WalkOutcome};
use agentic_word_clearing::webster::import_webster;

fn main() {
    std::panic::set_hook(Box::new(|_| {}));
    let args: Vec<String> = std::env::args().skip(1).collect();
    let json = args.iter().any(|a| a == "--json");
    let guard = std::panic::catch_unwind(|| run(args));
    match guard {
        Ok(code) => std::process::exit(code),
        Err(_) => {
            let message = "internal error; this is a bug in awc, please report it";
            if json {
                let reply = Failure {
                    ok: false,
                    command: None,
                    code: 1,
                    error: "E99",
                    message,
                };
                if let Ok(text) = serde_json::to_string(&reply) {
                    let mut out = std::io::stdout().lock();
                    let _ = writeln!(out, "{text}");
                }
            }
            eprintln!("awc: {message}");
            std::process::exit(1);
        }
    }
}

fn run(args: Vec<String>) -> i32 {
    let cli = match parse_args(&args) {
        ParseOutcome::Parsed(cli) => *cli,
        ParseOutcome::Failed {
            error,
            command,
            json,
        } => return fail(&error, command.as_deref(), json),
    };
    let command = cli.command.clone().unwrap_or_default();
    if command == "help" {
        let mut out = std::io::stdout().lock();
        let _ = out.write_all(usage_text().as_bytes());
        let _ = out.flush();
        return 0;
    }
    if command == "version" {
        return version(cli.json);
    }
    match dispatch(&cli) {
        Ok(code) => code,
        Err(e) => fail(&e, Some(&command), cli.json),
    }
}

/// Print an error the way the spec says and return the exit code.
fn fail(error: &AwcError, command: Option<&str>, json: bool) -> i32 {
    if error.is_broken_pipe() {
        return 0;
    }
    if json {
        let reply = Failure {
            ok: false,
            command,
            code: error.exit(),
            error: error.code,
            message: &error.message,
        };
        if let Ok(text) = serde_json::to_string(&reply) {
            let mut out = std::io::stdout().lock();
            let _ = writeln!(out, "{text}");
            let _ = out.flush();
        }
    } else if error.code == "E04" && error.message == "no command was given" {
        let mut err = std::io::stderr().lock();
        let _ = err.write_all(usage_text().as_bytes());
        let _ = err.flush();
    } else {
        eprintln!("awc: {}", error.message);
        if error.exit() == 2 {
            let mut err = std::io::stderr().lock();
            let _ = err.write_all(usage_text().as_bytes());
            let _ = err.flush();
        }
    }
    error.exit()
}

fn version(json: bool) -> i32 {
    if json {
        let rest = object(vec![("version", json!(env!("CARGO_PKG_VERSION")))]);
        match print_success("version", rest) {
            Ok(()) => 0,
            Err(e) => e.exit(),
        }
    } else {
        match print_text(&format!("awc {}\n", env!("CARGO_PKG_VERSION"))) {
            Ok(()) => 0,
            Err(e) => e.exit(),
        }
    }
}

fn dispatch(cli: &Cli) -> AwcResult<i32> {
    let command = cli.command.clone().unwrap_or_default();
    match command.as_str() {
        "import-webster" => import_command(cli),
        "import-simple-wiktionary" => import_simple_command(cli),
        "import-wiktionary" => import_wiktionary_command(cli),
        "dicts" => dicts_command(cli),
        "lookup" => lookup_command(cli),
        "template" => template_command(cli),
        "clear" => clear_command(cli),
        "submit" => submit_command(cli),
        "check" => check_command(cli),
        "ledger" => ledger_command(cli),
        "find" => find_command(cli),
        _ => Err(AwcError::new(
            "E03",
            format!("unknown command \"{command}\""),
        )),
    }
}

fn expect_args(cli: &Cli, count: usize, what: &str, usage: &str) -> AwcResult<()> {
    let command = cli.command.clone().unwrap_or_default();
    let got = cli.positional.len();
    if got < count {
        return Err(AwcError::new(
            "E04",
            format!("{command} needs {what}: {usage}"),
        ));
    }
    if got > count {
        return Err(AwcError::new(
            "E06",
            format!("too many arguments for {command}"),
        ));
    }
    Ok(())
}

fn print_text(text: &str) -> AwcResult<()> {
    let mut out = std::io::stdout().lock();
    emit(&mut out, text)
}

/// A success object always begins `{"ok":true,"command":"<name>",...`.
#[derive(serde::Serialize)]
struct Success<'a> {
    ok: bool,
    command: &'a str,
    #[serde(flatten)]
    rest: Map<String, Value>,
}

/// The error object of BUILD-SPEC section 3.3.
#[derive(serde::Serialize)]
struct Failure<'a> {
    ok: bool,
    command: Option<&'a str>,
    code: i32,
    error: &'a str,
    message: &'a str,
}

fn object(pairs: Vec<(&str, Value)>) -> Map<String, Value> {
    let mut map = Map::new();
    for (key, value) in pairs {
        map.insert(key.to_string(), value);
    }
    map
}

fn print_success(command: &str, rest: Map<String, Value>) -> AwcResult<()> {
    let reply = Success {
        ok: true,
        command,
        rest,
    };
    let text = serde_json::to_string(&reply)
        .map_err(|e| AwcError::new("E99", format!("cannot write the JSON: {e}")))?;
    print_text(&format!("{text}\n"))
}

fn read_file_bytes(path: &str) -> AwcResult<Vec<u8>> {
    if path == "-" {
        let mut buf = Vec::new();
        std::io::stdin()
            .lock()
            .read_to_end(&mut buf)
            .map_err(|e| AwcError::new("E39", format!("the file cannot be read: {e}")))?;
        return Ok(buf);
    }
    let p = Path::new(path);
    match std::fs::metadata(p) {
        Ok(meta) if meta.is_dir() => {
            return Err(AwcError::new(
                "E30",
                format!("{path} is a folder, not a file"),
            ))
        }
        Ok(_) => {}
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
            return Err(AwcError::new("E30", format!("no such file: {path}")))
        }
        Err(e) => {
            return Err(AwcError::new(
                "E39",
                format!("the file cannot be read: {e}"),
            ))
        }
    }
    std::fs::read(p).map_err(|e| AwcError::new("E39", format!("the file cannot be read: {e}")))
}

fn read_json_file(path: &str, limit: usize) -> AwcResult<Value> {
    let bytes = read_file_bytes(path)?;
    if bytes.len() > limit {
        return Err(AwcError::new(
            "E33",
            format!("the file is {} bytes; the limit is {limit}", bytes.len()),
        ));
    }
    let text = String::from_utf8_lossy(&bytes);
    serde_json::from_str::<Value>(&text)
        .map_err(|e| AwcError::new("E31", format!("the file is not JSON: {e}")))
}

fn options_for(cli: &Cli, form_user: Option<&str>) -> AwcResult<Options> {
    Options::resolve(cli, form_user)
}

fn require_dictionary(opts: &Options) -> AwcResult<PathBuf> {
    if let Some(message) = &opts.choice_error {
        return Err(AwcError::new("E24", message.clone()));
    }
    match &opts.senses_dict {
        Some(path) => Ok(path.clone()),
        None => Err(AwcError::new(
            "E10",
            "no dictionary is installed. Run scripts/fetch-simple-wiktionary.sh (simplest) or scripts/fetch-webster-1913.sh once, or name one with --dict FILE",
        )),
    }
}

/// The chosen dictionary's records: the senses cleared are its senses.
fn senses_records(opts: &Options) -> AwcResult<Vec<Record>> {
    let path = require_dictionary(opts)?;
    load_records(std::slice::from_ref(&path))
}

fn import_command(cli: &Cli) -> AwcResult<i32> {
    expect_args(cli, 1, "a file", "awc import-webster FILE")?;
    let path = cli
        .positional
        .first()
        .cloned()
        .unwrap_or_default();
    let opts = options_for(cli, None)?;
    let bytes = read_file_bytes(&path)?;
    if bytes.len() > 200_000_000 {
        return Err(AwcError::new(
            "E33",
            format!("the file is {} bytes; the limit is 200000000", bytes.len()),
        ));
    }
    if bytes.len() < 1_000_000 && cli.out.is_none() {
        return Err(AwcError::new(
            "E34",
            format!(
                "the file is only {} bytes; the dictionary is about 28 MB. The download was cut short or the site returned an error page",
                bytes.len()
            ),
        ));
    }
    let text = String::from_utf8_lossy(&bytes);
    let records = import_webster(&text)?;
    if records.is_empty() {
        return Err(AwcError::new(
            "E36",
            format!("no dictionary entries were found in {path}"),
        ));
    }
    if records.len() < 50_000 && cli.out.is_none() {
        eprintln!(
            "awc: warning: only {} entries were found; the file may be incomplete",
            records.len()
        );
    }
    let destination = match &cli.out {
        Some(out) => PathBuf::from(out),
        None => opts.data_dir.join("dict").join("webster1913.jsonl"),
    };
    if let Some(parent) = destination.parent() {
        ensure_dir(parent)?;
    }
    let temp = PathBuf::from(format!(
        "{}.tmp-{}",
        destination.display(),
        std::process::id()
    ));
    {
        let mut options = std::fs::OpenOptions::new();
        options.write(true).create(true).truncate(true);
        #[cfg(unix)]
        {
            use std::os::unix::fs::OpenOptionsExt;
            options.mode(0o600);
        }
        let mut file = options.open(&temp).map_err(|e| {
            AwcError::new(
                "E39",
                format!("the file cannot be written: {e}"),
            )
        })?;
        for record in &records {
            let line = serde_json::to_string(record)
                .map_err(|e| AwcError::new("E99", format!("cannot write the record: {e}")))?;
            file.write_all(line.as_bytes())
                .and_then(|_| file.write_all(b"\n"))
                .map_err(|e| AwcError::new("E39", format!("the file cannot be written: {e}")))?;
        }
        file.sync_all()
            .map_err(|e| AwcError::new("E39", format!("the file cannot be written: {e}")))?;
    }
    std::fs::rename(&temp, &destination)
        .map_err(|e| AwcError::new("E39", format!("the file cannot be written: {e}")))?;

    let definitions: usize = records.iter().map(|r| r.senses.len()).sum();
    let with_derivation = records
        .iter()
        .filter(|r| r.derivation.as_ref().is_some_and(|d| !d.is_empty()))
        .count();
    let idioms: usize = records.iter().map(|r| r.idioms.len()).sum();
    if cli.json {
        print_success(
            "import-webster",
            object(vec![
                ("entries", json!(records.len())),
                ("definitions", json!(definitions)),
                ("with_derivation", json!(with_derivation)),
                ("idioms", json!(idioms)),
                ("path", json!(destination.display().to_string())),
            ]),
        )?;
    } else {
        print_text(&format!(
            "imported {} entries ({} definitions, {} with a derivation, {} idioms) to {}\n",
            records.len(),
            definitions,
            with_derivation,
            idioms,
            destination.display()
        ))?;
    }
    Ok(0)
}

fn lookup_command(cli: &Cli) -> AwcResult<i32> {
    expect_args(cli, 1, "a word", "awc lookup WORD")?;
    let word = cli.positional.first().cloned().unwrap_or_default();
    let opts = options_for(cli, None)?;
    let chosen = require_dictionary(&opts)?;
    let mut found = lookup_streaming(&word, std::slice::from_ref(&chosen))?;
    let mut finder = DerivationFinder::new(opts.fallback_dicts.clone());
    finder.fill_lookup(&mut found)?;
    let names = dictionary_names(&opts.dicts);
    if cli.json {
        print_success(
            "lookup",
            object(vec![
                ("word", json!(found.word)),
                ("key", json!(found.key)),
                ("matched_as", json!(found.matched_as)),
                ("dictionaries", json!(names)),
                ("entries", json!(found.entries)),
            ]),
        )?;
    } else {
        print_text(&lookup_human(&found, &names))?;
    }
    Ok(0)
}

fn template_command(cli: &Cli) -> AwcResult<i32> {
    expect_args(cli, 1, "a word", "awc template WORD")?;
    let word = cli.positional.first().cloned().unwrap_or_default();
    let opts = options_for(cli, None)?;
    let chosen = require_dictionary(&opts)?;
    let mut found = lookup_streaming(&word, std::slice::from_ref(&chosen))?;
    let mut finder = DerivationFinder::new(opts.fallback_dicts.clone());
    finder.fill_lookup(&mut found)?;
    if found.entries.is_empty() {
        return Err(AwcError::new(
            "E40",
            format!(
                "no entry for \"{}\" in: {}",
                found.word,
                dictionary_names(&opts.dicts).join(", ")
            ),
        ));
    }
    let form = template_from_lookup_with_sources(&found, &opts.user);
    print_success("template", object(vec![("form", json!(form))]))?;
    Ok(0)
}

fn append_tree(
    form: &Value,
    result: &EvalResult,
    opts: &Options,
    records: &[Record],
    names: &[String],
    at: &str,
    path: &Path,
) -> AwcResult<()> {
    let child_forms: Vec<&Value> = form
        .get("children")
        .and_then(|c| c.as_array())
        .map(|list| list.iter().filter(|c| c.is_object()).collect())
        .unwrap_or_default();
    for (child_form, child_result) in child_forms.iter().zip(result.children.iter()) {
        append_tree(child_form, child_result, opts, records, names, at, path)?;
    }
    if result.cleared {
        append_record(path, |seq| {
            build_line(opts, form, result, records, names, seq, at)
        })?;
    }
    Ok(())
}

fn submit_command(cli: &Cli) -> AwcResult<i32> {
    expect_args(cli, 1, "a file", "awc submit FILE")?;
    let path = cli.positional.first().cloned().unwrap_or_default();
    let value = read_json_file(&path, 8_000_000)?;
    if !value.is_object() {
        return Err(AwcError::new("E32", "the file's JSON must be an object"));
    }
    if let Some(version) = value.get("awc") {
        if version.as_i64() != Some(1) {
            return Err(AwcError::new(
                "E37",
                format!(
                    "this form is version {}; this program reads version 1",
                    version
                ),
            ));
        }
    }
    let form_user = value.get("user").and_then(|u| u.as_str());
    let opts = options_for(cli, form_user)?;
    let chosen = require_dictionary(&opts)?;
    let records = load_records(std::slice::from_ref(&chosen))?;
    let names = dictionary_names(&opts.dicts);
    let dict_name = chosen
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("")
        .to_string();
    let ledger_file = ledger_path(&opts);
    let mut cleared = cleared_keys(&ledger_file)?;
    let rules = Rules::from(&opts);
    let result = evaluate_with(&value, &records, &dict_name, &mut cleared, &rules, 1, &[]);
    let recorded = recorded_words(&result);
    let at = now_utc();
    if !recorded.is_empty() {
        if let Err(e) = append_tree(&value, &result, &opts, &records, &names, &at, &ledger_file) {
            if cli.json {
                print_success(
                    "submit",
                    object(vec![
                        ("user", json!(opts.user)),
                        ("cleared", json!(result.cleared)),
                        ("recorded", json!([])),
                        ("ledger_error", json!(e.message)),
                        ("result", json!(result)),
                    ]),
                )?;
            } else {
                eprintln!("awc: {}", e.message);
            }
            return Ok(e.exit());
        }
    }
    if cli.json {
        print_success(
            "submit",
            object(vec![
                ("user", json!(opts.user)),
                ("cleared", json!(result.cleared)),
                ("recorded", json!(recorded)),
                ("result", json!(result)),
            ]),
        )?;
    } else {
        print_text(&result_human(&result, &ledger_file.display().to_string()))?;
    }
    Ok(if result.cleared { 0 } else { 4 })
}

fn clear_command(cli: &Cli) -> AwcResult<i32> {
    if cli.json {
        return Err(AwcError::new(
            "E02",
            "clear is the typed walk; an agent uses \"awc template WORD\" and then \"awc submit FILE\"",
        ));
    }
    expect_args(cli, 1, "a word", "awc clear WORD")?;
    let word = cli.positional.first().cloned().unwrap_or_default();
    let opts = options_for(cli, None)?;
    require_dictionary(&opts)?;
    let records = senses_records(&opts)?;
    let names = dictionary_names(&opts.dicts);
    let stdin = std::io::stdin();
    let mut input = stdin.lock();
    let stdout = std::io::stdout();
    let mut out = stdout.lock();
    let outcome = run_clear(
        &opts,
        &records,
        &names,
        &word,
        cli.context.as_deref(),
        &mut input,
        &mut out,
    )?;
    Ok(match outcome {
        WalkOutcome::Cleared => 0,
        WalkOutcome::NotCleared | WalkOutcome::InputEnded => 4,
    })
}

fn check_command(cli: &Cli) -> AwcResult<i32> {
    expect_args(cli, 1, "a file", "awc check FILE")?;
    let path = cli.positional.first().cloned().unwrap_or_default();
    let opts = options_for(cli, None)?;
    let value = read_json_file(&path, 8_000_000)?;
    let items: Vec<&Value> = match &value {
        Value::Array(list) => list.iter().collect(),
        Value::Object(_) => vec![&value],
        _ => {
            return Err(AwcError::new(
                "E32",
                "the file's JSON must be an object or a list of objects",
            ))
        }
    };
    let mut results: Vec<Value> = Vec::new();
    let mut human = String::new();
    for (index, item) in items.iter().enumerate() {
        let Some(word) = item.get("word").and_then(|w| w.as_str()) else {
            return Err(AwcError::new("E38", format!("item {} has no \"word\"", index + 1)));
        };
        let sense_text = item.get("sense_text").and_then(|s| s.as_str()).unwrap_or("");
        let context = item.get("context").and_then(|s| s.as_str()).unwrap_or("");
        let sentences = item
            .get("sentences")
            .and_then(|s| s.as_array())
            .cloned()
            .unwrap_or_default();
        let judged = judge_all_values(&sentences, word, sense_text, context, opts.overlap);
        let accepted = judged.iter().filter(|j| j.ok).count();
        let all_ok = judged.iter().all(|j| j.ok);
        let verdict = if all_ok && accepted >= opts.min_sentences {
            "PASS"
        } else {
            "REJECT"
        };
        human.push_str(&format!(
            "{word}: {verdict} ({accepted} of {})\n",
            opts.min_sentences
        ));
        for j in &judged {
            for reason in &j.reasons {
                human.push_str(&format!("  sentence {} {reason}\n", j.i));
            }
        }
        results.push(json!({
            "word": word,
            "accepted": accepted,
            "needed": opts.min_sentences,
            "verdict": verdict,
            "judged": judged,
        }));
    }
    if cli.json {
        print_success("check", object(vec![("results", json!(results))]))?;
    } else {
        print_text(&human)?;
    }
    Ok(0)
}

fn ledger_command(cli: &Cli) -> AwcResult<i32> {
    expect_args(cli, 0, "", "awc ledger")?;
    let opts = options_for(cli, None)?;
    let path = ledger_path(&opts);
    let mut words = list_ledger(&path)?;
    if let Some(wanted) = &cli.word {
        let key = key_of(wanted);
        words.retain(|w| w.key == key);
    }
    if cli.json {
        let list: Vec<Value> = words
            .iter()
            .map(|w| {
                json!({
                    "word": w.word,
                    "key": w.key,
                    "at": w.at,
                    "times": w.times,
                })
            })
            .collect();
        print_success(
            "ledger",
            object(vec![
                ("user", json!(opts.user)),
                ("path", json!(path.display().to_string())),
                ("count", json!(words.len())),
                ("words", json!(list)),
            ]),
        )?;
    } else if words.is_empty() {
        print_text(&format!("no words cleared yet by {}\n", opts.user))?;
    } else {
        let mut text = format!("{} word(s) cleared by {}\n", words.len(), opts.user);
        for w in &words {
            text.push_str(&format!("{}  {}\n", w.word, w.at));
        }
        print_text(&text)?;
    }
    Ok(0)
}

fn find_command(cli: &Cli) -> AwcResult<i32> {
    expect_args(cli, 1, "a file", "awc find FILE")?;
    let path = cli.positional.first().cloned().unwrap_or_default();
    let opts = options_for(cli, None)?;
    let bytes = read_file_bytes(&path)?;
    if bytes.len() > 8_000_000 {
        return Err(AwcError::new(
            "E33",
            format!("the file is {} bytes; the limit is 8000000", bytes.len()),
        ));
    }
    let text = String::from_utf8_lossy(&bytes);
    let cleared = cleared_keys(&ledger_path(&opts))?;
    let mut seen: Vec<String> = Vec::new();
    let mut not_cleared: Vec<String> = Vec::new();
    for token in tokens(&text) {
        if seen.contains(&token) {
            continue;
        }
        seen.push(token.clone());
        if !cleared.contains(&key_of(&token)) && !not_cleared.contains(&token) {
            not_cleared.push(token);
        }
    }
    let total = seen.len();
    if cli.json {
        print_success(
            "find",
            object(vec![
                ("user", json!(opts.user)),
                ("words_in_text", json!(total)),
                ("not_cleared", json!(not_cleared)),
                ("count", json!(not_cleared.len())),
            ]),
        )?;
    } else if not_cleared.is_empty() {
        print_text("every word of this text is in your ledger\n")?;
    } else {
        let mut text = format!(
            "{} of {} different words in this text are not in your ledger:\n",
            not_cleared.len(),
            total
        );
        let mut line = String::new();
        for (i, word) in not_cleared.iter().enumerate() {
            let piece = if i == 0 {
                word.clone()
            } else {
                format!(", {word}")
            };
            if line.chars().count() + piece.chars().count() > 78 && !line.is_empty() {
                text.push_str(&line);
                text.push('\n');
                line = word.clone();
            } else {
                line.push_str(&piece);
            }
        }
        text.push_str(&line);
        text.push('\n');
        print_text(&text)?;
    }
    Ok(0)
}

// ---------------------------------------------------------------------------
// Dictionaries: which are installed, and importing the two new sources.
// ---------------------------------------------------------------------------

const SIMPLE_LICENCE: &str = "Simple English Wiktionary\n\
https://simple.wiktionary.org\n\
Licence: Creative Commons Attribution-ShareAlike 4.0 International (CC BY-SA 4.0)\n\
https://creativecommons.org/licenses/by-sa/4.0/\n\n\
The definitions in this file are the work of the Simple English Wiktionary\n\
contributors, imported from the official dump with the Agentic Word Clearing\n\
importer. Changes made by the importer: wiki markup removed, sections turned\n\
into records, labels and examples kept as text. The file is not part of the\n\
software repository.\n";

const WIKTIONARY_LICENCE: &str = "English Wiktionary, via kaikki.org\n\
https://en.wiktionary.org\n\
https://kaikki.org/dictionary/English/\n\
Licence: Creative Commons Attribution-ShareAlike 4.0 International (CC BY-SA 4.0)\n\
https://creativecommons.org/licenses/by-sa/4.0/\n\n\
The definitions and etymologies in this file are the work of the English\n\
Wiktionary contributors, extracted by kaikki.org from the Wiktionary dumps\n\
and converted with the Agentic Word Clearing importer. Changes made by the\n\
importer: senses, tags, examples and etymologies kept; wiki markup removed.\n\
The file is not part of the software repository.\n";

fn stem_of(path: &Path) -> String {
    path.file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("dictionary")
        .to_string()
}

fn write_licence(destination: &Path, text: &str) -> AwcResult<PathBuf> {
    let path = destination.with_file_name(format!("{}.LICENSE.txt", stem_of(destination)));
    std::fs::write(&path, text).map_err(|e| {
        AwcError::new("E39", format!("the file {} cannot be written: {e}", path.display()))
    })?;
    Ok(path)
}

fn open_private(path: &Path) -> AwcResult<std::fs::File> {
    let mut options = std::fs::OpenOptions::new();
    options.write(true).create(true).truncate(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600);
    }
    options.open(path).map_err(|e| {
        AwcError::new("E39", format!("the file cannot be written: {e}"))
    })
}

/// Write the records as one JSON object per line, then put the file in place.
fn write_records_file(destination: &Path, records: &[Record]) -> AwcResult<()> {
    if let Some(parent) = destination.parent() {
        ensure_dir(parent)?;
    }
    let temp = PathBuf::from(format!(
        "{}.tmp-{}",
        destination.display(),
        std::process::id()
    ));
    {
        let mut file = open_private(&temp)?;
        for record in records {
            let line = serde_json::to_string(record)
                .map_err(|e| AwcError::new("E99", format!("cannot write the record: {e}")))?;
            file.write_all(line.as_bytes())
                .and_then(|_| file.write_all(b"\n"))
                .map_err(|e| AwcError::new("E39", format!("the file cannot be written: {e}")))?;
        }
        file.sync_all()
            .map_err(|e| AwcError::new("E39", format!("the file cannot be written: {e}")))?;
    }
    std::fs::rename(&temp, destination)
        .map_err(|e| AwcError::new("E39", format!("the file cannot be written: {e}")))
}

fn import_simple_command(cli: &Cli) -> AwcResult<i32> {
    expect_args(
        cli,
        1,
        "a file",
        "awc import-simple-wiktionary FILE (the decompressed dump)",
    )?;
    let path = cli.positional.first().cloned().unwrap_or_default();
    let opts = options_for(cli, None)?;
    let bytes = read_file_bytes(&path)?;
    if bytes.starts_with(&[0x42, 0x5a, 0x68]) {
        return Err(AwcError::new(
            "E35",
            "the file is bzip2-compressed. Decompress it first: bunzip2 FILE (scripts/fetch-simple-wiktionary.sh does this)",
        ));
    }
    if bytes.len() > 2_000_000_000 {
        return Err(AwcError::new(
            "E33",
            format!("the file is {} bytes; the limit is 2000000000", bytes.len()),
        ));
    }
    if bytes.len() < 1_000_000 && cli.out.is_none() {
        return Err(AwcError::new(
            "E34",
            format!(
                "the file is only {} bytes; the Simple English Wiktionary dump is much larger. The download was cut short or the site returned an error page",
                bytes.len()
            ),
        ));
    }
    let text = String::from_utf8_lossy(&bytes);
    let records = import_simple_wiktionary(&text);
    if records.is_empty() {
        return Err(AwcError::new(
            "E36",
            format!("no dictionary entries were found in {path}"),
        ));
    }
    if records.len() < 1_000 && cli.out.is_none() {
        eprintln!(
            "awc: warning: only {} entries were found; the dump may be incomplete",
            records.len()
        );
    }
    let destination = match &cli.out {
        Some(out) => PathBuf::from(out),
        None => opts.data_dir.join("dict").join("simple-wiktionary.jsonl"),
    };
    write_records_file(&destination, &records)?;
    let licence = write_licence(&destination, SIMPLE_LICENCE)?;
    let definitions: usize = records.iter().map(|r| r.senses.len()).sum();
    let with_derivation = records
        .iter()
        .filter(|r| r.derivation.as_ref().is_some_and(|d| !d.is_empty()))
        .count();
    if cli.json {
        print_success(
            "import-simple-wiktionary",
            object(vec![
                ("entries", json!(records.len())),
                ("definitions", json!(definitions)),
                ("with_derivation", json!(with_derivation)),
                ("path", json!(destination.display().to_string())),
                ("licence", json!(licence.display().to_string())),
                ("attribution", json!("Simple English Wiktionary, CC BY-SA 4.0")),
            ]),
        )?;
    } else {
        print_text(&format!(
            "imported {} entries ({} definitions, {} with a derivation) to {}\n\
Simple English Wiktionary, CC BY-SA 4.0, https://simple.wiktionary.org — attribution written to {}\n",
            records.len(),
            definitions,
            with_derivation,
            destination.display(),
            licence.display()
        ))?;
    }
    Ok(0)
}

fn import_wiktionary_command(cli: &Cli) -> AwcResult<i32> {
    expect_args(cli, 1, "a file", "awc import-wiktionary FILE")?;
    let path = cli.positional.first().cloned().unwrap_or_default();
    let opts = options_for(cli, None)?;
    let destination = match &cli.out {
        Some(out) => PathBuf::from(out),
        None => opts.data_dir.join("dict").join("wiktionary.jsonl"),
    };
    if let Some(parent) = destination.parent() {
        ensure_dir(parent)?;
    }
    if path != "-" {
        let size = std::fs::metadata(&path)
            .map_err(|e| AwcError::new("E30", format!("no such file: {path} ({e})")))?
            .len();
        if size < 100_000_000 && cli.out.is_none() {
            return Err(AwcError::new(
                "E34",
                format!(
                    "the file is only {size} bytes; the kaikki English Wiktionary file is larger than 2 GB. The download was cut short or the site returned an error page"
                ),
            ));
        }
    }
    let index = derivations::index_path(&destination);
    let temp_dict = PathBuf::from(format!(
        "{}.tmp-{}",
        destination.display(),
        std::process::id()
    ));
    let temp_index = PathBuf::from(format!(
        "{}.tmp-{}",
        index.display(),
        std::process::id()
    ));
    let counts = {
        let dict_file = open_private(&temp_dict)?;
        let index_file = open_private(&temp_index)?;
        let mut out = std::io::BufWriter::new(dict_file);
        let mut idx = std::io::BufWriter::new(index_file);
        let index_writer: &mut dyn Write = &mut idx;
        let counts = if path == "-" {
            let stdin = std::io::stdin();
            let input = std::io::BufReader::new(stdin.lock());
            import_wiktionary(input, &mut out, Some(index_writer))?
        } else {
            let file = std::fs::File::open(&path).map_err(|e| {
                AwcError::new("E30", format!("no such file: {path} ({e})"))
            })?;
            import_wiktionary(std::io::BufReader::new(file), &mut out, Some(index_writer))?
        };
        out.flush()
            .and_then(|_| {
                out.get_ref()
                    .sync_all()
            })
            .map_err(|e| AwcError::new("E39", format!("the file cannot be written: {e}")))?;
        idx.flush()
            .and_then(|_| idx.get_ref().sync_all())
            .map_err(|e| AwcError::new("E39", format!("the file cannot be written: {e}")))?;
        counts
    };
    if counts.entries == 0 {
        let _ = std::fs::remove_file(&temp_dict);
        let _ = std::fs::remove_file(&temp_index);
        return Err(AwcError::new(
            "E36",
            format!("no dictionary entries were found in {path}"),
        ));
    }
    std::fs::rename(&temp_dict, &destination)
        .map_err(|e| AwcError::new("E39", format!("the file cannot be written: {e}")))?;
    std::fs::rename(&temp_index, &index)
        .map_err(|e| AwcError::new("E39", format!("the file cannot be written: {e}")))?;
    let licence = write_licence(&destination, WIKTIONARY_LICENCE)?;
    if counts.bad_lines > 0 {
        eprintln!(
            "awc: warning: {} line(s) were not valid JSON and were skipped",
            counts.bad_lines
        );
    }
    if cli.json {
        print_success(
            "import-wiktionary",
            object(vec![
                ("entries", json!(counts.entries)),
                ("definitions", json!(counts.definitions)),
                ("with_derivation", json!(counts.with_derivation)),
                ("phrases", json!(counts.phrases)),
                ("skipped_lines", json!(counts.bad_lines)),
                ("path", json!(destination.display().to_string())),
                ("derivation_index", json!(index.display().to_string())),
                ("licence", json!(licence.display().to_string())),
                ("attribution", json!("English Wiktionary via kaikki.org, CC BY-SA 4.0")),
            ]),
        )?;
    } else {
        print_text(&format!(
            "imported {} entries ({} definitions, {} with a derivation, {} phrases) to {}\n\
English Wiktionary via kaikki.org, CC BY-SA 4.0, https://en.wiktionary.org — attribution written to {}\n\
the derivation index is {}\n",
            counts.entries,
            counts.definitions,
            counts.with_derivation,
            counts.phrases,
            destination.display(),
            licence.display(),
            index.display()
        ))?;
    }
    Ok(0)
}

fn dicts_command(cli: &Cli) -> AwcResult<i32> {
    expect_args(cli, 0, "", "awc dicts")?;
    let opts = options_for(cli, None)?;
    if let Some(message) = &opts.choice_error {
        return Err(AwcError::new("E24", message.clone()));
    }
    let chosen = opts.senses_dict.clone();
    let list: Vec<Value> = opts
        .dicts
        .iter()
        .map(|path| {
            let kind = dictionaries::kind_of(path);
            let bytes = std::fs::metadata(path).map(|m| m.len()).unwrap_or(0);
            json!({
                "name": path.file_name().and_then(|n| n.to_str()).unwrap_or(""),
                "alias": dictionaries::alias_of(path),
                "kind": kind.label(),
                "rank": kind.rank(),
                "path": path.display().to_string(),
                "bytes": bytes,
                "chosen": chosen.as_ref() == Some(path),
            })
        })
        .collect();
    if cli.json {
        print_success(
            "dicts",
            object(vec![
                (
                    "chosen",
                    json!(chosen
                        .as_ref()
                        .and_then(|p| p.file_name())
                        .and_then(|n| n.to_str())),
                ),
                ("dictionaries", json!(list)),
            ]),
        )?;
        return Ok(0);
    }
    if list.is_empty() {
        print_text(
            "no dictionary is installed.\n\
Run scripts/fetch-simple-wiktionary.sh (simplest) or scripts/fetch-webster-1913.sh once.\n",
        )?;
        return Ok(0);
    }
    let mut text = format!(
        "{} dictionary(ies), ranked simplest first. The one in use: {}\n",
        list.len(),
        chosen
            .as_ref()
            .map(|p| format!(
                "{} ({})",
                dictionaries::alias_of(p),
                p.file_name().and_then(|n| n.to_str()).unwrap_or("")
            ))
            .unwrap_or_else(|| "none".to_string())
    );
    for path in &opts.dicts {
        let kind = dictionaries::kind_of(path);
        let marker = if chosen.as_ref() == Some(path) { "*" } else { " " };
        let size = std::fs::metadata(path).map(|m| m.len()).unwrap_or(0);
        text.push_str(&format!(
            "{marker} {}  {:<10} {:<28} {:>10} bytes  {}\n",
            kind.rank(),
            dictionaries::alias_of(path),
            kind.label(),
            size,
            path.display()
        ));
    }
    text.push_str("\nPick one for the senses: awc clear WORD --use simple|wiktionary|webster|NAME\n");
    print_text(&text)?;
    Ok(0)
}
