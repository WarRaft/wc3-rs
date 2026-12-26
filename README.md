# wc3-rs

A Warcraft III map editor in VS Code: a map is a project of plain files
(scripts, triggers, object data, terrain, placed things, imports …) edited
here as text and in visual editors (a World Editor of its own, trigger,
object, AI, info editors, model viewer), built into a `.w3x`, run in the
game. Its one binary `wc3` is the language server (`wc3 server`), the MCP
server (`wc3 mcp`), the build and more; the extension is in `extension/`.
The Marketplace's page is `extension/MARKETPLACE.md` (`publish.sh`'s
`--readme-path`); this file is the repository's.

<a href="https://send.monobank.ua/jar/7uKvD6jK8T"><img src="extension/images/donate.svg" alt="Donate via monobank jar" width="200" height="52"></a>

## At a glance

- **Code:**
  - `server/src/` — the language server and project model (crate
    `wc3_server`, also a library for wc3-mcp): `workspace.rs` (files,
    checks, reports), `facts.rs` (each file's part of the checks of the
    whole project), `index.rs` (symbols, hover, rawcodes),
    `analysis.rs`, `rename.rs`, `refactor.rs`, `format.rs`, `fix.rs`, `hints.rs`, `project.rs`
    (`wc3.bni`), `game.rs` (layers, `Lookup`), `paths.rs`, `build.rs`,
    `map.rs`, `mapfs.rs`, `objects.rs`, `triggers.rs`, `ai.rs`,
    `angelscript.rs` + `as_worker.rs` (AngelScript's compiler in a worker
    process per map), `test_map.rs`, `asset_upload.rs`,
    `texture.rs`, `models.rs`, one module per map file (`cameras`,
    `regions`, `sounds`, `terrain`, `placement`, `imports`, `minimap`,
    `mapinfo`, `trigstr`, `customtext`, `replays` …), `server.rs`,
    `protocol.rs`.
  - `editor/src/` — the World Editor's and model viewer's Rust side
    (`session.rs`, `terrain.rs`, `cliffs.rs`, `placed.rs`, `objdata.rs`,
    `pathing.rs`, `minimap.rs`, `viewer.rs`, `anim.rs`, `edit.rs`,
    `gltf.rs`, `classic.rs`, `capture.rs` …).
  - `cli/src/main.rs` — `wc3`: `server`, `mcp`, `build`, `test`,
    `settings`, `editor` (World Editor backend, one per project), `model`
    (viewer backend), `asset-plan` (`server/src/asset_upload.rs`),
    `as-worker`, `rmbg`.
  - `extension/` — `extension.js`, `world-editor.js`, `model-viewer.js`,
    `ai-editor.js`, `storage-explorer.js`, `uris.js`, `game-folder.js`, `webview/`, `syntaxes/`,
    `e2e/` (`run.js`, `suite.js`), `bin/` (the built `wc3-*`).
- **Build:** `server/build-mac.sh` (this Mac only, quick),
  `server/build.sh` (macOS universal, Linux x86-64 and ARM64, Windows into
  `extension/bin/`), `server/build-conf.sh` (one-time toolchain setup),
  `server/publish.sh` (Marketplace, one package per platform).
- **Test:** `cargo test` in `server/` and `editor/`; e2e in real VS Code:
  `node extension/e2e/run.js current` (`CURRENT` in `run.js`: only the
  work in hand has steps). Real maps: `../maps` (projects with `wc3.bni`);
  tests on them take paths from env vars (`WC3_PROJECT`, `MAP`,
  `EXTRACT_MAP` …).
- **MCP for Claude Code:** `.mcp.json` runs `extension/bin/wc3-macos mcp`.
- **Related:** every crate in `../` (parsers, file formats, wc3-build,
  wc3-mcp, storm-rs, wc3-run …); parser design in
  [parser-rs](../parser-rs/README.md#principles).

## Rules

- **What's there first.** Before writing anything: look in
  [docs/whats-there.md](docs/whats-there.md) (the one home of each thing,
  which event starts which chain), then search the code for it (by what it
  does, not only by a name). One thing has one home: what falls short is
  extended there, for all who use it, never made again beside it; an
  event has one way in, and what follows joins its chain. A new home or
  a chain changed: that file changes in the same commit.
- **Text is the one truth.** Visual editors edit the text live; previews
  (JASS of triggers etc.) follow unsaved text, never only on save.
- **A project is one map** (`wc3.bni`): `[map] root=` layers over the
  game's folders, last found wins; game data is never hardcoded, always
  read through the layers. A file's project is the nearest `wc3.bni`
  above it.
- **Hybrid development:** a map's binary files and project files live
  together indefinitely; no file changes how another is read; extracted
  folders aren't sources.
- **One binary** per OS (`wc3`); crate repositories stay split.
- **Version 0:** our own settings and syntax change outright, no
  deprecation or migration. Config booleans are `1`/`0`.
- **The game's way first:** facts from the game (tests in Game.dll via
  wc3-run, the Windows VM) and the community (Hive, XGM), not Blizzard's
  docs; JassHelper's and AdicHelper's sources for vJASS and cJass;
  Blizzard's own maps (not hand-edited ones) for what World Editor makes.
- **Resources are looked up as the game does:** extension dropped, tried
  by kind (textures `.dds .tga .blp`, models `.mdx .mdl`, sounds `.flac
  .wav`).
- **No hidden UI logic:** show items with counts, do exactly what was
  clicked.
- **Patches by meaning:** a root's `X.patch.ext` changes the editor's BNI
  file `X.ext` by keys (bni-rs `patch`), never by concatenation.
- **MCP is the editor:** whatever a tool does is also a command of the
  editor's, by the same code of the server; never another behaviour.
- **Documentation:** this file is the map, the rules and the plan; the rest is
  in `docs/` by topic, a file's own way in its header comment. No reports: what
  was done and measured goes where it's needed (a rule, a gotcha, "tried" with
  its reason) or nowhere: git has the rest.

## Plan

What's next, in order. What a topic still lacks, with no turn yet, is at the end
of its file in `docs/` (`## Left`). Done: the line goes, what stays true is
written in `docs/`.

1. **Refactorings, in the editor and MCP alike** ([code](docs/code.md)): a
   constant extracted; a signature changed (every call, `ExecuteFunc` strings
   said); code wrapped in a library or scope with its `requires` worked out;
   Call Hierarchy (`code_calls`).
2. **JassHelper's output lifted back** by a rule, not by an agent's script (two
   of which dropped calls): structs (`s__S_f[x]`, `sc__`, `sa__`, `st__`,
   dynamic arrays `s___X[base + i]`, `stub` with defaults, children) and sized
   global arrays, checking itself by a build and `jass_tree`.
3. **One model picker** wherever a model is named: the game's files or the
   site's store; the viewer's textures that fit a model.
4. **The Console**, what it doesn't do as the game yet: the ordered list in
   [frames](docs/frames.md#left).
5. **A map's own say in the drawing** is wc3-run's plan
   ([its README](../wc3-run/README.md#plan)), as is the speed of its scripts;
   the language of our own comes after ([our-vm](docs/our-vm.md)).

**Low priority:** AngelScript beyond what its testers need (our VM and host bot
give what UjAPI gives, inside a sandbox; the user, 2026-12-02); the campaign
editor (the work aims at multiplayer); the minimap picture's and icons' last
pixels ([world-editor](docs/world-editor.md#left)).
## Test data

`../maps`: Diablo III beta, The Castle, CruiserCommand, LastGuards,
three-corridors, Edemium, NewKa (cJass, a newer AdicHelper), LiA (protected),
Castle Revival and Diablo Reforged (Reforged 2.0; files over 90 MB not in
git), SSD (AngelScript). Every project builds with no error and its
`war3map.j` checks clean as strict JASS; a map with no triggers or code of the
project keeps its own script.

## Reference

| | |
|---|---|
| [whats-there](docs/whats-there.md) | the one home of each thing; what an event starts, in the extension, the server, the World Editor's process |
| [projects](docs/projects.md) | `wc3.bni`: roots, layers, settings; making a project, a map's page, Test Map |
| [languages](docs/languages.md) | which language a file is, sections, macros, cJass |
| [build](docs/build.md) | a map built: the outputs, the rules, what's done to the script |
| [our-vm](docs/our-vm.md) | running the script ourselves; the language of our own |
| [code](docs/code.md) | the symbol index, formatting, refactoring and checking a step |
| [lint](docs/lint.md) | every lint rule and group, the fixes |
| [triggers](docs/triggers.md) | `.wtg`, `.trg`, the trigger editor, Show JASS |
| [map-files](docs/map-files.md) | a map's binary files as text: objects, terrain, cameras, info ... |
| [world-editor](docs/world-editor.md) | the World Editor: the page, what's drawn, editing, derived files, shadows |
| [frames](docs/frames.md) | FDF, the Console: the interface run and drawn as the game does |
| [pictures](docs/pictures.md) | the picture viewer, icons |
| [formats](docs/formats.md) | the hex editor, txt2, SLK, `.wts`, text markup |
| [warraft-and-models](docs/warraft-and-models.md) | the asset store, previews, the declarations' posts, the model viewer |
| [mcp-and-releases](docs/mcp-and-releases.md) | `wc3 mcp`, a release, the tests in the editor |
