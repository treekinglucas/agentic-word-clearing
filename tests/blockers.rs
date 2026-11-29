//! One test for each fault found in review. Each fails against the old
//! build; each passes against
//! BUILD-SPEC.md version 2.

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
        dir.push(format!("awc-block-{}-{}-{}", std::process::id(), n, tag));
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
        &["import-webster", &fixture("mini-webster.txt"), "--out", &out, "--json"],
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

/// Blocker 1: `derived_forms` was on by default, so "likely" cleared "like".
#[test]
fn blocker1_a_derived_word_is_another_word() {
    let t = Temp::new("b1");
    let path = write_json(
        &t,
        "check.json",
        &json!({
            "word": "like",
            "sense_text": "To be pleased with; to enjoy.",
            "sentences": [
                "It is likely to rain before the hike ends.",
                "I like the smell of rain on dry ground."
            ]
        }),
    );
    let output = run(&t, &["check", &path, "--json"], None);
    assert_eq!(output.status.code(), Some(0));
    let value = stdout_json(&output);
    let results = value.get("results").and_then(|r| r.as_array()).unwrap();
    let first = results.first().unwrap();
    let judged = first.get("judged").and_then(|j| j.as_array()).unwrap();
    assert_eq!(judged.len(), 2);
    assert_eq!(
        judged.first().and_then(|j| j.get("ok")).and_then(|o| o.as_bool()),
        Some(false),
        "likely must not count as like"
    );
    let reasons = judged
        .first()
        .and_then(|j| j.get("reasons"))
        .and_then(|r| r.as_array())
        .unwrap();
    let joined = reasons
        .iter()
        .filter_map(|r| r.as_str())
        .collect::<Vec<&str>>()
        .join(" | ");
    assert!(joined.contains("does not use the word \"like\" itself"), "{joined}");
    assert_eq!(
        judged.get(1).and_then(|j| j.get("ok")).and_then(|o| o.as_bool()),
        Some(true),
        "a sentence with like itself must pass"
    );
}

/// Blocker 2: an idiom could be skipped and needed only one sentence.
#[test]
fn blocker2_an_idiom_cannot_be_skipped_and_needs_three() {
    let t = Temp::new("b2");
    import_mini(&t);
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

    let mut form = submit_case("full pass");
    if let Some(idioms) = form.get_mut("idioms").and_then(|i| i.as_array_mut()) {
        if let Some(first) = idioms.first_mut().and_then(|i| i.as_object_mut()) {
            first.insert(
                "sentences".to_string(),
                json!(["The old sailor had lantern jaws and a quiet voice."]),
            );
        }
    }
    let path = write_json(&t, "form2.json", &form);
    let output = run(&t, &["submit", &path, "--json"], None);
    assert_eq!(output.status.code(), Some(4));
    let value = stdout_json(&output);
    let reasons = serde_json::to_string(value.get("result").unwrap()).unwrap();
    assert!(reasons.contains("needs at least 3 accepted sentences (has 1)"));
}

/// Blocker 3: the context line could be left out, and `fits` was chosen for
/// the student.
#[test]
fn blocker3_context_and_fits_are_required() {
    let t = Temp::new("b3");
    import_mini(&t);

    let path = write_json(&t, "nocontext.json", &submit_case("no context given"));
    let output = run(&t, &["submit", &path, "--json"], None);
    assert_eq!(output.status.code(), Some(4));
    let value = stdout_json(&output);
    let reasons = serde_json::to_string(value.get("result").unwrap()).unwrap();
    assert!(reasons.contains("no context is given"));

    let path = write_json(&t, "nofits.json", &submit_case("context without fits"));
    let output = run(&t, &["submit", &path, "--json"], None);
    assert_eq!(output.status.code(), Some(4));
    let value = stdout_json(&output);
    let reasons = serde_json::to_string(value.get("result").unwrap()).unwrap();
    assert!(reasons.contains("does not name the definition that fits"));
}

/// Blocker 4: the form fields said `derivation_read` / `notes_read`.
#[test]
fn blocker4_the_form_fields_are_derivation_cleared_and_notes_cleared() {
    let t = Temp::new("b4");
    import_mini(&t);
    let output = run(&t, &["template", "lantern", "--json"], None);
    assert_eq!(output.status.code(), Some(0));
    let value = stdout_json(&output);
    let form = value.get("form").unwrap();
    assert_eq!(
        form.get("derivation_cleared").and_then(|v| v.as_bool()),
        Some(false)
    );
    assert_eq!(
        form.get("notes_cleared").and_then(|v| v.as_bool()),
        Some(false)
    );
    assert!(form.get("derivation_read").is_none());
    assert!(form.get("notes_read").is_none());
    if let Some(idioms) = form.get("idioms").and_then(|i| i.as_array()) {
        for idiom in idioms {
            assert!(idiom.get("skip").is_none());
            assert!(idiom.get("skippable").is_none());
        }
    }

    let path = write_json(&t, "form.json", &submit_case("full pass"));
    let output = run(&t, &["submit", &path, "--json"], None);
    assert_eq!(output.status.code(), Some(0));
    let ledger = fs::read_to_string(format!("{}/ledger/tester.jsonl", t.path())).unwrap();
    let line: Value = serde_json::from_str(ledger.lines().next().unwrap()).unwrap();
    assert_eq!(line.get("derivation").and_then(|v| v.as_str()), Some("cleared"));
    assert_eq!(line.get("notes_cleared").and_then(|v| v.as_bool()), Some(true));
    assert!(line.get("notes_read").is_none());
    assert!(line.get("idioms_skipped").is_none());
}

/// Blocker 5: the golden files were the version 1 ones.
#[test]
fn blocker5_the_golden_files_are_version_two() {
    let read = |name: &str| -> Value {
        let text = fs::read_to_string(format!(
            "{}/tests/golden/{}",
            env!("CARGO_MANIFEST_DIR"),
            name
        ))
        .unwrap();
        serde_json::from_str(&text).unwrap()
    };
    assert_eq!(read("form-cases.json").as_array().unwrap().len(), 56);
    assert_eq!(read("sentence-cases.json").as_array().unwrap().len(), 19);
    assert_eq!(read("lookup-cases.json").as_array().unwrap().len(), 14);
    let submit = read("submit-cases.json");
    let submit = submit.as_array().unwrap();
    assert_eq!(submit.len(), 24);
    let cleared = submit
        .iter()
        .filter(|case| {
            case.get("result")
                .and_then(|r| r.get("cleared"))
                .and_then(|c| c.as_bool())
                == Some(true)
        })
        .count();
    assert_eq!(cleared, 6);
    let mini = fs::read_to_string(format!(
        "{}/tests/golden/mini-webster.jsonl",
        env!("CARGO_MANIFEST_DIR")
    ))
    .unwrap();
    assert_eq!(mini.lines().filter(|l| !l.trim().is_empty()).count(), 10);
    let template = read("template-lantern.json");
    assert!(template.get("derivation_cleared").is_some());
    assert!(template.get("notes_cleared").is_some());
    assert!(template.get("derivation_read").is_none());
}

/// Blocker 6: README, docs and the walk prompts still described the three
/// out-tech switches.
#[test]
fn blocker6_no_out_tech_switches_in_the_published_text() {
    let root = env!("CARGO_MANIFEST_DIR");
    for file in ["README.md", "docs/CONFIG.md", "NOTICE"] {
        let text = fs::read_to_string(format!("{root}/{file}")).unwrap();
        for forbidden in ["derived_forms", "skip_labelled", "context_optional", "derivation_read", "notes_read"] {
            assert!(
                !text.contains(forbidden),
                "{file} still names {forbidden}"
            );
        }
    }
    let readme = fs::read_to_string(format!("{root}/README.md")).unwrap();
    assert!(readme.contains("must hold the word itself"));
    let walk = fs::read_to_string(format!("{root}/src/walk.rs")).unwrap();
    assert!(walk.contains("Read where the word came from. Press Enter when it is clear to you:"));
    assert!(walk.contains("Read them. Press Enter when they are clear to you:"));
    assert!(walk.contains("Use the word itself, spelled as above."));
    assert!(walk.contains("as printed"));
}
