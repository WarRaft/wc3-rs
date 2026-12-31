# Projects

A folder with a **`wc3.bni`** is a **project** (as `Cargo.toml` makes a
Rust package); every file below it is read with its settings. A project
is one map. Code: `server/src/project.rs` (the manifest), `game.rs`
(`Lookup`), `glob.rs` (masks), `paths.rs` (links and completion),
`workspace.rs` (the model), `mapfs.rs` (maps as folders),
`manifest_keys.rs` (what each setting means), `test_map.rs`, `wgc.rs`;
`extension/project-new.js`, `project-settings.js`, `manifest-edit.js`,
`webview/settings.js`.

## Which project a file is in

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
  The format is BNI ([bni-rs](../../bni-rs/README.md)); section and key
  names are case-sensitive; quote a value with a comma.
- **Without a project and its game nothing is done** to a map (every
  action of its page off). Nothing watches: the page checks again when it
  shows and before every action.

## Code and roots

- **`[code]` is code, `[map]` is the map.** `root=` layers are everything
  the map is made of (anything that must know the map's top:
  `war3mapImported\icon.blp`, `Units\UnitFunc.txt`); `[code] sources` are
  scripts the build compiles, anywhere. Roots are part of the project
  (checked, hinted), so `sources` names only what's outside the map.
  Maps kept in the repository to take things from are neither.
  `sources`/`exclude` in `[project]` are an error saying to move them.
- **Folders are the way to work:** the aim is a map as files with no
  `.w3x` while it's made; a `.w3x` root is for a base map or a protected
  one.
- **Code may live in a root** beside what it goes with (a package), the
  root also among `sources`: the build never puts code (`.j`, `.zn`,
  `.lua`, `.as`) from a root into the map — only what the game reads as
  it is (`.ai`, `.pld`, a map's own `Scripts\common.j`/`Blizzard.j`). A
  map's script in a root is never a source.
- **No root may hold another** (inside, holding, the same; a map in a
  folder root too): read top down, one that meets a root above is left
  out, an error — else a file would be in two maps' layers.
- **A missing folder is a warning,** the setting kept (a manifest shared
  between machines still loads).

## Where a file is found

- **Last found wins** (`Lookup`): every file the server reads for a
  project (`UI\WorldEditStrings.txt`, metadata tables …) through the
  `game=` folders, then the roots in order; any layer shadows any below;
  names in any case, `/` or `\`. **Nothing the game's files say is built
  into the server** (weather and tileset names come from them:
  `names.rs`).
- **Within a game folder** the folder's loose files first, then its
  archives in reverse of the game's order (`game.rs` has the list:
  `War3.mpq`, `War3x.mpq`, `War3xLocal.mpq`, the map's tileset's archive,
  `War3Patch.mpq`, `UjAPI.mpq`; missing skipped). The tileset's archive is
  `C.mpq` (the letter `war3map.w3i` says, as in the game: Game.dll
  0x6f01ddd0; a map without one, its `war3map.w3e`'s; followed in the World
  Editor as it changes) of the highest archive
  that has one (War3x.mpq's), opened where it lies: its water, cliffs,
  splats over the base (Game.dll opens `%c.mpq` at priority 6, War3.mpq
  2, War3x.mpq 3, War3Patch.mpq 8).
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
  (`Session::data_set_changed`).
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
  hook; `rename.rs`); the game's archives are never written. Projects with
  the same `game=` and roots share them; a game file shared by projects
  with different `game=` is read with the game files of the project the
  last navigation came from.

## What code sees

- **Visibility is the game's:** a map script sees `common.j` and
  `Blizzard.j`; an AI script (`.ai`) `common.j` and `common.ai`, and of
  the project only itself; map scripts don't see AI scripts. Projects with
  different `game=` don't see each other. A file outside every project
  sees all files (AI kept apart the same way).
- **Code the game runs as it is is strict JASS, whatever any setting
  says** (the game knows no header), read with the game's files only:
  `war3map.j` / `Scripts\war3map.j` at the top of any map or root (however
  deep), a build's own, a map's `.ai` and `.pld`. Other `.j` files are
  vJASS by default ([Languages](languages.md)).
- **A map's script is generated** (WE's, JassHelper's, ours): a lens over
  its first line and ⚙ in the explorer say so; it can be edited (a
  hotfix), lost on the next build; a rename in it changes it alone, one
  elsewhere never reaches it.
- **Inside a map, two cases** (`Workspace::lookup`, `scope`): a map that
  is a root goes through the **whole chain** (its `Scripts\Blizzard.j` is
  the project's own, unless a later root replaces it); a map that isn't a
  root (named nowhere or in `sources`) sees a **short chain** — the
  `game=` folders, then that map alone; its own scripts replace the
  game's for its files only, no diagnostics, seen by nothing else.

## `wc3.bni`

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
| `[code]` | `sources` | masks, comma-separated | the project's code, in every language; a plain path is a mask (`src`, `.`, `**/*.j`); may point outside (`../shared`). AngelScript: `src/war3map.as` is the map's `war3map.as`, `src/Scripts/a.as` its `Scripts\a.as` ([rules](build.md#the-authors-angelscript)) |
| `[code]` | `exclude` | masks | not code even inside `sources`; wins over it; roots untouched |
| `[map]` | `root` | a path a line: a folder, a map, or a file (a layer of itself: a `(listfile)`) | a layer whose top is the map's; each over the ones before |
| `[build]` | `name` | unique | a build ([Building a map](build.md)); one unnamed is the default (`build/map.w3x`) |
| `[build]` | `out` | project-relative | the map written; `build/<name>.w3x` without it; never inside a root or `sources` (error) |
| `[build]` | `script` | `j` (default), `lua`, `as`, `jvm` | what's in the map's root, `war3map.<it>` ([Outputs](build.md#outputs)); with your own `war3map.as`: `as` makes one script of both, `j` a `war3map.j` beside it; `lua`, `jvm` an error |
| `[build]` | `keep` | `war3mapMap.blp`, `war3map.mmp`, `war3map.shd` (one or more) | of what a build makes itself, the roots' own put in the map (a minimap drawn by hand); without it `.generated`'s, made anew |
| `[build]` | `uglify`, `inline`, `dead_code`, `string_hash` | `1`/`0` | [what's done to the script](build.md#what-a-build-does-to-the-script); `0` without |
| `[build]` | `array_size` | a number, from 2 | the game's `JASS_MAX_ARRAY_SIZE` (8192 without). `script=jvm`: any number, Reforged's 32768 too: every array has as many elements (one declared with more its own), and the constant is it. In the game's JASS (more only in a modified game) an array sized past it but one is split, and a struct without a size that has array members has as many instances as their elements fit in one (`8191 / size - 1`, JassHelper's) |
| `[build]` | `compatible` | `1`/`0` | the map runs in any 1.26a: what its `assets.bni` makes is put in it; `0` without: wc3-run makes it |
| `[build]` | `vm` | `1`/`0` (1 by default) | how wc3-run runs the build's JASS: its own VM (jass-vm) or the game's; into the map's `war3map.bni` (all players the same, or they desync). wc3-run's features (`WC3RunVersion`, the replacements) are never a map's: ours to test, `WC3RUN_FEATURES` |
| `[build]` | `press_key` | `1`/`0` (1 by default) | after loading, the game waits for a key or a click (single player); `0`: wc3-run starts it at once; into `war3map.bni`. The original game always waits |
| `[jass]` `[vjass]` `[zinc]` `[cjass]` `[lua]` `[as]` | `enable`, `strict`, `file`, cJass's features | [Languages](languages.md) | a file's header sets the same keys |
| `[jass]` | `string_limit`, `concat_limit` | bytes, 0 none | `long-string`: 1023 a literal, 4092 a concatenation (vanilla; UjAPI and Reforged keep more) |
| `[as]` | `natives` | JASS files | what AngelScript's `Jass::` registers (default `Scripts\common.j`, `common.ai`, and wc3-run's own natives without UjAPI) |
| `[lint]` | a rule or group id | `off`, `info`, `warning`, `error` | [Lint](lint.md); set twice: the last |
| `[fix]` | a fix's name | `1`, `0` (all `1` by default) | [Fixes](lint.md#fixes): what the Fix button makes |
| `[external]` | a tool's name | program and first arguments, BNI strings (`"wine","tools/ObjectMerger.exe"`; with a `/`: project-relative) | what `//! external NAME` runs ([External tools](#external-tools)) |
| `[icons]` | `source`, `set`, `quality` | a folder (`icons`), a frame set (`classic`), 1–100 (90) | icons made from pictures ([Pictures](pictures.md)); the folder is never built into the map |
| `[publish]` | `version`, `post` | a semantic version, a post's id | what Publish to WarRaft published last; written by the command, the next version must be higher |
| `[test]` | `name` | unique | a way to run the game ([Test Map](#test-map)); one unnamed is the default |
| `[test]` | `build` | a build's name, `default` (without it) | what Test Map builds; `default`: the build with no name |
| `[test]` | `game` | a path | Test Map's game folder; without it the last `[project] game` that has the game |
| `[test]` | `window` | `1`/`0` | `-window` (Reforged `-windowmode windowed`); default: a window, but full screen on Windows for Reforged and a version other than 1.26a |
| `[test]` | `window_size` | `800,600` (from `320,240`) | the window's size in points (wc3-run's `-windowsize`); default 4:3, three quarters of the screen's height. With `window=0`: the window Alt+Enter goes to |
| `[test]` | `window_pos` | `10,20` | its top left corner from the main screen's, in points (wc3-run's `-windowpos`); default: the system's choice (always, on Wayland) |
| `[test]` | `ujapi` | `1`/`0` (0 by default) | 1.26a with [UjAPI](#ujapi) |
| `[test]` | `command` | program and arguments; `{exe}`, `{game}`, `{map}` filled | runs the game instead (default: 1.26a by wc3-run) |
| `[test]` | `map` | a map in the game's folder (`Maps\Melee\(2)HillsOfGlory.w3m`) | run instead of a build |
| `[test]` | `player1`…`player24` | `user`/`computer`/`observer`; `human`/`orc`/`nightelf`/`undead`/`random`; `easy`/`normal`/`hard`; `team:N`, `color:N`, `handicap:N` (50–100), `script:"AI\my.ai"` | slots (a `.wgc`) |
| `[test]` | `speed`; `fog`, `victory` | `0` paused, `1` 100%, `4` 400%; `1`/`0` | a `.wgc` |

**Masks** (`glob.rs`): `*` part of a name, `?` a character, `**` any
folders (none too); project-relative unless absolute; any case; `/` or
`\`; one matching a folder or a map covers what's in it (`**/old` =
`**/old/**`; `**/war3map.lua` inside every map). `./src`, `a/../src` mean
`src`.

**Checks of `wc3.bni`** (BNI's own errors and lint, plus, at the exact
name or value):

- unknown section or key (warning); a language's key with no value or
  several (error); `[jass] strict=1` with no `file=` (error);
- a `sources` path missing, a mask matching nothing, an empty mask
  (warning; an `exclude` matching nothing isn't);
- `game` or `root` empty or several on a line (error), missing or not a
  folder / listed twice (warning); a second `[map]` (warning: roots
  added);
- a `[build]` with two names, a taken name, a second unnamed (error); an
  `out` inside a root or `sources` (error, the build won't run);
- a flag not `1`/`0` (error); an unknown lint rule or group (warning), a
  level it doesn't know (error); an unknown fix (warning), a fix not
  `1`/`0` (error).

**Paths in the editor** (`paths.rs`): every folder of a `game=`,
`sources=`, `exclude=`, `root=` value links (reveal in Explorer, else
the system's file manager); typing completes from the disk (folders for
`game`, files too for the rest; a mask up to its first wildcard).

## External tools

A build runs each `//! external NAME args` and `//! externalblock
[extension=x] NAME args` … `//! i line` … `//! endexternalblock` on the
map it wrote, in order, as JassHelper: `[external] NAME=`'s program and
arguments, then the map's path, the lookup paths (`;`-separated, `/` for
`\`: project folder, roots, game folders) and the directive's arguments;
a block's `//! i` lines are the tool's input, or the file `$FILENAME$`
names (with `extension=`); run in the project's folder. A non-zero exit
fails the build with its output at the directive's line; other output is
a note. Code alone (no `[map]`) makes no map: an error.

## Settings pages

- **All Settings** (`wc3.allSettings`, over `wc3.bni`): `wc3.bni` with
  every setting, read only, beside it (`manifest_keys::full`): each
  section's keys in order (languages', every `[lint]` rule,
  `[external]`), set ones as written, the rest at defaults (a non-value
  default such as `locale` and per-value keys commented out); which are
  defaults is said by inlay hints. Follows the text as typed.
- **Project Settings** (`wc3.projectSettings`, the gear): `[project]`,
  `[map]`, `[code]`, each `[build]`, each `[test]`, `[icons]` on one page, each
  with what it does and its default, edited there (folder dialogs, lists,
  builds and tests added/removed), Test Map's state by each test over it (game folder, version,
  runner, ready or what's wrong, Choose Folder…, Test Map). Another way to
  edit the text: each change goes into `wc3.bni` as made (comments and
  order kept: `manifest-edit.js`); the page follows the text. A section of
  `wc3.local.bni` is marked so and changed there. Languages, `[lint]`,
  `[external]` stay in the text.
- Help and `wc3.bni` hovers come from `manifest_keys.rs`; `wc3 settings
  [--project <path>] [-]` gives it with `test_map::status` as JSON (`-`:
  the settings in force on stdin).

## Making a project

- **New Project…** (a folder; the command, the WC3 Maps view): `wc3.bni`
  explaining each section, `root/` its root.
- **New Project from Map…** (`.w3x`/`.w3m`): the project in the map's
  folder; the map kept in `.backup/` as `YYYY-MM-DD_HH:MM:SS_<name>`
  (local time; `HH-MM-SS` on Windows); the project's copy `map.w3x`
  (`.w3m`) the lowest root, `root/` over it. Or, asked first, the map
  kept as it is: its own name (the built map's in `build/` too), the one
  root, the code in `src/` (MCP `project_new` `keep`). A map in `.backup/`
  or in a project makes none. A backup the same as one there already isn't
  made twice. A map in its author's AngelScript (`wc3 angelscript <map>`)
  gets `script=as` and `[test] ujapi=1`.
- Both write the game's folder into `wc3.local.bni` (this person's; in the
  project's own folder: into `wc3.bni`), and the `.gitignore` lines it
  lacks (`.DS_Store`, `build/`, `.wc3/`, `wc3.local.bni`; from a map
  `.backup/`, and `map.w3x` when over 90 MB).
- Both ask for the game's folder: one remembered, one another project
  names, another (checked: `War3.mpq`, `War3x.mpq`, `War3Patch.mpq` or
  `.build.info`), or later.
- MCP `project_new` does the same.

## A map's page

A `.w3x`/`.w3m` opened: a section per action (World Editor, Files, Names
of the files, Map as a folder) and a notice of what it lacks with its
fix: no project (Create Project), no or wrong game folder (Choose the
Game's Folder… → `[project] game=`; Open wc3.bni), not a root (Add It as
a Root), wrong roots (Open wc3.bni). An action clicked while something's
lacking shows the notice again; a notice's button checks first.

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

## Maps as folders

- **`wc3map:`** (`mapfs.rs`) shows a map as a folder (read, write, rename,
  delete, make folder; an empty folder lasts until the server stops: MPQ
  has none). Writing one file doesn't make others look changed.
- **Map writes are safe:** a write goes to a copy beside the map, which
  replaces it only when it reads back right (old files' bytes in place,
  new ones equal, none missing). Maps whose tables come before their files
  (some protectors) and the game's `.mpq`s are read-only.

## Test Map

As World Editor's: the build (`[test] build`, else the default) copied
into the game's folder as `Maps\Test\WorldEditTestMap.w3x` and the game
run with it (`War3.exe -loadfile …` in its folder, not waited for); a
script with errors isn't run.

- **Several `[test]`s**, each a `name=`: another build, window, game, players.
  As with builds, the one without a name runs when none is named (`Project::
  test_named`); with several and no such, VS Code asks which. By name: the
  lens over each `[test]`, Test Map As… (`wc3.testMapAs`), `wc3 test <name>`,
  MCP's `name`, a launch configuration's `test`.
- **The window's size and place** are wc3-run's: with Reforged, another
  version or `command=` they aren't used, and it's said
  (`test_map::not_taken`). (Reforged's own arguments for them: not known.)

- **Started by** the button in the title of every file of a project
  (`wc3.inProject`: a `wc3.bni` above the active file), the World Editor's
  Test map (saves first), `wc3 test [name] [--build <name>] [--project <path>]`, MCP's
  `test_map`.
- **From the editor** the game runs in a terminal of its own ("Warcraft
  III", `extension/debug.js`): wc3-run's log there, closing it ends the
  game; a task, so the terminal stays when the game fails (said, with Copy Log)
  till the next start, and closes when it ends well. The editor asks `wc3 test --no-start` (built and copied, what
  starts the game printed as JSON: `test_map::prepare`).
- **From `wc3 test` or MCP** (`test_map::start`) wc3-run's log goes to
  `wc3-test-map.log` in the system's temporary folder, and the game is
  watched for 3 s: one that ends failing by then (an AppImage that can't
  mount, no Game.dll) is an error with its last 20 lines.
- **No folder:** the extension asks (Choose Folder…), checks it the same
  way (`wc3 settings`) and writes it only when it's the game: `[project]
  game=` when none, else `[test] game=`.

### Which game

- **1.26a** (`Game.dll` 1.26.0.6401 by its `VS_FIXEDFILEINFO`) by wc3-run
  on every system (`wc3 run War3.exe -loadfile <map> -window`; the folder
  needs no War3.exe: Game.dll and Storm.dll beside the archives): a map
  tested the same everywhere, by our VM, with its debugger.
- **Another version:** on Windows it runs itself (`War3.exe -loadfile`),
  elsewhere it's said, not run ("Game.dll 1.27.0.52240; Test Map runs
  Warcraft III 1.26a"). The original on Windows to compare:
  `command="{exe}","-loadfile","{map}"`.
- **Reforged** (`_retail_/x86_64/`) runs itself on macOS and Windows
  (`Warcraft III.app` / `.exe` with `-launch -loadfile <map>`), the map in
  the user's maps (`~/Library/Application Support/Blizzard/Warcraft
  III/Maps/Test`, `Documents\Warcraft III\Maps\Test`;
  `test_map::reforged_in`, `map_path`); it asks for a Battle.net login
  first.
- **No Wine** (2026-12-01: no installers' windows; `command=` runs
  anything else).

### wc3-run in `wc3`

`wc3 run <folder> [arguments]` (decided 2026-12-21): nothing else to
install or find. `test_map::launch` starts the program it is in
(`own_run`, said by `wc3`'s `main`), or a developer's build in `WC3_RUN`.
The player's settings (graphics, the game's own options) are the
launcher's (`wc3_run::user`); the launcher has the same library in it,
for who plays with no VS Code.

- macOS: the program is linked as wc3-run is (`cli/build.rs`). The arm64
  half has no game (the guest needs the low 4 GB): its `wc3 run` starts
  the x86-64 half under Rosetta 2.
- Linux: built for glibc (2.26; VS Code asks for 2.28), not static musl:
  the game loads Vulkan, Wayland and X11 as it starts. It needs glibc
  alone, so the language backend starts in a container or over SSH too:
  ALSA's functions find libasound.so.2 at their first call
  (`server/linux/asound.c`), and `package-linux.sh` checks what's needed.

### UjAPI

`[test] ujapi=1`: 1.26a with UjAPI's original DLL (wc3-run's `-mod`; its
README: "A mod's DLLs"): its natives (its `common.j` over the game's, in
the editor too), the game's own VM; with a build of `script=as` or a
`war3map.as` of the project's its AngelScript module too, which runs the
map's `war3map.as`. A map whose script is AngelScript runs without it too,
by wc3-run (its natives in place of UjAPI's).

The files are `extension/ujapi/` (`UjAPI.dll`, `UjAPI.mpq`,
`Modules/AngelScript.dll`), put in the package by `publish.sh` from
`../UjAPI`, never in git; `wc3 install` copies the three beside its own
copy (`~/.wc3/ujapi/`); `WC3_UJAPI` a developer's folder; none of them: a
warning at `ujapi=1`.

### A game configuration

A `.wgc` (`wgc.rs` has the format): with any of `player<N>`, `speed`,
`fog`, `victory`, Test Map writes `Maps\Test\WorldEditTestGame.wgc`
beside the map and loads it instead: the slots without a lobby (no slots:
Player 1 a user of a random race).

### Debug the Map

F5 on a JASS/Zinc file, or a launch configuration of type `wc3`,
`project` its folder: Test Map with `WC3RUN_DEBUG=<port>`, the
extension's debug adapter (Debug Adapter Protocol, inline) listening
there. Breakpoints in `.j`/`.zn` files, continue, step over/in/out,
pause, each frame's variables; they're our VM's
([wc3-run](../../wc3-run/docs/jass-vm.md#the-debugger)): a map built
`script=jvm` has its sources' files and lines, one built otherwise has
`war3map.j`'s.

### Edit UI

`wc3.editUi`, the button beside Test Map (`extension/ui-editor.js`,
`webview/ui-editor.js`): Test Map with wc3-run's layers view
(`WC3RUN_LAYERS`) and the editor's port (`WC3RUN_INSPECT`), and a tab of
the game's frames:

- a tree (a search, the shown ones only);
- the selected frame's points, size, visibility, text and textures (a
  backdrop's background and edge, a texture region's file, a sprite's
  model), changed in the game as they're edited (the game's own
  functions), and its art; a frame's changes undone;
- the code of the changes (JASS `BlzFrame*`, FDF; a frame with no name by
  `BlzGetOriginFrame` when it's one: the command buttons, the items, else
  by `BlzFrameGetChild` of what it's in);
- a frame clicked in the layers view is selected in the tab, one selected
  in the tab lit there; the selected one dragged there is moved, or
  resized by its corners' or sides' handles (its points and size, a
  change of the tab's).

The MCP server's `ui_*` tools ask the same session through the
extension's bridge (`bridge.js`: `ui.start`, `ui.frames`, `ui.set`,
`ui.undo`, `ui.shot`, `ui.click`, `ui.select`, `ui.code`; `ui.start`
answers once the map's own interface is there).

Checked by e2e `edit-ui` by itself (no variables to give): the game runs
out of sight, its map built with `press_key=0` (else it waits for a key
after loading, its frames the loading screen's), the mouse in the layers
view asked for by frame (`UiEditor.gesture`).

## The project model

`workspace.rs` keeps every file of every project in memory and analyzes
them all (the Problems panel shows the whole project), in parallel: 25 MB
of JASS (60 `Blizzard.j`s) loads in ~0.2 s.

- **Projects:** every `wc3.bni` under the workspace folders, and the
  project of any file opened from elsewhere.
- **Files:** `sources` less `exclude`, everything in the roots,
  `wc3.bni`, the strict program's files (`[jass] file=`); known extensions
  only (`.j .pld .ai .zn .lua .as .angelscript .bni .slk .wts .trg`) and
  the `.txt` files that are BNI (a map's `war3map*.txt`, the game's by
  name, in any case: `BNI_FILES` in `document.rs`, the same as the
  extension's `bni-names.js`, which sets a `.txt` opened as plain text to
  BNI, as `package.json`'s names match exactly and it names only
  `wc3.bni`; not `HelpStrings.txt`, captions, licenses, `config.txt`).
  Hidden folders skipped; a nested project owns its files.
- **Game files** at the path found: on disk or inside an archive
  (`War3Patch.mpq/Scripts/Blizzard.j`, read-only).
- **Maps** that are roots, in a root folder, or matched by `sources` are
  read like folders (`Main.w3x/war3map.j`): files its `(listfile)` names
  with a known extension, the map script under the names the game looks
  for (`Scripts\war3map.j`, `war3map.j`, `war3map.lua`; `war3map.j` beside
  `Scripts\war3map.j` is never run, not loaded), and the game's own files
  it carries, found by the game's full list (`war3.listfile.txt`). A map
  saved again is re-read; one that can't be read adds nothing.
- **Nameless files** (protected maps) are shown in `_unknown` as
  `File00000123.mdx` (block number, kind guessed from data; an encrypted
  one by the key found from its data), read-only.
- **An archive no project takes in** (a backup, another map opened) and
  the project see nothing of each other: no names shared, no problems of
  one said for the other, none of the project's files checked again
  (`Workspace::apart`).
- **Text:** an open file's is the editor's; others are read from disk as
  UTF-8 with invalid bytes replaced; closing goes back to disk text.

### Files changed

- **One way in:** the chains are in
  [What's there, and what starts what](whats-there.md). Nothing in the
  extension but `disk.js` makes a watcher: a listener joins a step
  (`disk.on`), a file outside the workspace is followed while shown
  (`disk.follow`), one about to be opened is looked at (`disk.there`).
  E2e: `files-one-way`, `lists-and-outside`, `custom-script-gone`.
- **The server watches** workspace folders, projects, sources and `game=`
  folders itself. A changed source (not open) or map is re-read; in a game
  folder only its archives and `Scripts/common.j`, `Blizzard.j`,
  `common.ai` matter.
- **A changed `wc3.bni`** reloads and re-analyzes everything, and so does
  a folder a project names (`sources=`, `root=`, or one above it) made or
  removed ("source path 'src' does not exist" goes when `src` is made;
  other folders, a build's, change nothing).

### Read once a version

A `Document` (made with `Document::new`, its text changed only through
`apply`) finds each reading of its text when first asked and keeps it
until the text changes: its lines (`lines`), BNI as its file is read
(`bni`: triggers' and AI files' calls with their own syntax, a game's
`.txt` as the game), a trigger's (`trigger`), a map's triggers
(`triggers`), SYLK (`slk`), txt2 (`txt2`). The analysis and every query
of the version read the same: hover, references, completion, the trigger
editor's views (the project's `.trg` files each read once, not a query),
text forms' hints, hover and colors.

- A file's blocks come with its analysis (`blocks::Blocks`).
- A trigger's problems checked against the editor's data
  (`trigger_checked`) are kept by the data's reading
  (`Names::triggers_id`, a number per load: a reloaded project's are
  checked again).
- What the trigger files a file sees declare (their globals, their
  triggers' names) is the workspace's `project_triggers`, kept by the
  files' ids and `Document::revision`s, without the file itself: its own
  edits keep it.
- Read again per query only what isn't the document's text: an edit's new
  text, a `.wtg`'s slices (a document each, per query).

## Left

- The game data set: what Blizzard's World Editor shows of it, and a
  Reforged map in the game, aren't checked.
