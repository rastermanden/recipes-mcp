use crate::model::{Recipe, RecipeFile};
use std::fs;
use std::path::{Path, PathBuf};

#[derive(Debug)]
pub struct ParseError {
    pub file: PathBuf,
    pub line: Option<usize>,
    pub message: String,
}

impl std::fmt::Display for ParseError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self.line {
            Some(l) => write!(f, "{}:{}: {}", self.file.display(), l, self.message),
            None => write!(f, "{}: {}", self.file.display(), self.message),
        }
    }
}

/// Split `---\n<yaml>\n---\n<body>`. Returns (yaml, body, yaml_start_line).
pub fn split_frontmatter(raw: &str) -> Option<(String, String, usize)> {
    let rest = raw.strip_prefix("---\n").or_else(|| raw.strip_prefix("---\r\n"))?;
    let mut yaml = String::new();
    let mut body = String::new();
    let mut in_yaml = true;
    for line in rest.lines() {
        if in_yaml && line.trim_end() == "---" {
            in_yaml = false;
            continue;
        }
        if in_yaml {
            yaml.push_str(line);
            yaml.push('\n');
        } else {
            body.push_str(line);
            body.push('\n');
        }
    }
    if in_yaml {
        return None; // never closed
    }
    Some((yaml, body.trim().to_string(), 2))
}

/// Best-effort line number for a needle inside the file, for error messages.
pub fn find_line(raw: &str, needle: &str) -> Option<usize> {
    raw.lines()
        .position(|l| l.contains(needle))
        .map(|i| i + 1)
}

pub fn parse_str(raw: &str, path: &Path) -> Result<RecipeFile, ParseError> {
    let (yaml, body, yaml_start) = split_frontmatter(raw).ok_or_else(|| ParseError {
        file: path.to_path_buf(),
        line: Some(1),
        message: "missing or unterminated YAML frontmatter (expected a leading `---` \
                  line and a closing `---` line)"
            .into(),
    })?;

    let recipe: Recipe = serde_yaml::from_str(&yaml).map_err(|e| {
        let line = e.location().map(|loc| loc.line() + yaml_start - 1);
        ParseError {
            file: path.to_path_buf(),
            line,
            message: format!("frontmatter does not match the schema: {}", e),
        }
    })?;

    Ok(RecipeFile { recipe, body })
}

pub fn load_file(path: &Path) -> Result<RecipeFile, ParseError> {
    let raw = fs::read_to_string(path).map_err(|e| ParseError {
        file: path.to_path_buf(),
        line: None,
        message: format!("cannot read file: {}", e),
    })?;
    parse_str(&raw, path)
}

/// The generated index. It lives among the recipes but is not one, so every
/// walk over the directory has to skip it.
pub const INDEX_FILE: &str = "INDEX.md";

/// Every `*.md` directly inside `dir`, sorted by filename, minus the generated
/// index. Excluding it by name rather than by "has no frontmatter" is
/// deliberate: a recipe whose frontmatter breaks must still fail validation
/// loudly instead of quietly dropping out of the listing.
pub fn recipe_paths(dir: &Path) -> std::io::Result<Vec<PathBuf>> {
    let mut out = Vec::new();
    for entry in fs::read_dir(dir)? {
        let path = entry?.path();
        if path.extension().and_then(|e| e.to_str()) != Some("md") {
            continue;
        }
        if path.file_name().and_then(|n| n.to_str()) == Some(INDEX_FILE) {
            continue;
        }
        out.push(path);
    }
    out.sort();
    Ok(out)
}


/// Serialise back to `---\n<yaml>---\n\n<body>\n`.
pub fn to_markdown(file: &RecipeFile) -> Result<String, String> {
    let yaml = serde_yaml::to_string(&file.recipe).map_err(|e| e.to_string())?;
    let mut out = String::from("---\n");
    out.push_str(&yaml);
    if !yaml.ends_with('\n') {
        out.push('\n');
    }
    out.push_str("---\n");
    if !file.body.trim().is_empty() {
        out.push('\n');
        out.push_str(file.body.trim());
        out.push('\n');
    }
    Ok(out)
}
