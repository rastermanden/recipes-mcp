# recipes-mcp

Et opskrifts-repo med validering, portionsskalering og en MCP-server, så Claude
kan læse og skrive opskrifterne direkte.

```
recipes/*.md          én opskrift per fil, YAML-frontmatter
recipes/INDEX.md      genereret oversigt — rediger ikke i hånden
src/model.rs          skemaet som Rust-typer
src/parse.rs          frontmatter ind og ud
src/validate.rs       reglerne
src/scale.rs          skalering og {NNNN}-rendering
src/index.rs          INDEX.md-generering
src/site.rs           statisk site til GitHub Pages
src/store.rs          repo-IO og git-commit
src/server.rs         MCP over stdio
```

## Kom i gang

```sh
cargo build --release
cargo test
./target/release/recipes-mcp validate
./target/release/recipes-mcp index
./target/release/recipes-mcp site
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

Derudover én **advarsel** (ikke en fejl): en ingrediens uden `unit` bliver talt,
så hviler navnet på et utælleligt ord, skal der stå et tælleord foran. "stegte
løg" og "frisk koriander" giver en advarsel, "håndfuld stegte løg" og "store løg"
gør ikke — ellers ender man med "4 koriander", når opskriften skaleres.

To korte lister i `src/model.rs` styrer det: `MASS_WORDS` (utællelige ord som
ingefær, koriander, løg) og `COUNT_WORDS` (fed, stk, håndfuld, cm …). Navne, der
er tællelige i sig selv — "8 nelliker", "3 chili" — rammes ikke, og hører ikke
hjemme i `MASS_WORDS`. Udvid listerne, når en opskrift har brug for et ord, der
mangler.

Exit-koder: `0` rent (advarsler tæller ikke), `1` fejl fundet, `2` brugs- eller
IO-fejl.

## Indeks

`recipes/INDEX.md` er en genereret tabel — én række per opskrift med slug,
titel, portioner, køkken, tags og den samlede timertid (summen af
`steps[].timer_seconds`; trin uden timer tæller nul). Rækkerne er sorteret på
slug, så diffs kun flytter sig, når opskrifterne gør.

```sh
recipes-mcp index            # skriv recipes/INDEX.md
recipes-mcp index --check    # exit 1 hvis den er drevet fra opskrifterne
```

Filen er ikke en opskrift og valideres ikke som en. `parse::recipe_paths`
springer den over på navn — ikke på "mangler frontmatter", for en opskrift med
ødelagt frontmatter skal stadig fejle højlydt i stedet for at forsvinde
lydløst ud af listen.

`--check` regenererer i hukommelsen og sammenligner; den skriver aldrig. Både
`hooks/pre-commit` og CI kører den, så indekset ikke kan drive fra opskrifterne.

## Site og GitHub Pages

```sh
recipes-mcp site                 # skriv ./site
recipes-mcp site --out public    # eller et andet sted
```

Outputtet indeholder to ting per opskrift:

- `<slug>.html` — genereret side, hvor frontmatteren er foldet ud til
  ingrediensliste og fremgangsmåde med `{NNNN}` renderet
- `<slug>.md` — opskriftens egen markdown, kopieret ordret

plus `index.html`, en kopi af `INDEX.md` og en tom `.nojekyll`.

`.nojekyll` er ikke pynt. Pages kører ellers Jekyll, og Jekyll behandler
YAML-frontmatter som sidemetadata og renderer kun det, der står *under* den —
opskrifterne har hele deres indhold ovenfor, så en rå Jekyll-udgivelse ville
vise nihari som tre linjer prosa uden ingredienser og uden trin. Med
`.nojekyll` serveres begge filer, som de er: HTML til at læse, markdown til at
hente.

`.github/workflows/pages.yml` bygger og deployer ved hver push til `main`. Den
kører `validate` og `index --check` først, så en ugyldig opskrift eller et
forældet indeks aldrig når ud på nettet.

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

Serveren kan efterprøves i hånden med den almindelige MCP-håndtryksekvens:

```sh
printf '%s\n' \
  '{"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":"2025-06-18","capabilities":{},"clientInfo":{"name":"probe","version":"0"}}}' \
  '{"jsonrpc":"2.0","method":"notifications/initialized"}' \
  '{"jsonrpc":"2.0","id":2,"method":"tools/list","params":{}}' \
  '{"jsonrpc":"2.0","id":3,"method":"tools/call","params":{"name":"validate_repo","arguments":{}}}' \
  | ./target/release/recipes-mcp serve --dir recipes
```

`initialize` skal svare med `serverInfo.name` = `recipes`, `tools/list` med de
seks værktøjer, og `tools/call` med et `content`-array.

## Git-adfærd

`save_recipe` skriver direkte til arbejdstræet og laver én commit per gemning
(`Add <titel>` / `Update <titel>`). `INDEX.md` regenereres efter hver vellykket
skrivning og kommer med i den samme commit. Slå git fra med `--no-git`. Fejler
committen, bliver filen liggende og advarslen går til stderr — skrivningen
rulles ikke tilbage.

## Hooks og CI

```sh
git config core.hooksPath hooks
```

Hooket kører `validate` og `index --check`, så en commit hverken kan bære en
ugyldig opskrift eller et forældet indeks. `.github/workflows/validate.yml`
kører de samme to ting plus `cargo test` på hver push og pull request.

## Om afhængighederne

Serveren bygger på [`rmcp`](https://crates.io/crates/rmcp) med features
`["server", "transport-io", "macros"]` og kører på tokio over stdio. Det kræver
Rust 1.88 og `edition = "2024"` — derfor `rust-version = "1.88"` i `Cargo.toml`.
Versionerne er caret-ranges; de var tidligere pinnet med `=` for at holde koden
på 1.75, og det behov er væk.

`server.rs` er stadig en tynd skal over `Store`, og ingen anden fil kender til
protokollen. Værktøjsnavne og `inputSchema` er uændrede fra den håndrullede
JSON-RPC-server, så registrerede klienter mærker ikke skiftet.
