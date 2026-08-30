# Skema

Én markdown-fil per opskrift i `recipes/`. Al struktur ligger i YAML-frontmatter,
så filerne kan læses både af mennesker og maskiner. Brødteksten under
frontmatter er fri prosa — indkøbstips, baggrund, hvad der gik galt sidst.

## Skema

| Felt | Type | Krav | Beskrivelse |
|---|---|---|---|
| `schema_version` | int | ja | Altid `1`. Uden feltet afvises filen |
| `title` | string | ja | Visningsnavn |
| `slug` | string | ja | Matcher filnavnet uden `.md` |
| `servings` | int | ja | Antal portioner mængderne gælder for |
| `cuisine` | string | nej | Køkken |
| `tags` | list | nej | Fri klassifikation |
| `source` | url \| null | nej | Original, hvis ikke egen |
| `source_author` | string | nej | Ophavsperson |
| `description` | string | nej | To linjer om retten |
| `ingredients` | list | ja | Se nedenfor |
| `steps` | list | ja | Se nedenfor |
| `notes` | string | nej | Variationer, forberedelse, substitutter |

### `ingredients[]`

| Felt | Type | Krav | Beskrivelse |
|---|---|---|---|
| `id` | string | ja | Firecifret, unikt i filen. Refereres fra trin |
| `name` | string | ja | Inkl. tælleord for stykvarer: `fed hvidløg`, `store løg` |
| `amount` | number | ja | Mængde ved `servings` |
| `unit` | enum | nej | `g` `kg` `ml` `l` `tsp` `tbsp` `cup` `fl_oz` `oz` `lb` `pinch`. Udelades for stykvarer |
| `note` | string | nej | Indkøbstip eller præcisering |

### `steps[]`

| Felt | Type | Krav | Beskrivelse |
|---|---|---|---|
| `id` | string | ja | Unikt i filen |
| `title` | string | ja | Kort imperativ: "Brun løgene" |
| `content` | string | ja | Selve anvisningen |
| `timer_seconds` | int | nej | Kun når trinnet indebærer ventetid |

## Ingrediensreferencer

Skriv `{0001}` i et trins `content` for at indsætte ingrediensen med mængde.
Referencerne er det, der gør automatisk portionsskalering mulig: ændrer man
`servings`, følger mængderne inde i teksten med.

Regel: alle ingredienser bør refereres mindst én gang fra et trin. Ellers ved
kokken ikke, hvornår de skal i.

## Enheder

Metrisk som kilde til sandhed. `tsp`/`tbsp` bruges til krydderier og små
mængder, hvor vægt er upraktisk. Undgå `cup`.

## Konventioner

- Filnavn = `slug` = små bogstaver, bindestreger
- Mængder i `amount`, aldrig i `name` ("løg" + `amount: 2`, ikke "2 løg")
- Ét trin = én sammenhængende handling. Del op hvis der er en timer midtvejs
- Tilpassede opskrifter: udfyld altid `source`, og skriv anvisningerne med egne
  ord frem for at kopiere originalen
