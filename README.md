# recipes-mcp

Et opskrifts-repo med validering, portionsskalering og en MCP-server, så Claude
kan læse og skrive opskrifterne direkte.

```
recipes/*.md          én opskrift per fil, YAML-frontmatter
src/model.rs          skemaet som Rust-typer
src/parse.rs          frontmatter ind og ud
src/validate.rs       reglerne
src/scale.rs          skalering og {NNNN}-rendering
src/store.rs          repo-IO og git-commit
src/server.rs         MCP over stdio
```

## Kom i gang

```sh
cargo build --release
cargo test
./target/release/recipes-mcp validate
./target/release/recipes-mcp scale nihari 12
```

## Skema

Se `SCHEMA.md`. Kort version: `schema_version`, `title`, `slug`, `servings`,
`ingredients[]` og `steps[]` er påkrævet. Hver ingrediens har et firecifret `id`,
og trinnene refererer ingredienser med `{0001}`. Det er referencerne, der gør
skalering mulig — ændrer man `servings`, følger mængderne inde i teksten med.

## Regler validatoren håndhæver

- `schema_version` findes og er 1
- `slug` matcher filnavnet
- ingrediens-id'er er firecifrede og unikke
- `unit` er i den tilladte enum, eller udeladt for stykvarer
- hvert `{NNNN}` peger på en ingrediens, der findes
- **hver ingrediens refereres fra mindst ét trin**

Den sidste er den, du får brug for. Den fanger den fejl man altid laver: tilføje
en ingrediens og glemme at skrive den ind i fremgangsmåden.

Exit-koder: `0` rent, `1` problemer fundet, `2` brugs- eller IO-fejl.

## MCP-server

```sh
./target/release/recipes-mcp serve --dir /sti/til/repo/recipes
```

Registrér i Claude Desktop (`claude_desktop_config.json`):

```json
{
  "mcpServers": {
    "recipes": {
      "command": "/sti/til/recipes-mcp/target/release/recipes-mcp",
      "args": ["serve", "--dir", "/sti/til/repo/recipes"]
    }
  }
}
```

Værktøjer: `list_recipes`, `get_recipe`, `search_recipes`, `scale_recipe`,
`save_recipe`, `validate_repo`.

`save_recipe` validerer **før** den skriver. En ugyldig opskrift når aldrig
disken, og fejlen kommer tilbage som `isError` med fil og linjenummer.

## Git-adfærd

`save_recipe` skriver direkte til arbejdstræet og laver én commit per gemning
(`Add <titel>` / `Update <titel>`). Slå fra med `--no-git`. Fejler committen,
bliver filen liggende og advarslen går til stderr — skrivningen rulles ikke
tilbage.

## Hooks og CI

```sh
git config core.hooksPath hooks
```

`.github/workflows/validate.yml` kører `cargo test` og validerer alle opskrifter
på hver push.

## Om afhængighederne

Serveren taler MCP som almindelig JSON-RPC over stdio i stedet for at bruge
`rmcp`. Grunden er praktisk: `rmcp` 3.x kræver Rust 1.88 og edition 2024, og
denne kode er bygget og testet på 1.75. Vil du skifte, er det ét filbytte —
`server.rs` er en tynd skal over `Store`, og ingen anden fil kender til
protokollen. Sæt `edition = "2024"` i `Cargo.toml`, tilføj `rmcp` med
features `["server", "transport-io", "macros"]`, og lad hvert værktøj kalde den
tilsvarende `Store`-metode.

Versionerne i `Cargo.toml` er pinnet med `=` af samme grund. Har du en nyere
toolchain, kan du løsne dem til caret-ranges.
