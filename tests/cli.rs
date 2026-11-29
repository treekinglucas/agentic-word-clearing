//! Command tests: each makes its own temporary folder, runs the built binary
//! with AWC_DATA_DIR set to it, and asserts on the exit code and JSON.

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
        dir.push(format!("awc-test-{}-{}-{}", std::process::id(), n, tag));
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

fn stdout_json(output: &Output) -> Value {
    serde_json::from_slice(&output.stdout).unwrap_or_else(|e| {
        panic!(
            "stdout is not one JSON object: {e}\n{}",
            String::from_utf8_lossy(&output.stdout)
        )
    })
}

fn stderr_text(output: &Output) -> String {
    String::from_utf8_lossy(&output.stderr).to_string()
}

fn fixture(name: &str) -> String {
    format!("{}/tests/fixtures/{}", env!("CARGO_MANIFEST_DIR"), name)
}

fn import_mini(t: &Temp) -> String {
    let out = format!("{}/dict/mini.jsonl", t.path());
    let output = run(
        t,
        &[
            "import-webster",
            &fixture("mini-webster.txt"),
            "--out",
            &out,
        ],
        None,
    );
    assert!(output.status.success(), "import failed: {}", stderr_text(&output));
    out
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
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).unwrap();
    }
    fs::write(&path, serde_json::to_string(value).unwrap()).unwrap();
    path.display().to_string()
}

const WICK_CONTEXT: &str = "She turned the wick down and the flame grew small.";
const WICK_SENTENCES: &str = "The wick burned low before the meeting ended.\nWick good.\nHe cut a new wick for the oil stove yesterday.\nA wet wick will not catch fire easily.\n\ny\n\n";

#[test]
fn t01_no_arguments_prints_usage() {
    let t = Temp::new("t01");
    let output = run(&t, &[], None);
    assert_eq!(output.status.code(), Some(2));
    assert!(stderr_text(&output).contains("awc lookup WORD"));
}

#[test]
fn t02_unknown_command_is_e03() {
    let t = Temp::new("t02");
    let output = run(&t, &["nonsense", "--json"], None);
    assert_eq!(output.status.code(), Some(2));
    let value = stdout_json(&output);
    assert_eq!(value.get("error").and_then(|e| e.as_str()), Some("E03"));
    assert!(value.get("command").unwrap().is_null());
}

#[test]
fn t03_lookup_with_no_dictionary_is_e10() {
    let t = Temp::new("t03");
    let output = run(&t, &["lookup", "lantern", "--json"], None);
    assert_eq!(output.status.code(), Some(3));
    assert_eq!(
        stdout_json(&output).get("error").and_then(|e| e.as_str()),
        Some("E10")
    );
}

#[test]
fn t04_import_json() {
    let t = Temp::new("t04");
    let out = format!("{}/dict/mini.jsonl", t.path());
    let output = run(
        &t,
        &["import-webster", &fixture("mini-webster.txt"), "--out", &out, "--json"],
        None,
    );
    assert_eq!(output.status.code(), Some(0));
    let value = stdout_json(&output);
    assert_eq!(value.get("entries").and_then(|e| e.as_u64()), Some(10));
    assert!(PathBuf::from(&out).exists());
    let first = fs::read_to_string(&out).unwrap();
    assert!(first.starts_with("{\"key\":\"lantern\""));
}

#[test]
fn t05_small_dictionary_without_out_is_e34() {
    let t = Temp::new("t05");
    let output = run(
        &t,
        &["import-webster", &fixture("mini-webster.txt"), "--json"],
        None,
    );
    assert_eq!(output.status.code(), Some(5));
    assert_eq!(
        stdout_json(&output).get("error").and_then(|e| e.as_str()),
        Some("E34")
    );
}

#[test]
fn t06_missing_file_is_e30() {
    let t = Temp::new("t06");
    let output = run(&t, &["import-webster", "/no/such/file", "--json"], None);
    assert_eq!(output.status.code(), Some(5));
    assert_eq!(
        stdout_json(&output).get("error").and_then(|e| e.as_str()),
        Some("E30")
    );
}

#[test]
fn t07_plural_is_a_base_form() {
    let t = Temp::new("t07");
    import_mini(&t);
    let output = run(&t, &["lookup", "Lanterns", "--json"], None);
    assert_eq!(output.status.code(), Some(0));
    let value = stdout_json(&output);
    assert_eq!(
        value.get("matched_as").and_then(|m| m.as_str()),
        Some("base form: lantern")
    );
    let entries = value.get("entries").and_then(|e| e.as_array()).unwrap();
    assert_eq!(entries.len(), 1);
    assert_eq!(
        entries
            .first()
            .and_then(|e| e.get("senses"))
            .and_then(|s| s.as_array())
            .map(|a| a.len()),
        Some(3)
    );
    assert_eq!(
        entries
            .first()
            .and_then(|e| e.get("idioms"))
            .and_then(|s| s.as_array())
            .map(|a| a.len()),
        Some(4)
    );
}

#[test]
fn t08_no_entry_is_empty_and_ok() {
    let t = Temp::new("t08");
    import_mini(&t);
    let output = run(&t, &["lookup", "zzyzx", "--json"], None);
    assert_eq!(output.status.code(), Some(0));
    let value = stdout_json(&output);
    assert_eq!(
        value.get("entries").and_then(|e| e.as_array()).map(|a| a.len()),
        Some(0)
    );
}

#[test]
fn t09_lookup_human() {
    let t = Temp::new("t09");
    import_mini(&t);
    let output = run(&t, &["lookup", "lantern"], None);
    assert_eq!(output.status.code(), Some(0));
    let text = String::from_utf8_lossy(&output.stdout).to_string();
    assert!(text.contains("skip unless used this way: [Obs.]"));
    assert!(text.contains("derivation: F. lanterne"));
}

#[test]
fn t10_template_then_submit_unchanged() {
    let t = Temp::new("t10");
    import_mini(&t);
    let template = run(&t, &["template", "lantern", "--json"], None);
    assert_eq!(template.status.code(), Some(0));
    let value = stdout_json(&template);
    let form = value.get("form").unwrap();
    let output = run(&t, &["submit", "-", "--json"], Some(&serde_json::to_string(form).unwrap()));
    assert_eq!(output.status.code(), Some(4));
    let value = stdout_json(&output);
    assert_eq!(value.get("cleared").and_then(|c| c.as_bool()), Some(false));
    assert_eq!(
        value.get("recorded").and_then(|r| r.as_array()).map(|a| a.len()),
        Some(0)
    );
}

#[test]
fn t11_full_pass_is_recorded() {
    let t = Temp::new("t11");
    import_mini(&t);
    let path = write_json(&t, "form.json", &submit_case("full pass"));
    let output = run(&t, &["submit", &path, "--json"], None);
    assert_eq!(output.status.code(), Some(0));
    let value = stdout_json(&output);
    assert_eq!(
        value.get("recorded").and_then(|r| r.as_array()),
        Some(&vec![json!("lantern")])
    );
    let ledger = fs::read_to_string(format!("{}/ledger/tester.jsonl", t.path())).unwrap();
    assert_eq!(ledger.lines().count(), 1);
    let line: Value = serde_json::from_str(ledger.lines().next().unwrap()).unwrap();
    assert_eq!(line.get("seq").and_then(|s| s.as_u64()), Some(1));
    assert_eq!(line.get("word").and_then(|s| s.as_str()), Some("lantern"));
}

#[test]
fn t12_second_submit_adds_a_line() {
    let t = Temp::new("t12");
    import_mini(&t);
    let path = write_json(&t, "form.json", &submit_case("full pass"));
    assert_eq!(run(&t, &["submit", &path, "--json"], None).status.code(), Some(0));
    assert_eq!(run(&t, &["submit", &path, "--json"], None).status.code(), Some(0));
    let ledger = fs::read_to_string(format!("{}/ledger/tester.jsonl", t.path())).unwrap();
    assert_eq!(ledger.lines().count(), 2);
    let output = run(&t, &["ledger", "--json", "--user", "tester"], None);
    let value = stdout_json(&output);
    assert_eq!(value.get("count").and_then(|c| c.as_u64()), Some(1));
    let words = value.get("words").and_then(|w| w.as_array()).unwrap();
    assert_eq!(
        words.first().and_then(|w| w.get("times")).and_then(|t| t.as_u64()),
        Some(2)
    );
}

#[test]
fn t13_child_clears_before_parent() {
    let t = Temp::new("t13");
    import_mini(&t);
    let path = write_json(&t, "form.json", &submit_case("inside word cleared by child"));
    let output = run(&t, &["submit", &path, "--json"], None);
    assert_eq!(output.status.code(), Some(0));
    assert_eq!(
        stdout_json(&output).get("recorded").and_then(|r| r.as_array()),
        Some(&vec![json!("wick"), json!("lantern")])
    );
}

#[test]
fn t14_child_fails_so_parent_fails() {
    let t = Temp::new("t14");
    import_mini(&t);
    let path = write_json(&t, "form.json", &submit_case("child fails so parent fails"));
    let output = run(&t, &["submit", &path, "--json"], None);
    assert_eq!(output.status.code(), Some(4));
    assert_eq!(
        stdout_json(&output).get("recorded").and_then(|r| r.as_array()),
        Some(&vec![])
    );
    assert!(!PathBuf::from(format!("{}/ledger/tester.jsonl", t.path())).exists());
}

#[test]
fn t15_submit_a_list_is_e32() {
    let t = Temp::new("t15");
    let path = write_json(&t, "form.json", &json!([1, 2]));
    let output = run(&t, &["submit", &path, "--json"], None);
    assert_eq!(output.status.code(), Some(5));
    assert_eq!(
        stdout_json(&output).get("error").and_then(|e| e.as_str()),
        Some("E32")
    );
}

#[test]
fn t16_bad_json_is_e31() {
    let t = Temp::new("t16");
    let path = t.dir.join("form.json");
    fs::write(&path, "{\"awc\":1,").unwrap();
    let output = run(&t, &["submit", &path.display().to_string(), "--json"], None);
    assert_eq!(output.status.code(), Some(5));
    assert_eq!(
        stdout_json(&output).get("error").and_then(|e| e.as_str()),
        Some("E31")
    );
}

#[test]
fn t17_deep_brackets_are_e31_not_a_panic() {
    let t = Temp::new("t17");
    let path = t.dir.join("deep.json");
    fs::write(&path, "[".repeat(200_000)).unwrap();
    let output = run(&t, &["submit", &path.display().to_string(), "--json"], None);
    assert_eq!(output.status.code(), Some(5));
    assert_eq!(
        stdout_json(&output).get("error").and_then(|e| e.as_str()),
        Some("E31")
    );
    assert!(!stderr_text(&output).contains("panicked"));
}

#[test]
fn t18_form_version_2_is_e37() {
    let t = Temp::new("t18");
    let path = write_json(&t, "form.json", &json!({"awc": 2, "word": "wick"}));
    let output = run(&t, &["submit", &path, "--json"], None);
    assert_eq!(output.status.code(), Some(5));
    assert_eq!(
        stdout_json(&output).get("error").and_then(|e| e.as_str()),
        Some("E37")
    );
}

#[test]
fn t19_check_thin_sentence_rejects() {
    let t = Temp::new("t19");
    let path = write_json(
        &t,
        "check.json",
        &json!({"word": "lantern", "sense_text": "", "sentences": ["I like the lantern."]}),
    );
    let output = run(&t, &["check", &path, "--json"], None);
    assert_eq!(output.status.code(), Some(0));
    let value = stdout_json(&output);
    let first = value.get("results").and_then(|r| r.as_array()).and_then(|a| a.first()).unwrap();
    assert_eq!(first.get("verdict").and_then(|v| v.as_str()), Some("REJECT"));
    let text = serde_json::to_string(first).unwrap();
    assert!(text.contains("says almost nothing"));
}

#[test]
fn t20_bad_user_is_e22() {
    let t = Temp::new("t20");
    let output = run(&t, &["--user", "bad name!", "ledger", "--json"], None);
    assert_eq!(output.status.code(), Some(2));
    assert_eq!(
        stdout_json(&output).get("error").and_then(|e| e.as_str()),
        Some("E22")
    );
}

#[test]
fn t21_min_sentences_below_three_is_e21() {
    let t = Temp::new("t21");
    let output = run(&t, &["--min-sentences", "2", "ledger", "--json"], None);
    assert_eq!(output.status.code(), Some(2));
    assert_eq!(
        stdout_json(&output).get("error").and_then(|e| e.as_str()),
        Some("E21")
    );
}

#[test]
fn t22_find_lists_what_is_not_cleared() {
    let t = Temp::new("t22");
    import_mini(&t);
    let form = write_json(&t, "form.json", &submit_case("inside word cleared by child"));
    assert_eq!(run(&t, &["submit", &form, "--json"], None).status.code(), Some(0));
    let text = t.dir.join("text.txt");
    fs::write(&text, "The wick of the lantern.").unwrap();
    let output = run(&t, &["find", &text.display().to_string(), "--json", "--user", "tester"], None);
    assert_eq!(output.status.code(), Some(0));
    let value = stdout_json(&output);
    assert_eq!(
        value.get("not_cleared").and_then(|n| n.as_array()),
        Some(&vec![json!("the"), json!("of")])
    );
    assert_eq!(value.get("words_in_text").and_then(|w| w.as_u64()), Some(4));
}

#[test]
fn t23_clear_with_json_is_e02() {
    let t = Temp::new("t23");
    import_mini(&t);
    let output = run(&t, &["clear", "lantern", "--json"], None);
    assert_eq!(output.status.code(), Some(2));
    assert_eq!(
        stdout_json(&output).get("error").and_then(|e| e.as_str()),
        Some("E02")
    );
}

#[test]
fn t24_clear_wick_by_the_steps() {
    let t = Temp::new("t24");
    import_mini(&t);
    let input = format!("{WICK_CONTEXT}\n1.1\n\n{WICK_SENTENCES}");
    let output = run(&t, &["clear", "wick"], Some(&input));
    assert_eq!(output.status.code(), Some(0));
    let text = String::from_utf8_lossy(&output.stdout).to_string();
    assert!(text.contains("not accepted: is too short"), "{text}");
    assert!(text.contains("CLEARED: wick"), "{text}");
    let ledger = fs::read_to_string(format!("{}/ledger/default.jsonl", t.path())).unwrap();
    assert_eq!(ledger.lines().count(), 1);
}

#[test]
fn t25_clear_resumes_from_saved_progress() {
    let t = Temp::new("t25");
    import_mini(&t);
    let first = run(&t, &["clear", "wick"], Some("The lamp went out because its wick was wet.\n1.1\n\n"));
    assert_eq!(first.status.code(), Some(4));
    assert!(String::from_utf8_lossy(&first.stdout).contains("your progress is saved"));
    let state_path = format!("{}/state/default/mini-wick.json", t.path());
    let state: Value = serde_json::from_str(&fs::read_to_string(&state_path).unwrap()).unwrap();
    assert_eq!(
        state.get("done").unwrap(),
        &json!(["context", "fits", "inside:1.1"])
    );
    let second = run(&t, &["clear", "wick"], Some(WICK_SENTENCES));
    assert_eq!(second.status.code(), Some(0));
    let text = String::from_utf8_lossy(&second.stdout).to_string();
    assert!(text.contains("going on with"));
    assert!(text.contains("CLEARED: wick"));
    assert!(!PathBuf::from(&state_path).exists());
}

#[test]
fn t25b_blank_context_is_refused() {
    let t = Temp::new("t25b");
    import_mini(&t);
    let output = run(&t, &["clear", "wick"], Some("\n"));
    assert_eq!(output.status.code(), Some(4));
    let text = String::from_utf8_lossy(&output.stdout).to_string();
    assert!(text.contains("The steps start from where the word was met"), "{text}");
    assert!(!PathBuf::from(format!("{}/ledger/default.jsonl", t.path())).exists());
}

#[test]
fn t25c_clear_like_with_like() {
    let t = Temp::new("t25c");
    import_mini(&t);
    let input = "1.1\n\nIt is likely to rain before the hike ends.\nI like the smell of rain on dry ground.\nMy sisters like long walks after supper.\nMost cats like a warm windowsill in winter.\n\ny\n\n";
    let output = run(
        &t,
        &["clear", "like", "--context", "Do the children like the new teacher?"],
        Some(input),
    );
    assert_eq!(output.status.code(), Some(0));
    let text = String::from_utf8_lossy(&output.stdout).to_string();
    assert_eq!(
        text.matches("not accepted: does not use the word \"LIKE\" itself").count(),
        1,
        "{text}"
    );
    assert!(text.contains("CLEARED: like"), "{text}");
}

#[test]
fn t26_bad_state_is_set_aside() {
    let t = Temp::new("t26");
    import_mini(&t);
    let state_dir = t.dir.join("state").join("default");
    fs::create_dir_all(&state_dir).unwrap();
    fs::write(state_dir.join("mini-wick.json"), "not json").unwrap();
    let input = format!("{WICK_CONTEXT}\n1.1\n\n{WICK_SENTENCES}");
    let output = run(&t, &["clear", "wick"], Some(&input));
    assert!(String::from_utf8_lossy(&output.stdout).contains("set aside"));
    assert!(state_dir.join("mini-wick.json.bad").exists());
}

#[test]
fn t27_bad_ledger_lines_are_counted() {
    let t = Temp::new("t27");
    let ledger_dir = t.dir.join("ledger");
    fs::create_dir_all(&ledger_dir).unwrap();
    fs::write(
        ledger_dir.join("default.jsonl"),
        "{\"awc\":1,\"key\":\"lantern\",\"word\":\"lantern\",\"at\":\"2026-11-28T17:05:09Z\"}\ngarbage\n",
    )
    .unwrap();
    let output = run(&t, &["ledger", "--json"], None);
    assert_eq!(output.status.code(), Some(0));
    assert_eq!(
        stdout_json(&output).get("count").and_then(|c| c.as_u64()),
        Some(1)
    );
    assert!(stderr_text(&output).contains("1 line(s)"));
}

#[test]
fn t28_missing_named_dictionary_is_e11() {
    let t = Temp::new("t28");
    let output = run(
        &t,
        &["lookup", "lantern", "--dict", "/no/such.jsonl", "--json"],
        None,
    );
    assert_eq!(output.status.code(), Some(5));
    assert_eq!(
        stdout_json(&output).get("error").and_then(|e| e.as_str()),
        Some("E11")
    );
}

#[test]
fn t29_version_json() {
    let t = Temp::new("t29");
    let output = run(&t, &["version", "--json"], None);
    assert_eq!(output.status.code(), Some(0));
    assert_eq!(
        stdout_json(&output).get("version").and_then(|v| v.as_str()),
        Some(env!("CARGO_PKG_VERSION"))
    );
}
