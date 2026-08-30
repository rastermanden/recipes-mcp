use crate::index;
use crate::site;
use crate::model::RecipeFile;
use crate::parse::{self, INDEX_FILE, load_file, recipe_paths, to_markdown};
use crate::validate::{validate, Diagnostic, Severity};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

pub struct Store {
    /// Directory holding `*.md` recipe files.
    pub dir: PathBuf,
    /// Commit after each successful save.
    pub git: bool,
}

impl Store {
    pub fn new(dir: PathBuf, git: bool) -> Self {
        Store { dir, git }
    }

    pub fn path_for(&self, slug: &str) -> PathBuf {
        self.dir.join(format!("{}.md", slug))
    }

    pub fn list(&self) -> Result<Vec<RecipeFile>, String> {
        let paths = recipe_paths(&self.dir).map_err(|e| {
            format!("cannot read {}: {}", self.dir.display(), e)
        })?;
        let mut out = Vec::new();
        for p in paths {
            match load_file(&p) {
                Ok(f) => out.push(f),
                // A broken file must not take down the whole listing.
                Err(e) => eprintln!("skipping {}", e),
            }
        }
        Ok(out)
    }

    pub fn get(&self, slug: &str) -> Result<RecipeFile, String> {
        let path = self.path_for(slug);
        if !path.exists() {
            return Err(format!("no recipe with slug `{}`", slug));
        }
        load_file(&path).map_err(|e| e.to_string())
    }

    /// Free-text match against title, tags, cuisine and ingredient names.
    pub fn search(&self, query: &str) -> Result<Vec<RecipeFile>, String> {
        let q = query.to_lowercase();
        Ok(self
            .list()?
            .into_iter()
            .filter(|f| {
                let r = &f.recipe;
                r.title.to_lowercase().contains(&q)
                    || r.tags.iter().any(|t| t.to_lowercase().contains(&q))
                    || r.cuisine
                        .as_deref()
                        .map(|c| c.to_lowercase().contains(&q))
                        .unwrap_or(false)
                    || r.ingredients
                        .iter()
                        .any(|i| i.name.to_lowercase().contains(&q))
            })
            .collect())
    }

    /// Validate first, then write. An invalid recipe never reaches disk.
    pub fn save(&self, file: &RecipeFile) -> Result<PathBuf, String> {
        let path = self.path_for(&file.recipe.slug);
        let markdown = to_markdown(file)?;

        // Errors block the write; warnings are advisory and only reported.
        let diags = validate(&file.recipe, &path, &markdown);
        let errors: Vec<&Diagnostic> = diags.iter().filter(|d| d.is_error()).collect();
        if !errors.is_empty() {
            let joined: Vec<String> = errors.iter().map(|d| d.to_string()).collect();
            return Err(format!(
                "refusing to write {} — {} problem(s):\n{}",
                path.display(),
                errors.len(),
                joined.join("\n")
            ));
        }
        for d in diags.iter().filter(|d| !d.is_error()) {
            eprintln!("{}", d);
        }

        fs::create_dir_all(&self.dir).map_err(|e| e.to_string())?;
        let existed = path.exists();
        fs::write(&path, markdown).map_err(|e| e.to_string())?;

        // Regenerate the index from what is now on disk, so it ships in the
        // same commit and can never drift from the recipes.
        let mut staged = vec![path.clone()];
        match self.write_index() {
            Ok(index_path) => staged.push(index_path),
            // The recipe is written; a stale index is worth reporting, not fatal.
            Err(e) => eprintln!("warning: could not refresh {}: {}", INDEX_FILE, e),
        }

        if self.git {
            let verb = if existed { "Update" } else { "Add" };
            let message = format!("{} {}", verb, file.recipe.title);
            if let Err(e) = self.commit(&staged, &message) {
                // The file is written; a failed commit is worth reporting, not fatal.
                eprintln!("warning: {}", e);
            }
        }
        Ok(path)
    }

    pub fn index_path(&self) -> PathBuf {
        self.dir.join(INDEX_FILE)
    }

    /// The index as it should look for the recipes currently on disk.
    pub fn index_content(&self) -> Result<String, String> {
        Ok(index::render(&self.list()?))
    }

    /// Write `INDEX.md`, returning its path.
    pub fn write_index(&self) -> Result<PathBuf, String> {
        let path = self.index_path();
        let content = self.index_content()?;
        fs::create_dir_all(&self.dir).map_err(|e| e.to_string())?;
        fs::write(&path, content).map_err(|e| format!("{}: {}", path.display(), e))?;
        Ok(path)
    }

    /// Build the static site into `out`: an HTML page per recipe, the recipe's
    /// own markdown copied beside it, and `.nojekyll` so Pages serves both
    /// verbatim instead of running Jekyll over the frontmatter. Returns the
    /// number of recipes published.
    pub fn build_site(&self, out: &Path) -> Result<usize, String> {
        let files = self.list()?;
        fs::create_dir_all(out).map_err(|e| format!("{}: {}", out.display(), e))?;

        let write = |name: String, content: &str| -> Result<(), String> {
            let path = out.join(name);
            fs::write(&path, content).map_err(|e| format!("{}: {}", path.display(), e))
        };

        write(".nojekyll".into(), "")?;
        write("index.html".into(), &site::render_index(&files))?;
        // Generated fresh rather than copied, so the site is right even when
        // INDEX.md on disk has drifted.
        write(INDEX_FILE.into(), &self.index_content()?)?;

        for file in &files {
            let slug = &file.recipe.slug;
            write(format!("{}.html", slug), &site::render_recipe(file))?;
            let source = self.path_for(slug);
            let target = out.join(format!("{}.md", slug));
            fs::copy(&source, &target)
                .map_err(|e| format!("{} -> {}: {}", source.display(), target.display(), e))?;
        }
        Ok(files.len())
    }

    /// Compare the index on disk with a freshly generated one, without writing.
    /// `Ok(true)` means it is up to date.
    pub fn index_is_current(&self) -> Result<bool, String> {
        let expected = self.index_content()?;
        match fs::read_to_string(self.index_path()) {
            Ok(actual) => Ok(actual == expected),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(false),
            Err(e) => Err(format!("{}: {}", self.index_path().display(), e)),
        }
    }

    fn commit(&self, paths: &[PathBuf], message: &str) -> Result<(), String> {
        let repo = self.dir.parent().unwrap_or(&self.dir);
        let add = Command::new("git")
            .arg("-C")
            .arg(repo)
            .arg("add")
            .args(paths)
            .output()
            .map_err(|e| format!("git add failed to start: {}", e))?;
        if !add.status.success() {
            return Err(format!(
                "git add failed: {}",
                String::from_utf8_lossy(&add.stderr).trim()
            ));
        }
        let commit = Command::new("git")
            .arg("-C")
            .arg(repo)
            .arg("commit")
            .arg("-m")
            .arg(message)
            .output()
            .map_err(|e| format!("git commit failed to start: {}", e))?;
        if !commit.status.success() {
            return Err(format!(
                "git commit failed: {}",
                String::from_utf8_lossy(&commit.stderr).trim()
            ));
        }
        Ok(())
    }

    /// Validate every file in the directory. Returns (files_checked, diagnostics).
    /// Read and parse failures come back as errors so callers only inspect
    /// `Diagnostic::severity` to decide the exit code.
    pub fn validate_all(&self) -> Result<(usize, Vec<Diagnostic>), String> {
        let paths = recipe_paths(&self.dir).map_err(|e| {
            format!("cannot read {}: {}", self.dir.display(), e)
        })?;
        let mut diags = Vec::new();
        let count = paths.len();
        for p in &paths {
            let raw = match fs::read_to_string(p) {
                Ok(r) => r,
                Err(e) => {
                    diags.push(Diagnostic {
                        file: p.clone(),
                        line: None,
                        message: format!("cannot read: {}", e),
                        severity: Severity::Error,
                    });
                    continue;
                }
            };
            match parse::parse_str(&raw, p) {
                Ok(file) => diags.extend(validate(&file.recipe, p, &raw)),
                Err(e) => diags.push(Diagnostic {
                    file: e.file,
                    line: e.line,
                    message: e.message,
                    severity: Severity::Error,
                }),
            }
        }
        Ok((count, diags))
    }
}
