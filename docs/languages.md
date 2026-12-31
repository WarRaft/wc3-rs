# Languages

One rule for every language: a section of `wc3.bni` per language, its
keys set for the project there and for one file in its header. Code:
`parser_rs::settings` (sections, headers, tokens: `highlight`, `stray`,
`suppressions`), `Project::file_settings`, `jass_rs::Dialect::of`,
`analysis::suppress`, `parser_rs::expand` (macros and includes, every
token's source), wc3-build's `preprocess`, `cjass`, `cjass_syntax`,
`cjass_lib/`; the editor's `analysis::textmacro_expansion`.

## Which language a file is

- **A file's language is its extension:** `.j` JASS's family (`.ai`,
  `.pld` too), `.zn` Zinc, `.lua` Lua, `.as` AngelScript. vJASS has no
  extension of its own (it's written in `.j`). A `.j` file is read in the
  richest JASS enabled for it: strict when `[jass] strict=1`, else vJASS
  when `[vjass] enable=1` (the default: Reforged's WE has JassHelper),
  else jass-vm. Zinc is on by default (`.zn`, `//! zinc`). cJass's
  features apply over JASS, vJASS and Zinc alike.
- **Code the game runs as it is is strict JASS by its path** (a map's
  `war3map.j`, `.ai`, `.pld`, a build's output), whatever any setting or
  header says ([projects](projects.md)).
- **A language off isn't analyzed:** its files say only their header's
  problems, a block of it inside another (`//! zinc`) is an error; a
  build still builds it (a project moving off a language relies on the
  build). vJASS, Zinc and cJass need JASS: with `[jass] enable=0` they're
  off, and an `enable=1` of theirs is an error. `[jass] enable=0` turns
  off the project's sources, never the game's `common.j`/`Blizzard.j`.
- **A map's custom script with cJass on is one text** (the header and each
  enabled trigger's text in the trigger editor's order, as AdicHelper
  reads the script whole); problems said in the piece they're in.

## Sections of `wc3.bni`

| section | key | scope | default | meaning |
|---|---|---|---|---|
| any | `enable` | file, project | `1`; `[cjass]` `0` | the language is read |
| `[jass]` | `strict` | file, project | `0` | strict JASS, exactly the game's ([jass-rs](../../jass-rs/README.md#strict-jass-and-jass-vm)); off: jass-vm |
| `[jass]` | `file` | project | — | with `strict=1`, one a line: the files of the one program the game runs, glued in order (`jass_rs::strict::check`); `strict=1` without any is an error, as is vJASS, Zinc or cJass on with it |
| `[jass]` | `vm` | project | — | how wc3-run runs the map's JASS: left out or `1`, its own VM (`war3map.j` compiled as it loads, or the `war3map.jvm` of `[build] script=jvm`); `0` the game's VM (`vm=0` in `war3map.bni`). It doesn't change what's built |
| `[jass]` | `string_limit`, `concat_limit` | file, project | 1023, 4092 | `long-string` |
| `[as]` | `natives` | project | `Scripts\common.j`, `Scripts\common.ai` | JASS files (the map's roots, then the game) whose natives and globals are `Jass::` (UjAPI's: `AS\Native\common.j`, `AS\Native\UjAPI.j`) |
| `[cjass]` | a feature (below) | file, project | `enable`'s value | that feature on or off |
| `[lint]` | a rule or group | file, project | the rule's | [lint](lint.md) |

No compatibility (version 0): `[jass] dialect=` and `// @dialect` are unknown
keys like any other.

## A file's header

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

## Includes and macros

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

## AngelScript's checks

`war3map.as` (else `Scripts\war3map.as`; one script run, the order wc3-run
takes, and UjAPI's AngelScript.dll) is built by AngelScript's own compiler
([as-cpp](../../as-cpp), 2.40, the same on every system) as its files are edited,
unsaved text too: problems in each file (rule `as-compiler`). Code:
`server/src/angelscript.rs`, `as_worker.rs`.

- **as-rs's lint beside them at once**, told the map's types (natives',
  add-ons', its files') where AngelScript's parser asks; a file's types
  changed: the map's other files read again. **A compiler error on a line
  where as-rs says one is left out** (one problem, said once, ours); a compiler
  error alone is a case as-rs misses.
- **With `script=as`** the compiler is told what a build makes beside it
  (`Workspace::made_beside`, declarations alone).
- **A process per map** (`wc3 as-worker`), the natives kept registered while
  their files stay the same (~0.2 s for UjAPI's 3900); killed and restarted
  when a newer text comes; a crash said in `war3map.as`; results come as an
  event, the server not kept waiting.
- **Linked by its includes, not gathered** (`workspace::Modules`; held against
  UjAPI's parser): a script (`war3map.as`, or a file nothing includes) and all
  its `#include`s reach are one module, each file seeing every other whoever
  includes it; what no `#include` reaches isn't seen. Names, references, rename,
  completion and the types as-rs is told go by the module; a rename from a file
  of two modules changes both. An included file's names are global wherever the
  `#include` stands: one in a function is an error, in a namespace or a class
  a hint (rule `include-place`, `[lint]` switches it).
- **`using namespace N`** acts for the namespace it's written in, in the whole
  module, before its line too, in the nested ones, and through another's
  `using`; `N` is read from the global one; not through a qualifier (`P::h`,
  `::h`); in a function, its block alone (`as_rs::usings`,
  `Workspace::shown_namespaces`, `Occurrence::resolve_with`).
- **`common.j`'s natives** are `Jass::X` there, their types global.
- **An `#include`** is the map's file beside the one it's in (`..` a folder
  up), else from the map's root (`angelscript::include_places`; the map's files
  are the roots' and the sources', [build](build.md)): AngelScript.dll has the
  first alone, wc3-run's fix of it both. It's a link to the file, highlighted
  as a directive.
- What's registered is UjAPI's, held against its parser (as-cpp README, "Held
  against UjAPI").

## cJass

cJass (section numbers are its manual's, AdicHelper's `cJass Manual.html`,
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
| `blocks` | 2.4 | `{ }` for `loop`, `if` (no `then`), `else`, `elseif`, `else if` and vJASS's blocks, functions, methods |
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

- **A cJass feature used while off is an error naming it** with a quick
  fix turning it on (rustc's feature gates): a file that doesn't read is
  read with every feature on (`cjass::features_used`), each used feature
  that's off said where first used with its count; the fix writes `//
  @cjass.enable=1` or `// @cjass.<feature>=1` in the header; with cJass
  off, only its first. A feature's key wins over `enable` (as a rule over
  its group). Each feature is tested over each base it applies to, not
  every combination.

### cJass's library

`include "cj_types.j"` etc. finds the project's own file of the name
first, else AdicHelper's own `lib` as it ships (wc3-build
`src/cjass_lib/`: `cj_types`, `cj_types_priv`, `cj_typesEX`,
`cj_typesEX_priv`, `cj_order`, `cj_print`), read as any file.
`cj_antibj_base.j` is left out, including it an error saying why (its
replacements of `Blizzard.j`'s names are written in, so a project's own
`Blizzard.j` makes them wrong). The library is the reference: each file
reads clean (`every_library_file_reads_clean`). It takes
of AdicHelper's behaviour:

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
