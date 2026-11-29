//! Choosing a dictionary up front, the derivation from another dictionary,
//! and the switch notice on a word chain.

use std::fs;
use std::io::Write;
use std::path::PathBuf;
use std::process::{Command, Output, Stdio};
use std::sync::atomic::{AtomicUsize, Ordering};

use serde_json::{json, Value};

static COUNTER: AtomicUsize = AtomicUsize::new(0);

struct Temp {
    dir: PathBuf,
}

impl Temp {
    fn new(tag: &str) -> Temp {
        let n = COUNTER.fetch_add(1, Ordering::SeqCst);
        let mut dir = std::env::temp_dir();
        dir.push(format!("awc-dicts-{}-{}-{}", std::process::id(), n, tag));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        Temp { dir }
    }

    fn path(&self) -> String {
        self.dir.display().to_string()
    }
}

impl Drop for Temp {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.dir);
    }
}

fn run(t: &Temp, args: &[&str], stdin: Option<&str>) -> Output {
    let mut cmd = Command::new(env!("CARGO_BIN_EXE_awc"));
    cmd.args(args).env("AWC_DATA_DIR", &t.dir);
    for key in [
        "AWC_USER",
        "AWC_DICT",
        "AWC_USE",
        "AWC_WORD_CHAIN",
        "AWC_MIN_SENTENCES",
        "AWC_MIN_IDIOM_SENTENCES",
        "AWC_OVERLAP",
        "XDG_DATA_HOME",
        "APPDATA",
    ] {
        cmd.env_remove(key);
    }
    cmd.stdin(if stdin.is_some() {
        Stdio::piped()
    } else {
        Stdio::null()
    })
    .stdout(Stdio::piped())
    .stderr(Stdio::piped());
    let mut child = cmd.spawn().unwrap();
    if let Some(input) = stdin {
        if let Some(mut handle) = child.stdin.take() {
            handle.write_all(input.as_bytes()).unwrap();
        }
    }
    child.wait_with_output().unwrap()
}

fn stdout_json(output: &Output) -> Value {
    serde_json::from_slice(&output.stdout).unwrap_or_else(|e| {
        panic!(
            "stdout is not one JSON object: {e}\n{}",
            String::from_utf8_lossy(&output.stdout)
        )
    })
}

fn fixture(name: &str) -> String {
    format!("{}/tests/fixtures/{}", env!("CARGO_MANIFEST_DIR"), name)
}

fn install(t: &Temp, command: &str, fixture_name: &str, out_name: &str) {
    let out = format!("{}/dict/{out_name}", t.path());
    let output = run(
        t,
        &[command, &fixture(fixture_name), "--out", &out, "--json"],
        None,
    );
    assert!(
        output.status.success(),
        "{command} failed: {}",
        String::from_utf8_lossy(&output.stderr)
    );
}

fn install_both(t: &Temp) {
    install(t, "import-simple-wiktionary", "mini-simplewiktionary.xml", "simple-wiktionary.jsonl");
    install(t, "import-wiktionary", "mini-kaikki.jsonl", "wiktionary.jsonl");
}

#[test]
fn dicts_lists_simple_first_and_the_chosen_dictionary() {
    let t = Temp::new("list");
    install_both(&t);
    let output = run(&t, &["dicts", "--json"], None);
    assert!(output.status.success());
    let value = stdout_json(&output);
    let list = value.get("dictionaries").and_then(|d| d.as_array()).unwrap();
    assert_eq!(list.len(), 2);
    assert_eq!(list[0].get("alias").and_then(|a| a.as_str()), Some("simple"));
    assert_eq!(list[0].get("rank").and_then(|r| r.as_u64()), Some(1));
    assert_eq!(list[1].get("alias").and_then(|a| a.as_str()), Some("wiktionary"));
    assert_eq!(list[1].get("rank").and_then(|r| r.as_u64()), Some(3));
    assert_eq!(
        value.get("chosen").and_then(|c| c.as_str()),
        Some("simple-wiktionary.jsonl"),
        "the simplest installed dictionary is the default"
    );
}

#[test]
fn licence_and_attribution_are_written_beside_the_file() {
    let t = Temp::new("licence");
    install_both(&t);
    let simple = fs::read_to_string(format!(
        "{}/dict/simple-wiktionary.LICENSE.txt",
        t.path()
    ))
    .unwrap();
    assert!(simple.contains("CC BY-SA 4.0"));
    assert!(simple.contains("simple.wiktionary.org"));
    let wiktionary = fs::read_to_string(format!("{}/dict/wiktionary.LICENSE.txt", t.path())).unwrap();
    assert!(wiktionary.contains("kaikki.org"));
    assert!(PathBuf::from(format!(
        "{}/dict/wiktionary.derivations.jsonl",
        t.path()
    ))
    .exists());
}

#[test]
fn simple_for_the_senses_and_wiktionary_for_the_derivation() {
    let t = Temp::new("fallback");
    install_both(&t);
    let output = run(&t, &["template", "run", "--use", "simple", "--json"], None);
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let value = stdout_json(&output);
    let form = value.get("form").unwrap();
    let senses = form.get("senses").and_then(|s| s.as_array()).unwrap();
    assert_eq!(senses.len(), 8, "four verb and four noun senses of RUN");
    assert!(senses
        .iter()
        .any(|s| s
            .get("text")
            .and_then(|t| t.as_str())
            .unwrap_or("")
            .contains("go quickly")));
    let derivation = form.get("derivation").and_then(|d| d.as_array()).unwrap();
    assert!(!derivation.is_empty(), "the derivation came from Wiktionary");
    assert_eq!(
        form.get("derivation_source").and_then(|s| s.as_str()),
        Some("wiktionary.jsonl")
    );
}

#[test]
fn use_picks_the_dictionary_for_lookup_too() {
    let t = Temp::new("lookup");
    install_both(&t);
    let output = run(&t, &["lookup", "run", "--use", "wiktionary", "--json"], None);
    assert!(output.status.success());
    let value = stdout_json(&output);
    let entries = value.get("entries").and_then(|e| e.as_array()).unwrap();
    assert_eq!(entries.len(), 2);
    assert!(entries
        .iter()
        .all(|e| e.get("dictionary").and_then(|d| d.as_str()) == Some("wiktionary.jsonl")));
}

#[test]
fn an_unknown_dictionary_is_e24() {
    let t = Temp::new("unknown");
    install_both(&t);
    let output = run(&t, &["lookup", "run", "--use", "nope", "--json"], None);
    assert_eq!(output.status.code(), Some(2));
    let value = stdout_json(&output);
    assert_eq!(value.get("error").and_then(|e| e.as_str()), Some("E24"));
    let message = value.get("message").and_then(|m| m.as_str()).unwrap();
    assert!(message.contains("simple"), "{message}");
}

fn install_chain_dictionary(t: &Temp) {
    install(
        t,
        "import-simple-wiktionary",
        "mini-simplewiktionary.xml",
        "simple-wiktionary.jsonl",
    );
    let dict = format!("{}/dict/zap-dict.jsonl", t.path());
    let lines = [
        json!({
            "key": "zap",
            "headword": "zap",
            "senses": [{"n": 1, "text": "A blick on a tree."}],
        }),
        json!({
            "key": "blick",
            "headword": "blick",
            "senses": [{"n": 1, "text": "A bright light."}],
        }),
    ];
    let mut text = String::new();
    for line in lines {
        text.push_str(&serde_json::to_string(&line).unwrap());
        text.push('\n');
    }
    fs::write(&dict, text).unwrap();
    fs::write(
        t.dir.join("awc-config.json"),
        serde_json::to_string(&json!({"word_chain_threshold": 1})).unwrap(),
    )
    .unwrap();
}

#[test]
fn a_word_chain_offers_the_simpler_dictionary_once() {
    let t = Temp::new("chain");
    install_chain_dictionary(&t);
    let input = "\
The zap came from the sky.
1.1
blick
1.1

The blick shone across the yard.
A blick woke the dog.
He saw a blick near the door.

y

A loud zap scared the cat.
We heard a zap at noon.
The zap lit up the room.

y
";
    let output = run(&t, &["clear", "zap", "--use", "zap-dict"], Some(input));
    let text = String::from_utf8_lossy(&output.stdout).to_string();
    assert_eq!(output.status.code(), Some(0), "{text}");
    assert!(text.contains("CLEARED: zap"), "{text}");
    assert_eq!(
        text.matches("Many words inside definitions").count(),
        1,
        "the notice is given once: {text}"
    );
    assert!(
        text.contains("The source says get a simpler dictionary")
            || text.contains("the source says get a simpler dictionary"),
        "{text}"
    );
    assert!(text.contains("awc clear zap --use simple"), "{text}");
    assert!(text.contains("Your ledger keeps the words already cleared"), "{text}");
}

#[test]
fn a_bad_config_choice_does_not_stop_an_import() {
    let t = Temp::new("badconfig");
    install_both(&t);
    fs::write(
        t.dir.join("awc-config.json"),
        serde_json::to_string(&json!({"dictionary": "nope"})).unwrap(),
    )
    .unwrap();
    // Clearing reports the bad choice...
    let output = run(&t, &["lookup", "run", "--json"], None);
    assert_eq!(output.status.code(), Some(2));
    assert_eq!(
        stdout_json(&output).get("error").and_then(|e| e.as_str()),
        Some("E24")
    );
    // ...but an import still runs, because it needs no dictionary chosen.
    let out = format!("{}/dict/again.jsonl", t.path());
    let output = run(
        &t,
        &[
            "import-simple-wiktionary",
            &fixture("mini-simplewiktionary.xml"),
            "--out",
            &out,
            "--json",
        ],
        None,
    );
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
}
