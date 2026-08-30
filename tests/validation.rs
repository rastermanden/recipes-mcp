use std::path::Path;
use std::process::Command;

fn bin() -> &'static str {
    env!("CARGO_BIN_EXE_recipes-mcp")
}

fn run(args: &[&str]) -> (String, i32) {
    let out = Command::new(bin()).args(args).output().expect("run binary");
    let mut s = String::from_utf8_lossy(&out.stdout).to_string();
    s.push_str(&String::from_utf8_lossy(&out.stderr));
    (s, out.status.code().unwrap_or(-1))
}

fn fixture_dir(name: &str) -> String {
    format!("tests/fixtures/{}", name)
}

#[test]
fn valid_repo_passes() {
    assert!(Path::new(&fixture_dir("valid")).exists());
    let (out, code) = run(&["validate", "--dir", &fixture_dir("valid")]);
    assert_eq!(code, 0, "expected clean exit, got:\n{}", out);
    assert!(out.contains("no problems"), "{}", out);
}

#[test]
fn unreferenced_ingredient_is_reported() {
    let (out, code) = run(&["validate", "--dir", &fixture_dir("unreferenced")]);
    assert_eq!(code, 1);
    assert!(out.contains("never referenced"), "{}", out);
    assert!(out.contains("0002"), "{}", out);
    // The diagnostic must carry a line number.
    assert!(out.contains(".md:"), "{}", out);
}

#[test]
fn dangling_reference_is_reported() {
    let (out, code) = run(&["validate", "--dir", &fixture_dir("dangling")]);
    assert_eq!(code, 1);
    assert!(out.contains("no such ingredient"), "{}", out);
}

#[test]
fn missing_schema_version_is_rejected() {
    let (out, code) = run(&["validate", "--dir", &fixture_dir("noversion")]);
    assert_eq!(code, 1);
    assert!(
        out.contains("schema_version"),
        "expected a schema_version complaint, got:\n{}",
        out
    );
}

#[test]
fn slug_must_match_filename() {
    let (out, code) = run(&["validate", "--dir", &fixture_dir("badslug")]);
    assert_eq!(code, 1);
    assert!(out.contains("does not match filename"), "{}", out);
}

#[test]
fn bad_unit_is_rejected() {
    let (out, code) = run(&["validate", "--dir", &fixture_dir("badunit")]);
    assert_eq!(code, 1);
    assert!(out.contains("not one of"), "{}", out);
}

#[test]
fn scaling_doubles_amounts_and_renders_inline() {
    let (out, code) = run(&["scale", "simple", "4", "--dir", &fixture_dir("valid")]);
    assert_eq!(code, 0, "{}", out);
    // 200 g flour at 2 servings becomes 400 g at 4.
    assert!(out.contains("400 g mel"), "{}", out);
    // And the reference inside the step text is rendered, not left as {0001}.
    assert!(!out.contains("{0001}"), "{}", out);
    assert!(out.contains("Bland 400 g mel"), "{}", out);
}

#[test]
fn scaling_down_uses_danish_decimal_comma() {
    let (out, code) = run(&["scale", "simple", "1", "--dir", &fixture_dir("valid")]);
    assert_eq!(code, 0, "{}", out);
    assert!(out.contains("100 g mel"), "{}", out);
    // 1 egg at 2 servings becomes 0,5 at 1.
    assert!(out.contains("0,5 æg"), "{}", out);
}

#[test]
fn unknown_slug_fails_cleanly() {
    let (out, code) = run(&["scale", "nope", "4", "--dir", &fixture_dir("valid")]);
    assert_eq!(code, 2);
    assert!(out.contains("no recipe with slug"), "{}", out);
}

#[test]
fn countable_name_warns_without_failing() {
    let (out, code) = run(&["validate", "--dir", &fixture_dir("countable")]);
    // The whole point of a warning: it must not fail the run.
    assert_eq!(code, 0, "expected clean exit, got:\n{}", out);
    assert!(out.contains("warning:"), "{}", out);
    // `0001` is "stegte løg" — an uncountable name with no counting word.
    assert!(out.contains("0001"), "{}", out);
    // `0002` is "nelliker", countable on its own, and must not be flagged.
    assert!(!out.contains("0002"), "{}", out);
    assert!(out.contains("1 warning(s)"), "{}", out);
}
