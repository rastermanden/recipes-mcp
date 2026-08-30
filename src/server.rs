//! Minimal MCP server over stdio, spoken as plain JSON-RPC 2.0.
//!
//! Only the three methods a tool server needs: `initialize`, `tools/list` and
//! `tools/call`. Swapping this file for the `rmcp` crate later touches nothing
//! else — every tool below is a thin wrapper over `Store`.

use crate::model::RecipeFile;
use crate::scale::scale;
use crate::store::Store;
use serde_json::{json, Value};
use std::io::{BufRead, Write};

const DEFAULT_PROTOCOL: &str = "2025-06-18";

pub fn serve(store: Store) -> std::io::Result<()> {
    let stdin = std::io::stdin();
    let mut stdout = std::io::stdout();

    for line in stdin.lock().lines() {
        let line = line?;
        if line.trim().is_empty() {
            continue;
        }
        let request: Value = match serde_json::from_str(&line) {
            Ok(v) => v,
            Err(e) => {
                write(&mut stdout, &error_response(Value::Null, -32700, &format!("parse error: {}", e)))?;
                continue;
            }
        };

        let id = request.get("id").cloned();
        let method = request.get("method").and_then(|m| m.as_str()).unwrap_or("");
        let params = request.get("params").cloned().unwrap_or(json!({}));

        // Notifications carry no id and get no response.
        if id.is_none() {
            continue;
        }
        let id = id.unwrap();

        let response = match method {
            "initialize" => {
                let protocol = params
                    .get("protocolVersion")
                    .and_then(|v| v.as_str())
                    .unwrap_or(DEFAULT_PROTOCOL)
                    .to_string();
                ok_response(
                    id,
                    json!({
                        "protocolVersion": protocol,
                        "capabilities": { "tools": {} },
                        "serverInfo": { "name": "recipes", "version": env!("CARGO_PKG_VERSION") }
                    }),
                )
            }
            "ping" => ok_response(id, json!({})),
            "tools/list" => ok_response(id, json!({ "tools": tool_definitions() })),
            "tools/call" => {
                let name = params.get("name").and_then(|n| n.as_str()).unwrap_or("");
                let args = params.get("arguments").cloned().unwrap_or(json!({}));
                match call_tool(&store, name, &args) {
                    Ok(text) => ok_response(id, tool_result(&text, false)),
                    Err(text) => ok_response(id, tool_result(&text, true)),
                }
            }
            other => error_response(id, -32601, &format!("unknown method `{}`", other)),
        };

        write(&mut stdout, &response)?;
    }
    Ok(())
}

fn write(out: &mut std::io::Stdout, value: &Value) -> std::io::Result<()> {
    writeln!(out, "{}", value)?;
    out.flush()
}

fn ok_response(id: Value, result: Value) -> Value {
    json!({ "jsonrpc": "2.0", "id": id, "result": result })
}

fn error_response(id: Value, code: i32, message: &str) -> Value {
    json!({ "jsonrpc": "2.0", "id": id, "error": { "code": code, "message": message } })
}

fn tool_result(text: &str, is_error: bool) -> Value {
    json!({
        "content": [{ "type": "text", "text": text }],
        "isError": is_error
    })
}

fn tool_definitions() -> Value {
    json!([
        {
            "name": "list_recipes",
            "description": "List every recipe in the repo with slug, title, servings, cuisine and tags. Optionally filter by tag or cuisine.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "tag": { "type": "string", "description": "Only recipes carrying this tag." },
                    "cuisine": { "type": "string", "description": "Only recipes of this cuisine." }
                }
            }
        },
        {
            "name": "get_recipe",
            "description": "Full structured recipe for one slug: ingredients, steps, timers, notes and the prose body.",
            "inputSchema": {
                "type": "object",
                "properties": { "slug": { "type": "string" } },
                "required": ["slug"]
            }
        },
        {
            "name": "search_recipes",
            "description": "Free-text search across titles, tags, cuisine and ingredient names.",
            "inputSchema": {
                "type": "object",
                "properties": { "query": { "type": "string" } },
                "required": ["query"]
            }
        },
        {
            "name": "scale_recipe",
            "description": "Return a recipe rescaled to a target number of servings, with the {NNNN} references in each step rendered at the new quantities.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "slug": { "type": "string" },
                    "servings": { "type": "number", "description": "Target servings." }
                },
                "required": ["slug", "servings"]
            }
        },
        {
            "name": "save_recipe",
            "description": "Create or overwrite a recipe. The payload is validated first; an invalid recipe is rejected and nothing is written.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "recipe": {
                        "type": "object",
                        "description": "Full recipe object matching the schema, including schema_version and slug."
                    },
                    "body": {
                        "type": "string",
                        "description": "Optional free prose placed after the frontmatter."
                    }
                },
                "required": ["recipe"]
            }
        },
        {
            "name": "validate_repo",
            "description": "Run every validation rule across all recipe files and report the problems found.",
            "inputSchema": { "type": "object", "properties": {} }
        }
    ])
}

fn call_tool(store: &Store, name: &str, args: &Value) -> Result<String, String> {
    match name {
        "list_recipes" => {
            let tag = args.get("tag").and_then(|v| v.as_str());
            let cuisine = args.get("cuisine").and_then(|v| v.as_str());
            let items: Vec<Value> = store
                .list()?
                .into_iter()
                .filter(|f| match tag {
                    Some(t) => f.recipe.tags.iter().any(|x| x == t),
                    None => true,
                })
                .filter(|f| match cuisine {
                    Some(c) => f.recipe.cuisine.as_deref() == Some(c),
                    None => true,
                })
                .map(|f| {
                    json!({
                        "slug": f.recipe.slug,
                        "title": f.recipe.title,
                        "servings": f.recipe.servings,
                        "cuisine": f.recipe.cuisine,
                        "tags": f.recipe.tags
                    })
                })
                .collect();
            pretty(&json!(items))
        }
        "get_recipe" => {
            let slug = required_str(args, "slug")?;
            let file = store.get(slug)?;
            pretty(&serde_json::to_value(&file).map_err(|e| e.to_string())?)
        }
        "search_recipes" => {
            let query = required_str(args, "query")?;
            let items: Vec<Value> = store
                .search(query)?
                .into_iter()
                .map(|f| json!({ "slug": f.recipe.slug, "title": f.recipe.title }))
                .collect();
            pretty(&json!(items))
        }
        "scale_recipe" => {
            let slug = required_str(args, "slug")?;
            let servings = args
                .get("servings")
                .and_then(|v| v.as_f64())
                .ok_or_else(|| "missing `servings`".to_string())?;
            let file = store.get(slug)?;
            let scaled = scale(&file.recipe, servings)?;
            pretty(&serde_json::to_value(&scaled).map_err(|e| e.to_string())?)
        }
        "save_recipe" => {
            let recipe_value = args
                .get("recipe")
                .ok_or_else(|| "missing `recipe`".to_string())?;
            let recipe = serde_json::from_value(recipe_value.clone())
                .map_err(|e| format!("recipe does not match the schema: {}", e))?;
            let body = args
                .get("body")
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .to_string();
            let path = store.save(&RecipeFile { recipe, body })?;
            Ok(format!("wrote {}", path.display()))
        }
        "validate_repo" => {
            let (count, messages) = store.validate_all()?;
            if messages.is_empty() {
                Ok(format!("{} recipe(s) checked, no problems", count))
            } else {
                Ok(format!(
                    "{} recipe(s) checked, {} problem(s):\n{}",
                    count,
                    messages.len(),
                    messages.join("\n")
                ))
            }
        }
        other => Err(format!("unknown tool `{}`", other)),
    }
}

fn required_str<'a>(args: &'a Value, key: &str) -> Result<&'a str, String> {
    args.get(key)
        .and_then(|v| v.as_str())
        .ok_or_else(|| format!("missing `{}`", key))
}

fn pretty(value: &Value) -> Result<String, String> {
    serde_json::to_string_pretty(value).map_err(|e| e.to_string())
}
