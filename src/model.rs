use serde::{Deserialize, Serialize};

pub const SCHEMA_VERSION: u32 = 1;

/// Units accepted in `ingredients[].unit`. Absent means a countable item and the
/// counting noun belongs in `name` ("fed hvidløg", "store løg").
pub const UNITS: &[&str] = &[
    "g", "kg", "ml", "l", "tsp", "tbsp", "cup", "fl_oz", "oz", "lb", "pinch",
];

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

impl Ingredient {
    /// "1,5 kg okseskank i skiver" / "2 store løg" (no unit for countables).
    pub fn render(&self, factor: f64) -> String {
        let amount = format_amount(self.amount * factor);
        match &self.unit {
            Some(u) => format!("{} {} {}", amount, u, self.name),
            None => format!("{} {}", amount, self.name),
        }
    }
}
