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
cargo run -- scale nihari 12
```

Derefter er briefet til Claude Code gyldigt — punkt 1 til 4 i den rækkefølge.

## Hvad der allerede virker

- `cargo run -- validate` kører 6 regler over `recipes/*.md`
- `cargo run -- scale <slug> <portioner>` skalerer og renderer trinteksten
- `cargo run -- serve --dir recipes` starter MCP-serveren på stdio
- `hooks/pre-commit` blokerer commits med ugyldige opskrifter
- `.github/workflows/validate.yml` kører det samme i CI

## Kendte udeståender

Se punkt 1 til 4 i briefet. Punkt 1 er en datafejl i de to opskrifter,
ikke en kodefejl — tælleord mangler i `name` på stykvarer uden `unit`.
