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
- **Asset store** (website-rs README "Asset store", "Bundles"): Publish
  Asset to WarRaft (`wc3.publishAsset`, warraft.js; the models and
  textures picked: a model's portrait beside it and every file they name,
  the game's too, found through the project's layers (in no project the
  game known), else beside it, uploaded first (`asset_upload.rs`): which
  the site has and which are the game's it says itself, by their pixels).
  The site takes the models apart into `<bundle>`s (`bundles/pack`);
  several models: a post each, or one. By MCP: `warraft_upload`.
  The other way, an asset in a map: `wc3.asset.add` (a post's "To my map"
  or its address) and MCP `asset_add` write it in the map's `assets.bni`
  (in a folder root) and download its files, by `wc3 asset-add`; the
  map's data names it `bundle:<hash>`, picked from a list in the object
  editor's model and icon fields (`ObjectList` of kinds 100, 101). Every
  view reads it so (a layer over the game, under the roots), as does
  wc3-run; a build puts its files in the map only with `compatible=1`,
  and says what the map names that `assets.bni` hasn't. An asset's
  section changed (its textures by hand, `asset_add` over one read in
  place of the game's file): its reference changes, and the map's data
  is moved to the new one (`server/src/assets.rs` `moved`,
  `move_references`: paired by name, else by the game's file; the
  project's folder and folder roots, binary files too: a reference is
  as long as another; another's `emitters=` along; an archive root not).
  A texture of 64×64 (a button's) has its disabled one where the game
  asks for it (`CommandButtonsDisabled\DISbundle:<hash>`; wc3-build
  `assets` `disabled_button`, the `classic` set's `DISBTN` frame).
  Planned: one model picker (the game's files or the store) wherever a model is named;
  the viewer's textures that fit a model.
- **Model previews** for WarRaft (`wc3.makePreviews`, "WarRaft: Make
  model previews", the command palette only; the site's right
  `previews`): the site hands out its models without one (each marked
  taken); drawn in the background in one panel showing only the progress
  (`wc3.model.previewHost`: viewers out of sight in frames of it, each
  the editor's page with its scripts inlined), the game's a `wc3game:`
  file of the project picked (its game's textures), a user's downloaded
  with its textures (`/api/assets/<key>/given`: their paths written in),
  in `previews.js` (`fetchModel`, `drawPreview`, `filesOf`), which the
  bridge's `preview` uses too (wc3-mcp `warraft_previews`: a post's
  models right after it's published); by
  `wc3.model.frames` (a 256 px square round what the model draws over its animation: a small probe of the whole view first, 0.5% of the drawn trimmed at each side, a little room; `Stand` round as an animated WebP
  of 45 frames at most, libwebp's encoder in `wc3 model` (capture.rs: a
  frame only what changed), none for a model that doesn't move; its first
  frame a still); `n` at once found as it
  goes (every 10 made: one more while faster, else back; half the cores,
  6 at most); pause and stop in the panel; e2e `user-previews` (the MCP
  server's, a local site's post).

## Rules

- **What's there first.** Before writing anything: look in "What's there,
  and what starts what" below, then search the code for it (by what it
  does, not only by a name). One thing has one home: what falls short is
  extended there, for all who use it, never made again beside it; an
  event has one way in, and what follows joins its chain. A new home or
  a chain changed: the section changes in the same commit.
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

## What's there, and what starts what

### One home each

| What | Where |
|---|---|
| Files changed on disk | the extension's `disk.js`; the server's `Workspace::disk_changed`; the World Editor's `Session::disk_changed` |
| A project found, its paths written, its files saved, `wc3` run once for an answer (`runWc3`), a text changed by the smallest edit (`applyText`) | `project.js` |
| Addresses in VS Code (`Uri`s): our schemes' names, every URI of them made and taken apart, a path's URI and back, the server's ids, the map a path is in | `uris.js` (what the model viewer opens of a model's file: `modelUri`, a `.mdx` its text); nobody else writes a scheme's name, `.with({scheme})` `Uri.from`, or asks a URI for its `fsPath` (`pathOf`): a path isn't a URI's path (Windows: `d:\a` is `/d:/a`), and `fsPath` drops a network folder's server outside `file` |
| `wc3.bni`'s text (and a picture's `.bni`): read, a setting changed, a value quoted | `manifest-edit.js`; as the project reads it, `server/src/project.rs` |
| The settings in force (`wc3.bni` with `wc3.local.bni`'s sections), the file a section is changed in | `project.js` (`settingsText`, `fileFor`, `writeSettings`); `project.rs` (`load`, `in_force`, `file_of`). Nobody reads `wc3.bni` alone for a setting |
| `[map] root=` lines | `roots.js`; from Rust, `project.rs` (`add_root_after`, `listfile_root`) |
| The game's folder: asked for, checked, its version, remembered (`wc3.games`, the last chosen first) | `game-folder.js` (`pick`, `browse`, `known`); the check itself `server/src/game_folder.rs` (`wc3 game <folder>...`; MCP `project_new`, `project_info`'s `games`). Nobody else opens a dialog for it: what a place needs besides (Test Map: that it runs) is its `accept` |
| Which project a command is about | `pickManifest` (`extension.js`) |
| Frames to and from `wc3 server`, `editor`, `model` | `protocol.js` (`FrameReader`, `frameOf`, `partsOf`); Rust: `server/src/protocol.rs`. `wc3 rmbg` has its own, two-part |
| A page's head, nonce, HTML escaping, tooltips, keys | `webview-kit.js`, in the page `webview/kit.js` (`esc`); on or off is a switch: every `input type=checkbox` is drawn as one by `webview/kit.css`, no page styles its own; `hex.js` and the previews' panel have no kit, so an `esc` of their own |
| What a page waits for, said while it waits (the server's step, the seconds) | `saidWhileBusy`, `waitingPage` (`webview-kit.js`); in the page `{type: 'busy', text}` and `.kit-busy` |
| A map without `war3map.wtg`: what's offered, the files begun and made, which root's triggers are the map's | `no-triggers.js` (`plan`, `begin`, `triggersOf`); a project of a map's folder, `project-new.js` (`fromFolder`) |
| The game's files through the layers | `game.rs` (`Lookup`, `Game`); which extension a resource has, `wc3_build::resource` |
| A map's assets (`assets.bni`): an asset changed, the map's data moved to its new reference | `server/src/assets.rs` (`moved`, `move_references`), called by `assets::add` and `Workspace::disk_changed` (`assets_changed`: the text last seen, by any writer) |
| A map's assets (`assets.bni`): read, made into files, the folder of downloaded ones (`<settings>/wc3/assets`, `WC3_ASSETS`), a file checked against its key | `wc3_build::assets`; in a project (the layer, written, what's lacking) `server/src/assets.rs`; put in the map by `compatible=1` (`build.rs` `assets`), else made by wc3-run (`src/game/assets.rs`); downloaded by wc3-mcp `warraft.rs` (`add`, `fetch`: `wc3 asset-add`, `wc3 assets`, before a build and Test Map) for a project, by wc3-launcher `lobby.rs` (`download_assets`: the lobby's map; for a map played otherwise wc3-run `game::assets::fetch_by` asks it as the map's opened) |
| Object metadata | `objects.rs` (`metadata`, `metadata_in`); objects as the game sees them, `editor/src/objdata.rs` |
| Masks | `glob.rs` (an archive's names: storm-rs `find_files`) |
| String literals of code | `analysis::literals` |
| A binary file as text and back | `objects.rs`'s conversions (`OBJECTS_OP`), the format's own crate beneath |
| A tool's arguments, files read and written, numbers | wc3-mcp `source.rs` |
| A build, Test Map | `server/src/build.rs`, `test_map.rs`: the command, the CLI, the World Editor and MCP all come there |
| Refactorings (Move to File: a declaration of a file's top, a function, global, struct, library ..., into another file of the project's code; Extract to Function: lines selected made a function; Extract to Local: an expression made a local; Inline: a local, a call, a function's every call) | `server/src/refactor.rs` (what moves where the cursor is: `jass_rs::fix::top_at`/`tops`; the extractions `jass_rs::extract`; inlining `jass_rs::inline_at`); the editor's Refactor menu (`registerRefactors`: `refactor.move.file`, a file picked, one edit; `refactor.extract.function`, `refactor.extract.local`, a name asked; `refactor.inline`, several files one edit), MCP `code_move`, `code_extract`, `code_extract_local`, `code_inline` |
| What the original World Editor makes of a map (the reference) | `../wc3-we`: `wc3-we save <game> <map> <to>` runs worldedit.exe itself, no window |
| Our tools against it: files read and written, made anew, the built script | `wc3 check-we`, MCP `map_check_we`: `editor/src/check_we.rs` (scripts: wc3-build `compare.rs`) |

Alike by name only, not copies: `convert`, `diagnostics`, `list`, `find`
of each file kind's module (one shape, another format each).

### What starts what: the extension

- **VS Code starts it** (`activate`): the disk's watcher → `wc3 server`
  started → every `register…` → `sendRoots` (Init: the workspace's
  folders) → the documents already open told (`onOpen`).
- **A file changes on disk** → `disk.js`: gathered 150 ms → each path's
  state looked at, one told already dropped → one sequence, in order:
  1. `texts` (`textsChanged`): `wc3obj:` texts and the pieces of a custom
     script read again; deleted: the server told Close, their problems
     gone; not saved: kept;
  2. `maps` (`mapsChanged`): a map opened as a folder, what's open in it;
  3. `lists`: WC3 Maps, WC3 Editors (a map, a `wc3.bni`, a folder made or
     gone);
  4. `views`: the picture viewer (the picture, its `.bni`), the console
     (code: its functions; data: the map read anew).

  The server and the World Editor's process hear of it themselves
  (below); the extension doesn't pass it on.
- **A binary text or a piece is about to be read** (`stat`, `readFile`) →
  `disk.there`: not on disk → the same sequence at once, then
  FileNotFound.
- **A document opens, changes, closes** → `onOpen`, `onChange`, `onClose`
  → Open, Edit, Close to the server → its File report → `onFile`:
  problems, colours, a script's "generated" mark, the problems of a custom
  script's open pieces (`showPieceDiagnostics`). A report on a binary
  text closed meanwhile, or on a file deleted (`disk.gone`), shows nothing. Pieces never go to the server.
- **Typed in a piece** → put into its custom script (`putBack`), whose own
  change goes the way above; the custom script or the triggers changed →
  their open pieces follow.
- **A text a view shows changes** (saved or not) → that view alone: the
  trigger, AI, SLK, frames and settings pages, the model (300 ms), txt2's
  preview (120 ms), triggers as JASS and All Settings (300 ms), the
  console (60 ms, the function shown), the World Editor (the text sent to
  its process). Each listens for its own document only.
- **A page edits** → `WorkspaceEdit` on the text → the two chains above;
  never the file itself.
- **Saved:** `war3map.wtg` and `.wct` together (`PAIRED`); the disk's
  chain does the rest.
- **Workspace folders change** → `sendRoots`; the folders `disk.js`
  follows; the lists; the badges.
- **Build** (`wc3.build`) → the project's files saved → `wc3 build` → the
  output. **Test Map** (`wc3.testMap`; also the World Editor's button and
  Edit UI) → files saved → `wc3 settings` (the game's folder) →
  `wc3 test --no-start` → the game in a terminal; F5 the same with the
  debugger.

### What starts what: `wc3 server`

- **A burst of messages and disk events** (`Server::run`): disk paths
  together, each state once (`told`; a deletion again while the model has
  the file) → `handle` in turn → `update_watch`
  → `flush`: the waiting answers, the reports of what's dirty, then the
  queries, against the model as it is after the burst.
- **A path the system tells** (`Watched`; the World Editor's process too)
  → as its folder was named: macOS tells real paths, so a project opened
  through a link would hear of nothing.
- **`Workspace::disk_changed`**, in order: terrain usage, what a build
  made, the layers, names, object metadata dropped where the paths touch
  them → a `wc3.bni` or a folder a project names: everything read again
  (`sync_disk`) and stop → a game's archive or script: its game files →
  each path: a map read again, a source read again or gone; one open in
  the editor, or whose text is (`shadowed`), stays the editor's → a new
  `//! import`'s files.
- **A map written through `wc3map:`** (`Fs`) → `disk_changed` at once;
  the watcher's later word is the same state, dropped.
- **A binary text opens** (`wc3obj:`) → it stands for its file
  (`shadowed`), loaded or not yet: the code is in the model once.
- **A file opened** with the text the model has (a script clicked in the
  Explorer) → its highlighting alone (`Workspace::opened`): nothing else is
  read or checked again; another text → as an edit.
- **Close** → as it is on disk: nothing is read again; else the disk's text
  again, or, the file gone, the file's problems cleared. A file written
  again as it was changes nothing either.

- **An edit** → the file read again → names checked in it and in the files
  that name what it now declares otherwise (`Declarations::changed`); all
  files only when types, structs, modules or libraries changed. While it
  doesn't parse, what it declared when it last did stands. → what's unused
  or the same as another's over the whole project, from each file's
  `facts.rs` (found once, until that file is analyzed again). A check of
  the whole project goes in `Facts`, not in a walk of every file's text.

### What starts what: the World Editor's process

- **A frame of the page's** → `Session` → answers to the page; a change →
  the texts open in VS Code (`TEXT_OUT`), else on Save.
- **A disk change** (200 ms) → `Session::disk_changed`: the pieces' hashes
  → those changed and not edited here taken in, the rest said.

## Status

Open, in priority order (details in the sections below):

- **AngelScript (UjAPI) in the editor:** as-rs and AngelScript's own
  compiler (as-cpp, a worker per map) both check `war3map.as`; a compiler
  error on a line as-rs flags is hidden, one alone is a case as-rs misses.
  Registration and messages held against UjAPI's own parser
  (2026-12-23: the same on its examples and the map SSD).
  UjAPI otherwise has the lowest priority (2026-12-02): our own JASS VM
  and host bot give what it gives, inside a sandbox.
- **Refactoring a map with the tools** (an agent took Cursed-War-Reborn's
  deprotected script apart: its README, "Инструменты: опыт агента"; the
  steps reviewed 2026-12-20 by building each commit and comparing).
  Done: the stub dispatcher's default result (wc3-build `wcb__r_<type>`),
  `jass_state`'s `StringHash` and hashtables, `unused-function` only for
  functions of parameters (Fix no longer removes what a computed
  `ExecuteFunc` calls). Open:
  - *Checking a step* (what let the one real break through: the lift
    dropped `createFrame()` from `createArmyFrame`/`createHeroFrame`, 24
    buttons never made, `TalentsUI.hide` calling itself; `jass_state` ran
    with hashtables giving 0 and saw nothing):
    `jass_state … with` pairs renames now (by `anonymize=all` trees, in
    rounds, names alike but for underscores), leaves the build's
    machinery out (`si__`, `st__`, `sa__`, `f__`, `jasshelper__`,
    `wcb__`, and objects made of it) and pairs objects made alike by
    their calls: Cursed-War's step 3 (JassHelper's build against the
    lift's, 5 s) went from 2257 globals, 895/969 objects in one only to
    199 globals (the layout of arrays that changed: dynamic arrays as
    field arrays), 0 objects, 31 world calls (wrappers `ExecuteFunc`ed,
    `HideCLayer` twice, `initStructs`), and the broken step shows 11352
    globals, 203 world calls, the 64-deep `hide`. Struct instances are
    paired by making order and fields now (a shift, not every later one):
    the broken step reads `Button` 70/46 (24 only in JassHelper's),
    `Icon` 24, `uiElement` 74/50, `Vector2` 1848 only there, the rest
    renumbered and equal but for real changes (frame counters), 314
    globals in place of 11352; the right step has no instance apart. It runs `config`, `main`
    and some seconds only; `players: [0, 1]` gives it players (slot
    state, controller, name, the local player: Cursed-War's
    `libStartGame_init` runs through), `chat` what they type (its
    `-start` by player 0 at 2 s runs `startGame`: `GAME_START` true), but
    no spells, damage, leaving (both tools' work is the crate
    [jass-state](../jass-state), so the server can use it too). The game's
    own state too: wc3-run with `WC3RUN_STATE=<file>` writes what the
    map's script did in the game (`tests/state.sh`), `jass_state` takes it
    as `recorded`/`with_recorded`, so the host is checked against the
    game (BootyBay: what's left is races, starting units, mines, the
    host doesn't model). `jass_tree` reads a map's
    `war3map.j` strict (`this` a name) and takes `ExecuteFunc("F")`
    literals out with `anonymize=all`; it says "changed" alike for a
    call dropped from a body and a body only reshaped (`deallocate`). `project_build(compare: …)`: the
    semantic diff of two builds in one call.
  - *The build:* `onInit` order is JassHelper's now (wc3-build: modules'
    first, structs in libraries by `requires`, the rest as written, all
    before the libraries' initializers); across files "as written" is the
    order of `sources=`'s masks, each mask's files by path (done
    2026-12-21: `sources=src/first.j,src` puts one file first); a struct with an
    array member has `8191 / size - 1` instances now in the game's JASS
    (`[build] array_size=` for a modified game's bigger arrays); a method named by a string
    (`ExecuteFunc("s__S_m")`) is known to the lint by the name the build
    gives, and `F.name` / `S.m.name` are the strings (done 2026-12-21); a
    child can't give an inherited field its own default (the map's
    `allocateWithDefaults`).
  - *Lifting JassHelper's output:* a rule that lifts structs (`s__S_f[x]`,
    `sc__`/`sa__`/`st__`, dynamic arrays `s___X[base + i]`, `stub` with
    defaults, children) and sized global arrays (`s__X` + `// processed:`
    → `X[N]`), checking itself by a build and `jass_tree`: twice an
    agent's Python script did it, and dropped calls.
  - *`wc3 split` (done 2026-12-21, MCP `jass_split`):* the source stays
    unless said, JassHelper's marks and child structs told, every comment
    kept, the parts counted against the script. Cursed-War's 9b7b55d:
    functions left in `functions/` 342 → 2, in `vjass.j` 109 → 2.
  - *Rename (done 2026-12-21):* `jass_rename`'s `renames`, many names in
    one reading (873 of Cursed-War's in 2.4 s; one takes 1.3 s), all or
    none; `warnings`: a computed `ExecuteFunc` a name fits, strings left
    as they are; chains and swaps (`a → b`, `b → a`) in one call. The MCP
    server keeps the project's model between calls (files read again by
    time and size): `code_check` of Cursed-War 3.2 s, memory flat at
    ~230 MB over 30 calls (a model a call grew to 380 MB).
  - *MCP ergonomics:* done 2026-12-21: `code_check` `by_rule`/`by_file`,
    `code_fix` of the whole project, `only`/`exclude` (`style`), a diff in
    `dry_run`; `code_symbols` says it cut the list, `code_format` how many
    lines it looked at; `wc3 version` and MCP's `serverInfo` say the
    extension's version and the commit; `.mcp.json` written by
    project_new and the extension's New Project / "Write .mcp.json for AI
    Agents", naming `~/.wc3/bin/wc3` (`wc3 install`, run as the extension
    starts: a path that outlives updates); `tools/list` gives each tool's
    first sentence, `tool_help` the rest (67 → 27 thousand characters), a
    parameter a tool hasn't refused with the likely one; `code_move`,
    `code_cut` (a library out, what names it reported), `code_natives`
    (declarations of what's called and declared nowhere, types from the
    calls), `project_build(compare)`. Done 2026-12-22: parameters named
    alike (wc3-mcp README, Rules: `path` what a tool works on, `archive`,
    `dir`, `to`); every comment kept by Fix (a fix taking one out isn't
    made there), `code_move` (nothing moved else), `code_merge`'s
    `lost_comments`; `wc3 install` copies the extension's `bin/wc3-<system>`
    too (it copied only a program named `wc3`: `.mcp.json` named a
    `~/.wc3/bin/wc3` no one made), e2e `mcp-json`.
  - *Refactoring in the editor and MCP alike* (2026-12-22, plan: each
    refactoring once in `server/src/refactor.rs`, the Refactor menu
    (`refactor.*` code actions) and an MCP tool over it). Done: Move to
    File (`refactor.move.file`: a function, global, struct, interface,
    module, library or scope, native, type; a file of the code picked,
    or one made; greyed with why inside a library; refused outside
    `[code] sources=`; e2e `move-to-file`; MCP `code_move` the same);
    Extract to Function (`refactor.extract.function`, jass-rs `extract`:
    the lines selected, whole statements of one block, made a function
    above theirs: what they read its parameters, a value set and read
    after (or on a loop's next round) returned, a local only they use
    moved in; a name asked, `<function>Part` offered; greyed with why: a
    return, an exitwhen of a loop around, a local array, two values back;
    e2e `extract-function`; MCP `code_extract`; Cursed-War: 199 of 375
    random spans extract, 12 applied, no new error); Extract to Local
    (`refactor.extract.local`, jass-rs `extract_local`: an expression
    made a local, its type the expression's, set right above its
    statement; refused when it'd be made at another time: an and/or's
    right, after a call of its statement, an elseif, debug); Inline
    (`refactor.inline`, jass-rs `inline_at`: a local's reads made its
    value; a call made the function's value, `return e` alone, or its
    lines; at a function's name every call in the project and the
    function taken away; refused when meaning would change; parentheses
    by the operators' order, `and` looser than `or`; e2e
    `extract-local-inline`; MCP `code_extract_local`, `code_inline`;
    Cursed-War: 59 locals, 693 expressions, 76 calls, 238 functions
    inline or extract, 28 applied, no new error). Next: extract a
    constant, change a signature (every call, `ExecuteFunc` strings said),
    wrap in a library or scope with its `requires` worked out, Call
    Hierarchy (`code_calls`).
  - *Lint:* done 2026-12-21: `array-bounds` (an index written as a
    number or worked out of constants), `hidden-field`, `memhack`,
    `network-address` (off), unused private library/scope members (a
    costly `trigger X = CreateTrigger()` too: said, not removed), globals
    a build makes (`gg_rct_*`) said by `code_check`; `ExecuteFunc` of a
    local set to several literals, of a global by every value the project
    gives it. Done 2026-12-25: a counting loop's variable on its last
    round (Cursed-War's `WaitForPlayersUI`: arrays of 5 for 6 players),
    `ExecuteFunc` of a field or an array by every value given it, Fix
    leaving what a name made as the game runs may call (an empty
    `x_start` under `ExecuteFunc(id + "_start")`). Open: an index of a
    loop's variable and another (`TempTrans[pid * 7 + i]`); a
    concatenation with a variable (`talentId + "_start"`).
  - *Natives the game hasn't* (done 2026-12-25): the game compiles no
    script declaring one, and stays in its menu, saying nothing (seen:
    the same map with functions in their place loads). A build notes them
    (`Built.foreign`), Test Map and Edit UI refuse, naming them; not with
    `[test] command=` or `ujapi=1`.
- **Models:** editing (mdx-rs `edit`, wc3-mcp `mdx_edit`/`mdx_write`) and
  the viewer (`wc3 model`) have what Retera's Model Studio and
  WhiteoutFlakes' viewer offer for Warcraft III, but WhiteoutFlakes'
  renderer lighting (IBL, shadows, bloom, depth of field).
  A model in no project (`wc3.bni`) has a line over all the rest, Game:
  the folder its textures and sounds of the game come from, the last one
  chosen (else the first known), another picked there; one for all such
  views (`viewer::OUTSIDE`).
  The viewer's side panels (`webview/model.js`, `.side-panel`): Materials
  (geosets, layers with their texture's picture, texture animations),
  Textures (each its picture as drawn, file or replaceable, wraps, the
  materials using it; opened: the file beside the model or in the
  project, else the game's via `wc3.storage.openFile`), Sanity test
  (mdx-m3-viewer's, `webview/sanity/sanity.js`: its built page without
  the page, `window.mdxSanity`; run on the text as MDX, the viewer's
  `mdx` export: its MDL reader is older than ours; again on each change).
- **Extended declarations** (jass-rs `doc`): hover, `@rawcode`, `@color`,
  `@file`, `@frame`, `@pure`/`@effect` done. The game's declarations'
  descriptions are warraft.org's posts, asked for as they're wanted and
  kept on the editor's side (`extension/declarations.js`): the server
  says which of the game's names it looked up and hasn't (kind 137,
  each once, before the answer that wanted it); the editor gives those
  it keeps, asks the site for the rest together (`POST
  /api/declarations/lookup`, 500 names a request) and sends them (kind
  12, `server/src/declarations.rs`: jass-rs's base; the files that name
  one given other than before read again, every file's names checked
  again; a post's tags alone changed: nothing is); a hover that wanted one waits for it (3 s at most) and asks
  again. In the background (the start, each hour) the site's `GET
  /api/declarations/version`; only when it changed, the `rev`s of those
  kept, the changed asked again (`WC3: Check the Game's Declarations`
  now). `wc3 mcp` reads the kept file (`WC3_DECLARATIONS` when the editor
  starts it, else the newest `declarations.json` of the extension's
  storage in VS Code and its kin, for another MCP client). Not built
  in: one never asked for has no description, no post, no `@pure` (each
  `write`). A hover
  on one of the game's ends with a link to its post (its comments, what
  others found): `[warraft.org: Name, comments](…/post/<id>)`.
- **Low priority, needing research** (World Editor's own ways, found from
  Blizzard's maps): the minimap picture
  `war3mapMap.blp` (19/255 off on average, bluer on Northrend snow); the
  minimap icons `war3map.mmp` (World Editor's exactly in 96 of 108; the
  rest a pixel off along the playable area's shorter side near its ends;
  tried and worse: one scale, unrounded centring, size rounded down or to
  nearest).
- **The campaign editor:** the lowest priority (the work aims at
  multiplayer).
- **Test data:** `../maps` — Diablo III beta, The Castle, CruiserCommand,
  LastGuards, three-corridors, Edemium, NewKa (cJass, newer AdicHelper),
  LiA (protected), Castle Revival and Diablo Reforged (Reforged 2.0; files
  over 90 MB not in git), SSD (AngelScript). Every project builds with no
  error and its `war3map.j` checks clean as strict JASS (2026-11-29); a map
  with no triggers or code of the project keeps its own script.

## Projects

A folder with a **`wc3.bni`** is a **project** (as `Cargo.toml` makes a
Rust package); every file below it is read with its settings. A project
is one map. Code: `server/src/project.rs` (the manifest), `game.rs`
(`Lookup`), `glob.rs` (masks), `paths.rs` (links and completion),
`workspace.rs` (the model), `mapfs.rs` (maps as folders),
`manifest_keys.rs` (what each setting means), `test_map.rs`, `wgc.rs`;
`extension/project-new.js`, `project-settings.js`, `manifest-edit.js`,
`webview/settings.js`.

### Rules

- **The nearest `wc3.bni` wins:** in the file's folder or any above; a
  nested one starts its own project; a file with none uses the defaults.
  Settings apply to any file opened from under the project, in `sources`
  or not.
- **`wc3.local.bni` beside it is one person's own** (their game's folder),
  out of the repository. One rule: a section it has replaces `wc3.bni`'s
  of that name whole (every `[build]`; an empty section too); nothing is
  merged key by key, the replaced one isn't checked. Alone it makes no
  project. Read by `project::load` itself, so everything has it. What
  changes a setting writes into the file its section is in force from
  (`fileFor`, `file_of`). Choosing the game's folder when the project
  names games and none is on this computer writes `[project] game=` there
  (made, with its `.gitignore` line).
- **Every setting is optional:** an empty `wc3.bni` only marks the root.
  The format is BNI ([bni-rs](../bni-rs/README.md)); section and key
  names are case-sensitive; quote a value with a comma.
- **`[code]` is code, `[map]` is the map.** `root=` layers are everything
  the map is made of (anything that must know the map's top:
  `war3mapImported\icon.blp`, `Units\UnitFunc.txt`); `[code] sources` are
  scripts the build compiles, anywhere. Roots are part of the project
  (checked, hinted), so `sources` names only what's outside the map.
  Maps kept in the repository to take things from are neither.
  `sources`/`exclude` in `[project]` are an error saying to move them.
- **Folders are the way to work:** the aim is a map as files with no
  `.w3x` while it's made; a `.w3x` root is for a base map or a protected
  one. Code may live in a root beside what it goes with (a package), the
  root also among `sources`: the build never puts code (`.j`, `.zn`,
  `.lua`, `.as`) from a root into the map — only what the game reads as
  it is (`.ai`, `.pld`, a map's own `Scripts\common.j`/`Blizzard.j`). A
  map's script in a root is never a source.
- **No root may hold another** (inside, holding, the same; a map in a
  folder root too): read top down, one that meets a root above is left
  out, an error — else a file would be in two maps' layers.
- **Last found wins** (`Lookup`): every file the server reads for a
  project (`UI\WorldEditStrings.txt`, metadata tables …) through the
  `game=` folders, then the roots in order; any layer shadows any below;
  names in any case, `/` or `\`. Within a game folder: the folder's loose
  files first, then its archives in reverse of the game's order
  (`War3.mpq`, `War3x.mpq`, `War3xLocal.mpq`, the map's tileset's
  archive, `War3Patch.mpq`; missing skipped). The tileset's archive is
  `C.mpq` (the letter of the roots' `war3map.w3e`) of the highest archive
  that has one (War3x.mpq's), opened where it lies: its water, cliffs,
  splats over the base (Game.dll opens `%c.mpq` at priority 6, War3.mpq
  2, War3x.mpq 3, War3Patch.mpq 8). **Nothing the game's files say is built into the server**
  (weather and tileset names come from them: `names.rs`).
- **The map's game data set** (`game::data_set`, in `Lookup::open`: every
  reader has it): the tables are the ones a running game reads. A custom
  map's are `Custom_V1\…` in the game's archives (The Frozen Throne;
  `Custom_V0` before it), not `Units\…`: 498 objects of 1.26a have other
  values there (a tavern five heroes, not eight). As Game.dll picks it
  (`0x6f01f510`): the set `war3map.w3i` names (1 custom, 2 melee), else
  custom unless it's a melee map; a melee one's are `Units\…`,
  `Melee_V0\…` before The Frozen Throne. Over the folder's archives,
  under its loose files, higher `game=` folders and the roots. Reforged's
  are mods: `War3.w3mod:_Balance/Custom_V1.w3mod:`. No `war3map.w3i`, no
  set. The World Editor follows its own map info, saved or not
  (`Session::data_set_changed`). Not checked: what Blizzard's World
  Editor shows, a Reforged map in the game.
- **Resources are found as the game finds them** (wc3-build `resource`,
  `Game::find_resource`): the written extension dropped, the kind's tried
  in order, **the first found** wins across layers (a game `.dds` over a
  root's `.blp`); for one name the layers' rule stands. Textures `.dds
  .tga .blp`; models `.mdx .mdl`; sounds `.ogg .flac .wav` (`.ogg`'s place
  is a guess by Reforged 3.0.1's counts, 64013/6610/14). The editor's
  textures, models, cliffs, trigger icons, the sound editor's file check
  and the build's sound durations (FLAC `STREAMINFO`, Ogg's last page,
  to the millisecond as Reforged's WE) read so.
- **Patches by meaning** (`Game::read_patched`, bni-rs `patch`):
  `X.patch.txt` in any layer changes the editor file `X.txt` by keys — a
  modified editor's map (natives added to the GUI) needs only a root with
  its additions. Patches from the file's own layer and those above,
  lowest first (one below was a change to a file that layer replaces);
  no file anywhere: patches on an empty one. Only the files a reader asks
  for (`names.rs` `PATCHED`): `UI\TriggerData.txt`,
  `TriggerStrings.txt`, `WorldEditStrings.txt`,
  `WorldEditGameStrings.txt`, `WorldEditData.txt`; tables, binaries and
  scripts are read as they are (code needing natives declares them). The
  game never reads a patch, so a build leaves them out.
- **The game's scripts follow the same lookup, on purpose** (settled: no
  special cases): `Scripts\common.j`, `Blizzard.j`, `common.ai` are found
  like any file, so a root's own `Blizzard.j` replaces the game's for the
  whole project; breaking natives that way is the build's to catch. One
  file per game path. They get no diagnostics and a rename never touches
  them (the project's occurrences alone: a native's uses redirected, a
  hook; `rename.rs`); the game's archives are never written. Projects with the
  same `game=` and roots share them; a game file shared by projects with
  different `game=` is read with the game files of the project the last
  navigation came from.
- **Visibility is the game's:** a map script sees `common.j` and
  `Blizzard.j`; an AI script (`.ai`) `common.j` and `common.ai`, and of
  the project only itself; map scripts don't see AI scripts. Projects with
  different `game=` don't see each other. A file outside every project
  sees all files (AI kept apart the same way).
- **Code the game runs as it is is strict JASS, whatever any setting
  says** (the game knows no header), read with the game's files only:
  `war3map.j` / `Scripts\war3map.j` at the top of any map or root (however
  deep), a build's own, a map's `.ai` and `.pld`. A map's script is
  **generated** (WE's, JassHelper's, ours): a lens over its first line and
  ⚙ in the explorer say so; it can be edited (a hotfix), lost on the next
  build; a rename in it changes it alone, one elsewhere never reaches it.
  Other `.j` files are vJASS by default ([Languages](#languages)).
- **Inside a map, two cases** (`Workspace::lookup`, `scope`): a map that
  is a root goes through the **whole chain** (its `Scripts\Blizzard.j` is
  the project's own, unless a later root replaces it); a map that isn't a
  root (named nowhere or in `sources`) sees a **short chain** — the
  `game=` folders, then that map alone; its own scripts replace the
  game's for its files only, no diagnostics, seen by nothing else.
- **A missing folder is a warning,** the setting kept (a manifest shared
  between machines still loads).
- **Map writes are safe** (`mapfs.rs`): a write goes to a copy beside the
  map, which replaces it only when it reads back right (old files' bytes
  in place, new ones equal, none missing). Maps whose tables come before
  their files (some protectors) and the game's `.mpq`s are read-only.
- **Without a project and its game nothing is done** to a map (every
  action of its page off). Nothing watches: the page checks again when it
  shows and before every action.

### Reference: `wc3.bni`

```ini
[project]
game="C:/Games/Warcraft III"
game=../ujapi

[code]
sources=src,lib
exclude=**/old/**,test.j

[map]
root=base.w3x
root=../../multi_project_source
root=icons

[build]
name=release
out=release/map.w3x
uglify=1
```

| section | key | value | meaning |
|---|---|---|---|
| `[project]` | `game` | a path a line (absolute or project-relative) | a game folder; each over the ones before (a custom `Scripts/common.j` …) |
| `[reforged]` | `hd`, `de`, `locale` | 1/0, 1/0, four letters | a Reforged game folder's HD files, 2.0's Definitive graphics in HD's place, its locale (`ruRU`; the installed one by default): no other game has them, so they have a section of their own |
| `[code]` | `sources` | masks, comma-separated | the project's code, in every language; a plain path is a mask (`src`, `.`, `**/*.j`); may point outside (`../shared`). AngelScript: `src/war3map.as` is the map's `war3map.as`, `src/Scripts/a.as` its `Scripts\a.as` ([rules](#rules-of-the-map-built)) |
| `[code]` | `exclude` | masks | not code even inside `sources`; wins over it; roots untouched |
| `[map]` | `root` | a path a line: a folder, a map, or a file (a layer of itself: a `(listfile)`) | a layer whose top is the map's; each over the ones before |
| `[build]` | `name` | unique | a build ([Building a map](#building-a-map)); one unnamed is the default (`build/map.w3x`) |
| `[build]` | `out` | project-relative | the map written; `build/<name>.w3x` without it; never inside a root or `sources` (error) |
| `[build]` | `script` | `j` (default), `lua`, `as`, `jvm` | what's in the map's root, `war3map.<it>` ([Outputs](#outputs)); with your own `war3map.as`: `as` makes one script of both, `j` a `war3map.j` beside it; `lua`, `jvm` an error |
| `[build]` | `keep` | `war3mapMap.blp`, `war3map.mmp`, `war3map.shd` (one or more) | of what a build makes itself, the roots' own put in the map (a minimap drawn by hand); without it `.generated`'s, made anew |
| `[build]` | `uglify`, `inline`, `dead_code`, `string_hash` | `1`/`0` | wc3-build's options; `0` without |
| `[build]` | `array_size` | a number, from 2 | the game's `JASS_MAX_ARRAY_SIZE` (8192 without; some modified games have more): in the game's JASS an array sized past it but one is split, and a struct without a size that has array members has as many instances as their elements fit in one (`8191 / size - 1`, JassHelper's) |
| `[build]` | `compatible` | `1`/`0` | the map runs in any 1.26a: what its `assets.bni` makes is put in it; `0` without: wc3-run makes it |
| `[jass]` `[vjass]` `[zinc]` `[cjass]` `[lua]` `[as]` | `enable`, `strict`, `file`, cJass's features | [Languages](#languages) | a file's header sets the same keys |
| `[jass]` | `string_limit`, `concat_limit` | bytes, 0 none | `long-string`: 1023 a literal, 4092 a concatenation (vanilla; UjAPI and Reforged keep more) |
| `[as]` | `natives` | JASS files | what AngelScript's `Jass::` registers (default `common.j`, `common.ai`) |
| `[lint]` | a rule or group id | `off`, `warning`, `error` | [Lint](#lint); set twice: the last |
| `[fix]` | a fix's name | `1`, `0` (all `1` by default) | [Fixes](#fixes): what the Fix button makes |
| `[external]` | a tool's name | program and first arguments, BNI strings (`"wine","tools/ObjectMerger.exe"`; with a `/`: project-relative) | what `//! external NAME` runs |
| `[test]` | `build` | a build's name | what Test Map builds; the default without |
| `[test]` | `game` | a path | Test Map's game folder; the last `[project] game` with `War3.exe` without |
| `[test]` | `window` | `1`/`0` | `-window` (Reforged `-windowmode windowed`); default: a window on macOS/Linux, full screen on Windows |
| `[test]` | `ujapi` | `1`/`0` (0 by default) | 1.26a with UjAPI's original DLL (wc3-run's `-mod`; README there: "A mod's DLLs"): its natives (its `common.j` over the game's, in the editor too), the game's own VM; with a build of `script=as` or a `war3map.as` of the project's its AngelScript module too, which runs the map's `war3map.as`. The files: `extension/ujapi/` (`UjAPI.dll`, `UjAPI.mpq`, `Modules/AngelScript.dll`), put in the package by `publish.sh` from `../UjAPI`, never in git; `wc3 install` copies the three beside its own copy (`~/.wc3/ujapi/`); `WC3_UJAPI` a developer's folder; none of them: a warning at `ujapi=1`. A map whose script is AngelScript needs it: Test Map says so |
| `[test]` | `command` | program and arguments; `{exe}`, `{game}`, `{map}` filled | runs the game instead (default: 1.26a by wc3-run) |
| `[test]` | `map` | a map in the game's folder (`Maps\Melee\(2)HillsOfGlory.w3m`) | run instead of a build |
| `[test]` | `player1`…`player24` | `user`/`computer`/`observer`; `human`/`orc`/`nightelf`/`undead`/`random`; `easy`/`normal`/`hard`; `team:N`, `color:N`, `handicap:N` (50–100), `script:"AI\my.ai"` | slots (a `.wgc`) |
| `[test]` | `speed`; `fog`, `victory` | `0` paused, `1` 100%, `4` 400%; `1`/`0` | a `.wgc` |
| `[build]` | `vm` | `1`/`0` (1 by default) | how wc3-run runs the build's JASS: its own VM (jass-vm) or the game's; into the map's `war3map.bni` (all players the same, or they desync). wc3-run's features (`WC3RunVersion`, the replacements) are never a map's: ours to test, `WC3RUN_FEATURES` |

**Masks** (`glob.rs`): `*` part of a name, `?` a character, `**` any
folders (none too); project-relative unless absolute; any case; `/` or
`\`; one matching a folder or a map covers what's in it (`**/old` =
`**/old/**`; `**/war3map.lua` inside every map). `./src`, `a/../src` mean
`src`.

**Checks of `wc3.bni`** (BNI's own errors and lint, plus, at the exact
name or value): unknown section or key (warning); unknown dialect,
`dialect` empty or several (error), set twice (warning, first used);
a `sources` path missing, a mask matching nothing, an empty mask
(warning; an `exclude` matching nothing isn't); `game` or `root` empty or
several on a line (error), missing or not a folder / listed twice
(warning); a second `[map]` (warning: roots added); a `[build]` with two
names, a taken name, a second unnamed (error); an `out` inside a root or
`sources` (error, the build won't run); a flag not `1`/`0` (error); an
unknown lint rule or group (warning), a level not `off`/`warning`/`error`
(error); an unknown fix (warning), a fix not `1`/`0` (error).

**Paths in the editor** (`paths.rs`): every folder of a `game=`,
`sources=`, `exclude=`, `root=` value links (reveal in Explorer, else
the system's file manager); typing completes from the disk (folders for
`game`, files too for the rest; a mask up to its first wildcard).

### Reference: making a project, a map's page

- **New Project…** (a folder; the command, the WC3 Maps view): `wc3.bni`
  explaining each section, `root/` its root.
- **New Project from Map…** (`.w3x`/`.w3m`): the project in the map's
  folder; the map kept in `.backup/` as `YYYY-MM-DD_HH:MM:SS_<name>`
  (local time; `HH-MM-SS` on Windows); the project's copy `map.w3x`
  (`.w3m`) the lowest root, `root/` over it. Or, asked first, the map
  kept as it is: its own name (the built map's in `build/` too), the
  one root, the code in `src/` (MCP
  `project_new` `keep`). A map in `.backup/` or in a project makes none.
- Both write the game's folder into `wc3.local.bni` (this person's; in the
  project's own folder: into `wc3.bni`). A map in its author's AngelScript
  (`wc3 angelscript <map>`) gets `script=as` and `[test] ujapi=1`. A backup
  the same as one there already isn't made twice.
- Both write `.gitignore` lines it lacks (`.DS_Store`, `build/`, `.wc3/`,
  `wc3.local.bni`;
  from a map `.backup/`, and `map.w3x` when over 90 MB) and ask for the
  game's folder (one remembered, one another project names, another —
  checked: `War3.mpq`, `War3x.mpq`, `War3Patch.mpq` or `.build.info` — or
  later). MCP `project_new` does the same.
- **A map's page** (a `.w3x`/`.w3m` opened): a section per action (World
  Editor, Files, Names of the files, Map as a folder) and a notice of what
  it lacks with its fix: no project (Create Project), no or wrong game
  folder (Choose the Game's Folder… → `[project] game=`; Open wc3.bni),
  not a root (Add It as a Root), wrong roots (Open wc3.bni). An action
  clicked while something's lacking shows the notice again; a notice's
  button checks first.
- **Restore (listfile)** and **Deep search** never change the map: names
  found go into the project's `(listfile)`, a file root right over the
  map (`root="(listfile)"`, made beside `wc3.bni` when missing). A file
  root is a layer of itself; the layers' names are what each has and what
  every `(listfile)` among them names.
- **Convert to Folder** (MCP `map_to_folder`): a copy into `.backup/`
  first; the map's named files written into the folder root over it (file
  roots between passed over; none: `root/` made as `root=root` right over
  the map, under its `(listfile)`). Asked in the page in a dialog of its
  own: what will be done, then per existing file Overwrite / Skip ("the
  same for the others"; a skipped one keeps the folder's and still leaves
  the map). Written files leave the map and their names its `(listfile)`;
  the map keeps only nameless files. An emptied `(listfile)` goes (file
  and `root=`); an emptied map goes to the trash with it.

### Reference: Test Map

As World Editor's: the build (`[test] build`, else the default) copied
into the game's folder as `Maps\Test\WorldEditTestMap.w3x` and the game
run with it (`War3.exe -loadfile …` in its folder, not waited for); a
script with errors isn't run. Started by `wc3 test` or MCP's `test_map`
(`test_map::start`), its output (wc3-run's log) goes to
`wc3-test-map.log` in the system's temporary folder, and it's watched for
3 s: one that ends failing by then (an AppImage that can't mount, no
Game.dll) is an error with its last 20 lines; the editor runs it in a
terminal instead (`--no-start`), its output there. `wc3 test [name] [--project <path>]`
(`--no-start`: built and copied, what starts the game printed as JSON:
`test_map::prepare`), the
button in the title of every file of a project (`wc3.inProject`: a
`wc3.bni` above the active file), the World Editor's Test map (saves
first). **Edit UI** (`wc3.editUi`, the button beside Test Map;
`extension/ui-editor.js`, `webview/ui-editor.js`): Test Map with wc3-run's
layers view (`WC3RUN_LAYERS`) and the editor's port (`WC3RUN_INSPECT`),
and a tab of the game's frames: a tree (a search, the shown ones only),
the selected frame's points, size, visibility, text and textures (a
backdrop's background and edge, a texture region's file, a sprite's
model) changed in the
game as they're edited (the game's own functions), its art, and the
code of the changes (JASS `BlzFrame*`, FDF; a frame with no name by
`BlzGetOriginFrame` when it's one: the command buttons, the items, else
by `BlzFrameGetChild` of what it's in), a
frame's changes undone;
a frame clicked in the layers view selected in the tab, one selected in
the tab lit there, the selected one dragged there moved, or resized by its corners'
or sides' handles (its points and size, a change of the tab's). The MCP server's `ui_*` tools ask the same session
through the extension's bridge (`bridge.js`: `ui.start`, `ui.frames`,
`ui.set`, `ui.undo`, `ui.shot`, `ui.click`, `ui.select`, `ui.code`;
`ui.start` answers once the map's own interface is there). Checked by e2e
`edit-ui` by itself (no variables to give): the game runs out of sight,
its map built with `press_key=0` (else it waits for a key after loading,
its frames the loading screen's), the mouse in the layers view asked for
by frame (`UiEditor.gesture`).

- **Which game:** 1.26a (`Game.dll` 1.26.0.6401 by its
  `VS_FIXEDFILEINFO`) by wc3-run on every system (`wc3 run War3.exe
  -loadfile <map> -window`; the folder needs no War3.exe: Game.dll and
  Storm.dll beside the archives): a map tested the same everywhere, by our
  VM, with its debugger. Another version: on Windows it runs itself
  (`War3.exe -loadfile`), elsewhere it's said, not run ("Game.dll
  1.27.0.52240; Test Map runs Warcraft III 1.26a"). The original on Windows
  to compare: `command="{exe}","-loadfile","{map}"`.
  Reforged (`_retail_/x86_64/`) runs itself on macOS and Windows (`Warcraft
  III.app` / `.exe` with `-launch -loadfile <map>`), the map in the user's
  maps (`~/Library/Application Support/Blizzard/Warcraft III/Maps/Test`,
  `Documents\Warcraft III\Maps\Test`; `test_map::reforged_in`,
  `map_path`); it asks for a Battle.net login first. No Wine
  (2026-12-01: no installers' windows; `command=` runs anything else).
- **No folder:** the extension asks (Choose Folder…), checks it the same
  way (`wc3 settings`) and writes it only when it's the game: `[project]
  game=` when none, else `[test] game=`.
- **wc3-run is in `wc3`** (`wc3 run <folder> [arguments]`, decided
  2026-12-21): nothing else to install or find. `test_map::launch` starts
  the program it is in (`own_run`, said by `wc3`'s `main`), or a
  developer's build in `WC3_RUN`. The player's settings (graphics, the
  game's own options) are the launcher's (`wc3_run::user`). The launcher
  has the same library in it, for who plays with no VS Code.
  - macOS: the program is linked as wc3-run is (`cli/build.rs`). The arm64
    half has no game (the guest needs the low 4 GB): its `wc3 run` starts
    the x86-64 half under Rosetta 2.
  - Linux: built for glibc (2.26; VS Code asks for 2.28), not static musl:
    the game loads Vulkan, Wayland and X11 as it starts. It needs glibc
    alone, so the language backend starts in a container or over SSH too:
    ALSA's functions find libasound.so.2 at their first call
    (`server/linux/asound.c`), and `package-linux.sh` checks what's needed.
- **A game configuration** (`.wgc`, `wgc.rs`; ChiefOfGxBxL's
  WC3MapSpecification `GameConfiguration/1.md`, XGM's "wgc file format"):
  with any of `player<N>`, `speed`, `fog`, `victory`, Test Map writes
  `Maps\Test\WorldEditTestGame.wgc` beside the map and loads it instead:
  the slots without a lobby (no slots: Player 1 a user of a random race).
- **From the editor** the game runs in a terminal of its own ("Warcraft
  III", `extension/debug.js`): wc3-run's log there, closing it ends the
  game.
- **Debug the Map** (F5 on a JASS/Zinc file, or a launch configuration of
  type `wc3`, `project` its folder): Test Map with `WC3RUN_DEBUG=<port>`,
  the extension's debug adapter (Debug Adapter Protocol, inline) listening
  there. Breakpoints in `.j`/`.zn` files, continue, step over/in/out,
  pause, each frame's variables; they're our VM's (wc3-run's "Our JASS
  VM"): a map built `script=jvm` has its sources' files and lines, one
  built otherwise has `war3map.j`'s.

### Reference: `[external]`

A build runs each `//! external NAME args` and `//! externalblock
[extension=x] NAME args` … `//! i line` … `//! endexternalblock` on the
map it wrote, in order, as JassHelper: `[external] NAME=`'s program and
arguments, then the map's path, the lookup paths (`;`-separated, `/` for
`\`: project folder, roots, game folders) and the directive's arguments;
a block's `//! i` lines are the tool's input, or the file `$FILENAME$`
names (with `extension=`); run in the project's folder. A non-zero exit
fails the build with its output at the directive's line; other output is
a note. Code alone (no `[map]`) makes no map: an error.

### Reference: settings pages

- **All Settings** (`wc3.allSettings`, over `wc3.bni`): `wc3.bni` with
  every setting, read only, beside it (`manifest_keys::full`): each
  section's keys in order (languages', every `[lint]` rule,
  `[external]`), set ones as written, the rest at defaults (a non-value
  default such as `locale` and per-value keys commented out); which are
  defaults is said by inlay hints. Follows the text as typed.
- **Project Settings** (`wc3.projectSettings`, the gear): `[project]`,
  `[map]`, `[code]`, each `[build]`, `[test]`, `[icons]` on one page, each
  with what it does and its default, edited there (folder dialogs, lists,
  builds added/removed), Test Map's state over it (game folder, version,
  runner, ready or what's wrong, Choose Folder…, Test Map). Another way to
  edit the text: each change goes into `wc3.bni` as made (comments and
  order kept: `manifest-edit.js`); the page follows the text. Help and
  `wc3.bni` hovers come from `manifest_keys.rs`; `wc3 settings [--project
  <path>] [-]` gives it with `test_map::status` as JSON (`-`: the settings
  in force on stdin). A section of `wc3.local.bni` is marked so and
  changed there. Languages, `[lint]`, `[external]` stay in the text.

### Reference: the project model

`workspace.rs` keeps every file of every project in memory and analyzes
them all (the Problems panel shows the whole project).

- **Projects:** every `wc3.bni` under the workspace folders, and the
  project of any file opened from elsewhere.
- **Files:** `sources` less `exclude`, everything in the roots,
  `wc3.bni`, the strict program's files (`[jass] file=`); known extensions
  only (`.j .pld .ai .zn .lua .as .angelscript .bni .slk .wts .trg`) and
  the `.txt` files that are BNI (a map's `war3map*.txt`, the game's by
  name, in any case: `BNI_FILES` in `document.rs`, the same as the
  extension's `bni-names.js`, which sets a `.txt` opened as plain text to
  BNI (`package.json` names only `wc3.bni`: its names match exactly); not
  `HelpStrings.txt`, captions, licenses, `config.txt`). Hidden folders
  skipped; a nested project owns its files.
- **Game files** at the path found: on disk or inside an archive
  (`War3Patch.mpq/Scripts/Blizzard.j`, read-only).
- **Maps** that are roots, in a root folder, or matched by `sources` are
  read like folders (`Main.w3x/war3map.j`): files its `(listfile)` names
  with a known extension, the map script under the names the game looks
  for (`Scripts\war3map.j`, `war3map.j`, `war3map.lua`; `war3map.j` beside
  `Scripts\war3map.j` is never run, not loaded), and the game's own files
  it carries, found by the game's full list (`war3.listfile.txt`).
  Nameless files (protected maps) are shown in `_unknown` as
  `File00000123.mdx` (block number, kind guessed from data; an encrypted
  one by the key found from its data), read-only. A map saved again is
  re-read; one that can't be read adds nothing.
- **`wc3map:`** shows a map as a folder (read, write, rename, delete, make
  folder; an empty folder lasts until the server stops: MPQ has none).
  Writing one file doesn't make others look changed.
- **Text:** an open file's is the editor's; others are read from disk as
  UTF-8 with invalid bytes replaced; closing goes back to disk text.
- **Files changed, one way in:** the chains are in "What starts what".
  Nothing in the extension but `disk.js` makes a watcher: a listener joins
  a step (`disk.on`), a file outside the workspace is followed while shown
  (`disk.follow`), one about to be opened is looked at (`disk.there`).
  E2e: `files-one-way`, `lists-and-outside`, `custom-script-gone`.
- **Disk:** the server watches workspace folders, projects, sources and
  `game=` folders itself. A changed source (not open) or map is re-read;
  in a game folder only its four archives and `Scripts/common.j`,
  `Blizzard.j`, `common.ai` matter; a changed `wc3.bni` reloads and
  re-analyzes everything, and so does a folder a project names
  (`sources=`, `root=`, or one above it) made or removed ("source path
  'src' does not exist" goes when `src` is made; other folders, a
  build's, change nothing).
- **Cost:** parallel; 25 MB of JASS (60 `Blizzard.j`s) loads in ~0.2 s.
- **Read once a version:** a `Document` (made with `Document::new`, its
  text changed only through `apply`) finds each reading of its text when
  first asked and keeps it until the text changes: its lines
  (`lines`), BNI as its file is read (`bni`: triggers' and AI files'
  calls with their own syntax, a game's `.txt` as the game), a trigger's
  (`trigger`), a map's triggers (`triggers`), SYLK (`slk`), txt2
  (`txt2`). The analysis and every query of the version read the same:
  hover, references, completion, the trigger editor's views (the
  project's `.trg` files each read once, not a query), text forms' hints,
  hover and colors. A file's blocks come with its analysis
  (`blocks::Blocks`). A trigger's problems checked against the editor's
  data (`trigger_checked`) are kept by the data's reading
  (`Names::triggers_id`, a number per load: a reloaded project's are
  checked again). What the trigger files a file sees declare (their
  globals, their triggers' names) is the workspace's `project_triggers`,
  kept by the files' ids and `Document::revision`s, without the file
  itself: its own edits keep it. Read again per query only what isn't the document's
  text: an edit's new text, a `.wtg`'s slices (a document each, per
  query).

## Languages

One rule for every language: a section of `wc3.bni` per language, its
keys set for the project there and for one file in its header. Code:
`parser_rs::settings` (sections, headers, tokens: `highlight`, `stray`,
`suppressions`), `Project::file_settings`, `jass_rs::Dialect::of`,
`analysis::suppress`, `parser_rs::expand` (macros and includes, every
token's source), wc3-build's `preprocess`, `cjass`, `cjass_syntax`,
`cjass_lib/`; the editor's `analysis::textmacro_expansion`.

### Rules

- **A file's language is its extension:** `.j` JASS's family (`.ai`,
  `.pld` too), `.zn` Zinc, `.lua` Lua, `.as` AngelScript. vJASS has no
  extension of its own (it's written in `.j`). A `.j` file is read in the
  richest JASS enabled for it: strict when `[jass] strict=1`, else vJASS
  when `[vjass] enable=1` (the default: Reforged's WE has JassHelper),
  else jass-vm. Zinc is on by default (`.zn`, `//! zinc`). cJass's
  features apply over JASS, vJASS and Zinc alike.
- **Code the game runs as it is is strict JASS by its path** (a map's
  `war3map.j`, `.ai`, `.pld`, a build's output), whatever any setting or
  header says ([Projects](#projects)).
- **A language off isn't analyzed:** its files say only their header's
  problems, a block of it inside another (`//! zinc`) is an error; a
  build still builds it (a project moving off a language relies on the
  build). vJASS, Zinc and cJass need JASS: with `[jass] enable=0` they're
  off, and an `enable=1` of theirs is an error. `[jass] enable=0` turns
  off the project's sources, never the game's `common.j`/`Blizzard.j`.
- **Headers are known before parsing:** a file's settings are defaults <
  the nearest `wc3.bni` < its header (comments at its top before code, one
  `@section.key=value` a line in the file's comment: `// @vjass.enable=0`,
  `-- @lua.enable=0`). Files parse in parallel in any order, so nothing
  one file says changes how another reads, and nothing mid-file changes
  the meaning above it; code needing other settings goes in its own file.
  One function gives a file's settings: server, build and MCP never read
  a file differently.
- **Scopes:** `file` keys may be set in a header; `project` keys (`[jass]
  file=`, `vm=`, `[map] root=`, `[build]`, `game=`) in a header are an
  error saying so. Unknown section or key, bad value, a key twice in a
  header: an error at its line. `// @jass.enable=0` leaves a file out
  (as `@ts-nocheck`).
- **Header settings are tokenized** (`@section` a decorator, the key a
  property, `.`/`=` operators, the value a number or enum member); the
  same text below the first line of code is a comment with an inlay hint
  that it sets nothing. A value is one word; a comment may follow.
  `//! import`, `//! zinc`, `#include` stay the language's tokens.
- **Lint suppressions stand anywhere** (they filter, don't change
  reading; as ESLint, `# noqa`, `NOLINT`): `// @lint.rule=off` in a header
  for the file; `// @lint-ignore rule[,rule]` at a line's end for it,
  alone on a line for the next. One suppressing nothing is a warning
  (`unused-lint-ignore`), so is an unknown name. A group suppresses its
  rules; parse errors aren't suppressed; problems told by neighbours (an
  unknown name) are. Order: header `@lint.rule` > header `@lint.group` >
  project `[lint]` rule > group > the rule's default.
- **Includes put text in place** (`//! import`, cJass's `include`,
  anywhere, inside a function too, as C's `#include`). A **unit** is a
  file nothing includes: read with its includes in place; an included
  file isn't read alone, its problems said in it with where it's included,
  what it declares the unit's and seen after the include. Included in two
  places: read in both (as clangd), each diagnostic said once. An included
  file is read in its includer's settings; its header's reading settings
  (`*.enable`, `jass.strict`, cJass's features) must agree, else an error
  at the include; its lint settings stand for its lines. A changed
  included file re-reads its units; a cycle is an error naming it (`c.j →
  d.j → c.j`), each file of it a unit saying it; `#guard` includes once.
  `//! import` is found as a build finds it (beside the file, else the
  project root; a build also the game's files): a file of the project
  wherever it is, its folder watched; one leading nowhere a warning.
- **One macro engine** (`parser-rs` `expand`) for editor and build alike:
  the lint reads exactly what the build writes. Order: cJass's
  preprocessor first (when on), then JassHelper's textmacros, the two maps
  composed (`Mapped::compose`); then cJass's syntax translated to jass-vm
  and vJASS as AdicHelper does (after macros: a macro may make it; a
  `//! zinc` block left as it is).
- **Every token knows where it's from** (written in a body or an
  argument, and the expansions that made it: clang's spelling/expansion
  locations). A problem wholly from a macro's body is said once at the
  body ("in what textmacro X makes") with each use as related information;
  one with any argument token at the use ("in the expansion of X
  (file:line)"). Names made by macros are where written
  (`written_symbols`: cJass's `nothing F() { }` declares `F`), so
  navigation, rename and overloads (`Workspace::called_overload`) work
  through them; a body's names are the macro's. Limits on nesting and
  size: a diagnostic, not a hang.
- **A cJass feature used while off is an error naming it** with a quick
  fix turning it on (rustc's feature gates): a file that doesn't read is
  read with every feature on (`cjass::features_used`), each used feature
  that's off said where first used with its count; the fix writes `//
  @cjass.enable=1` or `// @cjass.<feature>=1` in the header; with cJass
  off, only its first. A feature's key wins over `enable` (as a rule over
  its group). Each feature is tested over each base it applies to, not
  every combination.
- **A map's custom script with cJass on is one text** (the header and each
  enabled trigger's text in the trigger editor's order, as AdicHelper
  reads the script whole); problems said in the piece they're in.
- **No compatibility** (version 0): `[jass] dialect=` and `// @dialect`
  are gone, now unknown keys like any other.

### Status

- `define private` is the file's, not its library's alone.

### Sections

`[jass]`, `[vjass]`, `[zinc]`, `[cjass]`, `[lua]`, `[as]`.

| section | key | scope | default | meaning |
|---|---|---|---|---|
| any | `enable` | file, project | `1`; `[cjass]` `0` | the language is read |
| `[jass]` | `strict` | file, project | `0` | strict JASS, exactly the game's ([jass-rs](../jass-rs/README.md#strict-jass-and-jass-vm)); off: jass-vm |
| `[jass]` | `file` | project | — | with `strict=1`, one a line: the files of the one program the game runs, glued in order (`jass_rs::strict::check`); `strict=1` without any is an error, as is vJASS, Zinc or cJass on with it |
| `[jass]` | `vm` | project | — | how wc3-run runs the map's JASS: left out or `1`, its own VM (`war3map.j` compiled as it loads, or the `war3map.jvm` of `[build] script=jvm`); `0` the game's VM (`vm=0` in `war3map.bni`). It doesn't change what's built |
| `[jass]` | `string_limit`, `concat_limit` | file, project | 1023, 4092 | `long-string` |
| `[as]` | `natives` | project | `Scripts\common.j`, `Scripts\common.ai` | JASS files (the map's roots, then the game) whose natives and globals are `Jass::` (UjAPI's: `AS\Native\common.j`, `AS\Native\UjAPI.j`) |
| `[cjass]` | a feature (below) | file, project | `enable`'s value | that feature on or off |
| `[lint]` | a rule or group | file, project | the rule's | [Lint](#lint) |

**AngelScript's checks.** `war3map.as` (else `Scripts\war3map.as`; one
script run, the order wc3-run gives UjAPI's AngelScript.dll) is built by AngelScript's own compiler ([as-cpp](../as-cpp), 2.40, the same
on every system) as its files are edited, unsaved text too: problems in
each file (rule `as-compiler`). as-rs's lint beside them at once, told the
map's types (natives', add-ons', its files') where AngelScript's parser
asks; a file's types changed: the map's other files read again. With `script=as` the compiler is told what a
build makes beside it (`Workspace::made_beside`, declarations alone). **A
compiler error on a line where as-rs says one is left out** (one problem,
said once, ours); a compiler error alone is a case as-rs misses. The
compiler runs in a process per map (`wc3 as-worker`, as rust-analyzer's
flycheck): natives kept registered while their files stay the same
(~0.2 s for UjAPI's 3900), registered again when one changes; killed and
restarted when a newer text comes; a crash said in `war3map.as`; results
come as an event, the server not kept waiting. An `#include` is the map's
file beside the one it's in (`..` a folder up), else from the map's root
(`angelscript::include_places`; the map's files are the roots' and the
sources', [rules](#rules-of-the-map-built)): AngelScript.dll has the first alone,
wc3-run's fix of it both. It's a link to the file, highlighted as a
directive. What's
registered is UjAPI's, held against its parser (as-cpp README, "Held
against UjAPI").

### Reference: the editor and macros

- Hover on a `//! runtextmacro`: the macro, where it's defined, the lines
  it makes; on a `define` use: its expansion. **WC3: Expand Macros**:
  the file as its macros make it, beside it, read-only, following edits
  (`wc3expanded:`, `QUERY.CONTENT` "expanded"). A `define`'s body
  highlighted; definition, references and rename of a macro.
- A file declaring textmacros changed: their users are read again.
- Checked as written: a `define`'s syntax and body, unused parameters, a
  use of no macro, a redefinition, an ambiguous overload, recursion,
  cJass's scoping (`private` in a library or scope, `setdef`/`undef`,
  `#if`).
- What cJass's preprocessor does: `include`, `#guard`; `define`, `setdef`,
  `undef` (arguments, overloads, `<names>`, blocks, `` `a` ``, `##`); the
  predefined macros; `#if`/`#elseif`/`#else`/`#endif`; `#error`; `enum`.
  Its syntax: `;` and `\`, `{ }` blocks (`if` without `then`, `else`,
  `else if`, `loop`, vJASS's blocks, functions, methods), `whilenot`, `do
  { } whilenot`, `type name(args) { }`, `++`/`--`, `*=`/`/=`, several
  variables in one declaration.

### cJass's features

cJass (the sections below: its manual's, AdicHelper's `cJass Manual.html`,
in Russian <https://warraft.org/post/6b1ec3d18c6b52abea0696f0>) puts itself into every
dialect, so `[cjass] enable=0` by default; on, every feature is on unless
its key turns it off. What jass-vm already reads has no key: `call`,
`set`, `local` left out, locals anywhere, `!`, `&&`, `||`, `+=`, `-=`
(2.1, 2.2, 2.3.2's first two, 2.3.3).

| key | manual | what |
|---|---|---|
| `declarations` | 2.2 | several variables in one declaration (`integer i = 7, j, k`) |
| `increment` | 2.3.1 | `++`, `--`, prefix and postfix |
| `assignment` | 2.3.2 | `*=`, `/=` |
| `blocks` | 2.4 | `{ }` for `loop`, `if` (no `then`), `else`, `elseif` and vJASS's blocks |
| `whilenot` | 2.5 | `whilenot`, `do { } whilenot`, `do` for `loop` |
| `functions` | 2.6 | `type name(args) { }` functions and methods |
| `line_end` | 2.7 | `;` between statements, `\` joining a line to the next |
| `macros` | 3.1–3.6, 3.8 | `define` (block forms, `<names>`), `private`, `setdef`, `undef`, arguments, overloads, `` ` `` and `##` |
| `predefined` | 3.7 | `DATE`, `TIME`, `COUNTER`, `DEBUG`, `FUNCNAME`, `WAR3VER` |
| `include` | 4.1 | `include "file"`, `#guard` |
| `conditional` | 4.2 | `#if`, `#elseif`, `#else`, `#endif` |
| `error` | 4.3 | `#error "message"` |
| `enum` | 5.1 | `enum { }`, `enum (name) { }`, `enum ... endenum` |
| `stdlib` | 6 | cJass's library by `include` (`cj_types`, `cj_typesEX`, `cj_order`, `cj_print`; not `cj_antibj_base`) |

### cJass's library

`include "cj_types.j"` etc. finds the project's own file of the name
first, else AdicHelper's own `lib` as it ships (wc3-build
`src/cjass_lib/`: `cj_types`, `cj_types_priv`, `cj_typesEX`,
`cj_typesEX_priv`, `cj_order`, `cj_print`), read as any file.
`cj_antibj_base.j` is left out, including it an error saying why (its
replacements of `Blizzard.j`'s names are written in, so a project's own
`Blizzard.j` makes them wrong). The library is the reference: each file
reads clean (`every_library_file_reads_clean`). What that took
(AdicHelper's behaviour):

- comments and empty lines in a `define { }` block; a space before a
  macro's parameters (`F (a) = ...`); `<text>(a, b) = ...`, overloaded
  by argument count; a value going on past `\`, a `//` comment after it;
- `define private` in a `library`, `scope`, `struct`, `module` or
  `interface` (closed by its `end...` or `}`): outer macros of the name
  hidden there, back after (3.6);
- `type array a, b`: both arrays;
- `/* */` comments' lines left as they are;
- the string formatter `cj_print.j`'s macros feed:
  `!@@s"format"!@@a"types"..."@arg@arg... !@@e`, as `AdicHelper.asm`
  reads it. Each `%` or `^` is the first type its name starts with, of
  `^name^=template` (the library's, then `cj_sprintf_argTyp_User`'s, then
  the error types, whose empty name fits any); `\%`, `\^` the character;
  a template's `<`/`>` a string's end/start, each `$` the next argument.
  The result is read for macros again (`#s`). Joined literals are one
  (`"a" + "b"` → `"ab"`, empty ones dropped). An unknown type or missing
  argument: an error at the call, with AdicHelper's text
  (`(***unknown type***)`).

A user's kinds (manual 6.3.2):

```jass
setdef cj_sprintf_argTyp_User = "^u^=<GetUnitName($)>^xy^=(<R2S(GetUnitX($))>, <R2S(GetUnitY($))>)"
s = sprintf("%u at %xy", a, b, b)   // GetUnitName(a) + " at (" + R2S(GetUnitX(b)) + ", " + R2S(GetUnitY(b)) + ")"
setdef cj_sprintf_argTyp_User =
```

**Newer AdicHelper** (past 1.4.1.5, its source; seen in maps' built
`war3map.j`): `enum{` with no space; `type name[]` an array; an element's
or member's increment (`a[i]++`, `list[i].key--`); `type name[N]` vJASS's
sized array, `type array name[]` the brackets dropped; `thistype this` a
local without `local`; `if c` alone on its line gets `then`
(`f(x)then`, a `/* */` before it seen as `then`). And as JassHelper: an
interface method's parameter its type alone (`takes agent returns
nothing`); any of `endstruct`, `endinterface`, `endmodule` ending a type.

## Building a map

A build makes the map's script and the map out of everything a project
has: `wc3 build [name] [--project <path>]`, **WC3: Build Map…**, MCP
`project_build`. Code: `server/src/build.rs` (the build, `strict_check`),
the crate `wc3-build` (the IR and every step: its README has the
modules and tests).

### One model, several outputs

```
 this toolchain's JASS ─┐
 vJASS ─────────────────┤                          ┌─▶ JASS, as the game reads it
 Zinc ──────────────────┼─▶ the IR ─▶ checks ─▶ ───┼─▶ AngelScript (UjAPI)
 triggers (.wtg, .trg) ─┤                          └─▶ Lua
 custom script (.wct) ──┤
 the map's data ────────┘
```

- **The IR keeps what's object-oriented** (libraries, structs, methods,
  interfaces): only the JASS output lowers structs to arrays and an
  allocator; AngelScript gets classes.
- **The map's data is code too, made into IR nodes, not JASS text**:
  `war3map.w3i`'s players, forces, alliances, start locations, fog, sky,
  weather, music; `.doo`'s units, items and drops, destructables code
  names; `.w3r` regions with weather and sounds; `.w3c` cameras; `.w3s`
  sounds; `.wtg`/`.trg` variables and triggers; `.wct`. Every output gets
  the same tree.
- **One set of checks** for editor, build and MCP: same rules, `[lint]`,
  messages.
- **Checked against real maps by what each part does (its calls), not
  byte for byte;** taking a map's files into a folder doesn't change what's
  built.

### Outputs

- **`[build] script=j|lua|as|jvm`** (`j` without it): what's in the
  map's root, `war3map.<it>`, alone; every source goes through the IR to
  the one asked; nothing written twice. `jvm`: wc3-run's VM's program
  alone, no `war3map.j`: the program carries the declarations of the JASS
  made of the same code (`Program::script`), which wc3-run gives the game
  as the map's `war3map.j` (the map runs on wc3-run only; `vm=0`
  with it is an error). A Lua map gets
  `war3map.lua` and the Lua flag of `war3map.w3i` (1.31's layout; an
  older one is told so).
- **JASS, as the game reads it:** functions sorted topologically by
  calls; cycles go through `TriggerEvaluate` with arguments and result in
  per-function globals (JASS runs one thing at a time: no race). `main`
  and `config`, declared any number of times, merged; map-initialization
  triggers run after every `main` (as WE's `RunInitializationTriggers`).
  `set`, `call`, `local`, `takes nothing returns nothing` written; locals
  at the top, globals in `globals`. **Every build reads its `war3map.j`
  back as strict JASS** (game files only) and says what doesn't read as
  its own errors (`strict_check`).
- **AngelScript, for UjAPI** (decided with UjAPI's author, 2026-11-24):
  natives in `Jass::` (`Jass::CreateUnit`); each `handle` type a global
  type, a `uint`, empty `nil`; `'hfoo'` as in JASS; `integer`, `real`,
  `boolean`, `string` → `int`, `float`, `bool`, `string`; no `code`:
  UjAPI's funcdefs `void CallbackFunc()`, `bool BoolexprFunc()`, `function
  F` → `@F`. UjAPI ships no `Blizzard.j`: the used part is tree-shaken and
  written in AngelScript. The script (`war3map.as`, entries `void main()`,
  `void config()`) runs after natives are set up, so a global's initial
  value may call them. Arrays: a `WC3::<T>_array` class per element type
  the build writes, indexed as JASS (any index reads, unset = empty value,
  grows). **A struct is a class, its value a handle** (`S@`, 2026-11-25);
  where vJASS uses it as an integer (`SaveInteger(ht, k, 0, this)`,
  `S(LoadInteger(...))`) its number goes through its family's table, `0`
  is `null` (`thistype(0).next` an error). `ExecuteFunc(name)` is a direct
  call when the name is known before the game runs (literals, `+`,
  constants of them); else left and an error, the map written anyway (`wc3
  build` exits 2).
- **Lua:** natives and `Blizzard.j` as the game's Lua gives them (not
  written again: `bj_` globals are the game's).
- **Code alone** (no `[map] root`): only `build/war3map.<ext>`; `main` and
  `config` are the code's.

### vJASS and Zinc

The most used of each first, then what maps need; now all of
JassHelper's manual (wc3-build README). Zinc goes into the same IR.

### Rules of the map built

- **The map's files** are the roots' (last wins) less the project's own:
  patches, `.trg`, the code, `wc3.bni`, maps inside a root folder, and the
  script (made anew; a `Scripts\war3map.j` dropped: the game would take it
  first). Code in a root isn't copied, only built.
- **The script** is the map's part from the files the lookup finds; the
  triggers from the project's `.trg` files when any (by path order; map
  globals in `InitGlobals`, a file's private ones by the file), else the
  roots' `war3map.wtg`; the `war3map.wct` (header, and a custom-text
  trigger's code found by name in `war3map.wtg`); the project's code in
  the dialect its settings give, as the editor reads it (a language off
  still builds). Built from `.trg`, the map gets `war3map.wtg` and
  `war3map.wct` made of them.
- **The archive:** always a new one (the base's table sizes and
  protection aren't the build's) behind an `HM3W` header (name, flags,
  players from `war3map.w3i`: the human ones, as World Editor counts them in
  every one of Blizzard's maps). The first root a map → its files no name
  is known for (a protected map's) carried as stored
  (`storm_rs::archive::carry`: each hash entry at its place in every copy
  of the old table the bigger new one holds, the places its probe passes
  kept taken; encrypted with a key of their place → re-encrypted for the
  new one; a note says how many). Written beside `out` first: a failed
  build leaves the last map.
- **An archive no project takes in** (a backup, another map opened) and the
  project see nothing of each other: no names shared, no problems of one
  said for the other, none of the project's files checked again
  (`Workspace::apart`).
- **One place for code, `[code] sources=`,** whatever its language (decided
  2026-12-25). JASS, vJASS, Zinc and triggers are made into the script;
  its author's AngelScript is put in as it is: `war3map.as` (else
  `Scripts\war3map.as`; not one whose first line is wc3-build's) with every
  file it includes (`angelscript_files`). An `.as` file's name in the map is
  its path from the folder its mask starts at (`angelscript::Sources`, a
  layer of the lookup over the roots); one in a root (an extracted map) has
  its name there.
- **`script=as`: one script** of the author's AngelScript and what's made
  (decided 2026-12-25), so each sees the other's names (`gg_unit_…`,
  `udg_…`, a JASS function, what it uses of `Blizzard.j`). The map's
  `war3map.as` is the made one, which includes the author's, put in as
  `war3map.own.as`; `config` and `main` are the made ones' parts, then the
  author's (its own renamed `wcb__own_main`, `wcb__own_config`), as code in
  JASS has it: what its `config` sets wins. `wc3_build::jass::Beside`: what
  the author's uses is made, kept by `dead_code`, not renamed by `uglify`.
  Then built by AngelScript's compiler (`compile_angelscript`): a name
  declared by both is the build's error, not a map that says nothing.
- **`script=j`: two scripts,** `war3map.j` as of any map and the author's
  `war3map.as`; UjAPI's game runs both `config`s and both `main`s, the
  JASS's first (seen in 1.26a by wc3-run, 2026-12-25). They share the game,
  not their names. `lua`, `jvm`: an error.
- **A map's own script in a root with nothing to make it with** (no
  triggers, no code in the sources) is kept as it is, AngelScript as
  `war3map.j` is.
- An include not there, `.as` files and no `war3map.as` to include them:
  errors, never a map without its code. `.as` files it doesn't include
  aren't in the map (a note).
- **An empty `war3map.wtg` is no triggers** when the own script has a
  function World Editor makes none of (`authored`).
- **A map with no triggers and no project code keeps its own script**
  (a protected one's `Scripts\war3map.j` only: made from files alone it
  would lose its code); with code, the made script replaces it, with a
  note.
- **Out:** a `[build]` says `out=` and options; `wc3 build` without a name
  builds the default, else the first; no `[build]`: `build/map.w3x`;
  never into a root or the code.

### Reference: the editor

**WC3: Build Map…** (palette: the active file's project, else the
workspace's; Explorer menu of `wc3.bni`), ▶ over `wc3.bni`, a lens per
`[build]` (**Build debug**, **Build (default)**); no name and several
without a default: it asks. Open changed files are saved first (the build
reads the disk); `wc3 build` runs as its own process; its output goes to
**WC3 Build** (shown on failure; a built map offers to reveal it; exit 2
for errors in the script, the map written). Show JASS, Show Lua, Show
AngelScript of a trigger: live, from unsaved text ([Triggers](#triggers)).

**A root's old script** (`Workspace::check_remade`,
`build::makes_script`): the `war3map.j` a root has, when a build makes it
anew (the project has code, or the map triggers), is read by nothing: its
problems aren't said (the lens over it says it's generated), in the editor
and MCP's `code_check` alike. Without such code it's the map's own, and
they are.

**WC3: Split into Files…** (button over any `.j`, its Explorer menu; `wc3
split <file.j> [--to <folder>] [--dry] [--remove]`, MCP `jass_split`,
`server/src/split.rs`): a map's
script (deprotected, `main`/`config` merged, cleaned) taken apart into a
project's code, into a folder of the file's name beside it, the file then
removed (the command line and MCP keep it unless told). Every line is in
the parts, comments too, but `globals`/`endglobals` and JassHelper's
marks: counted, and nothing is written if one is lost. What it would write is asked first (a modal: how many files of
each kind). A file per thing, not per function:

- `triggers/<Name>.j`: a World Editor trigger: `InitTrig_<Name>`,
  `Trig_<Name>_…`, `gg_trg_<Name>`, and the functions `InitTrig_` gives
  it with `TriggerAddAction`/`TriggerAddCondition` whatever their names;
- `structs/<S>.j` (JassHelper's `si__S_F`, `s__S_…`, `sc__`, `sa__`,
  `st__`; children by `s__S__allocate`), `libraries/<X>.j` (what's between
  JassHelper's `//library X:` … `//library X ends`, `// scope X begins`,
  `//globals from X:`; its `X__…`; vJASS's own `library`,
  `scope`, `struct` blocks whole), `cjass.j` (`cj_…`), `vjass.j`
  (`jasshelper__…`, `f__…`, other vJASS);
- `map.j`: what World Editor writes from the map's files (`main`,
  `config`, `InitGlobals`, `Create*`, `InitCustom*`, `Unit<n>_DropItems`
  …, `gg_` but triggers'): a build makes it again, so it's there to be
  looked at and deleted;
- `functions/<F>.j`: the rest, each with the functions only it calls (a
  timer's callback, a filter);
- `globals.j`: globals more than one file uses (or none; `InitGlobals`'s
  uses don't count), a `gg_trg_` of no trigger, types, natives.

A function or global goes where everything using it is (calls, `function
F` references, `ExecuteFunc("F")` strings): a helper only one trigger
calls is the trigger's. Every declaration ends up in exactly one file, as
written, with the comments right above it; a file's globals at its top
with no `globals` block (a project's code is jass-vm's, which reads them
anywhere); a build sorts functions by calls, so files need no order. Names alike but for case get `_2`
(macOS, Windows). Last Guards' script: 1476 functions → 301 triggers, 30
functions, `map.j`, `globals.j`.

### Reference: what a build does to the script

Each by its own `[build]` key (off without it), in this order, before
names are shortened, for every output (wc3-build's modules of the same
names); a note says how much. No `optimize` (a project saying it is
warned with these names).

- `string_hash=1`: `StringHash("text")` of an ASCII literal under 1024
  bytes becomes the game's number (`SStrHash2`, pjass's `sstrhash.c`:
  Jenkins' lookup2, seed 0, `a`-`z` as `A`-`Z`, `/` as `\`; non-ASCII
  hashing changed between versions, so left).
- `inline=1`: as JassHelper's, a call of a one-line function becomes its
  line where nothing can change (each parameter read once, in order, any
  call after them; not a `set` of a parameter; not where the caller has a
  local of a name the line reads).
- `dead_code=1`: functions not reachable from `main`, `config`,
  `ExecuteFunc("name")` (a name known only at run time keeps them all) or
  a class's methods, and globals nothing reachable reads or sets, left
  out (Diablo III beta with `inline` too: 53 functions, 66 globals).
- Always, for `script=jass`: a local of a handle's type (by `extends`
  back to `handle` in the game's `common.j`) is set to null before each
  `return` and at its function's end, the game's VM's leak made up for
  in the build; the code (jass-vm) writes no nulls of its own. A returned
  local goes through a global `wc3__ret_<type>`.
- `uglify=1`: everything not the game's (natives, `common.j`,
  `Blizzard.j`, `common.ai`) renamed to the shortest free names (`a`, `b`,
  … `a1`); locals and parameters again per function. A name given as a
  literal is renamed with it (`ExecuteFunc("Name")`,
  `TriggerRegisterVariableEvent`'s variable); a non-literal keeps what it
  may name, the build says why. Three maps: 64–76% of their size, problems
  kept rule by rule.

### Reference: how far it's come

Done, in the order planned: names and types (editor, `code_check`,
`jass_natives`); this toolchain's JASS into the game's (`jass`,
`jass_build`); the map's script from its files (`map`: World Editor's
call for call on The Castle, CruiserCommand and 104 of Blizzard's 108
melee maps, the four others WE's for what their files don't say; sound
durations as WE); vJASS and Zinc into the IR and JassHelper's preprocessor
(`preprocess`: `textmacro`, `novjass`, `import`, `hook`, `inject`,
`dovjassinit`, `loaddata` as `loadStructs`, `external`); their objects in
JASS (`lower`, `structs`: everything of the manual, more index space than
an array split into the game's arrays); Lua (`lua`: Diablo III beta's
whole map passes `luac -p`, a test runs a script in `lua` against the
JASS's result; integer division toward zero, `+` of strings `..` with
null empty, `and`/`or` parenthesized, arrays as tables, `return` as `do
return … end`); AngelScript (`angelscript`: Diablo III beta → 27064 lines
as-rs reads); the map (`whole`). Diablo III beta (238 `.trg`), The Castle
(753), CruiserCommand (a JNGP root) build with no problem their own
`war3map.j` hasn't and every file the same (`a_real_project_built`,
`WC3_PROJECT`); Diablo built from its map and from its files in a folder
is the same file for file.

## Running the script ourselves (planned)

Two stages (decided 2026-12-02): stage 1 runs the code maps have (JASS,
vJASS, Zinc) in a VM of ours in wc3-run; stage 2, a language of our own,
comes long after on the same VM. Stage 1 makes all stage 2 needs at run
time (VM, natives, callbacks, coroutines, saving, determinism), proven on
existing maps. How it goes in and what's left: wc3-run's README "Our
JASS VM" and jass-vm's README.

### Stage 1: JASS, vJASS and Zinc run by wc3-run

Status: 1 plain JASS done (2026-12-05, `[build] vm=1`); 2 vJASS and Zinc
from the IR done (2026-12-06; `ExecuteFunc` the game's, by name); a map of
its program alone (`[build] script=jvm`, no `war3map.j`: wc3-run gives the
game the program's declarations) done 2026-12-08;
3 debugging from the editor done ("Debug the Map", [Test Map](#reference-test-map)).

- **jvm's natives declared by none** (`server/src/jvm.rs`): a project
  with a build for jvm (`[build] script=jvm`) has jvm's declarations
  (types, natives, constants: wc3-run's `jvm.j`, the one list of what jvm
  gives, which wc3-run's test holds its natives to; the site's posts only
  describe it) as one of the game's files, written to
  `.wc3/jvm.j` in its folder (hover, definition), those its game's
  `common.j` has left out; its build puts them first among its code (not
  when the map's own script is kept: that declares its own). Declaring
  one in the code is a second declaration; a build for the game's JASS
  doesn't know them.

- **Our VM instead of the game's** (Rust, in wc3-run): natives called
  directly with the game's signatures, the game's callbacks (`code`:
  timers, actions, filters) sent to it. Faster (our bytecode, registers),
  ours to debug.
- **vJASS and Zinc run as they are**, from the IR: structs real objects,
  direct and dispatched methods, no field arrays, no `TriggerEvaluate`, no
  8190 limit; a struct as an integer still works through its family's
  table (as the AngelScript output).
- **Proven by replays:** a game played back by our VM keeps every turn's
  checksum (`WC3RUN_DESYNC`); then the game's own `.ai` scripts.
- **Which VM runs is the map's** (its build's `vm`, into `war3map.bni`
  `[jass] vm`), never the player's: all players must run the same or they
  desync. A map that doesn't say runs on ours; `vm=0` the game's.
- **Saving:** our VM's state (every value, every waiting thread with its
  locals) goes into the save and comes back. From the first, not later.
- **Deterministic:** reals as the game computes them (wc3-run's
  softfloat), fixed iteration order, nothing of host time or addresses.
- **A sandbox, memory hacks impossible by construction** (2026-12-02):
  the game's VM lets a map reach any address (return-bug casts, `code` ↔
  integer, bytecode as numbers). Ours: every value its type, no
  conversions beyond the game's natives, bounded arrays, no bytecode or
  addresses nameable. A map trying it (a function returning another type
  than declared, known memory-hack patterns) is refused at load with what
  and where. Maps relying on memory-hack natives get them as wc3-run
  natives (a feature a map asks for). In the end ours is the sandbox for
  every map.
- **Our own host bot** (wc3-host): a game whose map asks for wc3-run's
  features takes only clients that have them.

### Stage 2: a language of our own

Put off until stage 1 runs real maps. Decided so far:

- **C-like declarations** (`int i = 0;`, `int f(int x)`, `var i = 0;`
  where the type is known; not `var i: int`). The parser must know a name
  is a type: the program's types gathered first, bodies after.
- **Strict types, implicit only without loss** (`int` → `real`, `unit` →
  `widget`); lossy by a named function (`trunc`, `round`); checks narrow
  (`if (w is unit u)`); maybe-none is `unit?`, used once checked.
- **No magic access:** no names in strings (`ExecuteFunc("f")`), no
  number-keyed hashtables for objects; functions are values (closures),
  data on an object typed (`map<unit, Data>`).
- **Ownership, simpler than Rust's, no GC:** what must be destroyed
  (timer, group, effect, trigger, location) is owned by one variable,
  destroyed at scope end or when dropped, given by a move; lent (`&`) only
  to parameters, never stored: no lifetimes. What the game kills (units,
  items, destructables) is a reference checked for being alive.
- **Coroutines:** `wait(1.0)`, `await` an event, locals kept; nothing lent
  across a wait; a unit used after a wait must be checked alive again (a
  compile error otherwise).
- **JASS once, then never:** a one-time transpiler of JASS/vJASS/Zinc
  (via the IR) into the language; raw unowned handles (unsafe) for what
  JASS can't tell; rewritten to ownership bit by bit. No output back to
  JASS.
- **Open:** name and extension; methods, interfaces or traits, generics;
  which handle types are owned (`Create*`/`Destroy*`); events and
  triggers as functions and closures.

## Hex editor

Any file opens in it (`wc3.hex`, Open in Hex Editor; `extension/hex.js`):
offsets, hex, text, drawn on a canvas at the screen's pixel ratio, only
the rows in view (100 MB scrolls as 1 KB). A byte picked by click or
arrows (Tab: hex or text), typed over, an undo each, saved as the file
(nameless `_unknown` files read-only). Shift + click/arrows/Home/End or a
drag selects; Cmd+A, Escape, Cmd+C (hex, or text from the text pane). The
side table: selection size and every number it fits (int8 … float64, LE
and BE) and as text (one byte: 8 from it). Go to (`0x1F` or `31`); Save
As… copies any file, one in a map too.

**A file its editor can't read opens here instead,** the error over it,
the bytes read before the stop in another colour, the byte stopped at
picked. The server says it in its error (`(at byte 0x16C)`:
`parser_rs::bin::BinError`; a model's text writer `mdx_rs::mdl::stops_at`).

## Pictures

### Rules

- **One viewer for every picture** (`extension/images.js`), from disk or a
  map: BLP, DDS, TGA, PNG, JPEG, GIF, WebP, BMP, TIFF, ICO, PSD (blp-rs
  `AnyImage`, the first frame). The server decodes (`texture.rs`), blp-rs
  encodes BLP as ijl15.dll does (`ijl_write`, to the byte).
- **Every BLP kind and every mip on its own** (BLP1/BLP2: JPEG, palette
  with 0/1/4/8-bit alpha, DXT1/3/5, BGRA), so a damaged mip leaves the
  others. BLP0 (beta; mips in `.b00`… files) isn't shown.
- **TGA as the game reads it** (the server's own reader): colour-mapped,
  true-colour, grey, plain or RLE, a run past a row's end, either origin;
  the descriptor's alpha bits don't decide alpha (palette previews say 8
  over 24-bit), a colour past the map is black. All 1594 TGAs known read
  (1.26's archives, Reforged, `../maps`; `server/examples/tga_check.rs`).
- **An icon is kept as its source alone** (a picture in `[icons] source=`,
  `icons` by default, never built into a map, plus a `.bni` of its name
  when not made the default way); its variants are made when looked up.

### Reference: icons

`server/src/icons.rs`. Sets make variants: built-in `classic` (64×64 BLP,
frames drawn in: `BTN`, `DISBTN`, `PASBTN`, `DISPASBTN`, `ATC`, `DISATC`;
disabled ones as the game's: half colour, half bright, checked on its
buttons), `reforged` (256×256, no frame, in the map's `_hd.w3mod`: not yet
checked in the game), and a project's own (folders with `set.bni` in the
icons folder). A set names variants (path in the map, steps: `fit`,
`resize`, `crop`, `key`, `mask`, `overlay`, `underlay`, `desaturate`,
`brightness`, `contrast`, `opacity`, `tint`), declares parameters
(`%param%` in paths and step files), may extend another (its variants and
parameters, then its own; a file of its own in the other's place: frames
alone make a set). `[icons] set=` the default set, `quality=` BLP's. An
icon's `.bni`: `[icon]` `set=` and the set's parameters.

- **Lookup:** `icons::Catalog`, a layer over the game's files and under
  the roots (`icons::Store`; a root's own file of the name wins), so the
  World Editor and every tool see them; cached in `.wc3/icons/` beside
  `wc3.bni` (`.wc3/.gitignore` is `*`), remade when the source, its
  `.bni`, its set or the quality change.
- **Build:** puts in the ones a map file or the script names (any case,
  `/` or `\`, `\\` in a string, any picture extension) and each one's
  disabled button (`CommandButtonsDisabled\DIS…`, asked by the game).
- **The viewer's As Icon:** every set's variants of a picture, editing its
  `.bni` (in its editor when open); the preview follows the text
  (`ClientMsg::Icons`, kind 11 → `Icons`, 136).

### Reference: the viewer's tools

- **Edit:** crop (dragged), trim uniform edges (clear or the corner's
  colour), square, rotate, flip, resize (a size, nearest powers of two,
  64/128/256), undo/redo; saved in the file's format or another. Tool
  icons are FontAwesome, named in tooltips.
- **Grid Cut (G):** a sheet cut into cells: offset and cell size per side,
  set by dragging grid lines by their triangles (the first the offset, any
  other the size: its distance from the first over the cells passed) or
  typed; square cells on request; guessed first (no network: the corner's
  colour is the background, runs of content between its lines, their
  pitch, smaller when the cells don't fit, the offset centring content;
  Shift+G guesses again); empty cells left out; saved to `<name>_cells/`
  as `<name>_<row>_<column>` PNG, BLP or TGA. Explorer's Grid Cut… does
  sheets and folders (guessed, the last saved, or typed). The arithmetic
  is one file for page and extension (`webview/grid.js`); MCP
  `image_grid_cut`.
- **Convert Images…:** BLP (JPEG quality, mips), PNG, TGA or JPEG beside
  themselves, one or a folder at any depth (`texture::convert`,
  `ClientMsg::Convert` kind 10 → `Converted` 135, on the files' thread).
  A BLP is asked what it's for: its longest side (64 an icon, 128 one for
  2K and 4K, 256 a unit or doodad, 512 ground, interface, 0 as it is;
  `texture::blp_size`; MCP `blp_write`'s `side`, 512 by default), never
  made bigger; always every mip (next).
- **Textures: what the game draws** (1.26a; read in Game.dll, names in
  wc3-run's `symbols`, and seen in the game with each level its own colour):
  - **A BLP is drawn no bigger than 512.** The device's largest side is cut
    to 512 (`GxD3d_ReadCaps`; OpenGL's 512 outright); a bigger BLP's levels
    over it are passed by: 1024 and 2048 look as their 512 mip, 1024×256 as
    512×128. A TGA isn't cut: 1024 is drawn whole.
  - **Every mip down to 1×1 is read, one missing and the texture is black**
    (6 of 10: black; Blizzard's 6,266 BLPs have all, or, World Editor's
    icons and shadows, one). Levels after the sixth are under 1% of a file:
    leaving them out saves nothing.
  - **The base alone isn't safe:** the smaller levels are then whatever the
    memory held (black here): right near, black from afar (512 on 440 units
    at a distance of 4400), black near too at a low texture quality; over
    512, black always. It would save some 30% (28 to 35% of a file are mips).
  - **An icon draws its biggest mip** (filter 1: one level uploaded), at a
    low texture quality the one `miplevel` says. A model, the ground: the
    mip nearest its size on the screen (LOD bias −0.5).
  - What makes a file small: its size first (half a side, a quarter of the
    bytes), then the JPEG's quality; not its mips.
- **Remove Background** (the viewer's; Explorer's on pictures and
  folders): `<name>.nobg.png` beside it, on the user's machine, by a
  network they pick (`extension/rmbg.js`, [rmbg-rs](../rmbg-rs/README.md),
  `cli/src/rmbg.rs`). The extension holds only the list
  (`rmbg-models.json`): ONNX Runtime from PyPI's `onnxruntime` wheel (1.32;
  1.23.2 for Intel Macs), SHA-256 checked; networks U2-Netp, Silueta,
  U2-Net (+human), IS-Net (+anime), BiRefNet (lite, general, portrait,
  massive), BEN2, downloaded on first use or in Background Removal
  Networks…, hashes checked (rembg's MD5, Hugging Face's SHA-256),
  offered again when the list's hash changes; the user's own `.onnx` in
  `wc3.rmbg.customModels`. Kept in the extension's global storage
  (`rmbg/`). The viewer shows the cut live as settings change (network,
  mask strictness, hard edge, a sticker's outline: width, feather, colour,
  canvas grown: `rmbg_rs::outline`): its own `wc3 rmbg` keeps the mask, so
  the network runs once. Save writes `.nobg.png` and the settings as
  `wc3.rmbg.*` (`model`, `threshold`, `binary` …), which the Explorer's
  command uses. `wc3 rmbg`: requests over stdio, the network opened once,
  killed to cancel.
- **Pathing** (`war3map.wpm`, [wpm-rs](../wpm-rs/README.md)) opens as a
  picture: a pixel a cell (32 world units), north up, as the game's
  pathing textures: red no walking, green no flying, blue no building
  (white: none). **Show** one flag at a time (also blight, no water,
  boundary, two unused bits); under the cursor the cell (from bottom left)
  and its flags. Save PNG.
- **Shadow map** (`war3map.shd`, [shd-rs](../shd-rs/README.md)): no
  header, size from `war3map.w3e` beside it (16 pixels a terrain cell).

## Map files as text

Each of a map's binary files opens as text, from disk or inside a map, and
saves back into the file; each crate's README has its format.

### Rules

- **The text is BNI** (a `[kind]` section with `version=`, then a section
  per item), written and read by the format's crate; the server's module
  adds hints and checks.
- **What a value means is an inlay hint, never in the text:** names and
  types from the game's files through the project's layers, so in the
  game's language (English from the crate where the game has none). The
  editor asks hints only for the lines in view and as many above and below
  (`QUERY.INLAY_HINTS`).
- **A field left out takes its default** (World Editor's for a new item);
  a value that isn't one, an unknown or repeated field, one the version
  doesn't have: errors while editing, and saving refuses them (the file
  stays). Comments and spacing aren't kept (the file has no room).
- **The layout the file doesn't say comes from `war3map.w3i` beside it**
  (cameras' 1.31 local rotation, `.doo`'s 1.32 skins), else a default.
- **Colours** (`r,g,b,a`) get a swatch and the colour picker, written back
  as the same numbers.

### Object data

`.w3a .w3b .w3d .w3h .w3q .w3t .w3u` ([w3abdhqtu-rs](../w3abdhqtu-rs/README.md),
`objects.rs`):

```ini
[w3a]
version=2

[ACwe]
reqLevel=6                          Required Level: int

[A000]
_parent=AHbz
Ubertip[2]="Line one"\n"Line two"   Tooltip - Normal - Extended: string
DataA[3]=12                         Number of Waves: int
```

`[ACwe]` a changed standard object, `[A000]` a custom one with its base;
the right column is hints (`objects::hints`).

- **Keys:** the field's name in the game's tables (`Cool`, `DataA`, `HP`:
  the metadata's `field`; a shared one with its `index` as a letter,
  `ButtonposA`/`ButtonposB`), or its 4-char id where nothing tells it
  apart; then `[level]` (abilities, upgrades, doodads) and after an id
  `.column` (`.A`). Both forms read; the hover shows the id.
- **Types from the metadata** (integer, real, unreal): only a value of
  another type, or an unreal without metadata, says it (`unreal 0.25`).
  The trailing `end` id isn't shown, saved as 0.
- **Metadata only from the `game=` folders,** never the project or map
  (which may replace them): the game's version decides the fields. No
  `wc3.bni` above or no `game=`: no names, no checks. A map next to its
  `wc3.bni` is that project's. Read once per `game=` set and kind, again
  when an archive or table changes.
- **Checks** are lint rules (`object-...`, [Lint](#lint)): wrong stored
  type (the game misreads it), past World Editor's limits, unknown field,
  a level or column that doesn't fit, another object's field. Hover: name,
  id, type, limits, levels, data column, whose field (`Data of AHbz,
  ACbz`; `AIbz has the data of AHbz`).
- A map's object file reopens (Reopen Editor With… > Object Editor) in its
  project's World Editor object editor on its tab (`wc3.objectEditor`,
  `wc3.showObject`); one not in a map has none (the panel says so).
- `.w3o` (Export All Object Data, [w3o-rs](../w3o-rs/README.md)): `[w3o]`,
  then each kind's text from its `[w3u]`, `[w3t]` … section, each with its
  kind's hints and checks.

### Cameras

`war3map.w3c` ([w3c-rs](../w3c-rs/README.md), `cameras.rs`): a section per
camera by name (`gg_cam_<name>`), fields `target_x`, `target_y`,
`z_offset`, `rotation`, `angle_of_attack`, `distance`, `roll`,
`field_of_view`, `far_z`, `near_z`; since 1.31 (`w3i` format 28+)
`local_pitch`, `local_yaw`, `local_roll`; no `w3i`: 1.27a's.

### Regions

`war3map.w3r` ([w3r-rs](../w3r-rs/README.md), `regions.rs`): a section per
region (`gg_rct_<name>`): `index`, `left`, `bottom`, `right`, `top`,
`weather` (an effect id, `0x00000000` none; hint its name from
`TerrainArt\Weather.slk` and `WorldEditStrings.txt`), `sound` (a quoted
variable), `color`.

### Sounds

`war3map.w3s` ([w3s-rs](../w3s-rs/README.md), `sounds.rs`): a section per
variable (`gg_snd_<name>`): `file`, `eax`, `flags`, fades, `volume`,
`pitch`, `channel` …; `default` is WE's "use default". Hints: EAX name
(`UI\SoundInfo\EAXDefs.slk`; empty = the default's), channel
(`WorldEditData.txt` `[SoundChannels]`), flags (WE's strings); channels and
flags are built into the game, so w3s-rs has English names too
(`CHANNELS`, `FLAGS`).

### Terrain

`war3map.w3e` ([w3e-rs](../w3e-rs/README.md), `terrain.rs`): **only the
header** as text (`version`, `tileset`, `custom_tilesets`, `ground`,
`cliffs`, `width`, `height`, `offset_x`, `offset_y`); points aren't text.
Hints: tileset name, each texture's name and how many points use it (points
read once, again on change), size in cells, world span, which games write
the version (`WorldEditData.txt` `[TileSets]`, `Terrain.slk`,
`CliffTypes.slk`). Saving puts the header onto the file, points kept: size
can't change; a texture list only so every point still finds its texture
(replacing a code retextures; removing a used one is refused with the
count); 11 ↔ 12 moves every point's flags; a field left out keeps the
file's.

### Custom script

`war3map.wct` ([wct-rs](../wct-rs/README.md), `customtext.rs`) is code:
the pieces one after another, each after a marker comment:

```jass
// @wct version=1
// @wct comment ""
// @wct header
function Helper takes nothing returns nothing
endfunction
// @wct trigger
function Trig_Init_Actions takes nothing returns nothing
endfunction
// @wct trigger none
```

- **A document of the model** when the project has it (a root, or
  `sources`): JASS, or Lua when `war3map.w3i` says so; indexed and seen
  like any script. Open (`wc3obj:`), its text stands for the file; each
  `trigger` marker's number an inlay hint; saved with `\r\n` as WE.
- **A disabled trigger's piece is no code** (`enabled=0` in `war3map.wtg`;
  WE builds enabled ones only, disabled ones are often notes): read as
  empty lines (`Workspace::custom_script_read`); a `.wtg` change re-reads
  it.

### Map info

`war3map.w3i` ([w3i-rs](../w3i-rs/README.md), `mapinfo.rs`): `[w3i]`, then
`[player]`, `[force]`, upgrades, techs, random unit and item tables in
file order. Hints: tileset names, flags set, a player's type and race, a
mask's players, force flags, upgrade availability, random tables' columns,
fog style (WE's strings; keys in w3i-rs's tables). The version (18 RoC, 25
TFT, 28 1.31, 31 1.32) decides the fields. A file a map optimizer cut
short says so (`cut=forces`) and saves back the same.

### Imports and minimap icons

`war3map.imp` ([imp-rs](../imp-rs/README.md), `imports.rs`,
`extension/imports.js`): only looked at (the editor `wc3.imports`): the
files' paths as a tree (a click opens one), that the file is of no use,
a button that deletes it (asked first; to the trash, a map's file for
good) and closes the page. Nothing of ours reads or writes it: a map's
files are what's in its roots. Blizzard's World Editor saves only the
files on it (tried with wc3-we): said on the page. `war3map.mmp`
([mmp-rs](../mmp-rs/README.md), `minimap.rs`): an `[icon]` each (`kind`,
`x`, `y`, `color`), the kind's name a hint.

### Replays

`.w3g` ([w3g-rs](../w3g-rs/README.md), `replays.rs`): `[w3g]` header and
game, `[settings]`, a `[player]` each (host first), a `[slot]` each, then
`[game]` a record a line: `turn=<ms>`, `player=<id>` and its actions
(`select=`, `order_target=` …; `raw=` an unknown kind's bytes), `checksum=`,
`chat=`, `leave=`. Hints: game time at a turn's end, who a player is,
action fields, slot race and status, chat mode. **Saving gives back the
exact data** (header CRC, block checksums as the game's): an edited name,
players or chat still plays; an edited action plays but differs from the
recorded checksums from there (the game doesn't check while viewing;
wc3-run's desync check does).

### Doodads and units

`war3map.doo` (doodads, destructables, cliff doodads) and
`war3mapUnits.doo` (units, buildings, items, start locations)
([doo-rs](../doo-rs/README.md), `placement.rs`): a header, then `[doodad]`,
`[special]` or `[unit]` per thing in file order. `id=`'s hint
(`hints.rs`, `Names::placed`): its object's name, or a random one's
(`doo_rs::RandomType`: `YYU:` "Random Unit, Level 10", `YkI/`, `YYB/`,
`uDNR`, `bDNR`, `iDNR`) in WE's words (`WESTRING_RANDOM_UNIT`,
`WESTRING_ITEMCLASS_*`, `WESTRING_LEVEL`, `WESTRING_ANYLEVEL`). The World
Editor draws a random one as WE: `[WorldEditArt]` `RandomUnitModel` scaled
by `[WorldEditMisc]` `Random{Unit,Building,Item}Scale`
(`placed::random_art`); MCP `doo_list` gives that name and model.

## Triggers

A map's GUI triggers (`war3map.wtg`, [wtg-rs](../wtg-rs/README.md)) and
`.trg` files, one trigger each, open as text and as World Editor's
trigger editor over it. Code: `server/src/triggers.rs` (`wtg_view`,
`wtg_edit`, `map_op`, `wtg_jass`, `converted`, `script_code`,
`custom_text_code`, `rename_trigger_in_code`), `customtext.rs`
(`reorder`, `Pieces::of_triggers`), `extension/theme-tokens.js`,
`trigger-markup.js`, `webview/`.

```ini
[trigger]
name="Hint Draenei"
category=1
event=MapInitializationEvent()
action=IfThenElseMultiple()
>condition:0=OperatorCompareBoolean($DraeneiUsed, OperatorEqualENE, "false")
>action:1=TriggerSleepAction("30.00")
>!action:2=DoNothing()
```

`!` disabled; `>` and `:block` nesting (if/then/else: condition 0, then
1, else 2). Parameter counts come from World Editor's
`UI\TriggerData.txt` through the layers (a modded editor's in a root
replaces it; patches: [Projects](#projects)): opening needs it, saving
checks names and counts against it.

### Rules

- **The text is the one truth.** The views are another way to edit it:
  every action becomes an edit of the text, so undo, save and the dirty
  mark are the text's; Show JASS/Lua/AngelScript and everything else
  follow the text as typed, saved or not.
- **Two homes, moved between in small steps, each reversible.** Nobody
  converts a whole map first: the first step is opening a `.w3x` and
  editing its triggers.
  - **In the map (`war3map.wtg`):** only what World Editor's trigger
    editor can do (its layout and `TriggerData.txt` can't hold more;
    what can't be stored would be lost). A map's variables are globals;
    custom script is one line. Saving writes `war3map.wtg` and makes
    `war3map.j` again from the map's files, as WE (the script behaves as
    WE's, not its text: conditions written plainly).
  - **In files (`.trg`):** **Extract Triggers…** takes all of
    `war3map.wtg` at once; from then on the files are the triggers and
    everything beyond WE is theirs (local and private variables,
    multi-line custom script, what comes next).
  - **And back:** a build from `.trg` files writes `war3map.wtg` and
    `war3map.wct` made of them (`wtg_rs::text::from_files`), so WE opens
    the map with the triggers it runs; what WE's files can't hold leaves
    the map's two as they were, with a note why. Diablo III beta and The
    Castle taken out and built back give the map's triggers and code again
    (categories renumbered; `triggers_taken_out_with_their_code_build`).
- **Hybrid development indefinitely:** binary map files and project files
  together in one build (`.trg` while `war3map.wct`, object data and
  terrain stay the map's). No file changes how another is read; a folder
  of extracted triggers not to be built stays out of `sources` (or in
  `exclude`), and then `war3map.wtg` is the triggers. **Taking a file out
  doesn't change the built script**, byte for byte (tested).
- **Triggers and custom script are one thing to edit, two files kept.** A
  custom-text trigger's code is in `war3map.wct`, by the trigger's place,
  not name (`// @wct trigger`, most `none`). Opening either opens the
  tree; the custom script opens beside as a document (unsaved edits
  count). Tree changes move the pieces with the triggers (new: an empty
  piece; delete; move), one edit of both files, one undo. Saving one saves
  the other, so code never lands on the wrong trigger. A custom script
  whose pieces don't match the triggers is said once and left alone.
- **A trigger's code is the custom script's text, a piece at a time:**
  Map Script and a custom-text trigger (picked, double click, Open Code)
  open `wc3code:…/war3map.wct/<trigger>.j`, a view of those lines (typing
  edits the custom script at once; a `none` piece loses its `none`). The
  server never gets it (its functions would be declared twice): its
  diagnostics, highlighting, navigation and rename are the custom
  script's, lines moved. A script is megabytes: its lines (`linesOf`) and markers
  are made once a version (`perVersion`; a map's open texts are
  cut nowhere else in `extension.js`), the piece found once for a
  list of places (`mover`), never for each; its outline is the script's
  blocks in its lines (`ownBlocks`), the same tree as a file's (it hung the extension's
  host for a minute; e2e `piece-outline`). A file deleted from disk (or its folder, its map) is forgotten with all its
  texts, though VS Code keeps their documents a while (`textsChanged` in
  `extension.js`): the server closes them, their problems go; put back, it's
  read again; opening a text looks at the disk first; one not saved stays
  (e2e `custom-script-gone`).
- **Custom script is read as World Editor builds it:** vJASS unless
  `[vjass] enable=0`; a disabled or comment trigger's code isn't code
  (lines read as empty); it sees what WE's script declares (`gg_trg_`,
  `udg_`) and what the map's files place and name
  (`wc3_build::map::declared_names`: `gg_rct_`, `gg_cam_`, `gg_snd_`,
  `gg_dest_`, `gg_unit_`/`gg_item_` as a build tells, by
  `wc3_build::objects::Objects`), the triggers from the open
  `war3map.wtg` text else the file; re-read when those change. MCP
  `code_check` sees the same.
- **A trigger renamed, its names follow:** its `gg_trg_<name>` and
  `InitTrig_<name>` wherever the custom script writes them (whole names),
  in the same edit; its other functions (`Trig_<name>_Actions` …) keep
  theirs. References `$gg_trg_<name>` in every trigger file, Custom Script
  tokens (not comments or strings) and the project's code (the index's
  names) are retargeted once the name is done (Enter or focus lost), each
  file an edit. One that would then mean another trigger is left, marked,
  and said: never moved to mean another.
- **Variables change safely:** uses are `$name`s the trigger reader
  parses (not strings or comments) and name tokens in code (the JASS lexer
  in `scriptcode`, the index elsewhere); **nothing is found by searching
  text.** Renamed with it everywhere; what breaks a use (deleting a used
  one, a narrower scope, another type where a parameter or `SetVariable`
  takes the old, array-ness changed, code naming `udg_<name>` /
  `udg_<trigger>__<name>` / `<name>` when that changes) is shown with why
  and done only once confirmed; then **Show Places**. A clashing name or
  scope (another file's global; a private or local hiding a global) is
  refused.
- **A new `.trg` field is optional, its absence meaning WE's trigger** (a
  `[variable]` without `scope=` a public global), so old or extracted
  files read the same. A file holds one `[trigger]`: a second is an
  error.
- **WE's name of a trigger** (`gg_trg_…`): its name with `_` for each byte
  not valid in JASS (a Cyrillic letter is two), `u` after a trailing `_`
  (`wtg_rs::jass::ident`); two names may collide (`Шляпа`, `Кепка`): such
  references are marked.

### Reference: `war3map.wtg` in the editor

`wc3.wtgTriggers`; Open as Text / Open as Triggers switch the same
document. Left: the tree drawn by the view (categories with triggers, a
disabled one dimmed, a comment italic, then variables); right: the picked
trigger edited as a `.trg`. Tools: new category, trigger (in the selected
category, after its last), variable; rename (F2); delete (Delete, asked).
Drag a trigger onto a trigger (before it) or a category (its end);
Alt+Up/Down within its category. A variable opens WE's dialog without a
scope. Custom script there is one line (a multi-line edit refused; text
with one is a problem and doesn't save). The server cuts each `[trigger]`
out (without `category=`) and treats the triggers as a project of `.trg`
files; a trigger is picked by its place, not line. A comment
(`comment=1`) shows its text alone. `category=` shows the category name as
a hint.

**1.31+ maps** open the same: the tree's keys (`tree=1`, `id=`, a
category's `parent=`), sections in tree order; a trigger's view leaves out
`id=`; saved as 1.31's, ids kept, new ones of their type. Their
`war3map.wct` (`@wct magic`) has pieces only for non-comment triggers
(`Pieces::of_triggers`, `order`). MCP `wtg_*` likewise; a build reads them
as classic and writes WE's classic layout.

**Extract Triggers…** (the trigger editor's button, the `.wtg` editor's
title; not the Explorer menu): the map's triggers into the project's code,
`triggers/` beside wc3.bni, a `[code] sources=triggers` of its own (added
when no mask covers it; wc3.bni changed only then). A window
(`wc3.extractTriggers`) says where they go and what goes away: the map's
`war3map.wtg` and `war3map.wct` (to the trash), the project's files
standing for them. Only into an empty folder; only from a map's folder (a
root of files, not an archive). **Convert to JASS** (on at first,
`triggers::extract_jass`): a `.j` per trigger as a build makes it, its
`main` WE's `InitTrig_<name>`; a custom-text trigger its code; an off one
or a comment its text commented out; `_triggers.j` WE's part: the
variables, `trigger gg_trg_X = null` of the off and custom-text ones,
`InitGlobals`, `InitCustomTriggers` (every `InitTrig_` in the editor's
order, a custom-text one's only when its code has it) and a `main` calling
them, then the map-init triggers' `ConditionalTriggerExecute`: the build
merges it after the map's own `main`, so the order is WE's (Diablo III
beta: the same state after `main` and 600 s as WE's script, `jass_state`).
Off: a folder per category (`000_Init`), a `.trg` per trigger
(`000_Spawn.trg`: the game builds top to bottom, so order is in names;
the name stays in `name=`), variables in `_variables.trg`; unsafe
characters `_` (`wtg_rs::text::to_files`); a custom-text trigger's code a
`.j` of its name beside it, `// @vjass.enable=1` first (WE's custom text
is JassHelper's). Both: the map's own custom script (the header, its
`@wct comment` first) in `_custom.j` (`_custom.lua` for Lua), which a
build reads instead of the map's wct (`custom_script_beside`, and writes
back into a built map's wct). From the text as in the editor (unsaved
edits count). MCP `trg_extract` (`jass=true`) the same; e2e
`extract-triggers`.

**Convert to Custom Text** (`</>`, asked): the trigger becomes custom
text, its code the game's JASS WE's script has of it
(`custom_text_code`: `InitTrig_<name>` making `gg_trg_<name>`, map-init
ones `run_on_init=1`): a map's in its `war3map.wct` piece, a `.trg`'s in
the `.j` beside it (locals and private variables declared in it); one
undo.

### Reference: `.trg`

One `[trigger]` without `category=` (the folder is the category), always
TFT's version:

```ini
[trigger]
name="Spawn"
event=MapInitializationEvent()
action=ForLoopAMultiple("1", "10")
>action:0=DisplayTextToForce(GetPlayersAll(), "Hello")

[variable]
name="i"
type="integer"
scope=local
size=1
initial="0"
```

`[variable]`s may go before or after; a file of them alone
(`_variables.trg` at the top) holds the map's. One project is one map:
every trigger file sees every global.

| `scope=` | what | seen |
|---|---|---|
| none | a map global | every trigger file |
| `private` | this file's global | this file; named so none clashes |
| `local` | a local of the actions (one function) | the actions and their blocks; not events or conditions |

The actions are one function, blocks too: a build writes WE's block
functions as loops (`ForGroupMultiple`: over a copy, `FirstOfGroup` +
`GroupRemoveUnit` until `null`, so a removed unit doesn't end it;
`ForForceMultiple`: the player slots with `IsPlayerInForce`;
`Enum...Multiple`: gathered first, then looped), so locals are seen and
*Picked unit* is the loop's. A local needs its file's `[trigger]`; the
`war3map.wtg` text has globals only. A `$name` not seen where used is
unknown, a problem at its line. An empty file is fine: the trigger shows;
the first thing put in gives it a `[trigger]`.

### Reference: the view

Events, Conditions, Actions; each line its phrase from
`UI\TriggerData.txt`, `TriggerStrings.txt` (the game's language; a modded
editor's in a root), its category's icon and WE's own textures
(`ReplaceableTextures\WorldEditUI\*`: categories' from
`TriggerData.txt`, the rest `WorldEditData.txt` `[WorldEditArt]`);
parameters coloured by kind (preset, variable, value, call); blocks (If -
Conditions, Then - Actions, Else - Actions, Loop - Actions); disabled
dimmed; a function the files lack shows as its call, marked. Errors of
the text and what `TriggerData.txt` says (unknown function, extra
parameter) are counted; the count goes to the first.

- **Fields:** name, comment (`description`), Enabled, Initially On; name
  and comment go in as typed (Enter leaves, Escape restores); the file
  name is only what an empty name means; an empty one leaves its field
  out; the `gg_trg_…` name in the name's tooltip.
- **Lines:** Ctrl+E on/off; Delete (with what's inside); Alt+Up/Down in
  the block; drag before/after a line or to a heading's/block's end (an
  action never where a condition goes). Shift+click/Up/Down selects a run
  in one block (stopping at its end), Ctrl/Cmd+click toggles any; copy,
  cut, delete, enable/disable take all (as the first becomes), paste after
  the last, drag moves all in text order. Ctrl+C/X/V via the clipboard as
  text lines (paste into a text editor and back).
- **New** (+, Ctrl+Shift+N): after the selected line or at the end of the
  selected heading/block: a category, then a function with its hint and
  default parameters (`_Defaults`).
- **Double click / Enter on a line:** its function dialog (as WE); a new
  function keeps the line's place and on/off, and keeps what's inside only
  in blocks it has. On a variable: name, type, scope, array, size,
  initial value. On a heading or block: fold. **Show in Text** in either
  dialog.
- **A parameter's dialog** (click): Preset, Variable (the globals seen and
  locals in scope), Function (filtered, with its defaults, links in turn),
  Value — whichever its type has; an empty value shows its name. Objects
  (`unitcode`, `abilcode`, `heroskillcode`, `buffcode`,
  `destructablecode`, `doodadcode`, `itemcode`, `techcode`:
  `names::OBJECT_TYPES`) show their names (`hfoo`: Footman) and are picked
  by name with id, filtered (an unknown id typed is taken); names WE's
  (`w3abdhqtu_rs::ObjectNames`, the map's object data over them,
  `TRIGSTR_` resolved, colours dropped). **Custom Script** in a `.trg`:
  lines of JASS (Tab, Ctrl+Enter OK), stored as one text line with `\n`,
  each written indented by a build.
- **Custom Script is read as the code it's part of** (`script_code`): the
  trigger built into JASS as a build does (`wtg_rs::jass::compile`), each
  custom-script line marked (`// @cs <line> <k>`), read whole: each line
  gets its tokens and parse errors at its own columns, so an `if` in one
  action and `endif` in another read as one, a local declared in one is
  seen in others, a missing `endif` is said on the last custom-script line
  before it's found. A line the build changes or drops is read alone.
- **One way of colouring:** values and custom-script tokens are classes
  `tok-<type>`, `tok-<modifier>` (code's semantic token types; a
  variable is a `variable` as `udg_hero` in code), coloured by the current
  theme (`theme-tokens.js`): its file and includes read as VS Code does
  for semantic highlighting (`semanticTokenColors`, else the type's
  TextMate scopes), the user's `editor.semanticTokenColorCustomizations`
  and `editor.tokenColorCustomizations` over them; resent when they
  change; the page's own colours without them. `.tmTheme` (plist) themes
  and JSON themes' `tokenColors` naming one are read. Semantic colours
  count as in the editor: `editor.semanticHighlighting.enabled`, else
  (`configuredByTheme`) the customizations' `enabled` (the theme's over
  the general), else the theme's `semanticHighlighting` (unsaid: off);
  off, TextMate scopes. e2e `theme-colors`.

### Reference: Show JASS, Lua, AngelScript

The view's buttons (language icons, tooltips styled as hovers), the
title, the Explorer menu of a `.trg`: what the trigger builds into,
beside it read-only (`<name>.j`, `.lua`, `.as`; a map's
`war3map.wtg.j` … of the picked trigger), analyzed as JASS without a file
(highlighting, lint in Problems while open), following the text. JASS is
this toolchain's (`wtg_rs::jass`: no `set`/`call`/`local`/`takes nothing
returns nothing`, globals at the top level), which the build makes the
game's; Lua and AngelScript are wc3-build's conversion of it
(`converted`; AS with the project's `common.j` in `Jass::`), the trigger's
own code only; what's wrong (an unresolvable `ExecuteFunc`) said at the
top. Names as WE's (`Trig_<name>_Conditions`, `_Actions`); `InitTrig_` is
a `main` of the trigger's own, merged by the build; the trigger made where
declared:

```jass
trigger gg_trg_Gate1 = CreateTrigger()

function main
    TriggerRegisterDeathEvent(gg_trg_Gate1, gg_dest_B000_0261)
    TriggerAddAction(gg_trg_Gate1, function Trig_Gate1_Actions)
endfunction
```

Globals `udg_<name>` (private `udg_<trigger>__<name>`), locals at the
actions' top; a preset as its code (`bj_UNIT_FACING`), a function by its
`_Name_ScriptName`, an object id in single quotes; disabled lines left
out.

## txt2

XGM's article markup (`.txt2`), highlighted by the server with
[txt2-rs](../txt2-rs/README.md); unclosed blocks (`((cut`/`((кат` without
`))`, `>>` without `<<`) are errors; every Russian keyword has an English
twin (`((code`, `((layout` …). **Open Preview to the Side** (title button,
`Cmd+K V`; `Cmd+Shift+V` in place): the page as the site shows it, live,
scroll synced both ways, a double click goes to the line, links open in
the browser.

## Frame definitions (FDF)

`UI\FrameDef\*.fdf` parsed and highlighted as typed by
[fdf-rs](../fdf-rs/README.md); the editor's game interface reads
`StringList`s with the same parser.

### Rules

- **One grammar for every statement** (a name, values, an optional `{ }`):
  nothing knows `Frame` from `Width`, so anything the game reads parses
  (the game's 84 files: no problem). Colours by shape: a name with a block
  a keyword, without one a property; strings, numbers (`-0.002f`), bare
  words, comments. Problems: a missing `,`, an unclosed `{`, a stray `}`.
- **Names** ([fdf-rs](../fdf-rs/README.md#names)): a block declares the
  last string of its header before a bare word (`Frame "BACKDROP" "Name"
  INHERITS "T" {` declares `Name`); a top-level table (`StringList {`) its
  keys; every other string refers by its text. Seen: the project's frame
  files and the game's (what `UI\FrameDef\FrameDef.toc` lists and the
  `.fdf` paths their strings name, through `game=`).
- **Code links softly, by text alone:** a string literal in any code
  language whose text is a declared frame or key is a reference to it,
  whatever it's passed to; no function is named. The names are a set per
  project (O(1) lookup), rebuilt when code or frame files change. What a
  literal means by its parameter is the extended declarations' (`@frame`,
  [Status](#status)).

### Status

Done as planned. What's left of the Console (each part of the
[Reference](#reference) says its own: "Not there"), in the order proposed;
strike out what's done:

1. ~~Walking: turns that take time, in an arc; stopping some 10 short of the
   goal as the game does.~~
2. ~~A group's order: its formation, one pace for all (Game.dll's
   `CPrCluster`, 0x6F490FC0).~~
3. A building made on another put aside; waygates in the search for a way.
4. Trees: chopped, harmed by units; orders on destructables; what they drop.
5. Fights: missed and critical hits, bounces and lines of missiles, auras on
   attack; sleeping creeps; only those seen attacked (the fog).
6. Abilities: Raise Dead, devouring, spirit link, mana flare, a tornado's
   slow, sentinels, entangled and haunted mines, mana regenerated by
   upgrades, Cluster Rockets' end.
7. Sight: ships' height over the water, forces' shared vision of the map's
   info, the naga's stairs as a slope, detecting in 0.6 s.
8. The camera: shakes, `SetCameraRotateMode`, cinematic models, turned with
   the unit, a pan's height (`...WithZ`).
9. Small natives: `SetItemTypeSlots`, `SetUnitTypeSlots`, `GetSpellAbility`;
   a click on one of the queue.

Left of 2, small: scene 16 of `code-formation` (four on patrol through one
another), all the same to tick 205 of it. There the third turns back at
about -470, 6 (tick 199, as many cells looked at, 19): the game's goes, by
where it's seen at (told each 0.1 s), by about the first cell's middle, 50.5,
64.5, ours straight on to the part's end, as
nothing's between. Perhaps `Path_Visible` sees something in the way
there; it isn't checked. Next: a probe in it (0x6F49BEE0) at that tick. Two checks
were let looser by 2: `code-spells`' step 2 (whom one waits for in the crowd:
a cast 0.97 s later, 1 s allowed), `code-crowds` (two 31.8 apart in one
picture, 30 allowed; the game's nearest are 35.6).

How to find such a difference: the game's events by wc3-run's
`tests/maps/moves-trace.py`, ours printed in the same form where
`moves.meets.rs` searches, waits, tries again; the first tick they differ
at; the units' numbers differ, as each counts them as they come. A change to
how units meet is checked by all of `code-ways`, `code-crowds`,
`code-turns`, `code-formation`, `code-fights`, `code-spells` together: one
alone can be right by what breaks another.

Known not to be as the game: a unit removed is gone at once (there it still
answers till the turn's over); `EnumItemsInRect`'s order (few seen); where by its building one
trained with a rally point comes out (the side nearest it here).

Not known, to be measured if it matters: why a peasant killed as the map
starts keeps the idle workers' button; why a hero with its levels taken
keeps the skills' button with no points; the order in a group of units
selected as they're made, and of the map's units and the code's once moved
(`GroupAddUnit`'s is known: [Groups](#reference));
the order of a neutral camp's units that want one place; why the goblin
laboratory's Reveal is grey with units near.

### Reference

- **Screen Transitions** (`wc3.transitions.open`; `extension/transitions.js`,
  `webview/transitions/`, `server/src/transitions.rs`): the 501 transitions
  of wc3-run's `ScreenTransitionName` native (gl-transitions'), a card
  each, playing under the mouse, found by words or a tag; the one picked
  plays from one picture of the game to another with its parameters (a
  slider by its `@range`, a colour, a texture of the map or the game), and
  its script in JASS or Zinc is copied or inserted where the cursor was.
  The list, the shaders (GLSL ES 3.00, drawn by one WebGL 2 context) and
  the script are `wc3 transitions`'s, the script MCP's too
  (`screen_transitions`, `screen_transition_code`). The crate's version is
  the one wc3-run has: change both. What was set is kept between runs.
  Checked: e2e `transitions` (every shader made by WebGL, a card's
  picture, a parameter, a texture, the script inserted).
- **An agent's tools by hand** (`extension/agent-tools.js`): the rule is
  that what an agent does by MCP a person does by a command, by the same
  code; `wc3 tool <name>` runs a tool (arguments JSON on stdin, the
  answer JSON). **Take Code out of Triggers…** (a map's Explorer menu;
  `wct_extract`: which ones is picked, `sources=src` added when there's
  none), **Run a Scenario in the Game** (`game_play`: a `.scenario` file,
  a lens over it; elsewhere a new one with an example; the pictures on a
  page, `.wc3/play/result.md`), **Run the Map's Script without the Game…**
  (`jass_state` of the map built), **Set Up AI Agents for Every Folder**
  (`wc3 install --user`: `claude mcp add --scope user`, so an agent has the
  server where there's no project yet; without Claude Code, the command to
  copy). Checked: e2e `agent-tools`.
- **Frames** (`wc3.fdf.view`, the button in an `.fdf`'s title;
  `extension/fdf-view.js`, `webview/fdf-view.js`, `editor/src/frames.rs`):
  a view beside the text of one of the file's frames as the game lays it
  out in its 0.8 × 0.6 screen, without the game: fdf-rs's definitions and
  layout (checked against Game.dll's), textures by the skin chosen
  (`UI\war3skins.txt`, the map's `war3mapSkin.txt` over it), texts in the
  game's fonts. The files read: the game's `FrameDef.toc`'s, then the
  `.toc` beside the file that lists it, up to it. It follows the unsaved
  text; what the game would stop at is said. The tree has every frame,
  those hidden at first and those nowhere greyed, why in their tooltip.
  One picked shows its inheritance, size, points and the code that
  reaches it, and is found in the text (the text's cursor picks too);
  dragged, resized by a handle, moved by the arrows (Shift: ten times)
  or given numbers, its own `SetPoint`, `Width`, `Height` change in the
  text (fdf-rs's `edit.rs`), undone as typing is. A frame whose place
  code says is drawn in the middle. The models it
  names are drawn and played as the game does (`editor/src/sprites.rs`,
  `webview/console-models.js`; the rules: UI's README, "Models in an
  FDF"): checked against the game's picture and frames of wc3-run's
  `tests/maps/fdf-models.sh` (`frames.test.rs`, env `FDF_MODELS`,
  `FDF_MODELS_TREE`); one picked says what's played, and why it's black or
  over the whole screen. Grey: a model code says, or one not found. Not
  compared with the game's picture: how a backdrop's background and edge
  are tiled, a text's exact place.
- **Console** (`wc3.console.view`, "Console of the Map's Units", the
  button over a `wc3.bni`; `extension/console-view.js`, the Frames view's
  page, `editor/src/console.rs`): the game's whole console as a unit of
  the project's map has it when the map starts, without the game. A unit
  picked in the bar: its name, life, mana, damage, armor, inventory and
  command card from the map's object data, the building menu and a hero's
  skills opened by a double click on their buttons. A button picked shows
  the object, its tips, its `Buttonpos`, what it lacks; a frame, the code
  that reaches it. Two buttons that want one place are said. The project's
  files saved, it's made anew (unsaved changes of object data aren't
  seen). Checked against the game's own frames (`console.test.rs`, env
  `CONSOLE_GAME_TREES`, the folder the [UI](../UI/README.md) repo's
  `tests/consoles.sh` writes): 55 consoles and menus. The portrait
  plays through its model's camera, in its owner's colour, and the clock
  shows the bar's Time of day, as the game draws both
  (`editor/src/sprites.rs`, `webview/console-models.js`; the rules: UI's
  README, "The portrait and the clock"). **Frames moved**
  (`editor/src/moves.rs`): the bar's "Frames by" picks a function of the
  project's `.j` files that places frames (or makes one, in a library run
  as the map starts); its calls (`BlzFrameSetPoint`, `BlzFrameSetAbsPoint`,
  `BlzFrameSetAllPoints`, `BlzFrameClearAllPoints`, `BlzFrameSetSize`,
  `BlzFrameSetVisible`, `FrameHold`) are run as far as they're known
  without the game (locals, arrays, loops, the file's constants and the
  functions it calls in it; a condition or a value that isn't is said,
  with its line) and the console laid out with
  them, as the text is typed. A frame dragged, resized, moved by the
  arrows, given numbers, hidden, put back changes that text: the numbers
  of the call that alone says it, else calls at the function's end. What
  the game sets again whenever a unit's selected (the command and hero
  buttons, the info panel's icons: their place; those, the item slots, the
  heroes' bars: whether shown) is written with the jvm's `FrameHold`, and
  shown at the game's place without it; for a script without `FrameHold`
  (not jvm) it's said that it may not stay. Checked with 89 frames moved
  by code in the game (`CONSOLE_GAME_MOVED`, UI's `tests/moved.sh`): the
  same 55 consoles, every frame where the game has it. Not compared: which
  of two frames moved over each other is drawn on top. **Frames made**
  (`editor/src/made.rs`): what the function makes (`BlzCreateFrame`,
  `BlzCreateSimpleFrame`, `BlzCreateFrameByType`, of the game's FDF files
  and the TOCs the project's code loads by a path written in it) is in
  the tree and on the screen, as it sets them: texts, fonts, textures,
  models, scale, opacity, colours, bars' values, enabled, tooltips
  (hidden), parents, destroyed, and the lights of wc3-run's
  `FrameSetLight`. Moved, the number changed is the one that says it,
  given to a helper too (`Button("x", 0.1, 0.2)`); else calls put where
  the function last changes it, by its variable or its name. Nothing
  made is said, with why (no definition in the TOCs, a simple frame by
  the other native). Checked against the game (`made.test.rs`, env
  `CODE_FRAMES_TREE`; UI's README, "Frames made by code"). A text
  area is scrolled by the code (`BlzFrameSetValue` of it) and by the
  wheel over it or its bar pulled or pressed, a slider by its thumb
  (elsewhere it's picked and moved): the view's alone, till the code says another. Simple frames are drawn as the game does, all
  together by their levels and layers (`console::levels`; UI's README);
  two textures over each other of one level and layer are said: the game
  draws either on top.
  **Structs** (`editor/src/moves.structs.rs`) are followed as JassHelper
  makes them: instances, `create` (a child's by its parent's) and
  `allocate` with the fields' defaults, static fields and arrays, `super`,
  `stub` methods and interfaces' by the instance's struct, operators,
  delegates, modules taken in, array structs, `S.m.exists`. "Frames by"
  lists their methods too, and whatever calls a function that makes or
  moves frames (`create` is matched by its name, so one too many may be
  listed). A method of an instance is shown with a `this` nothing is known
  of; a module's is shown by the structs' that call it. A frame a field
  has is said by it (`icon.frame`, `this.text`), a private one's only in
  its struct. A global or a static field other code sets too is taken as
  it's declared, said so; one declared with no value isn't known then.
  The functions of the project's other files are followed (a private one
  only in its library), with their libraries' constants; a number written
  there isn't changed from here: calls are put in the function shown. The
  other files, FDF files and TOCs are read as they're typed, not saved. A
  text's width is the game's within 4% (its advances are whole pixels by
  the font's hints), so a line that just fits may break otherwise.
  What it asks of a frame (`BlzFrameGetParent`, `GetName`, `GetWidth`,
  `GetHeight`, `GetText`, `GetValue`, `GetAlpha`, `GetEnable`,
  `IsVisible`; `editor/src/moves.frames.rs`) is what the code has set, or
  what its definition says (a frame's made with it too, by its name or
  as a child: `BlzFrameGetChild`, `GetChildrenCount`, the nameless ones
  the game makes in a control among them). Of the game's own frames, what they are as a map starts
  (`editor/src/game-frames.txt`, read from 1.26a by wc3-run's
  `tests/maps/game-frames.sh` and `.py`, then `GAME_FRAMES_RAW=<it>
  cargo test games_frames_are_marked -- --ignored`: sizes and texts of
  the FDF files are read there, the map's too); not known: what changes
  with what's picked (the info panel's, the command buttons' and the
  hero bar's shown, enabled, values), texts the game's code sets, how
  many are in the GameUI and ConsoleUI (the game adds its own later).
  Dialogs (LogDialog, AllianceDialog, EscMenu...) aren't there in the
  map's initialization: said. Two of one name and context are two frames;
  `BlzGetFrameByName` gives the last there is.
  **Events** (`moves.events.rs`): the triggers the function makes and
  registers (`BlzTriggerRegisterFrameEvent`, actions, conditions,
  `BlzGetTriggerFrame`, `...Value`, `...Text`, `BlzFrameClick`) run as
  its frames are clicked, turned, typed in. With "Play" in the bar the
  mouse is the player's (it comes to the last drawn control: a TEXT
  hides a button, a BACKDROP doesn't); without it a picked frame's panel
  has its events and buttons that make them. What's done is kept as a list
  (none picked: the panel has it, what each ran) and done again after the
  function at each change of the text, a frame known by its name and which
  of those of the name; "Start over" forgets it. What's told runs after
  what runs now is done, as it comes back in a turn in the game. A number
  an event's trigger says is changed where it's written; what it says by
  no number is refused, with the line. `GetLocalPlayer` is the player
  whose console it is. Checked against the game: wc3-run's
  `tests/maps/code-events` (`fdf-models.sh <game> <out> code-events`,
  `CODE_EVENTS_TREE=<out>/tree.json cargo test codes_events`). **Timers**
  (`moves.timers.rs`): those of 0 fire as the function's done, the others
  as the time goes on ("Run timers", or "Next timer" to the next one);
  the time is one of the things done, kept and done again as the clicks;
  5000 fire at most, said. As 1.26a has them: of one time in the order
  they're started, a timer's triggers before its function; a periodic one
  of 0 fires each 0.0001; one let go after a pause fires at what was left,
  once more after its whole time, and stops, periodic or not. Checked:
  wc3-run's `tests/maps/code-timers` (`CODE_TIMERS_TREE`). **Waits**
  (`moves.waits.rs`): `TriggerSleepAction`, `PolledWait` stop a trigger's
  action where it is (in a loop, an expression, a function it called: the
  bodies and calls left are kept, the statement done again with what its
  calls gave), it goes on as the time does; the function shown too. As
  1.26a has them: on at the network's first turn (0.1) after the time;
  who ran it goes on at once (`TriggerExecuteWait` too), the trigger's
  next action once it's done; in a timer's function, a condition,
  `evaluate` a wait ends it, said (`ExecuteFunc` and `execute` can);
  `BlzGetTriggerFrame` and the like tell nothing after it, said.
  Checked: wc3-run's `tests/maps/code-waits` (`CODE_WAITS_TREE`). **Other
  events** (`moves.told.rs`): keys (Esc, the arrows: pressed with Play, or
  by the panel's buttons), chat, a dialog's buttons, a variable set (its triggers run there, each time
  it's another and the limit holds), all as 1.26a tells them; any other
  (units, regions ...) is made to come by its button: who it's of isn't
  known but for the unit it's registered for or the one selected, its
  filter isn't asked, a condition not known is taken as true, said. The game's `common.j` and `Blizzard.j` are read after the
  project's code (`Map::scripts`), so constants and the `...BJ`s are the
  game's. Checked: wc3-run's `tests/maps/code-player`
  (`CODE_PLAYER_TREE`). **Dialogs** are drawn, the game's own
  `ScriptDialog.fdf` frames (`Made::dialog`), their buttons clicked with
  Play or in the panel: the window is made with the first message or
  button, its buttons' frames as it's shown, all gone as it's hidden, so
  `BlzGetFrameByName("ScriptDialogButton", 1)` is the first button of the
  first one shown; as high as its content takes, in steps of 0.048; a
  message isn't broken into lines, however long. One's shown at a time.
  Not shown: the game greys the rest, and with one player its time stands
  till it's closed (here the time goes as you say). Checked: wc3-run's
  `tests/maps/code-dialog` (`CODE_DIALOG_TREES`, 28 of them).
  **Units** (`moves.units.rs`, what the map says of
  one: `console.units.rs`): the map's (`gg_unit_...`) and those of
  `CreateUnit`, asked their names, types, life, mana, stats, items,
  places, owners; groups (of a player, in a range, selected; in 1.26a's
  order: heroes first); a unit picked in the list is selected as the
  player would (the one before told deselected first), one the code
  selects is shown. What the code sets of them is
  followed and the whole console shows it: life, mana, owner, place, user
  data, speed, a hero's level, experience, stats, skill points and skills,
  abilities given and taken, items (made, given, dropped, their charges);
  the list has the units made, not the dead, the food and the heroes' bar
  too; with no one selected the console is empty, as the game's. As 1.26a
  counts: a level or a lasting stat adds to the life there is as much as
  to the most it can be, an item or a passing one keeps its part.
  Types added, damage done aren't followed,
  said. Checked: wc3-run's `tests/maps/code-units` (`CODE_UNITS_TREE`)
  and `code-panel` (`CODE_PANEL_TREES`, eight consoles whole). Not known:
  why a peasant killed as the map starts keeps the idle workers' button,
  why a hero with its levels taken keeps the skills' button with no
  points. **Hashtables** (`moves.tables.rs`), by `GetHandleId`,
  `StringHash` and vJASS's `key`s: as 1.26a has them, one of each type at
  a place; a null handle isn't kept, what was there stays; a handle asked
  as another type's, or destroyed, is null; one flushed whole keeps
  nothing more. Saved where isn't known: what's there isn't known after,
  said; what only other code saves is said too. A handle's number is
  ours, not the game's (said when it's made text). Checked: wc3-run's
  `tests/maps/code-hashtables` (`CODE_HASHTABLES_TREE`).
  **Several selected** (`moves.units.rs`): twelve at most, by the code
  (`SelectUnit`, the BJs) or here: "and with them…" (Shift and a click), a
  button of the panel (its kind's turn, then it alone), Tab with Play. No
  one is selected, as the code has it, till it or the player does: the
  bar's unit is only shown till then. The panel: by `prio`, then by type,
  those whose turn it is bigger and lit, each hero apart; the face, the
  commands, the items are the first's of them. An order's done and told
  in a turn; of several only the player's and passive allies' stay; the
  dead are let go untold. Checked: `code-group` (`CODE_GROUP_TREES`, 26
  consoles). Not known: why, of units selected as they're made, the
  first few are in the group the other way round.
  **Gold, lumber, food** (`moves.players.rs`): 0 at first (the map's
  melee start isn't run), as the code sets them (0 to 1000000); food goes
  on from what it's set to as units come and go, red over the cap; upkeep
  by `UpkeepUsage` (50, 80); `TriggerRegisterPlayerStateEvent` runs where
  the state's set. Checked: `code-resources` (`CODE_RESOURCES_TREES`).
  **Orders** (`moves.orders.rs`, `console.orders.rs`): `Issue...Order`,
  `Group...Order`, `GetUnitCurrentOrder`, `PauseUnit`, the three
  `..._ISSUED_..._ORDER` events; the card lights what the unit's at. By
  hand with Play: the card's buttons (the right one: cast by itself or
  not), what one's pointed at asked in the panel (a unit, "x, y"), "right
  click…". As 1.26a: told where it's given, before the native comes back;
  one with nothing to go for is done at once (`GetUnitCurrentOrder` 0),
  hold stays lit; `IssuePointOrder` of "smart" gives false though it's
  done; a spell for a target given with none is taken and does nothing;
  what's turned on or off, `SetUnitPosition` (told as "stop") end what it
  was at. Needs are asked: mana, cooldown, research
  (`SetPlayerTechResearched` too), targets (`targs`), gold. What an
  ability is ordered with no table says: `ability-orders.txt`, measured
  (wc3-run's `tests/maps/abilities.py`); the orders' numbers,
  `orders.txt`, are Game.dll's. Units go at once at their speed, by the
  ways below; what a spell does, fights, work, what's built or trained (paid
  for, Cancel shown) aren't followed, said. Checked: `code-orders`
  (`CODE_ORDERS_TREES`, 122 steps, what's not compared is named there).
  **Spells** (`moves.spells.rs`): `..._SPELL_CHANNEL`, `CAST`, `EFFECT`,
  `FINISH`, `ENDCAST`, `GetSpellAbilityId`, `GetSpellTarget...`; a unit's
  death is told too. As 1.26a: there and faced (0.03 s and its
  `turnrate`), CHANNEL and CAST together (in the order's native, if it's
  faced already), EFFECT a casting point later, the mana and cooldown
  after it (a stop in EFFECT doesn't save them); FINISH, ENDCAST at the
  end, the target let go by then (null, 0,0). Broken off: ENDCAST alone,
  the target still there, before the new order is told; stopped in CHANNEL
  or CAST itself FINISH comes after it; the target dead before the effect:
  FINISH, ENDCAST, no mana spent. What's done at once has all five in the
  order. `UnitResetCooldown` isn't so yet for an order right after it. A
  paused unit takes only "stop"; let go, its order is given again, told.
  One for a place ordered on a unit is told as an order to a place.
  Channel (`ANcl`): its data says its target, its order, how long it's
  held; "Disable Other Abilities" locks it. Each ability's own way (`now`,
  `self`, `quiet`, `+time`) is in `ability-orders.txt`, measured. Checked:
  `code-spells` (`CODE_SPELLS_TREES`). Not there: Cluster
  Rockets' and such ends by their data (seconds measured),
  `GetSpellAbility`.
  **Casts** (`moves.casts.rs`, `console.casts.rs`): what a spell does, by
  what its ability works by (`code`) and its data, at its level; so a
  custom ability made of one has it too, an item's as well. As 1.26a:
  - At once or as what's thrown comes (`Missilespeed`): damage (spells',
    magic's, by the armor), healing (on one ethereal 1.66 of it), mana
    burned; a wave reaches each as it comes there; a chain goes on each
    0.25 s, the healing one to the most hurt.
  - Left on a unit: one of an ability at a time, its buff (what
    `GetUnitAbilityLevel` answers to), for its `Dur`, a hero `HeroDur`:
    slower (from 150) and quicker (to 400), stunned, held, silenced, an
    animal (its speed), ethereal, safe, unseen till it attacks or casts;
    damage each second, the first at once or a second on. Shadow Strike's
    slow wears off each second, Doom's is till death and makes its demon,
    one asleep wakes as it's hurt.
  - Held (Blizzard, Earthquake, Drain Life): over with what's cast. Where
    a star or a lightning falls is the game's dice: each in turn here,
    noted.
  - Summoned: told (`..._SUMMON`), in front of its caster by the
    ability's area where it's free, or where it's told; it dies as its
    time's over (`UnitApplyTimedLife` too). An infernal lands 1 s after
    it's told.
  - Another shape (Metamorphosis, Chemical Rage, Robo-Goblin): another type
    after `Dur`, for `HeroDur` if it has one; Chemical Rage's EFFECT is told
    again as it's over.
  - An ability's order isn't always what `Order` says: the Lava Spawn's is
    `lavamonster`, Inferno's `dreadlordinferno`, Drain Life's `drain`.
  Not done is noted as it's cast. Checked: `code-casts` (60 abilities,
  `CODE_CASTS_TREES`).
  The rest of them (`moves.powers.rs`). As 1.26a:
  - Purged: off with its buffs, then slow, a part less each (`DataA`);
    one summoned is hurt by what dispels. Spell Steal: the buff goes to
    the nearest of the other side. Voodoo takes off what's bad.
  - Another's unit is taken (Charm, Possession, Control Magic, of one
    summoned only): not one with a cargo hold (`Abun`). A banshee flies
    into it, stunned, and dies. Dark Conversion makes it a zombie, whose
    it was still, told as summoned to its caster's owner.
  - Arrows (`AHfa`, `ANba` ...): one is an attack (its point, its cooldown),
    turned on it's each attack while there's mana. One killed under Black
    Arrow is a minion, told before the death.
  - The dead: raised whole, told as summoned; a ghoul eats till it's
    whole.
  - Of two abilities with one order it's the one given last.
  - An upgrade's life and mana (`rhpx`, `rhpo`, `rmnx`) is its units' at
    once, as great a part as there was.
  Dice, noted: where a volcano's rocks, a stampede, locusts strike. Not
  there: a tornado's slow, a mana flare's burns, a spirit link's sharing,
  the mana's regeneration by upgrades, devouring, sentinels, entangled
  mines, Raise Dead. Checked: `code-powers` (64 scenes,
  `CODE_POWERS_TREES`).
  **Under them, by themselves** (`moves.autos.rs`). As 1.26a:
  - One stunned or asleep is told 851973, as paused; what it was at (a
    spell not yet cast too) is kept, what it's ordered meanwhile is taken
    untold, the last of it; 0.01 s after it's itself again that's ordered,
    told. Silenced: an ability's order isn't taken; an animal attacks and
    goes. Held: its way is over, another is taken and waits. What fights
    one made ethereal: that one's told to stop.
  - Cast by itself (Heal, Inner Fire, Bloodlust, Slow, Curse, Faerie Fire,
    Cripple): with nothing to do it looks round as it's made, as it's
    done, as it's hit, else each 3 s; heals whoever's hurt, the rest go on
    those that fight. Which of several: the nearest here, unknown there.
  - One that can't fight, hit by an attack, runs 300 from it, told 851983
    (a worker 851986). One unseen attacks no one unless told.
  - A phoenix with no life left is told 852482 and its spell's events, an
    egg 1 s after; 10 s later itself again. Its egg killed is dead.
  - Militia: to the nearest hall, there another type for 45 s; the bell
    (`townbellon`) tells all in its area, the last first. Of several timed
    lives the shortest counts (`BTLF` has a level then).
  - The panel's icons: the buffs by their ids, the last first, 8 at most.
  Checked: `code-buffs` (`CODE_BUFFS_TREES`).
  **Places** (`moves.places.rs`): locations, rects, regions, the map's own
  `gg_rct_...`, bounds, start locations, `GetLocationZ` by its terrain,
  and every `...Loc` native that's followed as its x, y one; a building's
  rally point. As 1.26a: one removed isn't null, all it's asked is 0; what's
  made, put or ordered at none isn't; a spell's target let go is a place
  at 0,0, a spell with none has null; `GroupEnumUnits...Counted` puts in
  all, whatever it's told; a rect has a unit if it has its whole 32 by 32
  cell, a region is of such cells, all a rect touches; `IsUnitInRange`
  counts to the unit's edge, `GroupEnumUnitsInRange` to its middle.
  Blizzard.j's filters are there (`GetUnitsInRectOfPlayer`,
  `GetUnitsOfTypeIdAll`). Trigonometry, roots and powers too: a last digit
  can differ (the game has its own tables). Checked: `code-places`
  (`CODE_PLACES_TREES`). Not known: the order in a
  group of the map's units and the code's once they've moved.
  **Regions' events** (`moves.regions.rs`): `TriggerRegisterEnterRegion`,
  `LeaveRegion` (the BJs and GUI's too), `TriggerRegisterUnitInRange`, as
  units walk, are put, made, revived. As 1.26a: a unit come to another
  cell leaves the regions that have the old and not the new, then enters
  those the other way, the region last given cells first; the filter's
  asked in the native itself (no `GetTriggerUnit` yet), the triggers run
  once what runs is done, so the unit may be elsewhere by then.
  `GetTriggerPlayer` is null. Nothing's told of cells changed under a
  unit, a death, a removal. A unit's range is looked at every 0.125 s from
  when it's registered, to the other's edge; those in it already are told
  the first time. A region made in `globals` crashes the game at
  `RegionAddRect`: said. Checked: `code-regions` (`CODE_REGIONS_TREES`).
  Not so: a unit removed still answers (its place, its regions) till the
  turn's over there, here it's gone at once.
  **Items** (`moves.items.rs`): taken, dropped, given, moved, used, by the
  code and the player (with Play: a click on one uses it, a place or a unit
  asked if it needs one; a right click takes it up, then a slot, a place, a
  unit). As 1.26a: PICKUP_ITEM and DROP_ITEM are told in the native (as a
  unit comes there, if it walks), the item its by then, its still; one of
  another's is dropped, then taken; one there's no place for stays on the
  ground. Used: an order (852008 and its slot), all five spell events at
  once, USE_ITEM with the charge spent, DROP_ITEM as the last is, then it's
  gone; a town portal is cast its time first. `UnitUseItem` of one for a
  target is true and does nothing; `UnitUseItemPoint` is always false.
  Put down (852001) no order is told, moved to a slot (852002 and it) one
  is. A tome or a rune is taken and dropped, not used: it works with the
  slots full. Cooldowns are by group (`cooldownID`), kept for those taken
  later; `UnitResetCooldown` resets only what's held. What's done: life,
  mana, stats, levels, experience, gold, lumber; else said. What each is
  used with no table says: `item-orders.txt`, measured (wc3-run's
  `tests/maps/items.py`). Checked: `code-items` (`CODE_ITEMS_TREES`).
  Nearly so: `EnumItemsInRect`'s order (few seen).
  **Sight** (`moves.sight.rs`, `console.sight.rs`): `IsVisibleToPlayer`,
  `IsFoggedToPlayer`, `IsMaskedToPlayer`, `IsUnitVisible` and its like,
  fog modifiers, `SetFogState...`, `FogEnable`, shared vision. Kept only
  when the project's code asks of it. As 1.26a: cells of 128, masked, fogged
  or seen, looked at anew each 0.4 s; the fog's state, a modifier as it's
  made (not as it's started) and a unit made show at once. A unit sees a
  circle round its cell, `sight` by day, `nsight` by night, changing by 200 a
  second; a modifier's circle has its radius in whole cells, none to the
  north's last row. The units (not the buildings) of a player the map hasn't
  see 4 cells. `IsUnitInvisible` is true of any not seen. **In its way**
  (Game.dll 0x6F409E00, taken cell by cell): a cell's height is the highest
  of its corners' cliff levels, 128 each, or what stands in it: a tree's, a
  gate's, a creeps' building's `occH` over the cliff level at its place (that
  one cell alone, however wide it is). The circle's cells go from the middle
  out, each past two nearer ones: one higher than the unit's own level is
  seen and hides what's past it. The 3×3 round it is always seen; who flies
  sees over all. Kept as the game has them: one killed or removed clears its
  cell for others as high there too; a bridge's middle cell stays high after
  it; at the map's edge the middle's cells are taken out of their order.
  Checked: `code-trees` (`CODE_TREES_TREES`) and `code-sight`
  (`CODE_SIGHT_TREES`), each cell the same. Nearly so: one that detects does at
  once (there in 0.6 s); on the naga's stairs one's as high as their
  `cliffHeight` (there as their slope is). Not there: ships' height over the
  water, forces' shared vision of the map's info, the fog in what units go
  for.
  **Destructables** (`moves.trees.rs`, `console.trees.rs`): those of
  `war3map.doo` (`gg_dest_...`, their life) and those the code makes, dead
  ones too: put on the grid by their pathing's sides, life and its most,
  killed, restored, removed, `TriggerRegisterDeathEvent` (told within the
  call, once more as one's removed), `EnumDestructablesInRect` in the game's
  order, the occluder's height; hidden they're in sight's way still. Not
  there: units harming them or chopping, orders on them,
  what they drop, their looks.
  **Ways** (`moves.cells.rs`: the cells and the searches, Game.dll's own
  read; `moves.ways.rs`, `console.ground.rs`): units go round `war3map.wpm`'s
  cells, the destructables', the buildings' `pathTex`, those who stand. A
  cell is 32; a unit takes a square of 1 to 4 a side by its collision (under
  16, 32, 48). As 1.26a: first a wide search (0x6F49A640) over free squares of
  64 to 512, without units, 400 looked at; then cell by cell (0x6F4A3CC0, 700
  looked at) to a place some 640 along it; at each turn straight on as far as
  nothing's between (0x6F49BEE0). What can't be come to: as near as it can,
  the order's done then. Something new across the way: up to it, then another
  way. Made, put (`SetUnitPosition`, summoned) where there's no room
  (0x6F4A3FF0): the first cell with room in rings round it (bottom row to the
  right, up, top row, down), at its middle, as high as the place given
  (a bridge's deck counts); `SetUnitX`, who flies, buildings aren't moved. One
  told to go from inside a tree is put out of it first. One follows another
  to `FollowRange` from side to side. A destructable removed takes what it
  does dead till the time goes on. Checked: `code-ways` (`CODE_WAYS_TREES`):
  each place the same; the ways within a cell or so, the time within 0.4 s.
  It looks from each corner again for how far on it sees, with those who
  stand there then. The wide way's points are cells' middles; its next
  part's looked for within 0.98 of a cell of this one's end. Not there: a
  building made on another isn't put aside; waygates.
  **How they turn** (`moves.turns.rs`, `moves.soft.rs`): a tick (0.03 s, the
  game's clock of sums truncated) at a time, in Game.dll's software floats,
  bit for bit (now and then, some 327 ticks apart, less later, a tick lasts
  0.035 s by those sums): the velocity kept, its way turned by `turnRate` at most,
  standing while it has more than `propWin` to turn; there within 0.49 of a
  cell. The body after it by `orientInterp`. Checked: `code-turns`
  (`CODE_TURNS_TREES`, 44 scenes, tick by tick); the running game's numbers
  taken by wc3-run's `WC3RUN_PROBE=6f494179:7`.
  **Those who meet** (`moves.meets.rs`), a tick (0.03 s) at a time while any
  two are near: each looks at the cells one cell ahead (0x6F49D8D0). One who
  goes is there (0x6F49D770): it waits 5 ticks for it; unless that one's the
  same player's and slower: then that one's told to wait 20, and it goes round
  it. One who stands, waits, turns is there: another way's looked for, round
  all who don't go just then (after a long search, 10 ticks between two). Some
  8 such tries without coming to a turn of its way, 2 within 12 cells of the
  end: the order's over there. Those told last are moved first; those just
  told, not yet gone, stand for the ones before them. Turned over 60 degrees,
  it turns where it stands. Checked: `code-crowds` (`CODE_CROWDS_TREES`, 24
  scenes: head on, across, from behind, in a gap, a corridor, to one place):
  when and where each ends, none goes through another; three against three
  only that they end. By the probe 12 scenes of 24 are the game's all along,
  8 more within 3 units. A wall or a tree it would touch is as one who
  stands. A player's searches have 1100 looks in two ticks, who's over waits
  in line. Who waits still turns to where it's told to go.
  **Groups** (`moves.groups.rs`, Game.dll's `CPrCluster`): the first 12 of a
  group told to go to a place. Those within 40 cells of one another by the
  way go together, at the slowest's pace, to places in rows by their types'
  `formation`; those who belong behind are held till the ones before them are
  ahead, 99 ticks at most. On a long way the whole row goes by its points.
  They don't see one another as they set off (65 ticks), and wait for one
  another when they meet, never go round. A patrol has no formation: each by
  itself. `GroupAddUnit`'s order there: heroes first, by type, then as made.
  Checked: `code-formation` (`CODE_FORMATION_TREES`, 22 scenes, 93 units,
  each within 12 units all along). Not as there: four on patrol through one
  another, two of them from their third way on.
  **The camera** (`moves.camera.rs`): put, panned, its fields, bounds,
  setups (`gg_cam_...` of `war3map.w3c` too), after a unit; where it looks,
  where it's at. As 1.26a: places are asked as of the last picture, fields
  as they're now (angles in radians, a setup's in degrees); all goes evenly;
  with no time said 3000 a second; `SetCameraQuickPosition` moves nothing.
  Checked there too. Nearly so: its height (the game smooths the ground's).
  Not there (noted): shakes, `SetCameraRotateMode`, cinematic models,
  turning with the unit; a pan's height (`...WithZ`).
  **Shops** (`moves.shops.rs`, `console.shops.rs`): bought of by the code
  (`IssueNeutralImmediateOrder(ById)`, one's own by `IssueImmediateOrderById`;
  at a target it's always false) and the player, a click on the goods. As
  1.26a, all in the native: the order told of the shop, SELL_ITEM or SELL
  (the trigger player the shop's, the item no one's yet, the unit its
  buyer's already), PICKUP_ITEM; not with the slots full, the gold or the
  food short. Who buys: of those in range (`Aneu`'s first data) the most to
  the north, not the nearest; one who's come is seen at the shops' next look
  (each 2 s, the first at 2.05 s). Stock: full from the start, with a
  `stockStart` one then, one more each `stockRegen`; the card shows it.
  `AddItemToStock` and its like work only where there's `Asid` (`Asud` for
  units): a marketplace, not a goblin merchant. An item given to a shop with
  `Apit`: PAWN_ITEM, DROP_ITEM, half its gold (`PawnItemRate`).
  `SetUnitOwner` to another: CHANGE_OWNER, what it did over. A town portal
  takes him and his near to the hall's right bottom corner; scrolls raise
  the dead (Animate Dead anyone's, Resurrection his own); with none near
  they aren't used. Checked: `code-shops` (`CODE_SHOPS_TREES`). Nearly so:
  where those taken or raised stand (within a cell or two). Not there:
  `SetItemTypeSlots`, `SetUnitTypeSlots`.
  **Healing** (`moves.healing.rs`): life and mana come back as the time
  goes on ("Run timers" runs while there's some to come). As 1.26a: all the
  time, not in steps; by `regenHP` when `regenType` says (night, blight:
  the map's and `SetBlight`'s), `regenMana`, a hero's strength and
  intelligence (0.05 a point; none of it while it's paused; the 0.01 of
  mana most heroes have isn't there), items (two rings add). An aura gives
  a buff of 4 s each 2 s, the first 0.5 s on (its owner has its own at
  once); a fountain's two at a time add up, so it's twice as fast after
  2.5 s. Potions over a while give each second, the last one drunk only.
  With 0.405 life or less a unit's dead. `TriggerRegisterUnitStateEvent`
  is told as the limit is come to, in the native that does it or by the
  time, the last registered first; one that holds already isn't, EQUAL and
  NOT_EQUAL never are (said). The time of the day goes on too
  (`SetFloatGameState`, `SuspendTimeOfDay`, `SetTimeOfDayScale`), 0 at
  first. Checked: `code-healing` (`CODE_HEALING_TREES`).
  **Damage** (`moves.fights.rs`, `console.fights.rs`): of the attack's kind
  by the armor's (`DamageBonus...`), then, of `DAMAGE_TYPE_NORMAL` alone,
  1 / (1 + 0.06 × armor) (a hero's agility, items, upgrades in it); none
  to one invulnerable, of magic to one immune. As 1.26a:
  `EVENT_UNIT_DAMAGED` is told in the native with what's done of it, the
  life taken after (of what it is then); 0 or less is told too. Killed:
  the experience (a level told), then its death, its killer said.
  Experience is shared by the player's heroes within 1200, each by its own
  level (`HeroFactorXP` of creeps); none there: by all of them. One
  removed has its part till the turn's over; `SuspendHeroXP`,
  `SetPlayerHandicapXP`. The creeps give a bounty, others as
  `PLAYER_STATE_GIVES_BOUNTY` says. `SetHeroLevel(h, 1)` of a new hero
  makes it the second level. Checked: `code-damage`
  (`CODE_DAMAGE_TREES`).
  **Attacks** (`moves.attacks.rs`): in range (from edge to edge) it swings
  (`..._UNIT_ATTACKED`), hits at its damage point or shoots, waits its
  cooldown (a hero's agility, items); stopped before the hit it has none.
  One with nothing to do looks for the nearest (buildings that don't fight
  last), on its way by "attack" or a patrol too; one hit goes for who did
  it, with those of its side within 600; a peon runs; a creep's camp comes
  with it. After, it's back within 50 of where it was; 1000 from there and
  long unhurt it's told to go back (a creep in any case). An order to
  attack one invulnerable is one to its place. Mortars hit all round by
  their areas, their own too. Immolation burns each second (a paused one
  once) for its mana, out with it. Dice are the game's: the middle of them
  here, said. Checked: `code-fights` (`CODE_FIGHTS_TREES`): who does what,
  within half a second (the game begins when it picks). Not there: missed
  and critical hits, bounces and lines of missiles, auras on attack,
  sleeping creeps.
  **Making** (`moves.making.rs`, `console.making.rs`): units, upgrades,
  heroes made alive, buildings made another, seven asked at once. As
  1.26a: the order's told, then paid, the first starts (`..._START`) if
  there's food for it (else it waits), the next as it's done; a timer due
  then comes before. Let go (851976, the last asked): units and upgrades
  told, then given back, a building's price (0.75 of it) back, then told;
  all of it back as the building dies. A hero's alive again 3 s after its
  death's over (`HERO_REVIVABLE`), its price and time in fives. A building
  made another is it at once, its greatest life the old till it's done; it
  costs the whole of its price or what's over the old by
  `RelativeUpgradeCost`. Built: the price is taken as it's ordered, the
  place on the grid of 64 and free (on blight, if it says so), there with
  a tenth of its life as the worker comes, the rest as it goes on: by a
  human's beside it (each more 0.6 as fast, 0.15 of the price), an orc's
  or elf's in it (an ancient takes it), an undead's by itself. Mending
  takes 1.5 of the time, 0.35 of the price, a piece of gold as it's
  begun. The panel of a building at work has its queue. Checked:
  `code-making` (`CODE_MAKING_TREES`), `code-queue`
  (`CODE_QUEUE_TREES`). Not there: a mine haunted or entangled, a click
  on one of the queue.
  Not known: the order
  of a neutral camp's units that want one place, why the goblin
  laboratory's Reveal is grey with units near.
- **In `.fdf`:** go to definition (into the game's archive), references,
  hover (line, place, enclosing frame), rename (the project's frames and
  keys, not the game's); outline as a tree; workspace symbols; completion
  in a string (`"` starts it); a path string links to its file (`IncludeFile
  "UI\FrameDef\UI\EscMenuTemplates.fdf"`); an inherited frame declared
  nowhere: `unknown-name`, once the game's files are seen.
- **From code:** F12, references and rename through such strings;
  Ctrl+Space in any string offers frames and keys (not on `"`); `"` closes
  itself in JASS.
- **`.toc`:** a frame file a line (the game's `FrameDef.toc` in the model
  with its files; a map's via `BlzLoadTOCFile("war3mapImported\\Menu.toc")`,
  which may list the game's). Lines coloured, each a link (the project's
  over the game's); warnings `missing-file` (neither the project's nor the
  game's; an FDF string naming a `.fdf` too) and `toc-last-line` (no line
  break after the last: the game doesn't read it). A string in code naming
  a file the project sees links to it.

## SLK tables

A `.slk` opens as a table to edit; **Open as Text** / **Open as Table**
switch (title bar, Reopen Editor With, Explorer). The text is highlighted
and checked by [slk-rs](../slk-rs/README.md) (records, values, formulas,
comments; parse errors and lint as typed).

- **The table is the same document:** the server reads the sheet from the
  text and turns a written cell into the fewest text edits (`sheet.rs`,
  `slk_rs::set_cell`): the cell's `K` changes, a new cell a record in
  reading order, a cleared one loses its record, neighbours keep their
  place (`X`, `Y` carry over). Input becomes a number, `TRUE`/`FALSE`, an
  error (`#VALUE!`) or text; a text cell stays text; `"quoted"` is text.
- **Drawn on a canvas, only what's in view** (`webview/slk.js`): 50,000
  cells scroll like a few.
- Column letters, row 1 (**Row 1 as header**), row numbers and column A
  (**Freeze column A**) stay in view; **Find rows** keeps matching rows;
  arrows, Page Up/Down, Home/End (Ctrl/Cmd: edges); Enter, F2, double
  click or typing edits, Enter/Tab write and move, Escape cancels, Delete
  clears; copy/paste a cell or a tab-separated block; numbers right,
  booleans and errors coloured, formulas italic, comments marked; hover
  shows a cell's text, formula, comment.

## World Editor

The map's world (terrain, cliffs, water, doodads, units, regions,
cameras, pathing, sounds, info, object data, triggers) seen and edited
in a VS Code page, as World Editor and [HiveWE](../HiveWE-main) show it.
HiveWE (C++, Qt, Vulkan) is the reference for *what* to compute (tile
variations, cliff meshes, water colours, camera); none of its code is
taken as is. Others used: Retera's Model Studio (billboards, highlights,
geoset colours), Waric (how the game reads cameras and heights).

Code: `editor/` (lib `wc3_editor` over `wc3_server`'s project model, run
as `wc3 editor`): `session.rs` (the open map, `Snapshot` undo),
`protocol.rs`, `lock.rs`, `tileset.rs`, `terrain.rs`, `textures.rs`,
`cliffs.rs`, `types.rs`, `placed.rs`, `overlays.rs`, `picture.rs`,
`edit.rs`, `pathing.rs`, `minimap.rs`, `resize.rs`, `tiles.rs`,
`newmap.rs`, `objdata.rs`, `constants.rs`, `anim.rs`, `particles.rs`,
`light.rs`; models in `../mdx-rs`, CASC in `../casc-rs`. The page:
`extension/world-editor.js`, `extension/webview/editor/` (`camera.js`,
`terrain.js`, `objects.js`, `particles.js`, `light.js`, `overlays.js`,
panels: `mapinfo.js`, `constants.js`, `objecteditor.js`,
`thinglists.js`, `mapsettings.js`; the trigger editor
`webview/triggers.js`).

### Rules

- **Rust does the work, the page draws.** A process per project (`wc3
  editor --project <root>`) holds the map: reads every file through
  `game::Lookup`, decodes textures and models, works out what's drawn
  and applies every edit (brushes, placement, undo). The page
  (WebGL2) uploads what it's sent and sends back input; it never edits
  the map.
- **The editor protocol:** `server/src/protocol.rs`'s framing (`u32`
  length | `u8` kind | body, LE), its own kinds documented in its Rust
  module, a JS twin in the page. The extension passes frames as bytes
  without reading them: big arrays go with no JSON.
- **One project, one map, one editor,** across VS Code windows too (an OS
  file lock keyed by the project path: a crash leaves none; a second
  window says where it's open). Reopened just after closing, it waits for
  the old process, then retries 5 s before saying another window has it.
- **The files are the truth** (the files the build reads; hybrid). An
  edit is written to the layer the file comes from (a folder root's file,
  inside a map root). A file no root has isn't written anywhere by
  itself: the editor asks where (`Missing`, `SaveInto`: the first root,
  another, or a folder or map made a root in `wc3.bni`). A project with no
  root or no `war3map.w3e` is asked a root the same way, or a new map is
  made in a folder root (`newmap.rs`; in development a map is files).
- **In step both ways with text forms and the disk** (decided with the
  user, step 7): an open text form and the editor are one (the text is
  the truth). The editor says which pieces have one (`Follow`); typed
  text comes in (`Text`, debounced; an undo; an error said, nothing
  taken); its changes go out to the document (`TextOut`: then the
  document holds them unsaved); its Save has VS Code save those documents
  (`SaveDocs`) and writes the rest. An echo is ignored. The process
  watches the roots (`notify`, 200 ms), takes in each changed piece that
  has no editor changes; one that has is kept and said (Reload drops
  them). Its own saves aren't changes (bytes hashed). Page frames during a
  gather wait their turn.
- **World Editor's derived files are made again on every save** that
  changes their inputs: `war3map.wpm`, `war3mapMap.blp`, `war3map.mmp`
  (MCP `map_derive` the same). **What can be made of the map's files
  lives in `.generated` alone** (`project::GENERATED`, beside `wc3.bni`,
  put in its `.gitignore`): the minimap's picture and icons and the shadows
  now, converted icons and textures later (`build::GENERATED_NAMES`). The editor writes
  them there, nothing asked (a new map, a repository with none); a build
  makes them anew there each time (`build::DERIVED`, the editor's code
  given by the one binary) and never reads a root's copy (a map saved by
  World Editor has one: it may show what's no more). `.generated` is a
  layer over the roots. The pathing isn't one of them: a
  brush paints it, it's the map's own (a root's `war3map.wpm`).
- **The baked shadows (`war3map.shd`) are World Editor's, cell for cell**
  ([how](#reference-the-shadow-map)), made on a save, by `map_derive` and
  by a build. Not for `script=jvm` nor `script=as` without UjAPI
  (`build::has_shadows`): the original game can't run those maps, and
  wc3-run draws its own shadows; then the map has none, a root's neither,
  unless `[build] keep=war3map.shd`.
- **Heights the camera looks at depend only on where and how far,** never
  time: nothing drifts after a move; over the same place it's the same.
- **A drag never goes on by itself:** a button released outside the page
  is released on the next move without it or on focus loss.
- **The view of each map is kept** (layers, camera, time of day, minimap
  place) in `globalState` by project folder, plus its own copy this run
  (globalState updates late).
- **MCP tools where they make sense:** what the editor computes that an
  assistant can use without the page becomes a `wc3 mcp` tool over the
  same Rust code.
- **Each step ends working:** built, tested (Rust tests on `../maps`, an
  e2e step), this list updated. The work in hand alone has an e2e step.

### Status

Steps done: 1 the shell, 2 terrain, 3 cliffs, 4 doodads and units, 5
overlays, 6 editing (a terrain brushes, b things placed, c regions and
pathing, d cameras, e a thing's properties, f sounds, g–h the object
editor, j map info, gameplay constants, game interface, the
triggers panel), 7 in step with the rest, 8a animation, 8b particles, 8c
light, 8d size and tiles, Reforged HD a–f. Open:

- Fog's exponential styles are drawn linear.
- Research (low priority, [Status](#status) at the top):
  the minimap picture's last error, `.mmp`'s last pixel.

### Reference: the page

- **WC3 Editors** view beside WC3 Maps (every project, open or not; click
  opens/shows, menu closes); **Open World Editor** over `wc3.bni` (beside
  Build), its Explorer menu, the palette. Closing the panel ends the
  process; a crash is said with a way to reopen.
- **Bar:** the map's name (size, tileset, author); icon buttons with the
  page's tooltips (name, key, what): undo, redo, save, reload, Test map,
  the windows (Tools, Map, Triggers, Info, Constants, Interface,
  Objects), layers, time of day (dragged while the day runs, it continues
  from there), controls (F1), Donate. Under the view: what was said, and
  the game's X, Y, Z and cell under the mouse. `ResizeObserver` follows
  the page size.
- **Windows:** one open at a time (its button lit, a second click or the
  cross closes); Tools and Map on the right 12 px in, the rest over all of
  it 12 px in; none at first; a panel closing itself unlights its button.
  Object editor kinds and buttons (New, Copy, Paste, Delete, Export,
  Import, Raw data/Ctrl+D) are icons.
- **Minimap:** top left at first; left button held moves the camera
  there; right drag moves the minimap within the view (kept with the
  view).
- **Camera:** right drag, WASD, arrows (the map follows the mouse both
  ways), a trackpad (`webview/gestures.js`, the model viewer's too: a pinch
  zooms 1:1, two fingers move, with Alt turn; told from a wheel by
  `wheelDelta`'s notches; the setting `wc3.view.scroll` when that's wrong), Page Up / Page Down (higher or lower, kept as it's moved, the
  camera never under the ground; Home resets); Ctrl+Shift+C as WE's: the
  game's angle, turn and distance over the same place (`gameView`,
  `MiscData.txt`'s 304, 90, 1650), a command (`wc3.editor.gameView`): the
  key is VS Code's external terminal's otherwise;
  two cameras, Game camera (V) switching. The game's: the ground's
  height there (HiveWE's and Waric's `interpolated_height` /
  `CM_GetHeightAtPoint`, unsmoothed; a cliff a jump). The developer's
  (default): heights convolved with a Gaussian of deviation distance / 8
  from a Gaussian pyramid (`HeightPyramid` in `terrain.js`: Burt and
  Adelson, kernel [1 4 6 4 1]/16, level k deviation sqrt((4^k − 1)/3)
  cells, continuous between levels as trilinear mips; within 7% of a true
  Gaussian of a step); never below the ground at the eye. Diablo's map:
  its steepest step a cell vs the game camera's ten. A given height (a
  thing looked at, a camera looked through) is kept till the camera
  moves. Field of view: the game's horizontal fov made the picture's
  height as the game does, 2 atan(tan(fov/2)/1.66) (45.8° for WE's 70;
  Waric's reading; HiveWE used 50° high); roll turns the picture
  clockwise (Waric).

### Reference: what's drawn

- **Terrain** (`tileset.rs`, `terrain.rs`, `textures.rs`): ground textures
  by `TerrainArt\Terrain.slk` (never a hardcoded list), sent once and
  cached; per tile up to four layers with variations (HiveWE's
  `get_tile_variation` and blend order; a tile `u32` texture | cell <<
  16, flags: cliff, ramp's ground or side); corner heights with layer height; WebGL2
  `texelFetch`, a quad per tile instanced. Water at its height, colours
  `TerrainArt\Water.slk`. Boundary and blight shown. In HD a ground or
  cliff texture is its `_Diffuse.dds` first.
- **Cliffs** (`cliffs.rs`): models `Cliffs<ABCD><n>.mdx` in the type's
  `cliffModelDir`, a variation the game's files have (no table); drawn
  instanced, a quarter turn, each vertex lifted by the ground between the
  corners under it; no ground under.
- **Ramps** as the game has them (Game.dll 1.26a, not HiveWE's rule, which
  left slits): `w3e_rs::ramps` tells each point's part, its rise (1/2, where
  two meet 1/4 or 3/4 of a layer) and each cell (`Ramps::cell`): the ramp's
  own is ground; at its sides a `CliffTrans` model of the table's 16 shapes
  over two cells; no such shape: ground. The 274 maps of the test folder:
  every model there, no cell bare.
- **Things placed** (`types.rs`, `placed.rs`): a type's fields from the
  game's tables and `ItemFunc.txt`, the map's object data over them by the
  metadata's keys; since 1.32 art from the skin files
  (`DoodadSkins.txt`, `UnitSkin.txt`: `file`, `numVar`, `vertR` lists;
  `file:hd` with HD). The model as HiveWE finds it (`placed::model_of`: a
  doodad's variation after its name, a destructable's in place of the
  extension, `texFile` its replaceable texture; a unit's or item's
  `file`); geosets hidden at `Stand`'s start left out; textures ≤256;
  team colour the average of `TeamColor<nn>.blp`; units on the ground,
  doodads at their height; a type's `maxPitch`/`maxRoll` tilt it
  (`placed::tilt`, as Waric's `G_ApplyObjectTerrainTilt`): below 0 a
  fixed turn in radians, after the stretch (looked at beside the game on
  DeadSoul and Black Shield Fortress; Diablo III beta's floor bricks: a wall with
  `maxRoll=-180.64`, 3π/2), above 0 the most it leans with the ground,
  degrees; turned `Rz·Ry·Rx` (`placed::turn`, the page's `placeTurn`,
  instance floats 16–17). The map's `vertR`/`G`/`B` by variation
  (`vertr01`...; version 1 `dvr2`). A layer is one-sided but with 0x10, as
  the game: a room's walls seen through from outside, a mirrored thing
  (a negative scale) inside out. Picking (`Objects::hits`): the box first, then
  the model's triangles (through an arch's opening what's behind is met;
  units and items too), only by the side drawn (one-sided layers, mirrored
  things: a pillar the camera is in hides nothing) and where the texture isn't clear (a glow's
  square, a leaf's corners: `layer_seen`; a model clear all over gets a
  cube; the page's green of what's picked is weighed the same, `seen` in
  `objects.js`), a click helper's cube; nearest
  first, but the smaller ones within it before it (never one behind a
  surface met). What's animated is met **as it's drawn** (`placed::Posed`,
  the shader's `skinned` and `facing` in Rust: keep the two the same): the
  click brings a `Pose` (the last picture's time, still or not, the
  camera's axes), a thing's place in its loop is its instance's float 18,
  a geoset hidden now isn't met; the box first tried is of the whole
  animation (`Reach`, made once a model). A click again at the
  same place (the camera not moved) picks the next there, inner to outer,
  then the first again (`Pick`'s `after`; the bar says `2 of 5 here`); a
  double click doesn't go on to the next.
  **Click helpers** (layer K, on as World Editor has them): WE's cube
  (`UI\WorldEditData.txt` `ClickHelper`, `ClickHelperScale` 0.4,
  `ClickHelperColor`'s alpha) for the types with `useClickHelper` and, ours,
  whatever has no mesh or whose model isn't found, and what lies flat (not
  thicker than 8: a carpet; its cube a quarter as wide as it, `flat`);
  scaled with its thing, never under its size at scale 1; an instance of one has `HELPER_KIND`
  added to its kind. The selection's window,
  one (button, I, a double click; `show.selection`, its place
  `selectionAt` kept with the view, moved by its head): one thing, its
  icon, words (`Thing`'s text `said`), X, Y, Z, facing with a dial to
  drag, a doodad's scale (linked while all three are one) and Object
  Editor: its type picked there (`type`, `type_list`); several, zeros:
  what's typed is added to where each is (`GroupShift`, a doodad's scale times it), live, from where they were when the
  typing began, zeros again on Enter or leaving the field, one undo;
  none, it says so. Several are turned (Alt and a drag, the dial, a number,
  Q/E) and scaled around their common centre, the mean of where they stand,
  or each in place (`show.around`, the window's choice). Around it, each
  stands on the floor of its new place (as dragged: ground, steps, not the
  others picked; up to 96 over its floor, `STEP_UP`: under a bridge it stays
  under it), its height over it kept, or scaled; units only move. A field's
  mark (X, Y, Z, °, ×) dragged changes it live (`scrub`). e2e `thing-popup`.
  **The frame of handles** (`handles.js`, over what's picked with the
  Select tool, no mode of its own): a side pulled scales along that axis of
  the map, the other side stays (Alt: from the middle); a corner its whole
  size; the top its height, its foot on the ground; the arrow over the top
  raises and lowers it (Z; with Shift by 16, or its foot to the edges of
  what's beside it; keys too: Shift + Page Up, Page Down); the ring turns it
  (as Alt and a drag). The mouse over a handle: what it does is said. Shift: the scale by tenths, the facing by 15°, a side to the
  edges of the doodads beside it. The scale and the length are said beside the
  mouse, and why it stops (`ThingFrame`: the type's limits). One undo a pull
  (`GroupShift`). A destructable has the corners, the arrow and the ring, a unit and an
  item the ring; what has a footprint is scaled in place. The box is of the
  model's vertices (`reachOf`), so edges meet. Dragged from the thing with
  Shift it goes by the grid (`GroupMove`'s `snap`: the first to a multiple of
  64, the rest as far; what has a footprint is on its own grid always).
  Several things (a box, Shift and a click, a group picked) have one round
  them all, scaled as one, or each in place (the window's choice, `show.around`);
  it stops when one of them is at its type's limit (`things_frame`: the
  times all may be scaled); with a destructable among them the corners
  alone; what has a footprint goes to the grid's nearest place. e2e `handles`,
  `handles-several`.
  **The game scales along the map's axes, after the turn** (`S · R · v`, its
  tilt too; tried in 1.26a with a table at 0, 45, 90° and with `maxRoll`): at
  45° a scale of 3, 1 skews it. So it's drawn and picked, so the handles go,
  and a turn by quarters swaps a doodad's x and y scales
  (`placed::turned_scale`): it keeps its shape.
  **A doodad's size** is the game's (tried in 1.26a): its file's scale
  each way kept within its type's `minScale` to `maxScale` (object data's
  too), times `defScale` (`placed::doodad_scale`); a scale past them stays
  in the file, said. A destructable's isn't kept in its.
  **A doodad's height** is given (`doo` flag 4, `placed::FIXED_Z`) or the
  ground's, which it then follows; put, dragged, pasted or shifted, it's
  given when it's off the ground there (`Session::off_ground`). Dragged or
  pasted together, those with a height given go up or down all as one, by
  the lowest of them (`heights_together`: a roof stays on its house on
  uneven ground). Reset Height (beside Z, the window's and the panel's)
  puts those picked on the ground: `ThingSet` `fixed_z` 0. Start locations: WE's own model (`[WorldEditArt]
  StartLocation`, `placed::world_edit_art`) in the player's colour
  (HiveWE omits them); random things WE's question mark ([Doodads and
  units](#doodads-and-units)). A `.mdx` not found is the `.mdl` of its
  name (Castle Revival's imports).
- **What units and items stand on** (`Objects::standing_at`): the ground or,
  over it, the highest triangle of a walkable **destructable** (`walkable`: a
  bridge, a dais), as the game (`Ground_HeightOver` 0x6F0126F0: a vertical
  segment, ±2560): from either side, seen or not (an invisible platform),
  but a geoset `Unselectable` or hidden now; a doodad's `walkable` does
  nothing to it. Only drawn so: the file has the ground's height, as World
  Editor writes. Put or dragged with the mouse, a unit goes where the ray
  meets the platform (`Session::place_point`).
- **What doodads lie on** (`Session::On::Surface`, `Objects::surface_hit`):
  put, dragged (alone or in a group) or pasted, a doodad goes on what's
  walked on under the mouse (`walkable` destructables **and** doodads:
  stairs, bridges), where it's seen (not an invisible platform), else on
  the ground; ours, not the game's rule: the file just has its z. Its
  height over that (`Session::lift`: a lamp on a wall; up to 32 sunk is on
  it still) is kept. Not so: what's walkable itself (stairs go along the
  ground, not onto those beside them), what's moved together (a step and
  the carpet on it stay as they were). Flat always: no tilt.
- **Animation 8a** (`anim.rs`): `Stand` (or the first sequence) baked
  into bone matrices, 20 fps, ≤120 frames (node moved, turned, scaled
  about its pivot under its parent; keys as the game interpolates,
  its own way past the last; global sequences their own loops); vertices'
  bones and weights (matrix group, ≤4, equal weights); matrices in a
  texture, skinned on the GPU, each thing at its own loop phase (Animate,
  N). **Billboards**: 0x8 faces the camera, 0x10/0x20/0x40 about x/y/z
  alone; a bone under one baked within it (`anim::BONE`, 16 floats), the
  shader turning it to the camera with the node's and parents' turns left
  out as the game (Retera's `RenderModel`; axis-locked ones worked out the
  same way). **Geoset colour/alpha** (`KGAO`, `KGAC` with flag 2; stored
  BGR as Retera reads) baked per frame (`anim::geoset_colors`); alpha 0
  dropped; a geoset hidden all through Stand isn't sent. Loop frames are
  worked out in integers in shaders (`loopFrame`: a float `mod` read past
  the last row and blinked: 258 blinks in 150 frames, none now). A
  Reforged geoset's `lod`: LOD 0 alone (as HiveWE). Smooth: baked 60 a
  second, the shader between two frames.
- **Particles 8b** (`particles.rs`, `particles.js`): `PRE2` described
  (speed, variation, latitude, gravity, life, size, segments, head cells,
  texture) and per frame its place, visibility (`KP2V`), rate (`KP2E`);
  the page keeps no particle: each is its number, the shader derives birth,
  path and place (random from number and round; length along x, width
  along y, as Game.dll's +0x4f1a30, not HiveWE), a camera-facing
  square, the game's filter modes; one draw per emitter for all things.
  A particle's size goes by its thing's z scale alone (checked against
  the game on DeadSoul's fog, 2.5 × 2.5 × 0.8; by x it was white).
  Tails (`head_or_tail` 1, 2): a quad back along velocity (`tail_length`).
  Model-space emitters (0x80000): a particle follows the emitter;
  otherwise it stays where born with that time's visibility and rate.
  **Ribbons** (`RIBB`): per frame place, `KRVS`, `KRHA`, `KRHB`, `KRAL`,
  `KRCO`, `KRTX` (`RIBBON_FRAME`, 20 floats); a quad between segments born
  every `1/rate`, places from baked frames, gravity since, texture along
  by age, each segment its own colour and cell.
- **Light 8c** (`light.rs`, `light.js`): the day and night models of the
  map's light tileset (`war3map.w3i`'s, else its terrain's) from
  `WorldEditData.txt` (`[TerrainLights]` ground and cliffs,
  `[UnitLights]` things); their sun baked every half hour through `Stand`
  (direction, colour × intensity, ambient; BGR); a zero-length global
  sequence doesn't move a track (the game's reading; HiveWE's didn't).
  `LITE` of 1800 read (Reforged's day/night models). `war3map.shd` laid
  on ground and cliffs; the map's fog (the info's flag 0x2000; style 0 is
  linear); the water's colours by depth times the map's own (flag
  0x10000, Game.dll 0x6F752AB0), both told anew when the info changes
  (`Session::info_changed`); time of day (noon; slider;
  Day cycle: 8 minutes a day as the game), Shadows, Fog.
- **The models' lights** (`mdx_rs::view::lights`, `light.js` `Lamps`;
  Lights, L): torches, lamps and light sources (`LITE`, omnidirectional)
  light the ground, cliffs and things by the game's rule (Game.dll 1.26a:
  `Lights_Near` 0x6F7B5F20, `GxD3d_SettleLights` 0x6F52E830): strength /
  (1 + 0.0005 d²), the same for every light (a model's attenuation start
  and end are **not read**: only its intensity and colour change how far
  it's seen, and a thing's scale changes nothing); the ground in squares
  of 1024, each lit by the 8 strongest at its middle (the sun one of
  them; here always). The game works the light out at triangles' corners,
  ours at each pixel, so a lamp over a big triangle shows a round pool
  (as wc3-run's). Not done: a placed model's directional light.
- **HD** (e): an HD layer sends normal, ORM, emissive, team colour
  textures and tangents (`TANG`); as HiveWE's `skinned_mesh_hd.frag`: team
  colour by the ORM's alpha, the normal map's xy (z derived) about the
  tangent (w the bitangent sign), emissive after light; the normal taken
  to the world so HD takes the map's day and night. Missing slots: flat
  normal, ORM without team colour, no glow. Highlight as Retera's (HiveWE
  none): half vector, strength by smoothness (ORM G) and metal (B),
  coloured by reflections (slot 5, an environment map at the screen
  place) or the surface's. An HD replaceable texture's stand-in takes the
  slot's suffix (`LordaeronFallTree_Diffuse`, `_Normal`, `_ORM`,
  `_Emissive`), else trees came out red.
- **Overlays** (`overlays.rs`): pathing (a byte a cell) and regions (4 px a
  cell, filled and outlined) laid on ground and cliffs; bounds (camera,
  playable) and cameras (eye → target) as lines; the minimap
  (`picture::paint`, units in owners' colours); `ground_hit`. Keys P, R,
  C, B, M; the pathing (P) has the destructables' over it, of the hidden
  ones too (no layer of its own).
  Both follow what's placed, once a drag is done (`Footprints`): the
  pathing shown is the one a save would write (`pathing_now`).

### Reference: editing

Every edit is an undo (`edit::Snapshot`: terrain, doodads, units,
regions, pathing, cameras, sounds, info, misc, objects, strings,
whole; `Many` for several files at once); Save writes each
changed file into its layer. After an edit the affected messages are sent
again (an edit places everything again: ~30 ms for 13 000 things; only
new models sent). MCP tools that change the same files: `w3e_brush`,
`w3e_tiles`, `map_resize`, `doo_*`, `w3r_*`, `w3c_*`, `w3s_*`, `w3i_*`,
`imp_*`, `obj_*`, `wts_set`.

- **Terrain brushes** (`edit.rs`): raise, lower, plateau, smooth, ground
  texture, cliff up/down, water, dry; a stroke one undo. **Steps pile up
  between updates**: a step costs next to nothing, working the terrain out
  for the page more, so the page gathers the mouse's way
  (`lead`, a step each quarter of the brush, 20 a second held still) and
  sends it once the last is answered; the process lays every brush frame
  waiting, of one stroke or many (`Editor::frames`, `Session::lay`), and
  shows them once (`Session::show`). **Only what changed is worked out**
  (`Session::terrain_part`): the points are compared with those last shown
  (`terrain::changed`), each piece cut out with `terrain::REACH` corners
  round it (as far as anything drawn follows a point) and put through the
  same `Draw::new` and `Cliffs::with` as the whole map, so there's one set
  of rules; things on it settle (`Objects::settle`). The page is told the
  pieces (`TerrainPart`, `CliffsPart`, `InstancesPart`). All of it again
  when most changed, a ground texture was added, or a special doodad is by.
  The pathing, the minimap and the bounds' lines follow at the stroke's
  end. A new rule that looks further than `REACH` shows in the test
  `a_brushs_pieces_worked_out_alone_are_what_the_whole_is`; on real maps:
  `STROKES=<maps> WC3_GAME=<game> cargo test -- --ignored strokes_shown`.
  Ramps as HiveWE's `update_ramp` (from each
  corner toward the middle, down a layer), one that leaves a cell the game
  has no model for not laid, as World Editor (`Ramps::broken`); a
  cliff brush removes a corner's ramp when it changes layer and pulls
  neighbours to within two layers (`check_nearby`, `edit::pull_nearby`: a
  three-layer step has no model; `Brush::pull`, the terrain window's
  Neighbours within two levels, on at first: off, only the brush's own
  change, holes where a step has no model). Shallow/deep water as HiveWE's: the
  cliff one or two layers down, the surface one/two over the ground layer;
  raising a corner over water dries it. Blight only where no cliff is in
  the 3×3 (`edit::cliff_corner`); a texture removes it. Boundary +/− (a
  cell brush; drawn darker; unpassable in the pathing). Variations:
  Random as WE (cliff 0, 1, 2 alike; ground 0, 4, 8, 12, 16, 17 alike,
  each's next three rarer: `edit::ground_variation`; HiveWE's table has 0
  where 17 is), only where a texture is new or a layer changes (a switch under the
  textures, off at first: over the same texture too, each corner once a
  stroke, `Brush::again`); or a fixed
  number (ground 0–17, cliff 0–7). Noise (WE's Apply Height Noise),
  Ripple (ours: rings, a wave each half radius, falling to the edge).
  Circle, Square or Diamond (`Brush::shape`; `−` / `=` changes the size). Tests: `brush` takes `cells`,
  `corner` asks a corner's state, `pathingCell` a pathing cell's flags.
- **Custom only (N)** (`onlySwitch`, kit.js): wherever a list mixes the
  map's own with the game's, a switch shows its own alone, with how many
  what's searched has: the object palette, the object editor (Changed only
  beside it; both: either) and its id picker, a trigger parameter's objects
  (`choices`: `true` after one the map adds), the sound files (a root
  gives them); Gameplay Constants and Game Interface: Changed only. A new
  such list gets it too.
- **How a thing stands** (`placed.rs` `stand`): of its model's animations
  with `Stand` in their name the one with the most of the unit's
  `animProps` (`uani`) and the least besides: one `HumanTower.mdx` is the
  Scout, Guard, Cannon and Arcane Towers (a model a set of tokens), a sea
  turtle isn't in its `Stand Swim`, a lumber mill not in its `Stand Work`.
- **Things** (6b): the object palette (every type, the game's and the
  map's, WE's names and groups, hidden ones left out; icons lazily, 64 a
  request, ≤32 px, `names::plain` without colours); Place (facing 270°, a
  random doodad variation, a free number; a doodad as WE's palette: its
  `fixedRot` when ≥0, quarter turns when its pathing texture isn't square
  or uniform, scale 1; Random Rotation / Random Scale (symmetric, Z
  only, XY only) between `minScale` and `maxScale` where
  `canPlaceRandScale`); drag to move, Alt and a drag turns after the mouse (with Shift by 15°; the
  drag one undo), Q/E turn, Delete; Ctrl+C (kept as
  then, so Ctrl+X loses nothing), Ctrl+V at the mouse with everything
  else as it was (not start locations: a player has one). Several: Shift
  click toggles, a drag of nothing or with Shift draws a box
  (`objects.inside`); move, turn each in place, delete, copy and paste
  around the mouse, each one undo across files. **What a click and a box
  pick** (the Select tool's panel, kept with the view: `show.pickKinds`):
  doodads, destructables, units (start locations too), items, each on or
  off; a click passes over what's off to what's behind (`Pick`'s kinds).
- **Groups of things** (asked by a landscaper: a building of many pieces
  picked again in a crowded place; `groups.rs`, `GroupEdit`, `Groups`):
  the Select tool's panel: New of picked, a group's name picks its things
  (Select), + and − the things picked added and taken out, rename, delete
  (pressed twice; its things stay). Kept (as the brushes and the
  symmetry, the file gone with the last) in `groups.bni` beside `wc3.bni`
  (a section a group, `doodads=` and `units=` its things' numbers in
  `war3map.doo` and `war3mapUnits.doo`), never in the map; written at
  once, no undo, no Save. By number, not place: a thing deleted is
  counted in its group, back by undo it's in it again; told again after
  every change of what's placed. e2e `thing-groups`.
- **The stamp** (as Factorio's blueprints; the landscaper's ask): Ctrl+C/X,
  or a group's stamp button, holds the things by the mouse, their ghosts
  drawn (`objects.js` `setGhosts`, the picked flag); Q/E turn it 15°
  (Shift 90°), a click a copy (`Paste`'s `turn`: offsets and facings
  turned around their middle, footprints turned), again and again; Esc
  or another tool lets go; Ctrl+V pastes once, turned as the stamp.
- **The editor by commands** (`commands.rs`, frames `Command`/`Answer`;
  MCP `editor_do`): what the mouse and keys do, as JSON in the game's
  coordinates: info, things, place, set, move, delete, stamp, brush,
  group, picture, history, undo/redo (steps), save; refs `d12`/`u5` by
  number. One command is one undo (`Edits::join`); undo says what it took
  back, history lists the steps. A brush's `points` are led through as the
  mouse leads it (a step each quarter of the brush); a refusal says the
  room's own reason; `picture` has the cliffs and the trees. Through the bridge (`editor.do`,
  `editors.command`) into the editor open on the project, the page showing
  each change, not saved; with none open, wc3-mcp opens a session of its
  own under the project's lock and saves.
- **History** (`Edits`' steps named: `edits.label` set by the dispatcher
  from the message, `label_of` in `lib.rs`, commands "By command: …";
  `History`, `HistoryGo`): the clock button or Ctrl+H (⌘Y) opens the list,
  the next undo under Now, redo's greyed above; a click goes back to
  before a step or forward through it. A step of several snapshots of
  one file (`Many`) is redone in their order.
- **Symmetry** (`symmetry.rs`, `SymmetryEdit`, `Symmetry`; MCP
  `editor_do`'s `symmetry`): areas of the grid (the Symmetry tool's drag),
  each vertical (left and right), horizontal (top and bottom) or quad (the
  four quarters), on or off, kept in `symmetry.bni` beside `wc3.bni`.
  Mirrored: brush strokes (same stroke), placing (facing mirrored), paste
  and stamp, deleting with twins (same type within half a cell of the
  mirror), facing and scale sets; one undo. No cycle: a copy is never
  mirrored again; a point in several areas is mirrored by the last on (⚠
  in the panel). Not yet: dragging things moves no twins. e2e
  `history-symmetry`.
- **The tool strip and brushes saved** (e2e `tool-strip`): the tools on a
  strip under the bar, the cursor first, then what draws (height, texture,
  cliffs, water, blight, boundary, pathing), placing a button a kind
  (units, items, doodads, destructables), regions, cameras, sounds,
  symmetry; the panel (A) only the tool's settings. A brush saved (Save
  brush, in the brush's window): the tool and its settings under a name, a button on the strip,
  1 to 9 its key, in `brushes.bni` beside wc3.bni (`brushes.rs`, `BrushEdit`
  / `Brushes`; the command `brushes`, `brush`'s `saved`). World Editor
  1.26a's keys, read from worldedit.exe's table (28-byte records at file
  offset 0x3afc20: command, 1, key, modifiers 1 Shift 2 Ctrl): Space
  select, T D U R M its palettes (terrain, doodads, units, regions,
  cameras), A the palette, Enter the properties, P S L F B G C its layers,
  Ctrl+R / Ctrl+M regions / cameras shown, Ctrl+1…6 brush size 1 2 3 5 8 12 (12 and its key ours),
  Ctrl+F9 Test Map, F4 triggers, F5 sounds, F6 the object editor (the
  Ctrl and F ones bound in package.json over the editor: VS Code has them).
  WASD no longer moves the view (World Editor's letters; the arrows do).
- **The terrain window** (e2e `terrain-window`): the terrain's tools out of
  the strip (one button there, T) into one window as World Editor's
  palette: height, cliffs and water, texture, other, each an icon over its
  name; the brush the pathing's kind (size buttons 1 2 3 5 8 12, a number,
  a slider, shape buttons). A stroke laid along the way the mouse went (a
  step a quarter of the brush on, toward the mouse, the rest when the
  button is let go), the 50 ms tick laying it again where the mouse stays.
- **The brush's window** (e2e `brush-window`): the button after Select's
  opens it, a window of its own (`show.brushWindow`, kept with the view):
  at the right, or left of the tools', the map's or the history's while
  one's open (`showBrushWindow` measures them); in it the size (the terrain's or the
  pathing's buttons, number, slider), shape, strength, the shape drawn by
  cells, Save brush and the brushes saved. The pathing tool left the strip:
  Replace, Add, Remove are the terrain window's (a Pathing part, Walk, Fly,
  Build under them while one's picked, Import/Export); the textures its
  last part, each variation a square, Random first (a ground's: the cell
  of its texture that variation shows, `PaletteEntry::variations`, 18 of
  24 px by `terrain::variation`; a cliff's 8: the game's piece of that number seen from its low side, the
  highest below where it has none, `cliffs::pictures`).
- **A brush drawn by cells** (e2e `mask-brush`): the fourth shape, a grid
  of 1 to 16 cells across painted in the brush's window, stretched over the
  brush's size (`Shape::Mask`, `Brush::mask`, rows from the south; on the
  wire `u8` n and n × n bytes); its cells laid alike, no falloff (`Brush::reach`);
  the pathing brush stretches it over its n by n cells; shown on the ground
  by the shader (`u_mask`, a row a `uint`); saved in brushes.bni as
  `mask=` rows, the north first, `#` on, `/` between (the `brush` command
  and `w3e_brush` take the same).
- **Doodads, destructables and units hidden** (e2e `hide-kinds`): Ctrl+D
  doodads, O destructables, Ctrl+U units with items, a layer button each
  (the pathing apart, P): not drawn (`Objects::setHidden` leaves them out of the instance
  buffers, their lights too), not picked by a click or a box; their pathing
  is the terrain's overlays, drawn all the same with the pathing (a pile of
  rocks hidden to see what it blocks). Placing a kind shows it.
- **Fixes after the landscaper's try** (e2e `editor-fixes`): Esc lets any
  tool go (Select); the facing dial, Q/E and Alt+drag turned nothing (the
  page's `groupShift` sent no `one`: NaN, refused); the object editor's
  right click gives the Place tool its type; the Place tool's type drawn
  under the mouse (`GhostAsk`/`Ghost`: `Objects::ghost` reads its model);
  a field past World Editor's limits taken, said (`objdata::beyond`; WE
  takes it with Shift, the game always).
- **The controls** (F1: the command `wc3.editor.controls`, so VS Code's
  palette doesn't open over it): every key and what's done unseen, by
  part (history, picking, the things picked, the stamp, symmetry, groups, placing, brushes, the view,
  the map); a new key or a hidden rule goes there too.
- **The keys** (`keys.js`, the controls' window's page Change keys): every
  action with a key, or without one yet, is in `editor.js`'s `ACTIONS` (its
  id, its own keys, what it does); a new one goes there, never by a
  `keydown` of its own. What the person changed is VS Code's setting
  `wc3.editor.keys` (ids to keys, only those changed): one for every map
  and window. A key of another action's is asked about, never taken in
  silence. Keys are by their place on the keyboard (`KeyboardEvent.code`),
  so any layout does. The page has a press first and keeps it from VS Code
  (a listener on the document: VS Code's is on the window);
  `package.json`'s are for when the page hasn't the focus, and give the
  key (`wc3.editor.key`), not the action. The page says a key by
  `data-action` (a tooltip) and `data-keys` (text), never written out.
  Esc and what's held with the mouse (Shift, Alt, Ctrl) aren't changed. e2e `keys`.
- **Start locations** (`place_start`, `starts_follow`): first of the
  palette's units, put for the player picked there (1 to 12, 24 since
  1.32): the one it has moves; a player the map hasn't is added to
  `war3map.w3i`, said, the same undo. A player's start in `war3map.w3i` (what
  the script is built of) follows its start location however that's moved.
- **The grid and the room** (`pathing::Footprint`, `Room`; worldedit.exe
  0x53FED0, 0x5395F0, 0x544510): placed, dragged or pasted, any destructable
  (with no `pathTex` too), a doodad with a `pathTex`, a building and a start
  location stand on the 64 grid, between its lines where half the texture's
  side is odd (Blizzard's 501 maps: all but a few); a doodad of category C
  (Cliff/Terrain) with a `pathTex` on one of 128;
  what's dragged with them goes as far as the first of them. A building has
  no room on another, on a solid doodad or destructable (any colour of both
  textures), on ground its `preventPlace` names or out of the map's bounds;
  nor has a doodad or a destructable with a footprint on a building or on
  another of them, unless Shift is held (placing, dragging, pasting:
  Ctrl+Shift+V), when their middles 25.6 apart will do (0x534880):
  refused and said, a drag stays where there last was room. Collisions
  (J, on at first) off: nothing of this is asked (`pathing::Meet`), the
  grid stays; a stroke's own still don't pile up. (Placed so all the same, the game moves
  the buildings itself.) It's asked only where a thing is
  put: what stands on others stays, and a tree with its `pathTex` taken
  away, put there and given it back stands on them (map makers do so).
  Numbers typed (x, y, Move by) are taken as they are. Not done of World
  Editor's: units under a building, a town hall within 750 of a gold mine,
  doodads on cliffs and water (`onCliffs`, `onWater`).
- **Special doodads** (`specials.rs`, its module doc has World Editor's
  rules by address): the doodads of category C (a cliff's caves, collapses,
  slides, ruined floors) are pieces of the terrain, kept by their cell in
  `war3map.doo`'s second list; the main list never has them (nor has any of
  Blizzard's 253 maps). A click puts one (`place_special`; a command's
  `place` answers `{special, cell}`): the ground shaped to it by its pathing
  texture's alpha, the cliffs around pulled within two layers, those it
  covers gone; it goes when a corner's layer under it changes, and isn't
  picked otherwise. Drawn with no ground nor cliff under it
  (`terrain::tile::SPECIAL`), each vertex lifted by the ground, in its
  cliff's texture. Seen in the game to stand alike (2026-12-24; e2e
  `caves-and-brush`); its shape checked on every one of Blizzard's (the
  ignored test `blizzards_caves_stand_on_their_shapes`). Not mirrored by the
  symmetry. Those put before 0.0.49 are plain doodads of the main list.
- **The brush drawn** (`drawBrush`, terrain.js): the squares it takes, by
  the rule of `Brush::reach` (a square round each corner; the cells for the
  boundary), not its ideal shape; size 1 is the nearest corner.
- **A corner with no cliff texture (15)**: `terrain::cliff_texture_at`, as
  worldedit.exe 0x577F90: its cell's, those around, else the first.
- **How a thing faces** (`pathing::Facing`; worldedit.exe 0x5395F0): a type
  with a `fixedRot` of 0 or more (every tree, the walls, the gates) never
  turns, said; one whose pathing texture isn't square and of one colour
  turns by quarters (Q/E: one a press), put on the grid as it lies then; the
  rest anyhow. So by keys, a drag, the facing typed, a stamp, a mirror. The
  game holds destructables to the same whatever their file says, doodads not
  (tried in it, 2026-12-24): a destructable is drawn, and its pathing laid,
  as the game does it.
- **Placing by a stroke** (`place_step`): the button down puts one, held
  it puts one at every free spot on the mouse's way (tried each 32), one
  undo; what has no footprint a cell from the stroke's others, a unit the
  width of its `collision`. While what's placed has a footprint, what the
  others cover shows (orange) and what it would (green, red with no room:
  `PlaceSpot`, `Spot`).
- **A thing's properties** (6e, `ThingAsk`/`ThingSet`; several picked: a
  value set at the side goes to all that have the field, one undo): x, y, a doodad's
  z, facing, a doodad's scale xyz (`scale_xyz`: all three; a unit's and an
  item's is their type's, the file's not shown), a destructable's one
  `scale` (the game takes the file's x for all three ways, tried in it: it's
  drawn so too; several of both kinds: each kind its own field); a doodad's variation (< `numVar`) and state; a
  destructable's life %; owner (Players 1–24, four neutrals); a unit's HP
  % and mana (−1 the type's), acquisition (−1 normal, −2 camp), colour (−1
  owner's); a hero's (capital-letter id) level and stats (0 the type's); a
  gold mine's (`Agld` in `abilList`) gold. Lists as text (`ThingSetText`,
  `thinglists.js`): inventory `ratc,,ckng,,,`, abilities `AHhb:2:0`, drops
  `ratc:50,ckng:50;sreg:100` or a map item table (`item_table`, −1 none);
  random units/items: `any:<level>[:<class>]`, `group:<g>:<column>`,
  `table:hfoo:50,hkni:50` (100% at most). A model-less thing stays picked
  until said gone.
- **Regions** (6c): click picks the last drawn over the point; drag draws
  `Region 000`… in its own colour; inside moves, Shift moves the nearest
  corner; WE's 32-unit grid; rename as typed; Delete. **Pathing brush**
  (as HiveWE's Pathing Palette): Replace, Add or Remove of no walk / fly /
  build, sized in pathing cells (1–64, four a terrain cell; presets 1, 3,
  5, 7, 9, 11), Circle, Square or Diamond, snapped to the 32-unit grid and
  previewed cell by cell on ground and cliffs; `0x80` kept in step with
  `NO_WALK` on dry land (1.26a amphibious pathing); Export / Import as a
  north-up PNG picture (`PathingExport`, `PathingImport`, water and blight
  kept).
- **Cameras** (6d): the list; click picks the nearest target or eye on
  screen; drag moves the target (height over ground kept). New from view
  (`Camera 001`…: target where the view looks, distance, rotation 90° −
  the view's yaw, angle of attack its pitch, fov 70, roll); Set to view
  (`overlays::at_height`: same eye and line, target at its height over the
  ground nearest the view's); a camera's height is over the terrain,
  water ignored (`placed::terrain_at`, as Waric; Waric's further −128
  unexplained, not taken); Look through (double click; Home: 70, no
  roll). Fields as typed (`CameraSet`: distance > 0, fov 1–179); a new
  `war3map.w3c` takes `war3map.w3i`'s layout (2.0: version 3).
- **Sounds** (6f): New of a file (game's or map's; a missing one made and
  said) as WE makes one (`w3s_rs::Sound::new`), variable `gg_snd_<file
  name>` (`_2` …); fields as text (empty = "use default"; volume 0–127,
  pitch > 0); Play (`SoundPlay`: a `.wav` the game has as `.flac`/`.mp3`
  too, decoded by the page's `AudioContext`); Browse… every name the
  layers know (`Game::names`, archive listfiles, folders walked, CASC
  root names) and files to be imported (6198 in 1.26a).
- **Map info** (6j, `mapinfo.js`, `InfoSet` / `Session::info_set`): as
  WE's Scenario menu: description, loading screen, prologue, options
  (`w3i_rs::FLAGS`), TFT environment (fog style, start, end, density,
  colour `r,g,b,a` stored BGR; weather; lighting; sound environment;
  water tint), players (add: 12, 24 since 1.32, WE's defaults; remove:
  out of forces too), forces, random groups (`unit_table.<i>.columns`,
  `.rows` `60:hfoo,ratc;40:hkni,`), item tables (`item_table.<i>.sets`),
  tech tree (`techs` `hfoo:3`, players as bits) and upgrades (`upgrades`
  `Rhme:0:2:1`, level from 0, shown from 1), camera bounds (`camera.left`
  …, kept a rectangle in the map; From the playable area:
  `resize::camera_bounds`, four cells in at the sides, two top and
  bottom). A `TRIGSTR_` value edits the string in `war3map.wts`. Blocks
  one under another, the list at the left (with counts) going to each;
  players a table. Every answer makes all of it anew (`render`), the
  focus, what's typed there and the scroll put back: never skipped for
  the focus (a button keeps it after its click).
- **Gameplay constants and game interface** (`constants.rs`,
  `constants::Book`): fields of `Units\MiscMetaData.slk` over the game's
  `MiscData.txt`, `MiscGame.txt`, `ItemFunc.txt`'s `[TWN1]`…, the map's
  `war3mapMisc.txt` over them; Use Custom (the map's `[Misc]`, or none:
  file removed on save); set as typed, checked by type and limits, on its
  own line, the line removed when it's the game's again (`1` = `1.0`),
  `\r\n`; ↺ the game's. Interface: `war3mapSkin.txt` over
  `UI\SkinMetaData.slk`'s 854 fields, defaults from `[FrameDef]` (the
  `StringList`s of `FrameDef.toc`'s files: `constants::string_list`),
  `[CustomSkin]` (`war3skins.txt` `[Default]` then the race), `[Errors]`
  (`CommandStrings.txt`), `[Categories]` (`UnitGlobalStrings.txt`); keys
  the metadata lacks kept; named as WE (`WESTRING_SKINVAL_…`); icons
  beside (`Icons` kind 255).
- **Object editor** (6g–h, `objdata.rs`, `objecteditor.js`): the seven
  kinds; standard values from tables and profiles kept apart (a `Profile`
  field from the profile first: `UnitUI.slk`'s `name` is `footman`); a
  field by its metadata key (`HP`, `DataA1`, a list item by level or
  `index`); fields that apply (`Metadata::applies`: abilities by code,
  units by `useUnit`/`useHero`/`useBuilding`; footman 196, paladin 219);
  by category, a row a level; set within `minVal`/`maxVal`; ↺ or empty
  the game's (a standard object's last change removes its entry). New
  (based on the picked one, WE's next id: the base's first letter for
  units, `I`, `B`, `D`, `A`, `R`, then `000` in `0-9A-Z`; the base's
  changes copied), Delete, Copy/Paste (its strings copied to new ones).
  Types: choices from `UI\UnitEditorData.txt` (`ObjectEnums`), lists as
  checkboxes, id lists named and picked (…, searched), icons. WE's tree
  (melee/campaign, race, units/buildings/heroes/special; items by class;
  abilities by units/heroes/items and race; Custom). Filters over the
  list (World Editor's tree's places): Melee, Campaign, Heroes,
  Buildings (units; heroes for abilities too), a race each (Human, Orc,
  Undead, Night Elf, Naga, Neutral: any other; the game's button art;
  units, abilities, buffs, upgrades): one of each kind chosen, none all;
  the list sends each object's race and icon (`Art`, a buff's
  `Buffart`, its own change first); the places' and the view's on a
  line, the races' under it. Icons/list: the list as the objects'
  icons, under their groups (not doodads, destructables). A group closes
  and opens by its head (a chevron, how many it has; a button for all):
  kept with the map's view between runs (`objectsClosed`); a search looks
  in all of them, open while it lasts; an object gone to or new opens its
  own. A model's
  field (`model`, `modelList`: its first) has an eye: the model in the
  model viewer (`wc3.storage.openFile`: the game's files, the
  project's roots over them; no extension: `.mdx`). Raw data (Ctrl+D):
  ids (`uhpm`, `Hbz1 (2)`) and stored text. Export…/Import… a kind's file.
  A file's path is kept with `\` however it's typed (`objdata::to_value`):
  the game doesn't find `Building/x.mdx`, a folder root does.
  A change takes effect at once on what's placed (`Types::apply`) and the
  palette. `TRIGSTR_` fields edit `war3map.wts` (`wts_rs::set_string`, BOM
  kept; also in step with its open text). A new file takes the others'
  version, else 2.
- **A map with no `war3map.wtg`** (`no-triggers.js`; the panel and the tab
  alike): in a project the editor opens empty, and nothing is on disk
  until it's saved (`wc3obj:` gives the begun text meanwhile); a `.w3x`
  in no project: Create Triggers in it, or Create Project; a folder in
  none: Create Project beside it. A backup: nothing offered. A
  `war3map.wct` with code and no triggers: opened, or its triggers' code
  taken out (undoable). Each page lists the files it will make.
- **Opened in this order:** the tree, then `war3map.wct` as a document (a
  big one keeps the server busy for seconds; edits wait for it).
- **Triggers panel:** the trigger editor's one code (`triggers.js`,
  `TriggerEditor.mount(root, host)`, `@scope (.trg-root)`) mounted in the
  panel, served by the extension through a stand-in of its tab
  (`openTriggers`, `trg` messages). A unit, item, destructable, region or
  camera parameter is picked on the map (`host.pickOnMap`, `MapName`:
  `gg_unit_hfoo_0012`, `gg_rct_`/`gg_cam_` + identifier with WE's `_u`);
  Show on the map (`MapFind`). **Used by triggers** under the tools: each
  `war3map.wtg` line naming what's picked, as WE's phrase
  (`QUERY.TRIGGER_VIEW`), and each `war3map.wct` line (by trigger or
  header); a click opens it. Its keys are its own; Save saves its
  documents.
- **Size and tiles** (8d): `resize.rs` as WE / HiveWE's `Map::resize`
  (new points the nearest old one's, random variation; (0, 0) moved so
  things stay; pathing and shadows likewise, new shadows none;
  `war3map.w3i` margins grown or the playable area reset; things off the
  terrain removed, regions cut, cameras looking off it removed; no undo
  across it); the playable area set (outside it the edge's; bounds four
  cells in at the sides, two top and bottom). `tiles.rs`: the tile setter
  (≤16 or 64 by version; a removed tile goes to the picked one; cliffs by
  `CliffTypes.slk` `groundTile`, ≤15; tileset changed in `w3i` too) and
  the tile pather (a tile's flags where it lies without a cliff; kept on
  save as a brush's paint).
- **New map** (`newmap.rs`, `NewMap`): as WE's, checked against Blizzard's
  maps: the tileset's ground tiles (`[TileSets]`, else `Terrain.slk`'s of
  its letter; Lordaeron Summer `Ldrt Ldro Ldrg Lrok Lgrs Lgrd`, cliffs
  `CLdi CLgr`), flat, the picked tile at layer 2 with WE's variations; a
  boundary of 6, 6, 4, 8 cells; playable area and camera bounds inside;
  one player, one force, its strings, Player 1's start location in the
  playable area's middle; `w3i` 25 classic, 31
  Reforged; pathing, shadows, minimap made on save.

### Reference: derived files

- **Pathing** (`pathing.rs`): worldedit.exe's own rules (its module doc has
  them, by address): World Editor makes the whole file anew on every save,
  and ours is the same byte for byte on Blizzard's maps and the projects'
  (`wc3 check-we`). **No destructable lays its pathing** (the game does when
  they stand), but a walkable one (a bridge) takes the terrain's flags from
  under it; special doodads (a cliff's cave) are left out, as a map opened
  and saved loses theirs, till one is put or goes (`specials_laid`). What a brush painted is kept over it (`pathing::Manual`, against
  what the files made when in step): World Editor loses it.
  Destructables' own (HiveWE's "dynamic"), shown with O:
  `pathing::destructables` (`pathTex`, a dead one's `pathTexDeath`, a
  walkable one's non-red cells its deck, `DECK` 1); Diablo: 12572 cells,
  2320 bridge decks.
- **Minimap** (`minimap.rs`): over the playable area, fitted in 256×256
  (`minimap::fit`). **Icons** (`icon_at`, worldedit.exe 0x595E50): gold
  mines (buildings with `Agld`, `Abgm`, `Aegm`), Neutral Passive buildings
  of no player's race marked `nbmmIcon`, then start locations in their
  player's colour (red 255,3,3 …), in file order (none placed: each
  player's of `war3map.w3i`); whole pixels from the left
  and the bottom. **Picture:** the terrain from above (`picture::paint`),
  shape kept (black outside), darker outside the camera bounds, doodads
  and destructables with `showInMM` a dot (`useMMColor`, `MMRed` …), no
  units; water the tileset's water texture's colour tinted by
  `Water.slk`, by depth (HiveWE: shallow `Smin`–`Smax` 10–64 of 128, deep
  to 72); filtered by `[MinimapGeneration]` (`MedianRadius=2`,
  `BlurRadius=.5`, `minimap::Filter`; `NoisePercent` left out); a JPEG
  BLP1, one mip, no alpha, type 5, by blp-rs (as ijl15.dll writes it). 19/255 off WE's on average
  (`minimap_pictures_near_world_editors_in_blizzards_maps`, ignored); tried
  and worse: the tileset's day light (21.4), a texture's first cell
  (20.1), its median (19.1).

### Reference: the shadow map

`war3map.shd` (`editor/src/shadows.rs`), read from worldedit.exe
(`MakeShadows` 0x5A4280; the rest in [wc3-we](../wc3-we/README.md)'s
`symbols/`). A cell is in shadow when from its middle toward the sun
(`UI\MiscData.txt` `[Light] Direction`) something's met:

- **The terrain:** a grid of heights, one a cell, of what's drawn there
  (ground, cliffs, ramps' sides, special doodads; not water), walked
  toward the sun.
- **Doodads with `shadow`** in the doodads' table (not trees, buildings or
  units): their model's triangles in `Stand`'s first frame, at the height
  the file has them.

Its slips are kept, as they show in the cells:

- a ramp's side is there only in the chunk (16 tiles) of the tile it's put
  for: over a border its other half isn't;
- of pieces that are over one tile the first put says its height;
- doodads are looked for in chunks from the cell's own toward the sun, the
  number up the map counted from the number *across* it, so away from
  the map's diagonal some are missed;
- a doodad whose nearest triangle along the line is behind the cell casts
  nothing on it;
- `maxPitch` and `maxRoll`, degrees in the table, limit as radians: 10
  limits nothing;
- `u + v` of a triangle is compared before it's rounded to 32 bits, the
  rest is stored in 32: the last bit decides cells at an edge.

Billboards face the camera World Editor opens with. Checked:

- World Editor itself (`wc3-we save --shadows`, then `world_editors_shadows`
  with `SHD_GAME`, `SHD_MAPS`, or `wc3 check-we --shadows <maps>`): 25 of
  Blizzard's maps, no cell differs. It has no camera there, so billboards
  are left out of both.
- The files Blizzard shipped (108 maps, 3.8 million cells in shadow): 64
  the same, 32 off by up to 20 cells, 12 by more. Of the 12, those
  worldedit.exe 1.26a baked for us (`Plaguelands`, `IsleOfDread`,
  `Battleground`, `DustwallowKeys`, `TranquilPaths`,
  `AzureTowerDefense`) came out as ours: it wasn't it that made these files,
  or not of this terrain.

### Reference: Reforged

- **Storage** (`../casc-rs`): `.build.info`, configuration, local indices,
  BLTE raw and zlib, encoding, Warcraft III's text root; `War3.w3mod:`,
  `War3.w3mod:_HD.w3mod:`; all 93777 files of 3.0.1 read. MCP
  `casc_list`, `casc_read`.
- **As a game layer** (`server/src/casc.rs`, `storm_rs::archive::Store`,
  `Layers::push_store`): a `[project] game=` folder with `.build.info` and
  `Data`; mods in HiveWE's order (`casc::prefixes`): the graphics mod's
  tileset, locale and itself, then the game's tileset, locale and itself,
  then `_Deprecated.w3mod`; the tileset the map's. `[reforged] hd=1`
  `_HD.w3mod`, `de=1` 2.0's `_DE.w3mod` in its place; `locale=` else the
  installed. A storage opened once is kept. A `.blp` it lacks is read as
  its `.dds`.
- **`.dds`** (blp-rs `dds`): DXT5, DXT1, ATI2 (BC5, z derived), DX10
  (BC1 sRGB), 8-bit RGBA by masks, every mip.
- **Models 1800** (mdx-rs): all 15088 of 3.0.1 byte for byte; skins
  (`Geoset::skin_of`: bones as places in `MATS`, weights); layers' textures
  by slot (`Layer::textures`, `diffuse`); `.tif` read as `.dds`.
- **Since 2.0:** the trigger editor's phrases in `TriggerData.txt`
  (`_Name_DisplayName`, `_Name_Parameters`); sounds `.ogg`; object words in
  the skin strings (`key:hd` with HD). e2e with Reforged: `WC3_GAME=<a
  Reforged install> E2E_HD=1 node e2e/run.js` passes; the ambient bird
  (AObd) crossing a block in a frame is logged `KNOWN (HD)`, not a blink.

## MCP

The tools are [wc3-mcp](../wc3-mcp/README.md)'s, run as `wc3 mcp`.

### Rules

- **One binary** per system, `wc3` (`cli/`, over `wc3_server` and
  `wc3_mcp`): `server/build.sh` puts `wc3-{macos,linux,linux-arm64,windows.exe}` in
  `extension/bin/`. The extension registers `wc3 mcp` with VS Code
  (`contributes.mcpServerDefinitionProviders`, id `wc3`, `registerMcp` in
  `extension.js`), started in the first workspace folder; without a
  packaged binary it takes `wc3` from cargo's build folder's
  `{release,debug}` (`cargoTarget`: `cargo metadata` in `cli/`; under Work
  one folder shared by the projects, `Work/target`). `wc3-server`
  and `wc3-mcp` still build alone for tests.
- **Claude Code in this repository:** `.mcp.json` runs
  `extension/bin/wc3-macos mcp` (on Linux/Windows point it at
  `wc3-linux`/`wc3-windows.exe`): build first (`server/build-mac.sh`),
  restart Claude Code after a build.
- **The tools answer as the editor does:** game files through `game` and
  `roots` when given, else the file's project settings, the same rule for
  a map that isn't a root (`game::Lookup::for_file`, shared with
  `Workspace::lookup`); the code tools use `wc3_server` in process
  (`code_check`, `jass_rename`, `jass_natives`, `code_definition`,
  `code_references`, `code_symbols` by `index::at` / `index::matches`).
- **Releases** (`server/publish.sh`), all from the developer's Mac (GitHub's
  Mac runners were waited for, or never came): the version a patch up in
  `extension/package.json`, committed and tagged (put back if anything
  fails before publishing), every system's binary by `build.sh` (its
  `package-*.sh`: Linux x86-64 and ARM64 by messense's cross toolchains),
  a package per platform with its binary alone, from the commit's files
  (`win32-x64`, `win32-arm64`: the same x64 file, which Windows 11 on ARM
  runs; `linux-x64`, `linux-arm64`; `darwin-x64`, `darwin-arm64`: the same
  universal file), its page `extension/MARKETPLACE.md` (pictures
  `extension/images/screens` from GitHub, made by e2e `screens` with
  `E2E_ZOOM=2`); then the push, the Marketplace and a GitHub release with
  the binaries for MCP clients without the extension
  (`releases/latest/download/wc3-{macos,linux,linux-arm64,windows.exe}`).
  The Marketplace's token is `vsce login warraft`'s. It refuses while a
  crate it's built from has changes or isn't pushed.
  `.github/workflows/build.yml` only checks every push to main: Linux (in
  manylinux_2_28, both started there) and Windows build.

## String tables

`.wts` ([wts-rs](../wts-rs/README.md)): `STRING` headers, WE's comments,
text and colour codes (`|cffff0000`, `|r`, `|n`) highlighted; parse errors
and `duplicate-string`. **Hover on `TRIGSTR_<n>`** in any file shows its
text (colours, line breaks, WE's comments on what uses it) from the
`war3map.wts` next to the file (same folder or same map), an open one as
edited (`trigstr.rs`). Files are read without their BOM (WE writes one),
so positions agree.

## Lint

Every diagnostic names its **rule** (its code in Problems); a rule has one
id in every language that checks the same thing. Rules are defined in
`parser_rs::RULES` (`parser-rs/src/diagnostic.rs`); this table follows it.
Parse errors aren't lint and can't be turned off.

```ini
[lint]
infinite-loop=warning     // on, as a warning (off by default)
unused-local=off
keyword-name=info         // a weak warning (VS Code's Information)
empty-branch=error
strict=error              // a group: every rule of it
```

### Rules

- Without a setting a rule is on at its own level unless off by default.
  A rule set by name beats its group wherever the lines are. In strict
  JASS the group `strict` is always errors, whatever `[lint]` says.
- **Names and types are checked across the project** (`unknown-name`,
  `argument-count`, `type-mismatch`, `array-access`,
  `constant-assignment`, `array-struct`'s calls; `jass_rs::names`): each
  JASS file against what every file it sees declares (its project's, the
  game's scripts it runs with, other languages' project-wide names: a
  public Zinc function known, its arguments not counted). A file's
  declarations changed: every JASS file re-checked. **Only where the
  game's `common.j` is found** (else every native would be unknown). The
  game's scripts and a map's own copies aren't checked; a map's
  `war3map.j` is, over the game's files alone. MCP `code_check` gives the
  same.
- **A map's own script keeps its style unsaid** (`empty-branch`,
  `unused-local`: WE writes thousands), what's wrong still said.
- **`infinite-loop` is off:** a looping, sleeping thread is normal (161 in
  the game's `Scripts`; `PlayGame` ends in `SleepForever()`).

### Reference: groups

| group | rules | for |
|---|---|---|
| `strict` | `implicit-signature`, `implicit-keyword`, `merged-function`, `function-overload`, `call-before-declaration`, `declaration-after-function`, `global-outside-globals`, `local-after-statement`, `reserved-name` (off in jass-vm: a build handles them); `missing-return`, `hidden-type`, `uninitialized-variable`, `return-conversion`, `constant-function`, `recursive-local`, `native-as-code`, `too-many-arguments`, `unsafe-in-globals`, `code-array`, `array-initializer`, `constant-without-value` (on: mistakes in any JASS) | what breaks the game compiling or running the script (pjass's checks, `../pjass-master`); always errors in strict JASS |
| `warnings` | `unsafe-rawcode`, `shadowed-name`, `long-string`, `number-overflow`, `long-name`, `filter-returns-boolean`, `function-as-number` (on); `shadowed-global`, `modulo-operator` (off) | what the game runs but is likely a mistake or a patch's limit (pjass's flags): warnings, never forced. `global-maybe-uninitialized`, `string-hash-collision` (off) are in no group |

### Reference: rules

| rule | languages | default | finds |
|---|---|---|---|
| `statement-outside-function` | JASS, Zinc | on | a statement at the top level |
| `modifier-outside-library` | Zinc | on | `private`/`public` outside a library |
| `duplicate-declaration` | JASS, Zinc, AngelScript | on | a name declared twice in a scope (a JASS parameter or local again: a warning; the last one is found, an earlier never: a typo) |
| `made-by-build` | JASS | on | an error, by name: in the project's code (not strict), a function a build makes of the map's files (`InitCustomTeams`, `RunInitializationTriggers` ...: it would be a second). `main` and `config` merge with the build's, so their lines aren't checked (call order would trip a line check): a button in the editor's title of a file with them (no lens), "Merge main and config with what the build makes", opens two editors side by side (not a diff: what's the same is what's marked): left the file's `main` and `config` (editable, in memory) with what they call of World Editor's put in (`Init*`, `Create*`, `InitTrig_*`, the build's: locals hoisted, renamed when a name is taken by another type); right `main` and `config` as World Editor's script would have them: the build's, and the file's own World Editor functions the build doesn't make (a protected map's files of them gone) called in World Editor's order (`InitSounds` ... `CreateAllUnits` before `InitBlizzard`, `InitGlobals` after, `InitCustomTriggers` before the triggers run), put in the same way, lines written as the left's where their tokens are alike. The lines both have are red (and in the overview ruler): take them out of the left, add anything (functions, globals); Apply (title ✓, or its lens) puts the left back where the first of them was, `main`, `config` and every function the build makes taken out, the file's own World Editor functions whose lines were all taken out of `main` called again at its top, the file left unsaved; ✗ discards. On the map's own script (a root's `war3map.j`, kept as it is by the build: nothing to merge with) the button asks to move it into the project's code first (the server's answer gives the project's `wc3.bni` as `move`): into `[code] sources=`'s first folder, else `src/` with `sources=src` added (`wc3.bni` saved), then merges the moved file; MCP `code_merge` and a refused move say so (e2e `merge-own-script`). MCP `code_merge` does the same (`show`: the duplicates' lines and the rest; `apply`: a given left, or the left without every duplicate). The build's part is made once per project (map roots and names as the editor has them, the project's code not read; the merge's with it read, so a placed thing the code names is made into its `gg_unit_`/`gg_dest_` variable as the build does) and again when a non-code file of the project or a root changes on disk |
| `unused-lint-ignore` | JASS, Zinc, Lua, AngelScript | on | a `@lint-ignore` that suppresses nothing |
| `unused-local` | JASS, Zinc, Lua, AngelScript | on | a local (or Lua local function) never used (shown faded) |
| `unused-function` | JASS | on | a warning at its name: a function of parameters of the project's code (not strict, not the game's, not a map's own script) no file of code calls or names (`function F`, `initializer`), no `ExecuteFunc` names (its name worked out as the map is built: `ExecuteFunc("F")`, of a constant or a local set once of `"F"`, `"A" + "B"`) and what a build makes of the map's files (triggers) doesn't name; by name alone, `main` and `config` never. Checked again over every file whenever code is analyzed (a call in one is another's use). Only functions of parameters: `ExecuteFunc` calls none such (the game calls no function with parameters by name), so nothing else can call it |
| `unused-function-takes-nothing` | JASS | off | the same for a function of no parameters: an `ExecuteFunc` whose name is told only as the game runs (`dynamic-execute-func`) may still call it, so it's off by default; on, Fix removes those too (`[fix] unused-function`) |
| `unused-global` | JASS | on | the same for a global (a constant): nothing reads or sets it but its declaration (a string naming it counts: `TriggerRegisterVariableEvent`) |
| `dynamic-execute-func` | JASS | on | an error at its argument: an `ExecuteFunc` whose name is told only as the game runs (a parameter, a call's value; a local set to one; a global the project sets to one, or sets nowhere): what it calls can't be known. A local set only to told names calls one of them; a global (not an array) every value the project's files give it. One whose name is told (a literal; `+` of those; a constant global, a local set once, of those: `jass_rs::execute`) is a call of the function: written as one literal, that string is a reference (go to definition, references, rename change it); a name no function has is `unknown-name`'s warning (where the game's scripts are seen). An error since no function of no parameters can be told unused while one is there (`unused-function-takes-nothing`) |
| `empty-function` | JASS | on | a function of no parameters with nothing in it (`main`, `config` aside; one with parameters may be a stub a doc comment declares) |
| `condition-chain` | JASS | on | a boolean function whose body is guards (`if E then return true\|false endif`, nothing else in each, no `else`) and a `return` last: World Editor's conditions (`Trig_X_Func002C`, `Trig_X_Conditions`); one `return` of the conditions says it. Found by its body, not its name |
| `wrapper-call` | JASS | on | a call of a function that only passes its parameters on (found by its body: Blizzard.j's `SetDestructableInvulnerableBJ`, `GetLastCreatedUnit`, `GetBooleanAnd`), where Fix writes what it passes on |
| `duplicate-function` | JASS | on | at a function the same as another of the project (Fix's `duplicate-function`): which one it's the same as |
| `shared-function` | JASS | on | at a function of a trigger's file (`<root>/triggers/X.j`, Split's layout) another file uses (the layout's `map.j`, `main`'s calls, aside): its place is `functions/<name>.j` (Fix moves it) |
| `constant-condition` | JASS | on | `x != a or x != b` (always true), `x == a and x == b` (always false), `x` the same text and `a`, `b` other integer or string literals: World Editor's "or" of "not equal to" where "and" was meant. Said, never fixed |
| `inline-function` | JASS | on | a function of no parameters doing one thing (or, a `condition-chain` one, doing one once fixed), called once by name in its own file (project-wide: no other reference, no string, nothing a build makes names it): World Editor's `Trig_X_Func001C` conditions |
| `unused-assignment` | JASS | on | a value set to a local (a parameter) nothing reads; a handle's set to null aside (shown faded) |
| `boolean-compare` | JASS | on | a boolean compared with `true`, `false` or `null` (`x == true`, `x != false`, the World Editor's `(...) != null`): `x` or `not x` says the same. The game's VM compares booleans by their truth (`IsUnitType`'s true, not 1, too; as a condition's and a filter's answer too) and a boolean against `null` as against `false` (wc3-run `tests/maps/booleans`, checked on Windows). Against `null` only what's known to be a boolean (a handle against `null` is another thing) |
| `life-405` | JASS | on | a unit's life compared with 0.405 (`GetUnitState(u, UNIT_STATE_LIFE) > .405`, `0.405`, `GetUnitStateSwap(UNIT_STATE_LIFE, u)`, the number on either side) to tell whether it's alive: a myth spread through maps, a unit is dead by its flag; common.ai's `UnitAlive(u)` tells it. Only that number |
| `ai-native` | JASS | on | strict only, an error at its first use: a native of the game's `common.ai` (`UnitAlive` ...) with no `native` of it before the first function (the game loads `common.ai` for AI scripts only); its fix declares it there. Not strict, a map's code uses them as the game's (an AI script sees all of `common.ai`), and a build declares those its script calls. A build's `war3map.j` is checked too |
| `handle-leak` | JASS | on | strict only, an error at the local: a local of a type going back to `handle` (by `extends`, the game's `common.j`'s and UjAPI's types, the code's own) that may still hold one where its function returns or ends, on any way through it (branches joined, loops twice round; a returned one held too). The game's VM lets go of parameters' handles, not locals': the object's id is never given again. A build's `war3map.j` is checked too (its nulls are the build's: `null_handles`) |
| `redundant-null` | JASS | on | not strict: a local (a parameter) set to null that nothing reads after: on every way from it to where its function leaves, read nowhere before it's set again (a `return` reading it reads it); a null in a loop stays (what its next round reads isn't worked out): the build nulls what the game's VM needs, wc3-run's VM lets go of all |
| `shadowed-variable` | AngelScript | on | a local hiding an outer variable |
| `missing-return` | JASS, Zinc, AngelScript | on | a function (or `get`) with a return type that may not return |
| `infinite-loop` | JASS, Zinc, Lua, AngelScript | **off** | a loop with no way out (`loop` without `exitwhen`, `while (true)` without `break`/`return`) |
| `empty-branch` | JASS, Zinc, Lua, AngelScript | on | an empty `then`/`else`/`if` body; an empty `else` has a quick fix removing it |
| `break-outside-loop` | Zinc, Lua, AngelScript | on | `break` outside a loop or switch |
| `continue-outside-loop` | AngelScript | on | `continue` outside a loop |
| `duplicate-label` | Lua | on | a label twice in a block |
| `undefined-label` | Lua | on | a `goto` with no visible label |
| `vararg-outside-vararg-function` | Lua | on | `...` in a function that doesn't take it |
| `item-outside-section` | BNI | on | `key=value` before the first section |
| `empty-section-name` | BNI | on | `[]` |
| `duplicate-section` | BNI | on | a section header repeated |
| `ignored-after-header` | BNI | on | text after `]`, which the game ignores |
| `comment-in-value` | BNI | on | `//` after a text value in a file the game reads: part of the value to the game (harmless after a number; a link's, `http://`, meant) |
| `spaces-in-key` | BNI | on | spaces around a key (`Name = x`): the game looks it up with them |
| `unterminated-string` | BNI | on | a `"` never closed |
| `unknown-name` | JASS, FDF | on | a function, variable or type declared nowhere the file sees; a frame an FDF block inherits that no frame file declares |
| `missing-file` | FDF, TOC, JASS | on | a frame file a `.toc` lists or an FDF string names, neither the project's nor the game's; a path where a doc comment says `@file` |
| `toc-last-line` | TOC | on | a `.toc`'s last line without a line break (the game doesn't read it) |
| `argument-count` | JASS | on | too many or few arguments, or `function F` of one that takes some |
| `type-mismatch` | JASS | on | a value of the wrong type (argument, set, returned, condition, operand) |
| `array-access` | JASS | on | an array without its index, or an index of a non-array |
| `array-bounds` | JASS | on | vJASS: an index written as a number outside the array's declared size (`integer array a[31]`, `a[31]`): a field's is another object's element, a global's works but isn't what's declared |
| `hidden-field` | JASS | on | vJASS: a struct's field named as one of the struct it extends: a second one, the parent's code reads its own (not a new default) |
| `memhack` | JASS | on | a warning: what memory hacks are made of: a function taking `code` and returning `integer` or the other way (`C2I`/`I2C`: the return bug), a local named as a global of another type (or its `l__` name), which reads one type as another |
| `network-address` | JASS | off | a warning at a string: a URL or an IP address (a map that calls out; turn on before publishing) |
| `constant-assignment` | JASS | on | a constant set |
| `array-struct` | JASS | on | what a struct `extends array` can't have: a member default, an array member, `onDestroy` (its own or a module's: said at `implement`); `allocate`, `create`, `destroy`, `deallocate` not its own or a module's |
| `unknown-object` | JASS | on | a rawcode where a doc comment says `@rawcode <kinds>` that no object of those kinds has |
| `implicit-signature` | JASS | **off** | `function`/`native` without `takes` or `returns` (`strict`) |
| `implicit-keyword` | JASS | **off** | an assignment without `set`, a call without `call`, a local without `local` (`strict`) |
| `merged-function` | JASS | **off** | several `main` or `config`, merged by the build (`strict`) |
| `function-overload` | JASS | **off** | an overload (jass-vm has them, the game doesn't; the build names each) (`strict`) |
| `ambiguous-call` | JASS | on | a call two overloads fit equally (convert an argument) |
| `declaration-after-function` | JASS | **off** | a global, `globals`, `native` or `type` after a function (`strict`) |
| `global-outside-globals` | JASS | **off** | a top-level variable outside `globals` (`strict`) |
| `call-before-declaration` | JASS | **off** | a function called or named above its declaration (itself is fine) (`strict`; a build orders them) |
| `local-after-statement` | JASS | **off** | a `local` after another statement (`strict`; a build moves them) |
| `shadowed-name` | JASS | on | a parameter or local named as a type or function (`local effect effect`) (`warnings`) |
| `hidden-type` | JASS | on | a primitive's name for a parameter or local, a type's for a global, or a type used after a local of its name hid it (`strict`) |
| `reserved-name` | JASS | **off** | `alias`, kept by the game (`strict`; a build renames it) |
| `uninitialized-variable` | JASS | on | a local read before set, a global read in `globals` before its value: the thread stops (crash in `globals`) (`strict`) |
| `return-conversion` | JASS | on | integer from a real function; `null` from integer, real, boolean or code (`strict`) |
| `constant-function` | JASS | on | a `constant function` setting a global or calling a non-constant one (`strict`) |
| `recursive-local` | JASS | on | a function calling itself in a local's value (`strict`) |
| `native-as-code` | JASS | on | `function N` of a native (`strict`) |
| `too-many-arguments` | JASS | on | more than 31 arguments (`strict`) |
| `unsafe-in-globals` | JASS | on | a call in `globals` that crashes (`GetObjectName`, `CreateQuest`, `CreateMultiboard`, `CreateLeaderboard`, `CreateRegion` on saving) or gives null (`OrderId`, `OrderId2String`, `UnitId2String`) (`strict`) |
| `code-array` | JASS | on | an array of `code` (`strict`) |
| `array-initializer` | JASS | on | an array given a value where declared (`strict`) |
| `constant-without-value` | JASS | on | a constant without its value (`strict`) |
| `unsafe-rawcode` | JASS | on | a rawcode of bytes an editor can't keep (control characters, line breaks, non-UTF-8); `0x...` is the safe spelling (`warnings`) |
| `long-string` | JASS | on | a literal over what a loaded save keeps (1023 bytes; a concatenation 4092), crashing the load; `[jass] string_limit`, `concat_limit` (`warnings`) |
| `number-overflow` | JASS | on | a literal too big for its type: the game cuts it (`warnings`) |
| `long-name` | JASS | on | a name over 3958 characters (`warnings`) |
| `keyword-name` | JASS | on | strict JASS only: a name that's a keyword in vJASS (`this`, `struct`, `method` ...; JassHelper's output is full of `local integer this`), a weak warning (`info`) at each declaration: the game reads it, the project's sources wouldn't; Fix renames it |
| `filter-returns-boolean` | JASS | on | a `Filter`/`Condition` function not returning boolean (`warnings`) |
| `function-as-number` | vJASS | on | a function's name alone where a number is wanted (`F(F)`): its number, meant for a function interface, goes there with no complaint of JassHelper's (`warnings`) |
| `shadowed-global` | JASS | **off** | a local or parameter hiding a global (`warnings`) |
| `modulo-operator` | JASS | **off** | `%`, missing before 1.29 (`warnings`) |
| `global-maybe-uninitialized` | JASS | **off** | a global without a value read in a function |
| `string-hash-collision` | JASS | **off** | two strings with the same `StringHash` |
| `as-compiler` | AngelScript | on | AngelScript's own compiler's error ([Languages](#languages); the server's, `angelscript::RULE`, not in `RULES`) |
| `object-value-type` | Object data | on | a value stored as another type than the metadata's (an error: misread); quick fix |
| `object-value-range` | Object data | on | a number outside WE's limits, a flag not 0 or 1 |
| `object-unknown-field` | Object data | on | a field the metadata lacks (a newer version's) |
| `object-field-level` | Object data | on | a level on a field without levels, none on one with, a wrong data column; quick fix |
| `object-field-owner` | Object data | on | another object's field (another ability's data, a units-only field of an item) |
| `duplicate-cell` | SLK | on | a cell two records set (the later wins) |
| `cell-outside-bounds` | SLK | on | a cell past the `B` record's size |
| `duplicate-string` | WTS | on | a string number defined twice |

## Symbol index

Every file carries its **symbols** (each name declared or referenced, its
kind and scope: `parser_rs::Occurrence`), recorded by the language crate
in the pass that makes the highlighting (so they agree; half-typed code
is indexed). JASS, Zinc (in `//! zinc` too), Lua, AngelScript, and FDF
(frames and keys in `Scope::Data`, matched by name across frame files,
apart from code's names). BNI has none. Code: `server/src/index.rs`,
`rename.rs`.

### Rules

- **Resolution by exact name within the name's scope:** parameters and
  locals their function (Lua: every `local` its own binding, so `local x =
  x + 1` is two); Zinc library members private by default, `public`
  project-wide; struct, class and table members one namespace matched by
  name across the project (no type inference), except vJASS's, matched by
  the type a use is on (a local's, parameter's, global's, field's, `this`)
  and by name after a call; AngelScript's implicit `this`; AngelScript
  namespaces looked up as AngelScript does (from the use's namespace
  outwards; `::X::C` exact; `Color::Red` and `Red` the same); everything
  else project-wide across languages (so F12 on `CreateTimer` from JASS,
  Zinc or Lua reaches `common.j`'s `native`).
- vJASS: a `public` name is one symbol however spelled (`Lib_name`
  outside); a rename changes its own part; a module's methods see the
  members of the structs implementing it (`jass_rs::Around`).
- **Rename replaces exactly what references find, or is refused with the
  reason:** not declared in the project (`print`, a native without its
  `common.j`), a JASS `native`; a member declared in several places; a new
  name that isn't a plain name in **every** language it's used in (each
  lexer decides; JASS checked as vJASS; JASS and Zinc start with a letter,
  JASS doesn't end with `_`); already declared in the scope; used in the
  game's scripts or a read-only map; a trigger's `InitTrig_<name>` (the
  trigger is renamed instead).
- **A map's `war3map.j` is a program apart:** a rename in it changes it
  alone (a hotfix, lost on the next build); one in the project's code
  never reaches it.
- When places are inside maps the editor asks: **Rename**, **Rename
  Outside Maps**, **Cancel**. An AngelScript class renames with its
  constructors and destructor. MCP `jass_rename` is this rename.
- **Nothing cached beyond the symbols:** a query scans what it needs; all
  queries answer after every earlier change is analyzed. The game's
  `Scripts` (293 files) load in ~80 ms, a query ~1 ms.

### Reference

| feature | answer |
|---|---|
| definition (F12) | the declarations, any file |
| references (Shift+F12) | every occurrence, declarations included unless asked otherwise |
| hover | declaration lines with file, line, namespace; or "not declared in the project"; a doc comment's text ([Status](#status)) |
| outline, sticky scroll, breadcrumbs | declarations except parameters and locals, each its whole block where it has one (`server/src/blocks.rs`, every language's by its crate's `blocks`, one model `parser_rs::blocks`: JASS's (the formatter's too) `function`…`endfunction`, `struct`, `library`, `scope` …; `{}` in cJass, Zinc, AngelScript; Lua's `end`), nested by blocks: inside a long function its line stays at the top |
| quick fixes (light bulb) | a diagnostic's fix, and the fixes changing the lines at the cursor or selected (`QueryKind::Actions`, `fix::actions`, proved to keep the program). JASS: Fix's (one a fix; the project's `[fix]` and lint rules as for Fix), then "Fix the whole file" (`wc3.fix`); Zinc, Lua, AngelScript: `parser_rs::quickfix`'s, an empty `else`, an unused local, Zinc's useless `private`/`public` |
| natives in a theme | a native named in code (JASS, Zinc, Lua, AngelScript), declared in any file the server reads (the game's `common.j`, UjAPI's, the project's own), is `function.defaultLibrary`: a theme's `semanticTokenColors` (`"function.defaultLibrary"`, `"function.defaultLibrary:jass"`) colors it apart from the code's functions; Blizzard.j's functions are code like the map's |
| occurrences highlight | the symbol under the cursor by meaning (the server's references in this file: not the same word in another function, a comment or a string); its declaration and what sets it (`set x =`, `x +=`) as written, the rest as read |
| signature help | JASS, Zinc, Lua, AngelScript: in a call being typed (`(` and `,` open it; so does the cursor put in a call: `extension/parameter-hints.js`, once till it leaves the call), the function's, method's or native's declaration (`index::parameters`: JASS's `takes … returns`, else the parentheses after the name; a declaration over lines joined up to its `)`, their comments left out: `index::declaration_text`), the argument at the cursor marked, its doc and each parameter's (its own doc comment, else the site's base), the site's link (`index::signature_help`) |
| folding | the blocks (`blocks::folds`; with each declaration's block worked out once per analysis, `blocks::Blocks` in the file's entry, which the outline, completion's function, a rename's hook read; folding works them out of the text when it changed since): JASS's `function`, `if` to `elseif` / `else` / `endif`, `loop`, `globals`, `struct`, `library`, `scope`, `//! textmacro`, `zinc`, `novjass`, `inject`; braces; Lua's `function` `if` `do` `repeat`; `/* */` over lines. The closer's line stays shown (`function F ⋯` then `endfunction`) |
| closing blocks | Enter after a block's opener left open closes it (server query `close`: the language's `blocks::close_after` on the file's blocks worked out with its analysis, `Blocks::closing`, only the line itself lexed; the same blocks as folding): JASS's `loop` → `endloop`, `if x` → `if x then` … `endif`, `function`, `globals`, `struct`, `method`, `library`, `//! textmacro` …; Lua's `function f()` → `end`, `while x` → `while x do` … `end`, `repeat` → `until`; a `{` left open (Zinc, AngelScript, cJass) → `}`. The closer at the opener line's indent, the new line a unit in, the cursor on it; an `elseif` gets its `then`. Not on undo/redo, nor when Enter split a line |
| completion | in a string, frames and keys (an object's id where a doc comment says one goes); elsewhere, not in a comment, names: what the file sees (the project's, the game's scripts it's run with), a `private` one only inside its library or scope, the locals and parameters of the function the cursor's in, the keywords; each its declaration's line beside it, its hover (doc comment, the site's link) once chosen |
| workspace symbols (Ctrl+T) | the same, name containing the text (any case) |
| rename (F2) | every occurrence in every project file, or why not |

## Formatting

**Format Document / Selection only move lines** (JASS, vJASS, custom
script, Zinc, AngelScript): each to its level, no line added, removed,
joined or split, so line numbers keep their meaning and the diff is
indentation alone. A level is the editor's indentation. JASS in its
dialect (`analysis::jass_dialect`), `//! zinc` blocks as Zinc; a
selection formats its lines with levels from the whole file; a string's
inside stays, a block comment's moves with its first line. Rules per
language in `jass-rs`, `zinc-rs`, `as-rs` READMEs; engine
`parser_rs::format`; the server's `Format` query (`format.rs`).

## Text markup

What the game reads in a text it shows, in BNI values (`war3mapSkin.txt`,
`war3mapMisc.txt`, the game's tables …) and JASS strings
(`parser_rs::markup`):

- `|cAARRGGBB` (`|C` too): highlighted as a keyword, with the color
  picker; a color picked is written back as it was written (`|C`,
  capitals). `|r`, `|n`: keywords.
- `%d`, `%s` (`%` and a letter): what a format fills in, as `~Name` in
  `TriggerStrings.txt` (parameters).
- Links (`http://…`, up to a space, a quote or `|`): open on a click
  (the server's `PathLinks`, container `url`); their `//` is no
  `comment-in-value`.
- `TRIGSTR_<n>` (not inside a word): a macro, string `n` of the map's
  `war3map.wts`; its hover shows the text (the table beside the file,
  else the project's: the last root with one, so a root's
  `scripts\war3map.j` reads the root's).

## Fixes

**The Fix button** (wand, over a JASS file: `wc3.fix`; MCP `code_fix`) rewrites what has
one meaning only, in the file and every file of the project's code it
changes: one open in the editor edited there and saved (one with unsaved
changes of its own before left unsaved, said), one not open written on
disk as it is, never opened in a tab (the server's watcher reads it); a
new one (a function moved to `functions/`) made, its folder too:
`jass_rs::fix` (rules in the
[jass-rs README](../jass-rs/README.md#fixes)), the server's `Fix` query
(`fix.rs`). Each fix is named, all on; `[fix] <name>=0` turns one off.

```ini
[fix]
redundant-parentheses=0
```

### Rules

- **Proved, never guessed:** a fix is made only when the code fixed reads
  as the same program (parsed again in its dialect); code that doesn't
  parse, cJass, textmacros, `//! novjass` and `//! inject` are left alone.
- **A source with the code it goes with:** every JASS file it sees that's
  the project's own (not the game's, not strict, not inside an archive).
  **A map's `war3map.j` alone** (strict: one whole program) and kept
  the game's JASS. Every other file is jass-vm's, the target: vJASS's,
  Zinc's and cJass's features are only switched on over it, so a vJASS
  file loses `call`, `set`, `local` too.
- **A fix doesn't write what lint reports:** `redundant-call`, `-set`,
  `-local` aren't made where `implicit-keyword` is on (the group
  `strict`), `redundant-nothing` where `implicit-signature` is,
  `redundant-globals` where `global-outside-globals` is.

### Reference: fixes

| fix | where | what goes |
|---|---|---|
| `empty-if` | any JASS | an `if` with nothing in it and no `else`, when its conditions do at most `@effect read` (its lines; a comment inside keeps it) |
| `empty-then` | any JASS | an `if` with nothing before its `else` (no `elseif`): its condition turned round and the else its body; `==`/`!=` swapped unless a side is real (a real's `==` has an epsilon), `<`/`>=`, `>`/`<=` only of integers, a `not` taken off, else `not (...)` around it (`and` binds looser than `or`: never De Morgan) |
| `empty-else` | any JASS | an empty `else` (its lines, when it has its own; a comment inside keeps it) |
| `unused-set` | any JASS | a value set to a local (a parameter) nothing reads, when making it does at most `@effect read`; a handle's set to null only with its local |
| `unused-local` | any JASS | a local nothing reads (the lint's `unused-local`, one only set too), with its sets, when its values do at most `@effect read` (lines go; a comment on one stays); a value that's a call changing something stays alone: `set u = CreateUnit(...)` → `call CreateUnit(...)` |
| `condition-chain` | any JASS | `condition-chain`'s functions, the body one `return`: in order, a guard returning false `not E and …` (`E` turned round as `empty-then` turns it: `not (not x)` → `x`, `not (a != b)` → `a == b`), one returning true `E or …`, the last `return` at the end (`and true`, `or false` left out); `or` binds tighter than `and`, so only an `and` in an `or` gets parentheses (`x or (y and z)`; `not x and y or z` needs none). `and`/`or` stop as soon as they know: what's evaluated is what the guards evaluated. A comment in the body keeps it. Proved like `empty-then`: the tree the guards' would be. Made before `inline-function` in one Fix, so one called once goes into its `if` |
| `redundant-parentheses` | any JASS | parentheses around a whole condition, value, index or argument, around one operand, around an operand whose loosest operator binds tighter than its neighbours (`((a - b) * c) + d`, `(a or b) and c` → `a or b and c`; `a - (b - c)` kept), doubled (the outer pair at a round: `not ((a and b))` → `not (a and b)`); a space where words would join (`x)and(y` → `x and y`) |
| `keyword-name` | strict | a name that's a keyword in vJASS renamed in the whole file to it with `_a` (`_b` ... the first the file has nowhere: no name, no word of a string or comment, so a declared `this_a` stays what it was); proved by renaming it back, token by token, to the file it was; a function's or global's name a string holds (`ExecuteFunc("method")`) isn't renamed
| `redundant-call` | not strict | `call` before a call |
| `redundant-set` | not strict | `set` before an assignment |
| `redundant-local` | not strict | `local` before a local |
| `redundant-nothing` | not strict | `takes nothing`, `returns nothing` |
| `boolean-compare` | all | `boolean-compare`'s comparisons written `x` (`== true`, `!= false`, `!= null`) or `not x` (`== false`, `!= true`, `== null`), the literal on either side; parentheses where `not` or the boolean would bind otherwise |
| `life-405` | not strict | `life-405`'s comparisons written `UnitAlive(u)` (`>`, `>=`), `not UnitAlive(u)` (`<`, `<=`; in parentheses where it would bind looser) |
| `redundant-null` | not strict | `redundant-null`'s sets, each alone on its line (a comment there kept) |
| `redundant-globals` | not strict | `globals` and `endglobals` (each alone on its line; a comment there keeps them), the globals' indentation: jass-vm reads globals anywhere at the top |
| `unused-global` | not strict | a global the project finds unused (`unused-global`'s warning, on and not suppressed), alone on its line, when its value does at most `@effect read` (`CreateGroup()` stays) |
| `unused-function` | not strict | a function the project finds unused (`unused-function`'s warning, and `unused-function-takes-nothing`'s when it's on), its lines `function` … `endfunction` (comments above it stay). Fix removes them in every file of the project it fixes; what they alone used goes at the next Fix |
| `wrapper-call` | any JASS | a call of a function that only passes its parameters on (its body one `call` or `return` of one function given its parameters, literals and globals as they are, of one of them alone, or of operators of its parameters: Blizzard.j's `SetDestructableInvulnerableBJ`, `GetLastCreatedUnit`, `GetBooleanAnd`; the project's too) written as what it passes on, when that does what the call did (arguments' order and effects, reals kept reals); `redundant-parentheses` then takes the extra parentheses off |
| `duplicate-function` | not strict | functions of the project the same (parameters' and value's types, body's tokens, spaces, comments and parameters' names aside; not empty, not `main`/`config`, none naming itself or named by what a build makes): the first (by file, then line) kept, every use of the others (the index's: calls, `function F`, `ExecuteFunc` strings) made its, they removed. A group used where Fix doesn't write (strict code, a map) is left. Edemium: 67 World Editor's callbacks (25 `RemoveUnit(GetEnumUnit())`) |
| `inline-function` | not strict | a function of no parameters doing one thing (`return e`, one call, one set), called once by name in its own file (`inline-function`'s warning): the call becomes what it does (a value in parentheses, a statement as the call's line) and the function goes; not where the caller has a local or parameter of a name it reads; one given as code (`function F`: `TriggerAddAction`, `Condition`) or named in a string never. A chain goes a link at a round, all in one Fix |
| `shared-function` | not strict | a trigger's function others use (`shared-function`'s warning; a duplicate's uses its kept one's) moved, as fixed, to `<root>/functions/<name>.j`, a new file (one of the name there already: it stays). Its name is the author's to make tell what it does (the editor's rename) |
| `empty-function` | not strict | a function of no parameters with nothing in it, with its calls (each a statement alone on its line, its arguments doing at most `@effect read`), when nothing else in the project names it (not `function F`, not a string, not what a build makes) |

## Tests in the editor

`extension/e2e/run.js` runs the extension in a VS Code of its own (the
installed one, `VSCODE` else `/Applications/Visual Studio Code.app`; its
own profile and extensions folder in a temp folder, no other extension,
its own window filling the screen), the language server from
`extension/bin/` (`server/build-mac.sh` first), on a copy of a map
(Diablo III beta by default) in a folder with a `wc3.bni` naming the game
(`WC3_GAME`).

- `cd extension && npm run e2e` (`node e2e/run.js [map.w3x] [all |
  current | step,step...]`); `npm run e2e:current` runs `suite.js`'s
  `CURRENT`.
- **Only the work in hand has steps;** a step goes when its work is done.
  Each step of `STEPS` has a name, says whether it uses the World Editor
  (opened before the first such step, closed after the last) and the
  steps it needs.
- `suite.js` drives it as a user: the trigger editors take page messages
  through the extension's `test` export (`triggerEditors`); the World
  Editor page by `page(message)`, answers in `state()`; checks are on
  documents, diagnostics and the map on disk.
- Output: `<out>/log.txt` (`E2E_OUT`, else a temp folder), printed at the
  end; screenshots `<out>/*.png` by macOS's `screencapture` (the terminal
  needs Screen Recording).
- Reforged: `WC3_GAME=<its folder> E2E_HD=1` (`E2E_LOCALE` for its
  `locale=`); steps check what doesn't depend on the language (ids, not
  names).
