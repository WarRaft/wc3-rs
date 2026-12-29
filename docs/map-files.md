# Map files as text

Each of a map's binary files opens as text, from disk or inside a map, and
saves back into the file. Each crate's README has its format; the server's
modules are in `server/src/`, the hints in `hints.rs`. Triggers:
[triggers](triggers.md); pathing and shadows: [pictures](pictures.md#pathing-and-the-shadow-map).

## Rules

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

## Text forms on disk

For version control a map's binary may be kept as its text: the file's name
and `.bni` (`war3map.w3u.bni` is `war3map.w3u`; without `.bni`, the game's
file the build makes). The text is the one above, comments kept.

- **Converted by a command**: WC3: Convert to Text, Convert to Binary on a
  file, a folder, `wc3.bni` (its folder roots); MCP's `map_text`, the same
  code (`text_form::convert`). Never by itself; a map may have some files so
  and some not. The binary goes only when the text gives the same file back,
  byte for byte; else it stays and what differs is said. `.gitattributes` written with it (`*.bni` text, the
  binaries `binary`).
- **Read by `Game`** (`server/src/game.rs`, `text_form.rs`) under the
  binary's name: the build, the World Editor, names and checks know no
  other. Only on disk: an archive holds the game's files.
- **Both forms in one root: a build's error**; the command asks which stays.
  Between roots, the layers' order as ever.
- **The editors write the form that's there** (`text_form::updated`), in a
  text only the lines that change: comments and the author's order stay.
  Sections and keys that repeat (`[player]`, `file=`) are matched in order,
  the same ones first, a thing placed by its `number=`; a section with a
  new name that says the same is renamed. The result is read back; one that isn't the file is made anew,
  a section at a time. The AI Editor's page writes so too (`updated_ai`).
- **Open in VS Code beside the World Editor** the text gets each change once
  the drag or stroke is done, not at its steps (`Session::sync_docs`).
- **Comments after a value** are read in all but `.wai.bni`, whose values
  are expressions: there on lines of their own.
- **A text that doesn't read** (a merge's marks): the build says its line,
  the World Editor keeps what it had, and nothing is written over it.
- **`[project] game=` is needed** by the objects (its tables name the
  fields), by the pathing and to put a `.wai` into text (its functions' parameters).
- **Which:** objects, `w3i`, `w3r`, `w3c`, `w3s`, `imp`, `wai`, `doo`, `w3e`, `wpm`.
  `wtg` and `wct` are `.trg`; `wts` is text; `shd`, `mmp` and the minimap
  are made (`.generated`).

**The terrain is two files:** `war3map.w3e.bni`, the header (as "Terrain"
above, textures by their codes), and `war3map.w3e.bin`, the points, so one is
read and written by its offset:

| At (u32 each) | |
|---|---|
| 0 | `W3EP` |
| 4 | this form's version (1) |
| 8 | bytes a point: 7, 8 in Reforged's 12 |
| 12 | the `w3e` version its bits are of (11: 4 bits of texture, 12: 6) |
| 16, 20 | width, height, in points |
| 24 | where the points start (32) |
| 28 | where the lists start: after the points |

Point (`x`, `y`) is at `start + (y * width + x) * size`, as the game has it;
the build puts them after the header. The lists: the ground's and cliffs'
codes the points were written with. Code: `w3e-rs`'s `points.rs`
(`to_bytes`, `parse`, `join`), `text_form.rs` (`save`, `save_points`,
`settle`).

- **The lists are compared with the text's, by codes**, whenever the two are
  read (a build, the World Editor, checks: in memory, the files stay);
  saving the text in VS Code writes the points so (`settle`). Moved or added, the points renumbered; another code
  in one's place, retextured; removed while points use it, or a replacement
  that can't be told from a move: an error (which, how many points).
- **Size:** only by the resize command; one that differs is an error.
- **`version=` changed:** the points written anew in the other size; to 11
  refused where a texture past the 16th is used.
- **Written** the `.bin` first, then the text if its header changed: broken
  off between them, the comparison mends it. With the same grid and lists
  only the points that differ are written, in place; else each file goes to
  a temporary one put in place.
- **The header open in VS Code:** the World Editor saves the points, the
  document its text.
- **One without the other** is an error: the text (its points are needed)
  or the points (`Game` doesn't show them as a map's file).
- **Reforged is checked by eye**: maps given to it, never reversed.

**The pathing is what's painted alone** (`war3map.wpm.bni`, `wpm-rs`'s
`text.rs`): World Editor makes the file of the terrain and what stands on it
([world-editor.md](world-editor.md#pathing)), so that is made whenever it's
read, and the text says what a brush laid over it:

```ini
[wpm]
width=256
height=256

[set no walking,no building]
40-47=12-19,30

[clear no flying]
10=0-3
```

- **A section** is the flags set and cleared (`[set ... clear ...]`, the names
  MCP's `wpm_set` takes); **a line** rows=columns from the bottom left, 32
  units a cell. Overlapping sections add up; one cell both set and cleared is
  an error.
- **`specials=1`**: the special doodads' pathing is in what's made (World
  Editor has it only while the map they were put on stays open; its files are
  of both kinds). Converting takes the one nearer to the file.
- **What's painted stays its own**: a tree put on painted cells and taken off
  leaves them painted, in the text and in the World Editor
  (`wpm_rs::text::Manual::over`). MCP's `map_derive` keeps it too.
- **Made by the editor's code** (`wc3_editor::pathing::of_game`), given to the
  server as `text_form::PATHING`; from the terrain, the doodads, their types'
  pathing textures, the tables and `tiles.bni`. So `[project] game=` is needed.
- **Another size than the terrain's** is an error: the World Editor resizes
  both. It never writes over such a text.

## Object data

`.w3a .w3b .w3d .w3h .w3q .w3t .w3u` ([w3abdhqtu-rs](../../w3abdhqtu-rs/README.md),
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
- **`_tail=hfoo`:** the id written after each field, which the game doesn't
  read, kept so the file comes back the same: in every field, or in those
  named (`_tail=hfoo,HP,Name`); 0s have no line.
- **Metadata only from the `game=` folders,** never the project or map
  (which may replace them): the game's version decides the fields. No
  `wc3.bni` above or no `game=`: no names, no checks. A map next to its
  `wc3.bni` is that project's. Read once per `game=` set and kind, again
  when an archive or table changes.
- **Checks** are lint rules (`object-...`, [lint](lint.md)): wrong stored
  type (the game misreads it), past World Editor's limits, unknown field,
  a level or column that doesn't fit, another object's field. Hover: name,
  id, type, limits, levels, data column, whose field (`Data of AHbz,
  ACbz`; `AIbz has the data of AHbz`).
- A map's object file reopens (Reopen Editor With… > Object Editor) in its
  project's World Editor object editor on its tab (`wc3.objectEditor`,
  `wc3.showObject`); one not in a map has none (the panel says so).
- `.w3o` (Export All Object Data, [w3o-rs](../../w3o-rs/README.md)): `[w3o]`,
  then each kind's text from its `[w3u]`, `[w3t]` … section, each with its
  kind's hints and checks.

## Cameras

`war3map.w3c` ([w3c-rs](../../w3c-rs/README.md), `cameras.rs`): a section per
camera by name (`gg_cam_<name>`), fields `target_x`, `target_y`,
`z_offset`, `rotation`, `angle_of_attack`, `distance`, `roll`,
`field_of_view`, `far_z`, `near_z`; since 1.31 (`w3i` format 28+)
`local_pitch`, `local_yaw`, `local_roll`; no `w3i`: 1.27a's.

## Regions

`war3map.w3r` ([w3r-rs](../../w3r-rs/README.md), `regions.rs`): a section per
region (`gg_rct_<name>`): `index`, `left`, `bottom`, `right`, `top`,
`weather` (an effect id, `0x00000000` none; hint its name from
`TerrainArt\Weather.slk` and `WorldEditStrings.txt`), `sound` (a quoted
variable), `color`.

## Sounds

`war3map.w3s` ([w3s-rs](../../w3s-rs/README.md), `sounds.rs`): a section per
variable (`gg_snd_<name>`): `file`, `eax`, `flags`, fades, `volume`,
`pitch`, `channel` …; `default` is WE's "use default". Hints: EAX name
(`UI\SoundInfo\EAXDefs.slk`; empty = the default's), channel
(`WorldEditData.txt` `[SoundChannels]`), flags (WE's strings); channels and
flags are built into the game, so w3s-rs has English names too
(`CHANNELS`, `FLAGS`).

## Terrain

`war3map.w3e` ([w3e-rs](../../w3e-rs/README.md), `terrain.rs`): **only the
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

## Custom script

`war3map.wct` ([wct-rs](../../wct-rs/README.md), `customtext.rs`) is code:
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

## Map info

`war3map.w3i` ([w3i-rs](../../w3i-rs/README.md), `mapinfo.rs`): `[w3i]`, then
`[player]`, `[force]`, upgrades, techs, random unit and item tables in
file order. Hints: tileset names, flags set, a player's type and race, a
mask's players, force flags, upgrade availability, random tables' columns,
fog style (WE's strings; keys in w3i-rs's tables). The version (18 RoC, 25
TFT, 28 1.31, 31 1.32) decides the fields. A file a map optimizer cut
short says so (`cut=forces`) and saves back the same.

## Imports

`war3map.imp` ([imp-rs](../../imp-rs/README.md), `imports.rs`,
`extension/imports.js`): only looked at (the editor `wc3.imports`): the
files' paths as a tree (a click opens one), that the file is of no use,
a button that deletes it (asked first; to the trash, a map's file for
good) and closes the page. Nothing of ours reads or writes it: a map's
files are what's in its roots. Blizzard's World Editor saves only the
files on it (tried with wc3-we): said on the page.

## Minimap icons

`war3map.mmp` ([mmp-rs](../../mmp-rs/README.md), `minimap.rs`): an `[icon]` each (`kind`,
`x`, `y`, `color`), the kind's name a hint.

## Replays

`.w3g` ([w3g-rs](../../w3g-rs/README.md), `replays.rs`): `[w3g]` header and
game, `[settings]`, a `[player]` each (host first), a `[slot]` each, then
`[game]` a record a line: `turn=<ms>`, `player=<id>` and its actions
(`select=`, `order_target=` …; `raw=` an unknown kind's bytes), `checksum=`,
`chat=`, `leave=`. Hints: game time at a turn's end, who a player is,
action fields, slot race and status, chat mode. **Saving gives back the
exact data** (header CRC, block checksums as the game's): an edited name,
players or chat still plays; an edited action plays but differs from the
recorded checksums from there (the game doesn't check while viewing;
wc3-run's desync check does).

## Doodads and units

`war3map.doo` (doodads, destructables, cliff doodads) and
`war3mapUnits.doo` (units, buildings, items, start locations)
([doo-rs](../../doo-rs/README.md), `placement.rs`): a header, then `[doodad]`,
`[special]` or `[unit]` per thing in file order. `id=`'s hint
(`hints.rs`, `Names::placed`): its object's name, or a random one's
(`doo_rs::RandomType`: `YYU:` "Random Unit, Level 10", `YkI/`, `YYB/`,
`uDNR`, `bDNR`, `iDNR`) in WE's words (`WESTRING_RANDOM_UNIT`,
`WESTRING_ITEMCLASS_*`, `WESTRING_LEVEL`, `WESTRING_ANYLEVEL`). The World
Editor draws a random one as WE: `[WorldEditArt]` `RandomUnitModel` scaled
by `[WorldEditMisc]` `Random{Unit,Building,Item}Scale`
(`placed::random_art`); MCP `doo_list` gives that name and model.

