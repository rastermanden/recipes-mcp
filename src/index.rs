//! `recipes/INDEX.md` — one table row per recipe, generated from the recipes
//! themselves. Nothing else reads it; it exists so the repo has a front page.

use crate::model::{RecipeFile, format_amount, format_duration};

/// Marks the file as generated. `index --check` compares whole contents, so
/// this is for humans, not for the tool.
pub const BANNER: &str =
    "<!-- Genereret af `recipes-mcp index` — rediger ikke i hånden. -->";

/// Total timer time across a recipe's steps. Steps without a timer count zero.
pub fn total_seconds(file: &RecipeFile) -> u64 {
    file.recipe
        .steps
        .iter()
        .filter_map(|s| s.timer_seconds)
        .sum()
}

/// A pipe inside a cell would split the column, so escape it.
fn cell(text: &str) -> String {
    text.replace('|', "\\|")
}

/// Render the whole file. Rows are sorted by slug so the diff only moves when
/// the recipes do.
pub fn render(files: &[RecipeFile]) -> String {
    let mut sorted: Vec<&RecipeFile> = files.iter().collect();
    sorted.sort_by(|a, b| a.recipe.slug.cmp(&b.recipe.slug));

    let mut out = String::new();
    out.push_str(BANNER);
    out.push_str("\n\n# Opskrifter\n\n");
    out.push_str("| slug | titel | portioner | køkken | tags | samlet tid |\n");
    out.push_str("| --- | --- | --- | --- | --- | --- |\n");

    for file in sorted {
        let r = &file.recipe;
        let cuisine = r.cuisine.as_deref().unwrap_or("—");
        let tags = if r.tags.is_empty() {
            "—".to_string()
        } else {
            r.tags.join(", ")
        };
        out.push_str(&format!(
            "| {} | {} | {} | {} | {} | {} |\n",
            cell(&r.slug),
            cell(&r.title),
            format_amount(r.servings),
            cell(cuisine),
            cell(&tags),
            format_duration(total_seconds(file)),
        ));
    }
    out
}
