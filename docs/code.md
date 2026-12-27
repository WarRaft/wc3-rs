# Code: the index, formatting, refactoring

What the editor and MCP answer about a project's code and how they change
it: `server/src/index.rs`, `rename.rs`, `format.rs`, `refactor.rs`,
`split.rs` (each file's header says its rules), over the language crates.
Lint and Fix: [lint](lint.md). The MCP tools' parameters:
[wc3-mcp](../../wc3-mcp/README.md#reference-code).

## Symbol index

Every file carries its **symbols** (each name declared or referenced, its
kind and scope: `parser_rs::Occurrence`), recorded by the language crate
in the pass that makes the highlighting (so they agree; half-typed code
is indexed). JASS, Zinc (in `//! zinc` too), Lua, AngelScript, and FDF
(frames and keys in `Scope::Data`, matched by name across frame files,
apart from code's names). BNI has none.

### How names resolve

- **By exact name within the name's scope:** parameters and
  locals their function (Lua: every `local` its own binding, so `local x =
  x + 1` is two); Zinc library members private by default, `public`
  project-wide; struct, class and table members one namespace matched by
  name across the project (no type inference), except vJASS's, matched by
  the type a use is on (a local's, parameter's, global's, field's, `this`)
  and by name after a call; AngelScript's implicit `this`; AngelScript
  namespaces looked up as AngelScript does (from the use's namespace
  outwards, `using namespace` too; `::X::C` exact; `Color::Red` and `Red` the
  same) among the files its `#include`s link ([languages](languages.md)); everything
  else project-wide across languages (so F12 on `CreateTimer` from JASS,
  Zinc or Lua reaches `common.j`'s `native`).
- **vJASS:** a `public` name is one symbol however spelled (`Lib_name`
  outside); a rename changes its own part; a module's methods see the
  members of the structs implementing it (`jass_rs::Around`).
- **A map's `war3map.j` is a program apart:** a rename in it changes it
  alone (a hotfix, lost on the next build); one in the project's code
  never reaches it.
- **Nothing cached beyond the symbols:** a query scans what it needs
  (~1 ms); all queries answer after every earlier change is analyzed.

### Rename

F2 and MCP `jass_rename` are one (`rename.rs`): it replaces exactly what
references find, or is refused with the reason.

- **Refused:** declared nowhere (`print`, a native without its
  `common.j`); a member of several structs that aren't one another's, when
  the use's struct isn't told; a new name that isn't a plain name in
  **every** language it's used in (each lexer decides; JASS checked as
  vJASS; JASS and Zinc start with a letter, JASS doesn't end with `_`);
  already declared in the scope; used inside a read-only map; a frame of
  the game's; a trigger's `InitTrig_<name>` (the trigger is renamed
  instead).
- **Natives and the game's scripts are never touched, and never stop a
  rename** (user, 2026-12-11): the project's own function of a native's
  name is renamed with its uses; a native or a game's function with no
  declaration in the project has its uses redirected (a hook, `CreateUnit`
  → `CreateUnitHook`, which may be declared already; its own body's uses
  stay).
- When places are inside maps the editor asks: **Rename**, **Rename
  Outside Maps**, **Cancel**. An AngelScript class renames with its
  constructors and destructor.
- **Many at once** (MCP `renames`): one reading, all or none; chains and
  swaps (`a → b`, `b → a`) work. `warnings` say a computed `ExecuteFunc` a
  name fits, and strings left as they are.

### What the editor shows

| feature | answer |
|---|---|
| definition (F12) | the declarations, any file |
| references (Shift+F12) | every occurrence, declarations included unless asked otherwise |
| hover | declaration lines with file, line, namespace; or "not declared in the project"; a doc comment's text, the site's for the game's names ([declarations](warraft-and-models.md#the-games-declarations)) |
| outline, sticky scroll, breadcrumbs | declarations except parameters and locals, each its whole block where it has one, nested by blocks: inside a long function its line stays at the top |
| occurrences highlight | the symbol under the cursor by meaning (the server's references in this file: not the same word in another function, a comment or a string); its declaration and what sets it (`set x =`, `x +=`) as written, the rest as read |
| natives in a theme | a native named in code (JASS, Zinc, Lua, AngelScript), declared in any file the server reads (the game's `common.j`, UjAPI's, the project's own), is `function.defaultLibrary`: a theme's `semanticTokenColors` (`"function.defaultLibrary"`, `"function.defaultLibrary:jass"`) colors it apart from the code's functions; Blizzard.j's functions are code like the map's |
| signature help | [below](#signature-help) |
| completion | in a string, frames and keys (an object's id where a doc comment says one goes); elsewhere, not in a comment, names: what the file sees (the project's, the game's scripts it's run with), a `private` one only inside its library or scope, the locals and parameters of the function the cursor's in, the keywords; each its declaration's line beside it, its hover (doc comment, the site's link) once chosen |
| folding, closing blocks | [below](#blocks) |
| quick fixes (light bulb) | a diagnostic's fix, and the fixes changing the lines at the cursor or selected (`QueryKind::Actions`, `fix::actions`, proved to keep the program). JASS: Fix's (one a fix; the project's `[fix]` and lint rules as for Fix), then "Fix the whole file" (`wc3.fix`); Zinc, Lua, AngelScript: `parser_rs::quickfix`'s, an empty `else`, an unused local, Zinc's useless `private`/`public` |
| workspace symbols (Ctrl+T) | declarations, name containing the text (any case) |
| rename (F2) | every occurrence in every project file, or why not |

### Signature help

JASS, Zinc, Lua, AngelScript, in a call being typed: `(` and `,` open it;
so does the cursor put in a call (`extension/parameter-hints.js`, once till
it leaves the call). It shows (`index::signature_help`) the function's,
method's or native's declaration, the argument at the cursor marked, its doc
and each parameter's (its own doc comment, else the site's base), the site's
link. The declaration (`index::parameters`) is JASS's `takes … returns`, else
the parentheses after the name; one over lines is joined up to its `)`, its
comments left out (`index::declaration_text`).

### Blocks

`server/src/blocks.rs` over each crate's `blocks`, one model
(`parser_rs::blocks`; JASS's is the formatter's too). Each declaration's
block is worked out once per analysis (`blocks::Blocks` in the file's entry):
the outline, completion's function, a rename's hook and closing read it.

- **Folding** (`blocks::folds`; worked out of the text when it changed
  since): JASS's `function`, `if` to `elseif` / `else` / `endif`, `loop`,
  `globals`, `struct`, `library`, `scope`, `//! textmacro`, `zinc`,
  `novjass`, `inject`; `{}` in cJass, Zinc, AngelScript; Lua's `function`
  `if` `do` `repeat`; `/* */` over lines. The closer's line stays shown
  (`function F ⋯` then `endfunction`).
- **Closing:** Enter after a block's opener left open closes it (server
  query `close`: `blocks::close_after`, `Blocks::closing`, only the line
  itself lexed): JASS's `loop` → `endloop`, `if x` → `if x then` … `endif`,
  `function`, `globals`, `struct`, `method`, `library`, `//! textmacro` …;
  Lua's `function f()` → `end`, `while x` → `while x do` … `end`, `repeat` →
  `until`; a `{` left open → `}`. The closer at the opener line's indent, the
  new line a unit in, the cursor on it; an `elseif` gets its `then`. Not on
  undo/redo, nor when Enter split a line.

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

## Refactoring

Each refactoring is made once, in `server/src/refactor.rs`; the editor's
Refactor menu (`refactor.*` code actions, `registerRefactors`) and an MCP tool
are over it (the user, 2026-12-22: in the editor and MCP alike). One that
can't be made is greyed in the menu, or refused by the tool, with why.

| refactoring | action, MCP | what it does | refused | e2e |
|---|---|---|---|---|
| Move to File | `refactor.move.file`, `code_move` | a declaration of a file's top (function, global, struct, interface, module, library or scope, native, type) into a file of the code picked, or one made | inside a library; outside `[code] sources=`; a comment lost | `move-to-file` |
| Extract to Function | `refactor.extract.function`, `code_extract` (`jass_rs::extract`) | whole statements of one block selected made a function above theirs: what they read its parameters, a value set and read after (or on a loop's next round) returned, a local only they use moved in; a name asked, `<function>Part` offered | a return, an `exitwhen` of a loop around, a local array, two values back | `extract-function` |
| Extract to Local | `refactor.extract.local`, `code_extract_local` (`extract_local`) | an expression made a local of its type, set right above its statement | it would be made at another time: an `and`/`or`'s right, after a call of its statement, an `elseif`, `debug` | `extract-local-inline` |
| Inline | `refactor.inline`, `code_inline` (`jass_rs::inline_at`) | a local's reads made its value; a call made the function's value (`return e` alone) or its lines; at a function's name every call in the project, and the function taken away; parentheses by the operators' order (`and` looser than `or`) | meaning would change | `extract-local-inline` |

Beside them: rename (above), `wc3 split` ([build](build.md)), merging
`main` and `config` ([lint](lint.md#main-and-config-beside-the-builds)), Fix
([lint](lint.md#fixes)), and MCP's `code_cut` (a library out, what names it
reported) and `code_natives` (declarations of what's called and declared
nowhere, types from the calls).

- **The MCP server keeps the project's model between calls** (files read
  again by time and size): a model made anew for each call grew its memory.
- **`.mcp.json`** for a project's AI agents is written by `project_new`, New
  Project and "Write .mcp.json for AI Agents". It names `~/.wc3/bin/wc3`, a
  path that outlives the extension's updates: `wc3 install`, run as the
  extension starts, copies its `bin/wc3-<system>` there (e2e `mcp-json`).

### Checking a step

A map taken apart by an agent once lost calls (`createFrame()` dropped from
two bodies, so 24 buttons were never made) with every tool content. What
tells it, after each step:

- **`project_build(compare: …)`**: the semantic diff of two builds in one call.
- **`jass_state … with`** ([jass-state](../../jass-state/README.md), which
  says how two states are compared): `config`, `main` and some seconds run
  with no game, the objects, calls and globals left compared. It pairs
  renamed names, objects made alike and struct instances, and leaves the
  build's machinery out, so a dropped call reads as objects and world calls in
  one only. Give it `players: [0, 1]` and `chat` (a map's `-start`), else what
  waits for players never runs; `spells` for casts.
  A right step isn't always an empty diff: arrays laid out otherwise (dynamic
  arrays as field arrays) and wrappers `ExecuteFunc`ed differ.
- **Against the game itself**: wc3-run's `WC3RUN_STATE=<file>`
  (`tests/state.sh`) writes what the script did in the game; `jass_state`
  takes it as `recorded` / `with_recorded`.
- **`jass_tree`** reads a map's `war3map.j` strict (`this` a name) and, with
  `anonymize=all`, takes `ExecuteFunc("F")` literals out. It says "changed"
  alike for a call dropped from a body and a body only reshaped
  (`deallocate`): read those.

### What a build does that a refactoring meets

- **"As written" across files** is the order of `[code] sources=`'s masks,
  each mask's files by path: `sources=src/first.j,src` puts one file first.
  `onInit`'s order is JassHelper's
  ([wc3-build](../../wc3-build/README.md)): modules' first, structs in
  libraries by `requires`, the rest as written, all before the libraries'
  initializers.
- **A struct with an array member** has `8191 / size - 1` instances in the
  game's JASS (`[build] array_size=` for a modified game's bigger arrays).
- **A method named by a string** (`ExecuteFunc("s__S_m")`) is known to the
  lint by the name the build gives; `F.name` and `S.m.name` are the strings.
- **Globals a build makes** of the map's files (`gg_rct_*`), declared in the
  code too, are said by `code_check`.
- **A native the game hasn't:** the game compiles no script declaring one and
  stays in its menu, saying nothing (the same map with functions in their
  place loads). A build notes them (`Built.foreign`); Test Map and Edit UI
  refuse, naming them, but not with `[test] command=` or `ujapi=1`.

## Left

Refactorings to come and lifting JassHelper's output are in the
[README's plan](../README.md#plan).

- `jass_state`: what its host doesn't model yet (a player leaving, attacks,
  orders, items picked: [jass-state](../../jass-state/README.md)).
- `array-bounds`: an index of a loop's variable and another
  (`TempTrans[pid * 7 + i]`).
- `ExecuteFunc` of a concatenation with a variable (`talentId + "_start"`):
  its function isn't told.
- vJASS: a child struct can't give an inherited field a default of its own
  (a map writes an `allocateWithDefaults` instead).
