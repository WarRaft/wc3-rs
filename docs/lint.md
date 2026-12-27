# Lint and fixes

Every diagnostic names its **rule** (its code in Problems); a rule has one
id in every language that checks the same thing. Rules are defined in
`parser_rs::RULES` (`parser-rs/src/diagnostic.rs`); the tables
here follow it. Checks of the whole project are the server's (`workspace.rs`,
`facts.rs`), fixes jass-rs's (`fix`) and the server's (`fix.rs`). Parse errors
aren't lint and can't be turned off.

```ini
[lint]
infinite-loop=warning     // on, as a warning (off by default)
unused-local=off
keyword-name=info         // a weak warning (VS Code's Information)
empty-branch=error
strict=error              // a group: every rule of it
```

## Rules of the settings

- Without a setting a rule is on at its own level unless off by default.
  A rule set by name beats its group wherever the lines are. In strict
  JASS the group `strict` is always errors, whatever `[lint]` says.
- **Names and types are checked across the project** (`unknown-name`,
  `argument-count`, `type-mismatch`, `array-access`,
  `constant-assignment`, `array-struct`'s calls; `jass_rs::names`): each
  JASS file against what every file it sees declares (its project's, the
  game's scripts it runs with, other languages' project-wide names: a
  public Zinc function known, its arguments not counted). A file's
  declarations changed: the files that name what changed are checked again,
  all of them when types, structs, modules or libraries changed. **Only where the
  game's `common.j` is found** (else every native would be unknown). The
  game's scripts and a map's own copies aren't checked; a map's
  `war3map.j` is, over the game's files alone. MCP `code_check` gives the
  same.
- **A map's own script keeps its style unsaid** (`empty-branch`,
  `unused-local`: WE writes thousands), what's wrong still said.
- **`infinite-loop` is off:** a looping, sleeping thread is normal (161 in
  the game's `Scripts`; `PlayGame` ends in `SleepForever()`).

## Groups

| group | rules | for |
|---|---|---|
| `strict` | `implicit-signature`, `implicit-keyword`, `merged-function`, `function-overload`, `call-before-declaration`, `declaration-after-function`, `global-outside-globals`, `local-after-statement`, `reserved-name` (off in jass-vm: a build handles them); `missing-return`, `hidden-type`, `uninitialized-variable`, `return-conversion`, `constant-function`, `recursive-local`, `native-as-code`, `too-many-arguments`, `unsafe-in-globals`, `code-array`, `array-initializer`, `constant-without-value` (on: mistakes in any JASS); `ai-native`, `handle-leak` (on, said in strict JASS only) | what breaks the game compiling or running the script (pjass's checks, `../../pjass-master`); always errors in strict JASS |
| `warnings` | `unsafe-rawcode`, `shadowed-name`, `long-string`, `number-overflow`, `long-name`, `filter-returns-boolean`, `function-as-number` (on); `shadowed-global`, `modulo-operator` (off) | what the game runs but is likely a mistake or a patch's limit (pjass's flags): warnings, never forced. `global-maybe-uninitialized`, `string-hash-collision` (off) are in no group |

## The rules

| rule | languages | default | finds |
|---|---|---|---|
| `statement-outside-function` | JASS, Zinc | on | a statement at the top level |
| `modifier-outside-library` | Zinc | on | `private`/`public` outside a library |
| `duplicate-declaration` | JASS, Zinc, AngelScript | on | a name declared twice in a scope (a JASS parameter or local again: a warning; the last one is found, an earlier never: a typo) |
| `made-by-build` | JASS | on | an error, by name: in the project's code (not strict), a function a build makes of the map's files (`InitCustomTeams`, `RunInitializationTriggers` ...: it would be a second). `main` and `config` merge with the build's, so their lines aren't checked (call order would trip a line check): the merge view compares them ([below](#main-and-config-beside-the-builds)) |
| `unused-lint-ignore` | JASS, Zinc, Lua, AngelScript | on | a `@lint-ignore` that suppresses nothing |
| `include-place` | AngelScript | on | an `#include` in a function (an error), or in a namespace or a class (a hint): its file's names are outside of it all the same |
| `unused-local` | JASS, Zinc, Lua, AngelScript | on | a local (or Lua local function) never used (shown faded) |
| `unused-function` | JASS | on | a warning at its name: a function of parameters of the project's code (not strict, not the game's, not a map's own script) no file of code calls or names (`function F`, `initializer`), no `ExecuteFunc` names (its name worked out as the map is built: `ExecuteFunc("F")`, of a constant or a local set once of `"F"`, `"A" + "B"`) and what a build makes of the map's files (triggers) doesn't name; by name alone, `main` and `config` never. Checked again over every file whenever code is analyzed (a call in one is another's use). Only functions of parameters: `ExecuteFunc` calls none such (the game calls no function with parameters by name), so nothing else can call it |
| `unused-function-takes-nothing` | JASS | off | the same for a function of no parameters: an `ExecuteFunc` whose name is told only as the game runs (`dynamic-execute-func`) may still call it, so it's off by default; on, Fix removes those too (`[fix] unused-function`) |
| `unused-global` | JASS | on | the same for a global (a constant): nothing reads or sets it but its declaration (a string naming it counts: `TriggerRegisterVariableEvent`) |
| `dynamic-execute-func` | JASS | on | an error at its argument: an `ExecuteFunc` whose name is told only as the game runs (a parameter, a call's value; a local set to one; a global the project sets to one, or sets nowhere): what it calls can't be known. A local set only to told names calls one of them; a global, a field or an array every value the project's files give it. One whose name is told (a literal; `+` of those; a constant global, a local set once, of those: `jass_rs::execute`) is a call of the function: written as one literal, that string is a reference (go to definition, references, rename change it); a name no function has is `unknown-name`'s warning (where the game's scripts are seen). An error since no function of no parameters can be told unused while one is there (`unused-function-takes-nothing`) |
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
| `array-bounds` | JASS | on | vJASS: an index written as a number, worked out of constants, or a counting loop's variable on its last round (not under a condition, nor with another way out of the loop), outside the array's declared size (`integer array a[31]`, `a[31]`): a field's is another object's element, a global's works but isn't what's declared |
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
| `as-compiler` | AngelScript | on | AngelScript's own compiler's error ([languages](languages.md); the server's, `angelscript::RULE`, not in `RULES`) |
| `object-value-type` | Object data | on | a value stored as another type than the metadata's (an error: misread); quick fix |
| `object-value-range` | Object data | on | a number outside WE's limits, a flag not 0 or 1 |
| `object-unknown-field` | Object data | on | a field the metadata lacks (a newer version's) |
| `object-field-level` | Object data | on | a level on a field without levels, none on one with, a wrong data column; quick fix |
| `object-field-owner` | Object data | on | another object's field (another ability's data, a units-only field of an item) |
| `duplicate-cell` | SLK | on | a cell two records set (the later wins) |
| `cell-outside-bounds` | SLK | on | a cell past the `B` record's size |
| `duplicate-string` | WTS | on | a string number defined twice |

## `main` and `config` beside the build's

A deprotected map's `main` and `config` have what the build makes written
into them. A file with them has a button in the editor's title (no lens),
**Merge main and config with what the build makes** (`server/src/merge.rs`):
two editors side by side, not a diff, since what's the same is what's
marked.

- **Left** (editable, in memory): the file's `main` and `config` with what
  they call of World Editor's put in (`Init*`, `Create*`, `InitTrig_*`, the
  build's: locals hoisted, renamed when a name is taken by another type).
- **Right**: `main` and `config` as World Editor's script would have them:
  the build's, and the file's own World Editor functions the build doesn't
  make (a protected map's files of them gone) called in World Editor's order
  (`InitSounds` ... `CreateAllUnits` before `InitBlizzard`, `InitGlobals`
  after, `InitCustomTriggers` before the triggers run), put in the same way,
  lines written as the left's where their tokens are alike.
- **Red** (in the overview ruler too): the lines both have. Take them out of
  the left, add anything (functions, globals).
- **Apply** (title ✓, or its lens) puts the left back where the first of the
  two was: `main`, `config` and every function the build makes taken out, the
  file's own World Editor functions whose lines were all taken out of `main`
  called again at its top, the file left unsaved. ✗ discards.
- **The map's own script** (a root's `war3map.j`, kept as it is by the build)
  has nothing to merge with: the button asks to move it into the project's
  code first (the server's answer gives the project's `wc3.bni` as `move`),
  into `[code] sources=`'s first folder, else `src/` with `sources=src` added
  (`wc3.bni` saved), then merges the moved file; MCP `code_merge` and a
  refused move say so.
- **MCP `code_merge`** does the same: `show` the duplicates' lines and the
  rest; `apply` a given left, or the left without every duplicate; comments
  lost are said (`lost_comments`).
- **The build's part** is made once per project (map roots and names as the
  editor has them, the project's code not read; the merge's with it read, so a
  placed thing the code names is made into its `gg_unit_`/`gg_dest_` variable
  as the build does), and again when a non-code file of the project or a root
  changes on disk.

## Fixes

**The Fix button** (wand, over a JASS file: `wc3.fix`; MCP `code_fix`) rewrites what has
one meaning only, in the file and every file of the project's code it
changes: one open in the editor edited there and saved (one with unsaved
changes of its own before left unsaved, said), one not open written on
disk as it is, never opened in a tab (the server's watcher reads it); a
new one (a function moved to `functions/`) made, its folder too:
`jass_rs::fix` (rules in the
[jass-rs README](../../jass-rs/README.md#fixes)), the server's `Fix` query
(`fix.rs`). Each fix is named, all on; `[fix] <name>=0` turns one off.

```ini
[fix]
redundant-parentheses=0
```

### What Fix may do

- **Proved, never guessed:** a fix is made only when the code fixed reads
  as the same program (parsed again in its dialect); code that doesn't
  parse, cJass, textmacros, `//! novjass` and `//! inject` are left alone.
- **Every comment stays:** a fix that would take one out isn't made there.
- **What a name made as the game runs may call stays:** an empty `x_start`
  under `ExecuteFunc(id + "_start")` isn't removed.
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

### The fixes

| fix | where | what goes |
|---|---|---|
| `empty-if` | any JASS | an `if` with nothing in it and no `else`, when its conditions do at most `@effect read` (its lines; a comment inside keeps it) |
| `empty-then` | any JASS | an `if` with nothing before its `else` (no `elseif`): its condition turned round and the else its body; `==`/`!=` swapped unless a side is real (a real's `==` has an epsilon), `<`/`>=`, `>`/`<=` only of integers, a `not` taken off, else `not (...)` around it (`and` binds looser than `or`: never De Morgan) |
| `empty-else` | any JASS | an empty `else` (its lines, when it has its own; a comment inside keeps it) |
| `unused-set` | any JASS | a value set to a local (a parameter) nothing reads, when making it does at most `@effect read`; a handle's set to null only with its local |
| `unused-local` | any JASS | a local nothing reads (the lint's `unused-local`, one only set too), with its sets, when its values do at most `@effect read` (lines go; a comment on one stays); a value that's a call changing something stays alone: `set u = CreateUnit(...)` → `call CreateUnit(...)` |
| `condition-chain` | any JASS | `condition-chain`'s functions, the body one `return`: in order, a guard returning false `not E and …` (`E` turned round as `empty-then` turns it: `not (not x)` → `x`, `not (a != b)` → `a == b`), one returning true `E or …`, the last `return` at the end (`and true`, `or false` left out); `or` binds tighter than `and`, so only an `and` in an `or` gets parentheses (`x or (y and z)`; `not x and y or z` needs none). `and`/`or` stop as soon as they know: what's evaluated is what the guards evaluated. A comment in the body keeps it. Proved like `empty-then`: the tree the guards' would be. Made before `inline-function` in one Fix, so one called once goes into its `if` |
| `redundant-parentheses` | any JASS | parentheses around a whole condition, value, index or argument, around one operand, around an operand whose loosest operator binds tighter than its neighbours (`((a - b) * c) + d`, `(a or b) and c` → `a or b and c`; `a - (b - c)` kept), doubled (the outer pair at a round: `not ((a and b))` → `not (a and b)`); a space where words would join (`x)and(y` → `x and y`) |
| `keyword-name` | strict | a name that's a keyword in vJASS renamed in the whole file to it with `_a` (`_b` ... the first the file has nowhere: no name, no word of a string or comment, so a declared `this_a` stays what it was); proved by renaming it back, token by token, to the file it was; a function's or global's name a string holds (`ExecuteFunc("method")`) isn't renamed |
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
| `duplicate-function` | not strict | functions of the project the same (parameters' and value's types, body's tokens, spaces, comments and parameters' names aside; not empty, not `main`/`config`, none naming itself or named by what a build makes): the first (by file, then line) kept, every use of the others (the index's: calls, `function F`, `ExecuteFunc` strings) made its, they removed. A group used where Fix doesn't write (strict code, a map) is left. Mostly World Editor's callbacks (`RemoveUnit(GetEnumUnit())`) |
| `inline-function` | not strict | a function of no parameters doing one thing (`return e`, one call, one set), called once by name in its own file (`inline-function`'s warning): the call becomes what it does (a value in parentheses, a statement as the call's line) and the function goes; not where the caller has a local or parameter of a name it reads; one given as code (`function F`: `TriggerAddAction`, `Condition`) or named in a string never. A chain goes a link at a round, all in one Fix |
| `shared-function` | not strict | a trigger's function others use (`shared-function`'s warning; a duplicate's uses its kept one's) moved, as fixed, to `<root>/functions/<name>.j`, a new file (one of the name there already: it stays). Its name is the author's to make tell what it does (the editor's rename) |
| `empty-function` | not strict | a function of no parameters with nothing in it, with its calls (each a statement alone on its line, its arguments doing at most `@effect read`), when nothing else in the project names it (not `function F`, not a string, not what a build makes) |

