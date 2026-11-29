//! The settings of BUILD-SPEC.md version 2, section 2, in
//! `<data>/awc-config.json`: the sentence floors and the overlap. The
//! strictness of the procedure is not a setting (spec 6.1, 7.4, 9).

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
        dir.push(format!("awc-config-{}-{}-{}", std::process::id(), n, tag));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        Temp { dir }
    }

    fn path(&self) -> String {
        self.dir.display().to_string()
    }

    fn write_config(&self, value: &Value) {
        fs::write(
            self.dir.join("awc-config.json"),
            serde_json::to_string(value).unwrap(),
        )
        .unwrap();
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

fn fixture(name: &str) -> String {
    format!("{}/tests/fixtures/{}", env!("CARGO_MANIFEST_DIR"), name)
}

fn import_mini(t: &Temp) {
    let out = format!("{}/dict/mini.jsonl", t.path());
    let output = run(
        t,
        &["import-webster", &fixture("mini-webster.txt"), "--out", &out],
        None,
    );
    assert!(output.status.success());
}

fn submit_case(name: &str) -> Value {
    let text = fs::read_to_string(fixture("submit-cases.json")).unwrap();
    let cases: Value = serde_json::from_str(&text).unwrap();
    for case in cases.as_array().unwrap() {
        if case.get("name").and_then(|n| n.as_str()) == Some(name) {
            return case.get("object").unwrap().clone();
        }
    }
    panic!("no submit case {name}");
}

fn write_json(t: &Temp, name: &str, value: &Value) -> String {
    let path = t.dir.join(name);
    fs::write(&path, serde_json::to_string(value).unwrap()).unwrap();
    path.display().to_string()
}

fn stdout_json(output: &Output) -> Value {
    serde_json::from_slice(&output.stdout).unwrap()
}

#[test]
fn floor_of_sentences_is_a_setting() {
    let t = Temp::new("floor");
    t.write_config(&json!({"min_sentences": 5}));
    import_mini(&t);
    let form = write_json(&t, "form.json", &submit_case("full pass"));
    let output = run(&t, &["submit", &form, "--json"], None);
    assert_eq!(output.status.code(), Some(4));
    let value = stdout_json(&output);
    let reasons = serde_json::to_string(value.get("result").unwrap()).unwrap();
    assert!(reasons.contains("needs at least 5 accepted sentences"));
}

#[test]
fn idiom_floor_is_a_setting_and_is_never_below_three() {
    let t = Temp::new("idiom");
    t.write_config(&json!({"min_idiom_sentences": 5}));
    import_mini(&t);
    let form = write_json(&t, "form.json", &submit_case("full pass"));
    let output = run(&t, &["submit", &form, "--json"], None);
    assert_eq!(output.status.code(), Some(4));
    let value = stdout_json(&output);
    let reasons = serde_json::to_string(value.get("result").unwrap()).unwrap();
    assert!(reasons.contains("needs at least 5 accepted sentences"));

    let below = run(&t, &["--min-idiom-sentences", "2", "ledger", "--json"], None);
    assert_eq!(below.status.code(), Some(2));
    let value = stdout_json(&below);
    assert_eq!(value.get("error").and_then(|e| e.as_str()), Some("E21"));
}

#[test]
fn the_old_switches_have_no_effect() {
    let t = Temp::new("strict");
    t.write_config(&json!({
        "derived_forms": true,
        "skip_labelled": true,
        "context_optional": true
    }));

    // A derived word is another word, whatever a config field says.
    let check = write_json(
        &t,
        "check.json",
        &json!({
            "word": "inform",
            "sense_text": "",
            "sentences": ["The information was clear to everyone there."]
        }),
    );
    let output = run(&t, &["check", &check, "--json"], None);
    assert_eq!(output.status.code(), Some(0));
    let value = stdout_json(&output);
    let first = value
        .get("results")
        .and_then(|r| r.as_array())
        .and_then(|a| a.first())
        .unwrap();
    assert_eq!(first.get("verdict").and_then(|v| v.as_str()), Some("REJECT"));
    let joined = first
        .get("judged")
        .and_then(|j| j.as_array())
        .and_then(|a| a.first())
        .and_then(|j| j.get("reasons"))
        .and_then(|r| r.as_array())
        .map(|rs| {
            rs.iter()
                .filter_map(|r| r.as_str())
                .collect::<Vec<&str>>()
                .join(" | ")
        })
        .unwrap_or_default();
    assert!(joined.contains("does not use the word \"inform\" itself"), "{joined}");

    import_mini(&t);

    // An idiom cannot be skipped, whatever a config field says.
    let mut form = submit_case("full pass");
    if let Some(idioms) = form.get_mut("idioms").and_then(|i| i.as_array_mut()) {
        if let Some(first) = idioms.first_mut().and_then(|i| i.as_object_mut()) {
            first.insert("skip".to_string(), json!(true));
        }
    }
    let path = write_json(&t, "form.json", &form);
    let output = run(&t, &["submit", &path, "--json"], None);
    assert_eq!(output.status.code(), Some(4));
    let value = stdout_json(&output);
    let reasons = serde_json::to_string(value.get("result").unwrap()).unwrap();
    assert!(reasons.contains("cannot be skipped"));

    // The context line is required, whatever a config field says.
    let form = submit_case("no context given");
    let path = write_json(&t, "form2.json", &form);
    let output = run(&t, &["submit", &path, "--json"], None);
    assert_eq!(output.status.code(), Some(4));
    let value = stdout_json(&output);
    let reasons = serde_json::to_string(value.get("result").unwrap()).unwrap();
    assert!(reasons.contains("no context is given"));
}
