use serde::{Deserialize, Serialize};

pub const SCHEMA_VERSION: u32 = 1;

/// Units accepted in `ingredients[].unit`. Absent means a countable item and the
/// counting noun belongs in `name` ("fed hvidløg", "store løg").
pub const UNITS: &[&str] = &[
    "g", "kg", "ml", "l", "tsp", "tbsp", "cup", "fl_oz", "oz", "lb", "pinch",
];

/// Counting words that make an uncountable ingredient countable.
/// Deliberately small — extend it when a recipe needs a word that is missing.
pub const COUNT_WORDS: &[&str] = &[
    "fed", "stk", "store", "små", "stængel", "håndfuld", "cm", "dåse", "pose", "bundt",
];

/// Ingredient words you cannot put a bare number in front of. A unit-less
/// ingredient built on one of these needs a counting word ahead of it, or
/// scaling reads as "4 koriander". Also deliberately small — most ingredients
/// are countable on their own ("8 nelliker", "3 chili") and belong nowhere near
/// this list.
pub const MASS_WORDS: &[&str] = &[
    "ingefær",
    "hvidløg",
    "løg",
    "koriander",
    "persille",
    "dild",
    "mynte",
    "basilikum",
    "purløg",
    "citrongræs",
];

/// Lower-cased words of `name` with surrounding punctuation stripped, so
/// "løg, tyndt snittet" yields ["løg", "tyndt", "snittet"].
fn words(name: &str) -> Vec<String> {
    name.split_whitespace()
        .map(|w| {
            w.trim_matches(|c: char| !c.is_alphanumeric())
                .to_lowercase()
        })
        .collect()
}

/// True if `name` opens with one of `COUNT_WORDS`.
pub fn starts_with_count_word(name: &str) -> bool {
    words(name)
        .first()
        .is_some_and(|w| COUNT_WORDS.contains(&w.as_str()))
}

/// True when a unit-less `name` rests on an uncountable word without a counting
/// word in front of it: "stegte løg" and "frisk koriander" qualify, while
/// "håndfuld stegte løg" and "store løg" do not. Matching is per whole word, so
/// the compounds "korianderfrø" and "ingefær-hvidløgspasta" are left alone.
pub fn needs_count_word(name: &str) -> bool {
    let rests_on_mass_noun = words(name)
        .iter()
        .any(|w| MASS_WORDS.contains(&w.as_str()));
    rests_on_mass_noun && !starts_with_count_word(name)
}

/// Display-only unit normalisation: a pile of small spoons reads badly once a
/// recipe is scaled up. `tsp` folds into `tbsp` at 3 or more, `tbsp` into `ml`
/// at 4 or more, so "6 tbsp" at 4x servings shows as "360 ml" instead of
/// "24 tbsp". Idempotent, and never applied to what is written to disk.
pub fn normalize_unit(amount: f64, unit: Option<&str>) -> (f64, Option<String>) {
    let mut unit = match unit {
        Some(u) => u.to_string(),
        None => return (amount, None),
    };
    let mut amount = amount;
    if unit == "tsp" && amount >= 3.0 {
        amount /= 3.0; // 3 tsp = 1 tbsp
        unit = "tbsp".to_string();
    }
    if unit == "tbsp" && amount >= 4.0 {
        amount *= 15.0; // 1 tbsp = 15 ml
        unit = "ml".to_string();
    }
    (amount, Some(unit))
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Ingredient {
    pub id: String,
    pub name: String,
    pub amount: f64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub unit: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub note: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Step {
    pub id: String,
    pub title: String,
    pub content: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub timer_seconds: Option<u64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Recipe {
    /// Required. Validation rejects files without it so migrations stay possible.
    pub schema_version: u32,
    pub title: String,
    pub slug: String,
    pub servings: f64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cuisine: Option<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub tags: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub source: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub source_author: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
    pub ingredients: Vec<Ingredient>,
    pub steps: Vec<Step>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub notes: Option<String>,
}

/// A recipe plus the free prose that follows the frontmatter.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RecipeFile {
    #[serde(flatten)]
    pub recipe: Recipe,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub body: String,
}

impl Recipe {
    pub fn ingredient(&self, id: &str) -> Option<&Ingredient> {
        self.ingredients.iter().find(|i| i.id == id)
    }
}

/// Format a quantity for display: Danish decimal comma, no trailing zeros.
pub fn format_amount(amount: f64) -> String {
    let rounded = (amount * 100.0).round() / 100.0;
    if (rounded - rounded.round()).abs() < f64::EPSILON {
        format!("{}", rounded.round() as i64)
    } else {
        let s = format!("{:.2}", rounded);
        let s = s.trim_end_matches('0').trim_end_matches('.').to_string();
        s.replace('.', ",")
    }
}

/// A duration as "3 t", "3 t 15 min" or "45 min". Seconds below a minute are
/// dropped; zero renders as "0 min".
pub fn format_duration(seconds: u64) -> String {
    let hours = seconds / 3600;
    let minutes = (seconds % 3600) / 60;
    match (hours, minutes) {
        (0, m) => format!("{} min", m),
        (h, 0) => format!("{} t", h),
        (h, m) => format!("{} t {} min", h, m),
    }
}

impl Ingredient {
    /// "1,5 kg okseskank i skiver" / "2 store løg" (no unit for countables).
    /// Units are normalised for readability — see `normalize_unit`.
    pub fn render(&self, factor: f64) -> String {
        let (amount, unit) = normalize_unit(self.amount * factor, self.unit.as_deref());
        let amount = format_amount(amount);
        match unit {
            Some(u) => format!("{} {} {}", amount, u, self.name),
            None => format!("{} {}", amount, self.name),
        }
    }
}
