# Kom i gang

```sh
tar xzf recipes-mcp.tar.gz
cd recipes-mcp

git init
git add -A
git commit -m "Initial commit: skema, validator, MCP-server, to opskrifter"
git config core.hooksPath hooks

cargo test          # 9 tests
cargo run -- validate
cargo run -- index
cargo run -- site
cargo run -- scale nihari 12
```

Kræver Rust 1.88 eller nyere (edition 2024).

## Hvad der allerede virker

- `cargo run -- validate` kører 6 regler over `recipes/*.md`
- `cargo run -- scale <slug> <portioner>` skalerer og renderer trinteksten
- `cargo run -- serve --dir recipes` starter MCP-serveren på stdio
- `hooks/pre-commit` blokerer commits med ugyldige opskrifter
- `.github/workflows/validate.yml` kører det samme i CI

## Lukkede udeståender

Punkt 1, 2, 3 og 5 i briefet er lukket:

1. Tælleord rettet i `recipes/*.md` (nihari `0023`, laksa `0006`, `0023`, `0025`).
2. Advarselsregel for utællelige navne uden tælleord — se `MASS_WORDS` og
   `COUNT_WORDS` i `src/model.rs`.
3. Serveren kører på `rmcp` over stdio; navne og `inputSchema` er uændrede.
4. Enhedsnormalisering (`tsp`/`tbsp`) — droppet med vilje: den gør opskrifter
   sværere at læse lige så ofte som lettere.
5. `recipes-mcp index` skriver `recipes/INDEX.md`; `--check` fanger drift og
   kører i både `hooks/pre-commit` og CI.
