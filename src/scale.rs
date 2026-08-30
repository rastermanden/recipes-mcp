use crate::model::{normalize_unit, Recipe};

/// Every `{NNNN}` reference in `text`, in order, duplicates included.
pub fn references(text: &str) -> Vec<String> {
    let bytes: Vec<char> = text.chars().collect();
    let mut out = Vec::new();
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == '{' {
            let mut j = i + 1;
            let mut id = String::new();
            while j < bytes.len() && bytes[j] != '}' {
                id.push(bytes[j]);
                j += 1;
            }
            if j < bytes.len() && !id.is_empty() && id.chars().all(|c| c.is_ascii_digit()) {
                out.push(id);
                i = j + 1;
                continue;
            }
        }
        i += 1;
    }
    out
}

/// Replace `{NNNN}` with the ingredient rendered at `factor`. Unknown ids are
/// left untouched so validation, not rendering, is what reports them.
pub fn render(text: &str, recipe: &Recipe, factor: f64) -> String {
    let chars: Vec<char> = text.chars().collect();
    let mut out = String::new();
    let mut i = 0;
    while i < chars.len() {
        if chars[i] == '{' {
            let mut j = i + 1;
            let mut id = String::new();
            while j < chars.len() && chars[j] != '}' {
                id.push(chars[j]);
                j += 1;
            }
            if j < chars.len() && !id.is_empty() && id.chars().all(|c| c.is_ascii_digit()) {
                match recipe.ingredient(&id) {
                    Some(ing) => out.push_str(&ing.render(factor)),
                    None => {
                        out.push('{');
                        out.push_str(&id);
                        out.push('}');
                    }
                }
                i = j + 1;
                continue;
            }
        }
        out.push(chars[i]);
        i += 1;
    }
    out
}

/// A copy of the recipe with amounts multiplied for `target` servings and every
/// step's content rendered with the scaled quantities inline.
pub fn scale(recipe: &Recipe, target: f64) -> Result<Recipe, String> {
    if !(target > 0.0) {
        return Err(format!("target servings must be greater than 0, got {}", target));
    }
    if !(recipe.servings > 0.0) {
        return Err("recipe has invalid servings".into());
    }
    let factor = target / recipe.servings;

    let mut scaled = recipe.clone();
    scaled.servings = target;
    // Display artefact only — this Recipe is rendered, never written back, so the
    // normalised units here stay out of the files on disk.
    for ing in &mut scaled.ingredients {
        let (amount, unit) = normalize_unit(ing.amount * factor, ing.unit.as_deref());
        ing.amount = amount;
        ing.unit = unit;
    }
    // Render against the *original* so amounts are computed once, not twice.
    for (i, step) in recipe.steps.iter().enumerate() {
        scaled.steps[i].content = render(&step.content, recipe, factor);
    }
    Ok(scaled)
}
