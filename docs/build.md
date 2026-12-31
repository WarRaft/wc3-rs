# Building a map

A build makes the map's script and the map out of everything a project
has: `wc3 build [name] [--project <path>]`, **WC3: Build Map…**, MCP
`project_build`. Code: `server/src/build.rs` (the build, `strict_check`),
`split.rs`, the crate `wc3-build` (the IR and every step: its
[README](../../wc3-build/README.md) has the modules and tests).

## One model, several outputs

```
 this toolchain's JASS ─┐
 vJASS ─────────────────┤                          ┌─▶ JASS, as the game reads it
 Zinc ──────────────────┼─▶ the IR ─▶ checks ─▶ ───┼─▶ AngelScript (UjAPI)
 triggers (.wtg, .trg) ─┤                          ├─▶ Lua
 custom script (.wct) ──┤                          └─▶ our VM's program (jvm)
 the map's data ────────┘
```

- **The IR keeps what's object-oriented** (libraries, structs, methods,
  interfaces): only the JASS output lowers structs to arrays and an
  allocator; AngelScript gets classes.
- **vJASS and Zinc** go into the same IR: all of JassHelper's manual, its
  preprocessor too.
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
  built. The map's part is World Editor's call for call, but in 4 of
  Blizzard's 108 melee maps, whose scripts have what their files don't
  say. Tests: `a_real_project_built` (`WC3_PROJECT`: no problem the map's
  own `war3map.j` hasn't, every file the same), `wc3 check-we`.

## Outputs

**`[build] script=j|lua|as|jvm`** (`j` without it): what's in the map's
root, `war3map.<it>`, alone; every source goes through the IR to the one
asked; nothing written twice.

### JASS (`j`)

As the game reads it: functions sorted topologically by calls; cycles go
through `TriggerEvaluate` with arguments and result in per-function
globals (JASS runs one thing at a time: no race). `main` and `config`,
declared any number of times, merged; map-initialization triggers run
after every `main` (as WE's `RunInitializationTriggers`). `set`, `call`,
`local`, `takes nothing returns nothing` written; locals at the top,
globals in `globals`. An array bigger than the game's is split into
several.

**Every build reads its `war3map.j` back as strict JASS** (game files
only) and says what doesn't read as its own errors (`strict_check`).

### Our VM's program (`jvm`)

wc3-run's VM's program alone, no `war3map.j`: the program carries the
declarations of the JASS made of the same code (`Program::script`), which
wc3-run gives the game as the map's `war3map.j`. The map runs on wc3-run
only; `vm=0` with it is an error. More in [Our VM](our-vm.md).

### AngelScript (`as`)

Run by wc3-run itself, or by UjAPI (`[test] ujapi=1`); the form is UjAPI's
(decided with its author, 2026-11-24). `Jass::` has wc3-run's own natives
(Reforged's among them) when UjAPI isn't the project's (`jvm::beside`):

- Natives in `Jass::` (`Jass::CreateUnit`); each `handle` type a global
  type, a `uint`, empty `nil`; `'hfoo'` as in JASS; `integer`, `real`,
  `boolean`, `string` → `int`, `float`, `bool`, `string`; no `code`:
  UjAPI's funcdefs `void CallbackFunc()`, `bool BoolexprFunc()`, `function
  F` → `@F`.
- UjAPI ships no `Blizzard.j`: the used part is tree-shaken and written in
  AngelScript.
- The script (`war3map.as`, entries `void main()`, `void config()`) runs
  after natives are set up, so a global's initial value may call them.
- Arrays: a `WC3::<T>_array` class per element type the build writes,
  indexed as JASS (any index reads, unset = empty value, grows).
- **A struct is a class, its value a handle** (`S@`, 2026-11-25); where
  vJASS uses it as an integer (`SaveInteger(ht, k, 0, this)`,
  `S(LoadInteger(...))`) its number goes through its family's table, `0`
  is `null` (`thistype(0).next` an error).
- `ExecuteFunc(name)` is a direct call when the name is known before the
  game runs (literals, `+`, constants of them); else left and an error,
  the map written anyway (`wc3 build` exits 2).

### Lua (`lua`)

Natives and `Blizzard.j` as the game's Lua gives them (not written again:
`bj_` globals are the game's). Integer division goes toward zero, `+` of
strings is `..` with null empty, `and`/`or` are parenthesized, arrays are
tables, `return` is `do return … end`. A Lua map gets `war3map.lua` and
the Lua flag of `war3map.w3i` (1.31's layout; an older one is told so).

### Code alone

No `[map] root`: only `build/war3map.<ext>`; `main` and `config` are the
code's.

## The map's script

- **What it's made of:** the map's part from the files the lookup finds;
  the triggers; the `war3map.wct`; the project's code in the dialect its
  settings give, as the editor reads it (a language off still builds).
- **Triggers** are the project's `.trg` files when any (by path order; map
  globals in `InitGlobals`, a file's private ones by the file), else the
  roots' `war3map.wtg`. Built from `.trg`, the map gets `war3map.wtg` and
  `war3map.wct` made of them.
- **Custom script:** the `war3map.wct`'s header, and a custom-text
  trigger's code: a `.trg`'s `X.j` beside it, else found by name in
  `war3map.wtg`.
- **One place for code, `[code] sources=`,** whatever its language (decided
  2026-12-25). JASS, vJASS, Zinc and triggers are made into the script;
  its author's AngelScript is put in as it is (below).
- **A map with no triggers and no project code keeps its own script**
  (a protected one's `Scripts\war3map.j` only: made from files alone it
  would lose its code), AngelScript as `war3map.j`; with code, the made
  script replaces it, with a note.
- **An empty `war3map.wtg` is no triggers** when the own script has a
  function World Editor makes none of (`authored`).
- **A root's old script** (`Workspace::check_remade`,
  `build::makes_script`): the `war3map.j` a root has, when a build makes
  it anew (the project has code, or the map triggers), is read by nothing:
  its problems aren't said (the lens over it says it's generated), in the
  editor and MCP's `code_check` alike. Without such code it's the map's
  own, and they are.

### The author's AngelScript

- **Which files:** `war3map.as` (else `Scripts\war3map.as`; not one whose
  first line is wc3-build's) with every file it includes
  (`angelscript_files`). An `.as` file's name in the map is its path from
  the folder its mask starts at (`angelscript::Sources`, a layer of the
  lookup over the roots); one in a root (an extracted map) has its name
  there.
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
  `war3map.as`; the game (ours, UjAPI's) runs both `config`s and both `main`s, the
  JASS's first (seen in 1.26a by wc3-run, 2026-12-25). They share the game,
  not their names.
- **`lua`, `jvm`:** an error.
- **Never a map without its code:** an include not there, or `.as` files
  and no `war3map.as` to include them, are errors. `.as` files it doesn't
  include aren't in the map (a note).

## The map's files

- **They are the roots'** (last wins) less the project's own: patches,
  `.trg`, the code, `wc3.bni`, maps inside a root folder, and the script
  (made anew; a `Scripts\war3map.j` dropped: the game would take it
  first). Code in a root isn't copied, only built.
- **What a build makes itself** (`war3mapMap.blp`, `war3map.mmp`,
  `war3map.shd`) comes from `.generated`, made anew, never a root's copy
  unless `[build] keep=` names it. The shadows are the original game's: a
  map for `jvm`, or AngelScript without UjAPI, has none (`has_shadows`).
- **The archive is always a new one** (the base's table sizes and
  protection aren't the build's) behind an `HM3W` header (name, flags,
  players from `war3map.w3i`: the human ones, as World Editor counts them
  in every one of Blizzard's maps).
- **Nameless files:** the first root a map → its files no name is known
  for (a protected map's) carried as stored (`storm_rs::archive::carry`:
  each hash entry at its place in every copy of the old table the bigger
  new one holds, the places its probe passes kept taken; encrypted with a
  key of their place → re-encrypted for the new one; a note says how
  many).
- **Written beside `out` first:** a failed build leaves the last map.
- **Out:** a `[build]` says `out=` and options; `wc3 build` without a name
  builds the default, else the first; no `[build]`: `build/map.w3x`;
  never into a root or the code.

## What a build does to the script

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
  out.
- Always, for `script=j`: a local of a handle's type (by `extends`
  back to `handle` in the game's `common.j`) is set to null before each
  `return` and at its function's end, the game's VM's leak made up for
  in the build; the code (jass-vm) writes no nulls of its own. A returned
  local goes through a global `wc3__ret_<type>`.
- `uglify=1`: everything not the game's (natives, `common.j`,
  `Blizzard.j`, `common.ai`) renamed to the shortest free names (`a`, `b`,
  … `a1`); locals and parameters again per function. A name given as a
  literal is renamed with it (`ExecuteFunc("Name")`,
  `TriggerRegisterVariableEvent`'s variable); a non-literal keeps what it
  may name, the build says why. A script comes out at 64–76% of its size.

## In the editor

**WC3: Build Map…** (palette: the active file's project, else the
workspace's; Explorer menu of `wc3.bni`), ▶ over `wc3.bni`, a lens per
`[build]` (**Build debug**, **Build (default)**); no name and several
without a default: it asks. Open changed files are saved first (the build
reads the disk); `wc3 build` runs as its own process; its output goes to
**WC3 Build** (shown on failure; a built map offers to reveal it; exit 2
for errors in the script, the map written). Show JASS, Show Lua, Show
AngelScript of a trigger: live, from unsaved text
([Triggers](triggers.md)).

## Split into Files

**WC3: Split into Files…** (button over any `.j`, its Explorer menu; `wc3
split <file.j> [--to <folder>] [--dry] [--remove]`, MCP `jass_split`,
`server/src/split.rs`): a map's script (deprotected, `main`/`config`
merged, cleaned) taken apart into a project's code, into a folder of the
file's name beside it, the file then removed (the command line and MCP
keep it unless told). What it would write is asked first (a modal: how
many files of each kind).

A file per thing, not per function:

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

How it's divided:

- A function or global goes where everything using it is (calls, `function
  F` references, `ExecuteFunc("F")` strings): a helper only one trigger
  calls is the trigger's.
- Every declaration ends up in exactly one file, as written, with the
  comments right above it; a file's globals at its top with no `globals`
  block (a project's code is jass-vm's, which reads them anywhere). A build
  sorts functions by calls, so files need no order.
- Every line is in the parts, comments too, but `globals`/`endglobals` and
  JassHelper's marks: counted, and nothing is written if one is lost.
- Names alike but for case get `_2` (macOS, Windows).
