//! Static site for GitHub Pages.
//!
//! Two things live side by side in the output: a generated HTML page per
//! recipe, and the recipe's own `.md` file copied verbatim. The frontmatter is
//! where the substance is, so publishing the markdown alone would show only the
//! trailing prose — the HTML page is what unfolds it. `.nojekyll` keeps Pages
//! from processing anything, which is also what keeps the raw `.md` files
//! reachable instead of being converted.

use crate::index::total_seconds;
use crate::model::{RecipeFile, format_amount, format_duration};
use crate::scale::render as render_references;
use pulldown_cmark::{Options, Parser, html};

fn escape(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

/// Free prose — descriptions, notes, the body after the frontmatter.
fn prose(markdown: &str) -> String {
    let mut options = Options::empty();
    options.insert(Options::ENABLE_TABLES);
    options.insert(Options::ENABLE_STRIKETHROUGH);
    let mut out = String::new();
    html::push_html(&mut out, Parser::new_ext(markdown, options));
    out
}

const STYLE: &str = "\
:root { color-scheme: light dark; --fg: #1a1a1a; --dim: #666; --line: #ddd; --bg: #fff; --accent: #7a3b1d; }
@media (prefers-color-scheme: dark) {
  :root { --fg: #e8e6e3; --dim: #9a9a9a; --line: #333; --bg: #16161a; --accent: #e0a071; }
}
* { box-sizing: border-box; }
body { max-width: 46rem; margin: 0 auto; padding: 2rem 1.25rem 5rem; background: var(--bg); color: var(--fg);
  font: 16px/1.65 -apple-system, BlinkMacSystemFont, 'Segoe UI', Roboto, Helvetica, Arial, sans-serif; }
h1 { font-size: 1.9rem; line-height: 1.2; margin: 0 0 .4rem; }
h2 { font-size: 1.15rem; margin: 2.2rem 0 .7rem; padding-bottom: .3rem; border-bottom: 1px solid var(--line); }
a { color: var(--accent); }
.meta { color: var(--dim); font-size: .92rem; margin: 0 0 1.4rem; }
.tags { margin: 0 0 1.6rem; }
.tag { display: inline-block; font-size: .78rem; color: var(--dim); border: 1px solid var(--line);
  border-radius: 999px; padding: .1rem .6rem; margin: 0 .3rem .3rem 0; }
ul.ingredients { list-style: none; padding: 0; margin: 0; }
ul.ingredients li { padding: .35rem 0; border-bottom: 1px solid var(--line); }
ul.ingredients .note { color: var(--dim); font-size: .88rem; }
ol.steps { padding-left: 1.3rem; }
ol.steps li { margin-bottom: 1.4rem; }
ol.steps .title { font-weight: 600; }
ol.steps .timer { color: var(--dim); font-weight: 400; font-size: .88rem; }
table { border-collapse: collapse; width: 100%; font-size: .94rem; }
th, td { text-align: left; padding: .5rem .6rem; border-bottom: 1px solid var(--line); }
th { color: var(--dim); font-weight: 600; font-size: .82rem; text-transform: uppercase; letter-spacing: .04em; }
.wrap { overflow-x: auto; }
footer { margin-top: 3rem; padding-top: 1rem; border-top: 1px solid var(--line); color: var(--dim); font-size: .88rem; }
";

fn page(title: &str, body: &str) -> String {
    format!(
        "<!doctype html>\n\
         <html lang=\"da\">\n\
         <head>\n\
         <meta charset=\"utf-8\">\n\
         <meta name=\"viewport\" content=\"width=device-width, initial-scale=1\">\n\
         <title>{}</title>\n\
         <style>{}</style>\n\
         </head>\n\
         <body>\n{}</body>\n\
         </html>\n",
        escape(title),
        STYLE,
        body
    )
}

/// One recipe: frontmatter unfolded into ingredients and steps, with the
/// `{NNNN}` references rendered at the recipe's own servings.
pub fn render_recipe(file: &RecipeFile) -> String {
    let r = &file.recipe;
    let mut b = String::new();

    b.push_str(&format!("<p><a href=\"index.html\">← Alle opskrifter</a></p>\n"));
    b.push_str(&format!("<h1>{}</h1>\n", escape(&r.title)));

    let mut meta = vec![format!("{} portioner", format_amount(r.servings))];
    if let Some(c) = &r.cuisine {
        meta.push(escape(c));
    }
    let total = total_seconds(file);
    if total > 0 {
        meta.push(format_duration(total));
    }
    b.push_str(&format!("<p class=\"meta\">{}</p>\n", meta.join(" · ")));

    if !r.tags.is_empty() {
        b.push_str("<p class=\"tags\">");
        for t in &r.tags {
            b.push_str(&format!("<span class=\"tag\">{}</span>", escape(t)));
        }
        b.push_str("</p>\n");
    }

    if let Some(d) = &r.description {
        b.push_str(&prose(d));
    }

    b.push_str("<h2>Ingredienser</h2>\n<ul class=\"ingredients\">\n");
    for ing in &r.ingredients {
        b.push_str(&format!("<li>{}", escape(&ing.render(1.0))));
        if let Some(n) = &ing.note {
            b.push_str(&format!(" <span class=\"note\">— {}</span>", escape(n)));
        }
        b.push_str("</li>\n");
    }
    b.push_str("</ul>\n");

    b.push_str("<h2>Fremgangsmåde</h2>\n<ol class=\"steps\">\n");
    for step in &r.steps {
        let timer = match step.timer_seconds {
            Some(s) => format!(" <span class=\"timer\">{}</span>", format_duration(s)),
            None => String::new(),
        };
        b.push_str(&format!(
            "<li><span class=\"title\">{}</span>{}<br>{}</li>\n",
            escape(&step.title),
            timer,
            escape(&render_references(&step.content, r, 1.0))
        ));
    }
    b.push_str("</ol>\n");

    if let Some(n) = &r.notes {
        b.push_str("<h2>Noter</h2>\n");
        b.push_str(&prose(n));
    }

    if !file.body.trim().is_empty() {
        b.push_str(&prose(&file.body));
    }

    // The point of the raw link: the markdown source stays first-class.
    b.push_str(&format!(
        "<footer>Kilden til denne side: <a href=\"{slug}.md\">{slug}.md</a></footer>\n",
        slug = escape(&r.slug)
    ));

    page(&r.title, &b)
}

/// The front page: every recipe, sorted by slug, linking to both renderings.
pub fn render_index(files: &[RecipeFile]) -> String {
    let mut sorted: Vec<&RecipeFile> = files.iter().collect();
    sorted.sort_by(|a, b| a.recipe.slug.cmp(&b.recipe.slug));

    let mut b = String::from("<h1>Opskrifter</h1>\n");
    b.push_str(&format!(
        "<p class=\"meta\">{} opskrifter</p>\n",
        sorted.len()
    ));
    b.push_str("<div class=\"wrap\">\n<table>\n<thead><tr>\
        <th>Titel</th><th>Portioner</th><th>Køkken</th><th>Tags</th><th>Tid</th><th>Kilde</th>\
        </tr></thead>\n<tbody>\n");

    for file in &sorted {
        let r = &file.recipe;
        let total = total_seconds(file);
        b.push_str(&format!(
            "<tr><td><a href=\"{slug}.html\">{title}</a></td><td>{servings}</td><td>{cuisine}</td>\
             <td>{tags}</td><td>{time}</td><td><a href=\"{slug}.md\">md</a></td></tr>\n",
            slug = escape(&r.slug),
            title = escape(&r.title),
            servings = format_amount(r.servings),
            cuisine = escape(r.cuisine.as_deref().unwrap_or("—")),
            tags = escape(&if r.tags.is_empty() {
                "—".to_string()
            } else {
                r.tags.join(", ")
            }),
            time = if total > 0 {
                format_duration(total)
            } else {
                "—".to_string()
            },
        ));
    }

    b.push_str("</tbody>\n</table>\n</div>\n");
    b.push_str(
        "<footer>Genereret af <code>recipes-mcp site</code>. \
         Rå markdown: <a href=\"INDEX.md\">INDEX.md</a></footer>\n",
    );
    page("Opskrifter", &b)
}
