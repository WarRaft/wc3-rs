# What's there, and what starts what

Read it before writing anything: the one home of each thing, extended there
and never made again beside it, and which event starts which chain. A new home
or a chain changed: this file changes in the same commit.

## One home each

| What | Where |
|---|---|
| Files changed on disk | the extension's `disk.js`; the server's `Workspace::disk_changed`; the World Editor's `Session::disk_changed` |
| A project found, its paths written, its files saved, `wc3` run once for an answer (`runWc3`), a text changed by the smallest edit (`applyText`) | `project.js` |
| Addresses in VS Code (`Uri`s): our schemes' names, every URI of them made and taken apart, a path's URI and back, the server's ids, the map a path is in | `uris.js` (what the model viewer opens of a model's file: `modelUri`, a `.mdx` its text); nobody else writes a scheme's name, `.with({scheme})`, `Uri.from`, or asks a URI for its `fsPath` (`pathOf`): a path isn't a URI's path (Windows: `d:\a` is `/d:/a`), and `fsPath` drops a network folder's server outside `file` |
| `wc3.bni`'s text (and a picture's `.bni`): read, a setting changed, a value quoted | `manifest-edit.js`; as the project reads it, `server/src/project.rs` |
| A path of the game's (`Units\X.blp`) to its file: the layers, the kind's extensions in the game's order, a map's root over the game's | `server/src/game.rs`: `Game::find_resource` (`read_resource` for a name as data gives it; `find_beside`: a model's folder too, for one kept outside a map), the extensions in `wc3-build/src/resource.rs`; a placed type's model, its variation in it, `editor/src/placed.rs` `model_of`. From JS, the viewer's `READ` (its answer says which file of the map's it is). Nobody else tries extensions, joins a root and a game's path, or looks beside a model |
| The settings in force (`wc3.bni` with `wc3.local.bni`'s sections), the file a section is changed in | `project.js` (`settingsText`, `fileFor`, `writeSettings`); `project.rs` (`load`, `in_force`, `file_of`). Nobody reads `wc3.bni` alone for a setting |
| `[map] root=` lines | `roots.js`; from Rust, `project.rs` (`add_root_after`, `listfile_root`) |
| The game's folder: asked for, checked, its version, remembered (`wc3.games`, the last chosen first) | `game-folder.js` (`pick`, `browse`, `known`); the check itself `server/src/game_folder.rs` (`wc3 game <folder>...`; MCP `project_new`, `project_info`'s `games`). Nobody else opens a dialog for it: what a place needs besides (Test Map: that it runs) is its `accept` |
| Which project a command is about | `pickManifest` (`extension.js`) |
| Frames to and from `wc3 server`, `editor`, `model` | `protocol.js` (`FrameReader`, `frameOf`, `partsOf`); Rust: `server/src/protocol.rs`. `wc3 rmbg` has its own, two-part |
| A page's head, nonce, HTML escaping, tooltips, keys | `webview-kit.js`, in the page `webview/kit.js` (`esc`); on or off is a switch: every `input type=checkbox` is drawn as one by `webview/kit.css`, no page styles its own; `hex.js` and the previews' panel have no kit, so an `esc` of their own |
| An angle to edit, anywhere | `angleInput` (`webview/kit.js`), or `data-angle="deg turn"` on an input: the value the file takes, the other unit under it, the dial, each following the others; the page listens to its own input only. A new angle field uses it, no dial of its own |
| A file dropped on a page's field from VS Code's Explorer (with Shift: without it VS Code opens the file) | `data-drop="texture"` on the input (`webview/kit.js`; the kinds there), `takeDrops` for the page (`file-drop.js`); the path a file has in the map's data, and whether it fits, `Lookup::path_of` (`server/src/game.rs`; MCP `game_path`). A new field that names a file says `data-drop` |
| What a page waits for, said while it waits (the server's step, the seconds) | `saidWhileBusy`, `waitingPage` (`webview-kit.js`); in the page `{type: 'busy', text}` and `.kit-busy` |
| A map without `war3map.wtg`: what's offered, the files begun and made, which root's triggers are the map's | `no-triggers.js` (`plan`, `begin`, `triggersOf`); a project of a map's folder, `project-new.js` (`fromFolder`) |
| The game's files through the layers | `game.rs` (`Lookup`, `Game`; the one place that lays them: the roots alone `Lookup::map`, by a map's info not saved yet `open_as`, what of the info picks them `ByMap`); which extension a resource has, `wc3_build::resource` |
| An asset of a map (`assets.bni`) changed, the map's data moved to its new reference | `server/src/assets.rs` (`moved`, `move_references`), called by `assets::add` and `Workspace::disk_changed` (`assets_changed`: the text last seen, by any writer) |
| A map's assets (`assets.bni`): read, made into files, the folder of downloaded ones (`<settings>/wc3/assets`, `WC3_ASSETS`), a file checked against its key | `wc3_build::assets`; in a project (the layer, written, what's lacking) `server/src/assets.rs`; put in the map by `compatible=1` (`build.rs` `assets`), else made by wc3-run (`src/game/assets.rs`); downloaded by wc3-mcp `warraft.rs` (`add`, `fetch`: `wc3 asset-add`, `wc3 assets`, before a build and Test Map) for a project, by wc3-launcher `lobby.rs` (`download_assets`: the lobby's map; for a map played otherwise wc3-run `game::assets::fetch_by` asks it as the map's opened) |
| Object metadata | `objects.rs` (`metadata`, `metadata_in`); objects as the game sees them, `editor/src/objdata.rs` |
| Ground copied and put elsewhere (heights, cliffs, textures, water, pathing), turned, mirrored | `editor/src/block.rs`; with the things on it: `session.rs` `copy`, `paste` |
| Masks | `glob.rs` (an archive's names: storm-rs `find_files`) |
| String literals of code | `analysis::literals` |
| A binary file as text and back | `objects.rs`'s conversions (`OBJECTS_OP`), the format's own crate beneath |
| A binary kept on disk as its text (`war3map.w3u.bni`) | `text_form.rs`: which names (`extension`: a file's kind in either form), read, written by its lines (`save`), converted; read through `Game`; one with no project `text_form::read`, a map's file beside another `beside`; a terrain's points `points_of`, `settle` (format: `w3e-rs` `points.rs`); what's painted of the pathing `wpm-rs` `text.rs` (`Manual`, `Paint`), laid over `editor/src/pathing.rs` `of_game` by `PATHING` |
| The map's `war3map.w3i` beside a file, in either form | `mapinfo::beside` |
| A tool's arguments, files read and written, numbers | wc3-mcp `source.rs` |
| A build, Test Map | `server/src/build.rs`, `test_map.rs`: the command, the CLI, the World Editor and MCP all come there |
| Refactorings: Move to File, Extract to Function, Extract to Local, Inline ([code](code.md#refactoring)) | `server/src/refactor.rs` (what moves where the cursor is: `jass_rs::fix::top_at`/`tops`; the extractions `jass_rs::extract`; inlining `jass_rs::inline_at`); the editor's Refactor menu (`registerRefactors`: `refactor.move.file`, a file picked, one edit; `refactor.extract.function`, `refactor.extract.local`, a name asked; `refactor.inline`, several files one edit), MCP `code_move`, `code_extract`, `code_extract_local`, `code_inline` |
| What the original World Editor makes of a map (the reference) | `../wc3-we`: `wc3-we save <game> <map> <to>` runs worldedit.exe itself, no window |
| Our tools against it: files read and written, made anew, the built script | `wc3 check-we`, MCP `map_check_we`: `editor/src/check_we.rs` (scripts: wc3-build `compare.rs`) |

Alike by name only, not copies: `convert`, `diagnostics`, `list`, `find`
of each file kind's module (one shape, another format each).

## What starts what: the extension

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

## What starts what: `wc3 server`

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
  doesn't parse, what it declared when it last did stands → what's unused
  or the same as another's over the whole project, from each file's
  `facts.rs` (found once, until that file is analyzed again). A check of
  the whole project goes in `Facts`, not in a walk of every file's text.

## What starts what: the World Editor's process

- **A frame of the page's** → `Session` → answers to the page; a change →
  the texts open in VS Code (`TEXT_OUT`), else on Save.
- **A disk change** (200 ms) → `Session::disk_changed`: the pieces' hashes
  → those changed and not edited here taken in, the rest said.

