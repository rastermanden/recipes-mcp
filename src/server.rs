//! MCP server built on `rmcp` over stdio.
//!
//! The tool names, descriptions and input schemas are the same ones the
//! hand-rolled JSON-RPC server exposed — only the protocol plumbing changed.
//! Every tool is still a thin wrapper over `Store`, so no other module knows
//! that MCP exists.

use crate::model::RecipeFile;
use crate::scale::scale;
use crate::store::Store;
use crate::validate::tally;
use rmcp::{
    ErrorData as McpError, RoleServer, ServerHandler, ServiceExt,
    model::{
        CallToolRequestParams, CallToolResponse, CallToolResult, ContentBlock, Implementation,
        JsonObject, ListToolsResult, PaginatedRequestParams, ServerCapabilities, ServerInfo, Tool,
    },
    service::RequestContext,
    transport::stdio,
};
use serde_json::{Value, json};
use std::sync::Arc;

struct RecipesServer {
    store: Store,
}

pub fn serve(store: Store) -> std::io::Result<()> {
    let runtime = tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .build()?;
    runtime.block_on(async move {
        let service = RecipesServer { store }
            .serve(stdio())
            .await
            .map_err(std::io::Error::other)?;
        service.waiting().await.map_err(std::io::Error::other)?;
        Ok(())
    })
}

impl ServerHandler for RecipesServer {
    fn get_info(&self) -> ServerInfo {
        ServerInfo::new(ServerCapabilities::builder().enable_tools().build())
            .with_server_info(Implementation::new("recipes", env!("CARGO_PKG_VERSION")))
    }

    async fn list_tools(
        &self,
        _request: Option<PaginatedRequestParams>,
        _context: RequestContext<RoleServer>,
    ) -> Result<ListToolsResult, McpError> {
        Ok(ListToolsResult::with_all_items(tool_definitions()))
    }

    async fn call_tool(
        &self,
        request: CallToolRequestParams,
        _context: RequestContext<RoleServer>,
    ) -> Result<CallToolResponse, McpError> {
        let args = request.arguments.map(Value::Object).unwrap_or_else(|| json!({}));
        // A failing tool is a result with `isError`, not a protocol error — the
        // caller needs to read the validation message.
        Ok(match dispatch(&self.store, request.name.as_ref(), &args) {
            Ok(text) => CallToolResult::success(vec![ContentBlock::text(text)]).into(),
            Err(text) => CallToolResult::error(vec![ContentBlock::text(text)]).into(),
        })
    }
}

/// `json!` always yields an object here; the schemas below are literals.
fn schema(value: Value) -> Arc<JsonObject> {
    match value {
        Value::Object(map) => Arc::new(map),
        _ => unreachable!("tool input schemas are JSON objects"),
    }
}

fn tool_definitions() -> Vec<Tool> {
    vec![
        Tool::new(
            "list_recipes",
            "List every recipe in the repo with slug, title, servings, cuisine and tags. Optionally filter by tag or cuisine.",
            schema(json!({
                "type": "object",
                "properties": {
                    "tag": { "type": "string", "description": "Only recipes carrying this tag." },
                    "cuisine": { "type": "string", "description": "Only recipes of this cuisine." }
                }
            })),
        ),
        Tool::new(
            "get_recipe",
            "Full structured recipe for one slug: ingredients, steps, timers, notes and the prose body.",
            schema(json!({
                "type": "object",
                "properties": { "slug": { "type": "string" } },
                "required": ["slug"]
            })),
        ),
        Tool::new(
            "search_recipes",
            "Free-text search across titles, tags, cuisine and ingredient names.",
            schema(json!({
                "type": "object",
                "properties": { "query": { "type": "string" } },
                "required": ["query"]
            })),
        ),
        Tool::new(
            "scale_recipe",
            "Return a recipe rescaled to a target number of servings, with the {NNNN} references in each step rendered at the new quantities.",
            schema(json!({
                "type": "object",
                "properties": {
                    "slug": { "type": "string" },
                    "servings": { "type": "number", "description": "Target servings." }
                },
                "required": ["slug", "servings"]
            })),
        ),
        Tool::new(
            "save_recipe",
            "Create or overwrite a recipe. The payload is validated first; an invalid recipe is rejected and nothing is written.",
            schema(json!({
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
            })),
        ),
        Tool::new(
            "validate_repo",
            "Run every validation rule across all recipe files and report the problems found.",
            schema(json!({ "type": "object", "properties": {} })),
        ),
    ]
}

fn dispatch(store: &Store, name: &str, args: &Value) -> Result<String, String> {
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
            let (count, diags) = store.validate_all()?;
            if diags.is_empty() {
                return Ok(format!("{} recipe(s) checked, no problems", count));
            }
            let (errors, warnings) = tally(&diags);
            let lines: Vec<String> = diags.iter().map(|d| d.to_string()).collect();
            Ok(format!(
                "{} recipe(s) checked, {} problem(s), {} warning(s):\n{}",
                count,
                errors,
                warnings,
                lines.join("\n")
            ))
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
