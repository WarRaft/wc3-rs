# Triggers

A map's GUI triggers (`war3map.wtg`, [wtg-rs](../../wtg-rs/README.md)) and
`.trg` files, one trigger each, open as text and as World Editor's trigger
editor over it. Code: `server/src/triggers.rs` (`wtg_view`, `wtg_edit`,
`map_op`, `wtg_jass`, `converted`, `script_code`, `custom_text_code`,
`rename_trigger_in_code`), `customtext.rs` (`reorder`,
`Pieces::of_triggers`), `extension/theme-tokens.js`, `trigger-markup.js`,
`webview/`.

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

`!` disabled; `>` and `:block` nesting (if/then/else: condition 0, then 1,
else 2). Parameter counts come from World Editor's `UI\TriggerData.txt`
through the layers (a modded editor's in a root replaces it; patches:
[projects](projects.md)): opening needs it, saving checks names and counts
against it.

## The text is the one truth

The views are another way to edit it: every action becomes an edit of the
text, so undo, save and the dirty mark are the text's; Show
JASS/Lua/AngelScript and everything else follow the text as typed, saved or
not.

## Two homes: the map and files

Moved between in small steps, each reversible. Nobody converts a whole map
first: the first step is opening a `.w3x` and editing its triggers.

- **In the map (`war3map.wtg`):** only what World Editor's trigger editor
  can do (its layout and `TriggerData.txt` can't hold more; what can't be
  stored would be lost). A map's variables are globals; custom script is one
  line. Saving writes `war3map.wtg` and makes `war3map.j` again from the
  map's files, as WE (the script behaves as WE's, not its text: conditions
  written plainly).
- **In files (`.trg`):** Extract Triggers… takes all of `war3map.wtg` at
  once; from then on the files are the triggers and everything beyond WE is
  theirs (local and private variables, multi-line custom script, what comes
  next).
- **And back:** a build from `.trg` files writes `war3map.wtg` and
  `war3map.wct` made of them (`wtg_rs::text::from_files`), so WE opens the
  map with the triggers it runs; what WE's files can't hold leaves the map's
  two as they were, with a note why. Categories are renumbered, the triggers
  and code are the same (test `triggers_taken_out_with_their_code_build`).

**Hybrid development indefinitely:** binary map files and project files
together in one build (`.trg` while `war3map.wct`, object data and terrain
stay the map's). No file changes how another is read; a folder of extracted
triggers not to be built stays out of `sources` (or in `exclude`), and then
`war3map.wtg` is the triggers. **Taking a file out doesn't change the built
script**, byte for byte (tested).

## Custom script (`war3map.wct`)

Triggers and custom script are one thing to edit, two files kept. A
custom-text trigger's code is in `war3map.wct`, by the trigger's place, not
name (`// @wct trigger`, most `none`; the text form:
[map files](map-files.md#custom-script)).

- **Edited together:** opening either file opens the tree; the custom script
  opens beside as a document (unsaved edits count). Tree changes move the
  pieces with the triggers (new: an empty piece; delete; move), one edit of
  both files, one undo. Saving one saves the other, so code never lands on
  the wrong trigger. A custom script whose pieces don't match the triggers
  is said once and left alone.
- **A piece at a time:** Map Script and a custom-text trigger (picked, double
  click, Open Code) open `wc3code:…/war3map.wct/<trigger>.j`, a view of those
  lines (typing edits the custom script at once; a `none` piece loses its
  `none`). The server never gets it (its functions would be declared twice):
  its diagnostics, highlighting, navigation and rename are the custom
  script's, lines moved.
- **A script is megabytes**, so its lines (`linesOf`) and markers are made
  once a version (`perVersion`; a map's open texts are cut nowhere else in
  `extension.js`), the piece found once for a list of places (`mover`), never
  for each: done per place, it hung the extension's host for a minute. Its
  outline is the script's blocks in its lines (`ownBlocks`), the same tree
  as a file's (e2e `piece-outline`).
- **A file deleted from disk** (or its folder, its map) is forgotten with all
  its texts, though VS Code keeps their documents a while (`textsChanged` in
  `extension.js`): the server closes them, their problems go; put back, it's
  read again; opening a text looks at the disk first; one not saved stays
  (e2e `custom-script-gone`).
- **Read as World Editor builds it:** vJASS unless `[vjass] enable=0`; a
  disabled or comment trigger's code isn't code (lines read as empty). It
  sees what WE's script declares (`gg_trg_`, `udg_`) and what the map's files
  place and name (`wc3_build::map::declared_names`: `gg_rct_`, `gg_cam_`,
  `gg_snd_`, `gg_dest_`, `gg_unit_`/`gg_item_` as a build tells, by
  `wc3_build::objects::Objects`), the triggers from the open `war3map.wtg`
  text else the file; re-read when those change. MCP `code_check` sees the
  same.

## Names

- **WE's name of a trigger** (`gg_trg_…`): its name with `_` for each byte
  not valid in JASS (a Cyrillic letter is two), `u` after a trailing `_`
  (`wtg_rs::jass::ident`); two names may collide (`Шляпа`, `Кепка`): such
  references are marked.
- **A trigger renamed, its names follow:** its `gg_trg_<name>` and
  `InitTrig_<name>` wherever the custom script writes them (whole names), in
  the same edit; its other functions (`Trig_<name>_Actions` …) keep theirs.
  References `$gg_trg_<name>` in every trigger file, Custom Script tokens
  (not comments or strings) and the project's code (the index's names) are
  retargeted once the name is done (Enter or focus lost), each file an edit.
  One that would then mean another trigger is left, marked, and said: never
  moved to mean another.
- **Variables change safely:** uses are `$name`s the trigger reader parses
  (not strings or comments) and name tokens in code (the JASS lexer in
  `scriptcode`, the index elsewhere); **nothing is found by searching text.**
  They're renamed with it everywhere. What breaks a use is shown with why and
  done only once confirmed, then **Show Places**: deleting a used one, a
  narrower scope, another type where a parameter or `SetVariable` takes the
  old, array-ness changed, code naming `udg_<name>` /
  `udg_<trigger>__<name>` / `<name>` when that changes. A clashing name or
  scope (another file's global; a private or local hiding a global) is
  refused.

## `war3map.wtg` in the editor

The editor `wc3.wtgTriggers`; Open as Text / Open as Triggers switch the same
document.

- **Left, the tree** drawn by the view: categories with triggers (a disabled
  one dimmed, a comment italic), then variables. **Right, the picked trigger**
  edited as a `.trg`.
- **Tools:** new category, trigger (in the selected category, after its last),
  variable; rename (F2); delete (Delete, asked). Drag a trigger onto a trigger
  (before it) or a category (its end); Alt+Up/Down within its category. A
  variable opens WE's dialog without a scope.
- Custom script there is one line (a multi-line edit refused; text with one is
  a problem and doesn't save).
- The server cuts each `[trigger]` out (without `category=`) and treats the
  triggers as a project of `.trg` files; a trigger is picked by its place, not
  line. A comment (`comment=1`) shows its text alone. `category=` shows the
  category name as a hint.
- **1.31+ maps** open the same: the tree's keys (`tree=1`, `id=`, a category's
  `parent=`), sections in tree order; a trigger's view leaves out `id=`; saved
  as 1.31's, ids kept, new ones of their type. Their `war3map.wct`
  (`@wct magic`) has pieces only for non-comment triggers
  (`Pieces::of_triggers`, `order`). MCP `wtg_*` likewise; a build reads them
  as classic and writes WE's classic layout.

### Extract Triggers…

The trigger editor's button, the `.wtg` editor's title; not the Explorer
menu. The map's triggers go into the project's code: `triggers/` beside
wc3.bni, a `[code] sources=triggers` of its own (added when no mask covers it;
wc3.bni changed only then). A window (`wc3.extractTriggers`) says where they
go and what goes away: the map's `war3map.wtg` and `war3map.wct` (to the
trash), the project's files standing for them. Only into an empty folder; only
from a map's folder (a root of files, not an archive). From the text as in the
editor (unsaved edits count). MCP `trg_extract` (`jass=true`) does the same;
e2e `extract-triggers`.

- **Convert to JASS on** (the default; `triggers::extract_jass`): a `.j` per
  trigger as a build makes it, its `main` WE's `InitTrig_<name>`; a
  custom-text trigger its code; an off one or a comment its text commented
  out. `_triggers.j` is WE's part: the variables, `trigger gg_trg_X = null` of
  the off and custom-text ones, `InitGlobals`, `InitCustomTriggers` (every
  `InitTrig_` in the editor's order, a custom-text one's only when its code
  has it) and a `main` calling them, then the map-init triggers'
  `ConditionalTriggerExecute`. The build merges it after the map's own `main`,
  so the order is WE's (Diablo III beta: the same state after `main` and 600 s
  as WE's script, by MCP `jass_state`).
- **Off:** a folder per category (`000_Init`), a `.trg` per trigger
  (`000_Spawn.trg`: the game builds top to bottom, so order is in names; the
  name stays in `name=`), variables in `_variables.trg`; unsafe characters `_`
  (`wtg_rs::text::to_files`). A custom-text trigger's code is a `.j` of its
  name beside it, `// @vjass.enable=1` first (WE's custom text is
  JassHelper's).
- **Both:** the map's own custom script (the header, its `@wct comment` first)
  in `_custom.j` (`_custom.lua` for Lua), which a build reads instead of the
  map's wct (`custom_script_beside`) and writes back into a built map's wct.

### Convert to Custom Text

The `</>` button, asked first: the trigger becomes custom text, its code the
game's JASS WE's script has of it (`custom_text_code`: `InitTrig_<name>`
making `gg_trg_<name>`, map-init ones `run_on_init=1`). A map's goes in its
`war3map.wct` piece, a `.trg`'s in the `.j` beside it (locals and private
variables declared in it); one undo.

## `.trg` files

One `[trigger]` without `category=` (the folder is the category), always TFT's
version; a second `[trigger]` is an error:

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

`[variable]`s may go before or after; a file of them alone (`_variables.trg`
at the top) holds the map's. One project is one map: every trigger file sees
every global.

| `scope=` | what | seen |
|---|---|---|
| none | a map global | every trigger file |
| `private` | this file's global | this file; named so none clashes |
| `local` | a local of the actions (one function) | the actions and their blocks; not events or conditions |

- **The actions are one function**, blocks too: a build writes WE's block
  functions as loops, so locals are seen and *Picked unit* is the loop's.
  `ForGroupMultiple`: over a copy, `FirstOfGroup` + `GroupRemoveUnit` until
  `null`, so a removed unit doesn't end it; `ForForceMultiple`: the player
  slots with `IsPlayerInForce`; `Enum...Multiple`: gathered first, then
  looped.
- A local needs its file's `[trigger]`; the `war3map.wtg` text has globals
  only. A `$name` not seen where used is unknown, a problem at its line.
- An empty file is fine: the trigger shows; the first thing put in gives it a
  `[trigger]`.
- **A new field is optional, its absence meaning WE's trigger** (a
  `[variable]` without `scope=` a public global), so old or extracted files
  read the same.

## The view

Events, Conditions, Actions; each line its phrase from `UI\TriggerData.txt`,
`TriggerStrings.txt` (the game's language; a modded editor's in a root), its
category's icon and WE's own textures (`ReplaceableTextures\WorldEditUI\*`:
categories' from `TriggerData.txt`, the rest `WorldEditData.txt`
`[WorldEditArt]`); parameters coloured by kind (preset, variable, value,
call); blocks (If - Conditions, Then - Actions, Else - Actions, Loop -
Actions); disabled dimmed; a function the files lack shows as its call,
marked. Errors of the text and what `TriggerData.txt` says (unknown function,
extra parameter) are counted; the count goes to the first.

- **Fields:** name, comment (`description`), Enabled, Initially On. Name and
  comment go in as typed (Enter leaves, Escape restores); an empty one leaves
  its field out; the file name is only what an empty name means; the
  `gg_trg_…` name is in the name's tooltip.
- **Lines:** Ctrl+E on/off; Delete (with what's inside); Alt+Up/Down in the
  block; drag before/after a line or to a heading's/block's end (an action
  never where a condition goes).
- **Several lines:** Shift+click/Up/Down selects a run in one block (stopping
  at its end), Ctrl/Cmd+click toggles any; copy, cut, delete, enable/disable
  take all (as the first becomes), paste after the last, drag moves all in
  text order. Ctrl+C/X/V via the clipboard as text lines (paste into a text
  editor and back).
- **New** (+, Ctrl+Shift+N): after the selected line or at the end of the
  selected heading/block: a category, then a function with its hint and
  default parameters (`_Defaults`).
- **Double click / Enter on a line:** its function dialog (as WE); a new
  function keeps the line's place and on/off, and keeps what's inside only in
  blocks it has. On a variable: name, type, scope, array, size, initial value.
  On a heading or block: fold. **Show in Text** in either dialog.
- **A parameter's dialog** (click): Preset, Variable (the globals seen and
  locals in scope), Function (filtered, with its defaults, links in turn),
  Value — whichever its type has; an empty value shows its name.
- **Objects** (`unitcode`, `abilcode`, `heroskillcode`, `buffcode`,
  `destructablecode`, `doodadcode`, `itemcode`, `techcode`:
  `names::OBJECT_TYPES`) show their names (`hfoo`: Footman) and are picked by
  name with id, filtered (an unknown id typed is taken); names WE's
  (`w3abdhqtu_rs::ObjectNames`, the map's object data over them, `TRIGSTR_`
  resolved, colours dropped).
- **Custom Script** in a `.trg`: lines of JASS (Tab, Ctrl+Enter OK), stored as
  one text line with `\n`, each written indented by a build. It's **read as
  the code it's part of** (`script_code`): the trigger built into JASS as a
  build does, each custom-script line marked (`// @cs <line> <k>`), read
  whole. So an `if` in one action and `endif` in another read as one, a local
  declared in one is seen in others, a missing `endif` is said on the last
  custom-script line before it's found. A line the build changes or drops is
  read alone.
- **One way of colouring:** values and custom-script tokens are classes
  `tok-<type>`, `tok-<modifier>` (code's semantic token types; a variable is a
  `variable` as `udg_hero` in code), coloured by the current theme and the
  user's customizations as VS Code does (`theme-tokens.js`'s header), resent
  when they change; the page's own colours without them. `.tmTheme` (plist)
  themes and JSON themes' `tokenColors` naming one are read. Semantic colours
  count as in the editor: `editor.semanticHighlighting.enabled`, else
  (`configuredByTheme`) the customizations' `enabled` (the theme's over the
  general), else the theme's `semanticHighlighting` (unsaid: off); off,
  TextMate scopes.

## Show JASS, Lua, AngelScript

The view's buttons (language icons, tooltips styled as hovers), the title, the
Explorer menu of a `.trg`: what the trigger builds into, beside it read-only
(`<name>.j`, `.lua`, `.as`; a map's `war3map.wtg.j` … of the picked trigger),
analyzed as JASS without a file (highlighting, lint in Problems while open),
following the text.

- **JASS** is this toolchain's (`wtg_rs::jass`: no
  `set`/`call`/`local`/`takes nothing returns nothing`, globals at the top
  level), which the build makes the game's.
- **Lua and AngelScript** are wc3-build's conversion of it (`converted`; AS
  with the project's `common.j` in `Jass::`), the trigger's own code only;
  what's wrong (an unresolvable `ExecuteFunc`) said at the top.
- **Names as WE's** (`Trig_<name>_Conditions`, `_Actions`); `InitTrig_` is a
  `main` of the trigger's own, merged by the build; the trigger made where
  declared:

```jass
trigger gg_trg_Gate1 = CreateTrigger()

function main
    TriggerRegisterDeathEvent(gg_trg_Gate1, gg_dest_B000_0261)
    TriggerAddAction(gg_trg_Gate1, function Trig_Gate1_Actions)
endfunction
```

- Globals `udg_<name>` (private `udg_<trigger>__<name>`), locals at the
  actions' top; a preset as its code (`bj_UNIT_FACING`), a function by its
  `_Name_ScriptName`, an object id in single quotes; disabled lines left out.
