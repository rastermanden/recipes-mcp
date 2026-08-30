use std::fs;
use std::path::{Path, PathBuf};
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

/// A scratch recipe directory seeded from the `valid` fixture, so the index
/// tests can write without touching the committed fixtures.
struct TempRepo {
    dir: PathBuf,
}

impl TempRepo {
    fn new(name: &str) -> TempRepo {
        let dir = std::env::temp_dir().join(format!("recipes-mcp-{}-{}", name, std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).expect("create temp dir");
        fs::copy("tests/fixtures/valid/simple.md", dir.join("simple.md")).expect("copy fixture");
        TempRepo { dir }
    }

    fn path(&self) -> String {
        self.dir.display().to_string()
    }

    fn index(&self) -> PathBuf {
        self.dir.join("INDEX.md")
    }

    fn out(&self) -> PathBuf {
        self.dir.join("_site")
    }
}

impl Drop for TempRepo {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.dir);
    }
}

#[test]
fn index_is_generated_and_stable() {
    let repo = TempRepo::new("generated");
    let (out, code) = run(&["index", "--dir", &repo.path()]);
    assert_eq!(code, 0, "{}", out);

    let first = fs::read_to_string(repo.index()).expect("INDEX.md written");
    // The banner keeps anyone from editing it by hand.
    assert!(first.starts_with("<!--"), "{}", first);
    assert!(first.contains("rediger ikke i hånden"), "{}", first);
    // One row for the one recipe. Its single step has no timer, so zero.
    assert!(first.contains("| simple | Simpel Dej | 2 |"), "{}", first);
    assert!(first.contains("| 0 min |"), "{}", first);

    // Regenerating must be byte-identical, or every save churns the diff.
    let (out, code) = run(&["index", "--dir", &repo.path()]);
    assert_eq!(code, 0, "{}", out);
    let second = fs::read_to_string(repo.index()).expect("INDEX.md still there");
    assert_eq!(first, second);
}

#[test]
fn index_check_detects_drift() {
    let repo = TempRepo::new("drift");
    let (out, code) = run(&["index", "--dir", &repo.path()]);
    assert_eq!(code, 0, "{}", out);

    let (out, code) = run(&["index", "--dir", &repo.path(), "--check"]);
    assert_eq!(code, 0, "a freshly written index must be current:\n{}", out);

    // Hand-edit it, and --check has to notice without rewriting the file.
    let edited = fs::read_to_string(repo.index()).unwrap() + "| bogus | Falsk | 1 | — | — | 0 min |\n";
    fs::write(repo.index(), &edited).unwrap();
    let (out, code) = run(&["index", "--dir", &repo.path(), "--check"]);
    assert_eq!(code, 1, "{}", out);
    assert!(out.contains("out of date"), "{}", out);
    assert_eq!(fs::read_to_string(repo.index()).unwrap(), edited, "--check must not write");

    // A missing index counts as drift too.
    fs::remove_file(repo.index()).unwrap();
    let (_, code) = run(&["index", "--dir", &repo.path(), "--check"]);
    assert_eq!(code, 1);
}

#[test]
fn index_file_is_not_validated_as_a_recipe() {
    let repo = TempRepo::new("skipped");
    let (out, code) = run(&["index", "--dir", &repo.path()]);
    assert_eq!(code, 0, "{}", out);

    // The failure mode this guards: validate picks up INDEX.md, cannot parse
    // its missing frontmatter, and fails.
    let (out, code) = run(&["validate", "--dir", &repo.path()]);
    assert_eq!(code, 0, "INDEX.md must not be validated as a recipe:\n{}", out);
    assert!(out.contains("1 recipe(s) checked"), "{}", out);
    assert!(!out.contains("INDEX.md"), "{}", out);
}

#[test]
fn site_publishes_pages_beside_the_raw_markdown() {
    let repo = TempRepo::new("site");
    let out = repo.out();
    let (stdout, code) = run(&["site", "--dir", &repo.path(), "--out", &out.display().to_string()]);
    assert_eq!(code, 0, "{}", stdout);

    // .nojekyll is what stops Pages from running Jekyll over the frontmatter.
    assert!(out.join(".nojekyll").exists());
    assert!(out.join("index.html").exists());
    assert!(out.join("simple.html").exists());

    // The generated page must unfold the frontmatter — that is the whole point,
    // since the markdown body alone carries none of the recipe.
    let html = fs::read_to_string(out.join("simple.html")).unwrap();
    assert!(html.contains("Simpel Dej"), "{}", html);
    assert!(html.contains("Ingredienser"), "{}", html);
    assert!(html.contains("200 g mel"), "{}", html);
    assert!(html.contains("Fremgangsmåde"), "{}", html);
    // {NNNN} references are rendered, not leaked.
    assert!(html.contains("Bland 200 g mel"), "{}", html);
    assert!(!html.contains("{0001}"), "{}", html);

    // And the source markdown stays reachable, byte for byte.
    let source = fs::read_to_string(repo.dir.join("simple.md")).unwrap();
    let published = fs::read_to_string(out.join("simple.md")).unwrap();
    assert_eq!(source, published, "published markdown must be the source verbatim");

    // The index links to both renderings.
    let index = fs::read_to_string(out.join("index.html")).unwrap();
    assert!(index.contains("simple.html"), "{}", index);
    assert!(index.contains("simple.md"), "{}", index);
}
