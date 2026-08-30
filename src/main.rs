mod index;
mod model;
mod parse;
mod scale;
mod server;
mod site;
mod store;
mod validate;

use std::path::PathBuf;
use std::process::ExitCode;
use store::Store;

const USAGE: &str = "\
recipes-mcp — structured recipe repo

USAGE:
    recipes-mcp validate [--dir <path>]
    recipes-mcp index    [--dir <path>] [--check]
    recipes-mcp site     [--dir <path>] [--out <path>]
    recipes-mcp serve    [--dir <path>] [--no-git]
    recipes-mcp scale <slug> <servings> [--dir <path>]

OPTIONS:
    --dir <path>   Recipe directory (default: ./recipes)
    --check        index: report drift instead of rewriting INDEX.md
    --out <path>   site: output directory (default: ./site)
    --no-git       Do not commit after a save

Exit codes: 0 ok, 1 validation problems or index drift, 2 usage or IO error.
";

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.is_empty() || args[0] == "-h" || args[0] == "--help" {
        print!("{}", USAGE);
        return ExitCode::from(0);
    }

    let mut dir = PathBuf::from("recipes");
    let mut git = true;
    let mut check = false;
    let mut out = PathBuf::from("site");
    let mut positional: Vec<String> = Vec::new();

    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "--dir" => {
                i += 1;
                match args.get(i) {
                    Some(v) => dir = PathBuf::from(v),
                    None => {
                        eprintln!("--dir needs a path");
                        return ExitCode::from(2);
                    }
                }
            }
            "--no-git" => git = false,
            "--check" => check = true,
            "--out" => {
                i += 1;
                match args.get(i) {
                    Some(v) => out = PathBuf::from(v),
                    None => {
                        eprintln!("--out needs a path");
                        return ExitCode::from(2);
                    }
                }
            }
            other => positional.push(other.to_string()),
        }
        i += 1;
    }

    let store = Store::new(dir, git);

    match positional.first().map(|s| s.as_str()) {
        Some("validate") => match store.validate_all() {
            Ok((count, diags)) => {
                for d in &diags {
                    println!("{}", d);
                }
                let (errors, warnings) = validate::tally(&diags);
                if !diags.is_empty() {
                    println!();
                }
                // Only errors fail the run; warnings are advisory.
                if errors == 0 {
                    if warnings == 0 {
                        println!("{} recipe(s) checked, no problems", count);
                    } else {
                        println!(
                            "{} recipe(s) checked, no problems, {} warning(s)",
                            count, warnings
                        );
                    }
                    ExitCode::from(0)
                } else {
                    println!(
                        "{} recipe(s) checked, {} problem(s), {} warning(s)",
                        count, errors, warnings
                    );
                    ExitCode::from(1)
                }
            }
            Err(e) => {
                eprintln!("{}", e);
                ExitCode::from(2)
            }
        },
        Some("index") => {
            if check {
                match store.index_is_current() {
                    Ok(true) => {
                        println!("{} is up to date", store.index_path().display());
                        ExitCode::from(0)
                    }
                    Ok(false) => {
                        println!(
                            "{} is out of date — run `recipes-mcp index` and commit the result",
                            store.index_path().display()
                        );
                        ExitCode::from(1)
                    }
                    Err(e) => {
                        eprintln!("{}", e);
                        ExitCode::from(2)
                    }
                }
            } else {
                match store.write_index() {
                    Ok(path) => {
                        println!("wrote {}", path.display());
                        ExitCode::from(0)
                    }
                    Err(e) => {
                        eprintln!("{}", e);
                        ExitCode::from(2)
                    }
                }
            }
        }
        Some("site") => match store.build_site(&out) {
            Ok(count) => {
                println!("wrote {} recipe(s) to {}", count, out.display());
                ExitCode::from(0)
            }
            Err(e) => {
                eprintln!("{}", e);
                ExitCode::from(2)
            }
        },
        Some("serve") => match server::serve(store) {
            Ok(()) => ExitCode::from(0),
            Err(e) => {
                eprintln!("{}", e);
                ExitCode::from(2)
            }
        },
        Some("scale") => {
            let slug = match positional.get(1) {
                Some(s) => s,
                None => {
                    eprintln!("scale needs a slug");
                    return ExitCode::from(2);
                }
            };
            let servings: f64 = match positional.get(2).and_then(|s| s.parse().ok()) {
                Some(v) => v,
                None => {
                    eprintln!("scale needs a numeric servings value");
                    return ExitCode::from(2);
                }
            };
            match store.get(slug).and_then(|f| scale::scale(&f.recipe, servings)) {
                Ok(scaled) => {
                    println!("{} — {} portioner\n", scaled.title, model::format_amount(scaled.servings));
                    for ing in &scaled.ingredients {
                        println!("  {}", ing.render(1.0));
                    }
                    println!();
                    for (n, step) in scaled.steps.iter().enumerate() {
                        let timer = match step.timer_seconds {
                            Some(s) => format!(" [{}]", model::format_duration(s)),
                            None => String::new(),
                        };
                        println!("{}. {}{}", n + 1, step.title, timer);
                        println!("   {}\n", step.content);
                    }
                    ExitCode::from(0)
                }
                Err(e) => {
                    eprintln!("{}", e);
                    ExitCode::from(2)
                }
            }
        }
        Some(other) => {
            eprintln!("unknown command `{}`\n\n{}", other, USAGE);
            ExitCode::from(2)
        }
        None => {
            print!("{}", USAGE);
            ExitCode::from(2)
        }
    }
}
