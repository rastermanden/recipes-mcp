use crate::model::{needs_count_word, Recipe, COUNT_WORDS, SCHEMA_VERSION, UNITS};
use crate::parse::find_line;
use crate::scale::references;
use std::collections::HashSet;
use std::path::{Path, PathBuf};

/// Errors fail the run (exit 1); warnings are advisory and do not.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Severity {
    Error,
    Warning,
}

#[derive(Debug, Clone)]
pub struct Diagnostic {
    pub file: PathBuf,
    pub line: Option<usize>,
    pub message: String,
    pub severity: Severity,
}

impl Diagnostic {
    pub fn is_error(&self) -> bool {
        self.severity == Severity::Error
    }
}

impl std::fmt::Display for Diagnostic {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let tag = match self.severity {
            Severity::Error => "",
            Severity::Warning => "warning: ",
        };
        match self.line {
            Some(l) => write!(f, "{}:{}: {}{}", self.file.display(), l, tag, self.message),
            None => write!(f, "{}: {}{}", self.file.display(), tag, self.message),
        }
    }
}

/// Count errors and warnings in one pass.
pub fn tally(diags: &[Diagnostic]) -> (usize, usize) {
    let errors = diags.iter().filter(|d| d.is_error()).count();
    (errors, diags.len() - errors)
}

/// All structural rules. `raw` is only used to locate line numbers.
pub fn validate(recipe: &Recipe, path: &Path, raw: &str) -> Vec<Diagnostic> {
    let mut out = Vec::new();
    let at = |needle: &str| find_line(raw, needle);
    let mut push = |severity: Severity, line: Option<usize>, message: String| {
        out.push(Diagnostic {
            file: path.to_path_buf(),
            line,
            message,
            severity,
        })
    };

    if recipe.schema_version != SCHEMA_VERSION {
        push(Severity::Error, 
            at("schema_version"),
            format!(
                "schema_version is {}, expected {}",
                recipe.schema_version, SCHEMA_VERSION
            ),
        );
    }

    let stem = path
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or_default();
    if recipe.slug != stem {
        push(Severity::Error, 
            at("slug:"),
            format!("slug `{}` does not match filename `{}`", recipe.slug, stem),
        );
    }

    if recipe.title.trim().is_empty() {
        push(Severity::Error, at("title:"), "title is empty".into());
    }
    if !(recipe.servings > 0.0) {
        push(Severity::Error, 
            at("servings:"),
            format!("servings must be greater than 0, got {}", recipe.servings),
        );
    }
    if recipe.ingredients.is_empty() {
        push(Severity::Error, at("ingredients:"), "no ingredients".into());
    }
    if recipe.steps.is_empty() {
        push(Severity::Error, at("steps:"), "no steps".into());
    }

    // Ingredients: id shape, uniqueness, amount, unit enum.
    let mut seen_ing: HashSet<&str> = HashSet::new();
    for ing in &recipe.ingredients {
        let anchor = format!("id: \"{}\"", ing.id);
        let line = at(&anchor).or_else(|| at(&ing.name));

        if ing.id.len() != 4 || !ing.id.chars().all(|c| c.is_ascii_digit()) {
            push(Severity::Error, 
                line,
                format!("ingredient id `{}` must be four digits", ing.id),
            );
        }
        if !seen_ing.insert(&ing.id) {
            push(Severity::Error, line, format!("duplicate ingredient id `{}`", ing.id));
        }
        if !(ing.amount > 0.0) {
            push(Severity::Error, 
                line,
                format!(
                    "ingredient `{}` has amount {}, must be greater than 0",
                    ing.id, ing.amount
                ),
            );
        }
        if let Some(u) = &ing.unit {
            if !UNITS.contains(&u.as_str()) {
                push(Severity::Error, 
                    line,
                    format!(
                        "ingredient `{}` has unit `{}`, not one of: {}",
                        ing.id,
                        u,
                        UNITS.join(" ")
                    ),
                );
            }
        }
    }

    // Steps: id uniqueness, title, references resolve.
    let mut seen_step: HashSet<&str> = HashSet::new();
    let mut referenced: HashSet<String> = HashSet::new();
    for step in &recipe.steps {
        let anchor = format!("id: {}", step.id);
        let line = at(&anchor).or_else(|| at(&step.title));

        if !seen_step.insert(&step.id) {
            push(Severity::Error, line, format!("duplicate step id `{}`", step.id));
        }
        if step.title.trim().is_empty() {
            push(Severity::Error, line, format!("step `{}` has an empty title", step.id));
        }
        if step.content.trim().is_empty() {
            push(Severity::Error, line, format!("step `{}` has empty content", step.id));
        }
        for r in references(&step.content) {
            if recipe.ingredient(&r).is_none() {
                push(Severity::Error, 
                    line,
                    format!(
                        "step `{}` references {{{}}} but no such ingredient exists",
                        step.id, r
                    ),
                );
            }
            referenced.insert(r);
        }
    }

    // The rule worth having: an ingredient nobody uses.
    for ing in &recipe.ingredients {
        if !referenced.contains(&ing.id) {
            let anchor = format!("id: \"{}\"", ing.id);
            push(Severity::Error, 
                at(&anchor).or_else(|| at(&ing.name)),
                format!(
                    "ingredient `{}` ({}) is never referenced from a step — the cook \
                     will not know when it goes in",
                    ing.id, ing.name
                ),
            );
        }
    }

    // Advisory: a unit-less ingredient is counted, so a name that rests on an
    // uncountable word has to carry a counting word. Otherwise scaling renders
    // "2 ingefær". Names that are countable on their own ("8 nelliker") are
    // fine and deliberately not flagged.
    for ing in &recipe.ingredients {
        if ing.unit.is_none() && needs_count_word(&ing.name) {
            let anchor = format!("id: \"{}\"", ing.id);
            push(
                Severity::Warning,
                at(&anchor).or_else(|| at(&ing.name)),
                format!(
                    "ingredient `{}` ({}) has no unit and names something uncountable \
                     — put a counting word in front ({}) or give it a unit, or scaling \
                     will read as `{}`",
                    ing.id,
                    ing.name,
                    COUNT_WORDS.join(", "),
                    ing.render(2.0)
                ),
            );
        }
    }

    out
}
