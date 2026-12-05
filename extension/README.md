# WC3

A Warcraft III map editor in VS Code.

<a href="https://send.monobank.ua/jar/7uKvD6jK8T"><img src="https://raw.githubusercontent.com/WarRaft/wc3-rs/main/extension/images/donate.png" alt="Donate via monobank jar" width="200" height="52"></a>

A map is a project of plain files (scripts, triggers, object data,
terrain, placed units and doodads, imports ...) that you open, edit and
build into a `.w3x` here, with the code and the map in one place, under
version control: the map's terrain and what's placed on it in a World
Editor of its own, its triggers, object data, info, constants and
imports in their editors, and every file of it as text too.

## Features

- **Publish to WarRaft** (`wc3.publish`, over a `wc3.bni`), step by
  step in the output "WC3 Publish": signed in; `[publish]` read (the
  last version, the map's post); the version picked, semantic
  (semver.org) and higher than the last (a patch, minor or major step
  on, or typed: `1.3.0-beta.1`; the site refuses a lower one too); a
  new version's "what's new" (its section of the project's
  `CHANGELOG.md`, `## 1.2.0`, else asked; never needed: left empty, the
  post is just the version and its file); the map built (a build with errors in its script isn't published); its
  name and pictures (`wc3 publish-info`: the preview, `war3mapPreview`,
  if it has one, and the minimap, `war3mapMap`, as WebP); the room on
  the site checked (the sizes against its limits and what you use);
  what's to be published shown and asked; uploaded to
  [warraft.org](https://warraft.org) and a post made (`<map></map>`: a
  map's post, the site's #map and its row of the maps; titled as
  the map is named, its header's name; the post the project's
  `README.md`, its elements, `<title>`, `<tags>` …, the site's, ours put
  first; the pictures shown above it) the first time; each version
  after that a post answering it with its file and what's new only (no
  README, tags or pictures; an update, the same major, replaces the
  versions before it on the site: not counted in the limit, their links
  lead to it, their bytes gone in 7 days); `[publish] version=` and `post=`
  written to `wc3.bni` (the Project Settings page's helpers: those lines
  only). Signing in is once (**Sign In to WarRaft**, or the status bar's
  WarRaft item): Discord's on the site, which gives VS Code a token kept
  in the editor's secrets till you sign out or revoke it on the site's
  "Мои файлы". `wc3.warraft.url` another site (a local one).
- An MCP server for chat agents in VS Code ([`wc3-mcp`](https://github.com/WarRaft/wc3-mcp),
  registered as **WC3**): tools that read and change SLK tables, MPQ
  archives and maps, object data, string tables, triggers and the other
  map files.
- Models' animations in the viewer's **Animations** (Retera's): each
  one's name, frames, looping, move speed, rarity; one copied (every key
  of its frames with it), an empty one added, one deleted; its extents
  (one's, or all) measured from its frames (`editor::extents`: the
  vertices moved by their bones, the geosets shown, the radius about the
  box's middle as Blizzard's: on the game's 5003 unit animations a median
  0.4% off theirs, nine in ten within 5%); each an edit of the text.
- Models' texture animations (`TXAN`) drawn moving in the viewer (each
  layer's texture coordinates moved, turned, scaled, baked as the bones
  are) and edited in its **Materials**: a layer's animation, each
  track's keys (a rotation in degrees), interpolation, global sequence; a
  key at the frame shown; one added, copied, a scroll, deleted.
- Models' particle emitters in the viewer's **Particles** (Retera's
  particle editor): each `PRE2` emitter's rate, life, speed, variation,
  latitude, gravity, size, filter mode, texture and its cells, its three
  segments' colours, alphas and scaling, its flags; a field a track
  animates marked; one copied, a new one under a bone; and each `RIBB`
  ribbon's heights, alpha, colour, life, segments a second, cells and
  material, and each `LITE` light's kind, attenuation, colours and
  intensities (Reforged's shadows and falloff), and each `ATCH`
  attachment point's name (the game's names offered), parent, pivot and
  model, a new one under a bone (each of them deleted too: the nodes
  after it renumbered), and each camera's name, position,
  target, field of view, near and far (one taken from the view, looked
  through, copied, deleted, a new one where the view is), the same way
  (the panel **Effects**);
  each an edit of the text.
- Models: a `.mdx` opens in the **model viewer** (its first line the
  model's name and what's in it, as the World Editor's has the map's;
  the controls under it): drawn as the World
  Editor draws what a map places (its layers blended as the game does,
  its bones moving it, its particles; its textures looked up through the
  file's project), turned about with the mouse (left drag turns, right
  drag or Shift moves, the wheel nears, a double click shows all of it),
  any of its animations played, in any player's colour. The viewer
  follows the model's text as it is now (saved or not): an edit shows a
  moment after, a text that isn't a model is said over the last one
  drawn. **Open as Text** opens that text, its form MDL (as Retera's
  Model Studio and HiveWE read it; written back into the same bytes),
  and saving the text saves the model; **Open in Model Viewer** shows a
  `.mdl` (or the text) drawn. **Edit** (as Retera's Model Studio): the
  model as its file has it, every geoset, its vertices as points and
  its bones and helpers with lines to their parents; Q picks vertices (a
  box; Shift adds, Alt takes off; a click the nearest; Ctrl+A all,
  Escape none), W moves them in the picture's plane, E turns them about
  the view, R scales them (a drag each, shown as it goes), Delete
  deletes them with their triangles; the panel splits them off, puts
  team colour under them, makes their geosets' normals again or flips
  them, gives them to a bone; with **Bones** (B) it picks bones, and W,
  E, R move their pivots, the panel adds a bone (at the picked
  vertices' middle, under the bone picked), puts bones under another,
  deletes the picked ones (their vertices their parents', the nodes
  after them renumbered).
  **Animate**: an animation at a frame (its line; Left and Right step),
  the bones where they are then; Q picks bones, W, E, R set their
  translation, rotation, scaling keys at the frame (from their values
  there, in their parents' space, worked out by the viewer's process as
  the animation is), Delete deletes their keys there. **Materials** opens
  a panel at the view's right: each geoset's material, each material's
  priority plane and layers (filter mode, texture, alpha, unshaded,
  two-sided; a layer added on top or deleted; a material copied), each
  texture, each geoset's visibility (animating: shown at the frame, a
  key there, its keys in the animation listed, one deleted; else all
  through), each
  texture (its file, or the game's replaceable one: team colour, glow,
  cliff, trees; its wraps; one added; one not found in red). An
  animation played is smooth: baked 60 times a second (`viewer::RATE`)
  and drawn between its two frames about the time (`objects.js`, the
  World Editor's too); still, the frame shown is worked out exactly
  (`anim::Rate::At`: the animation's keys about it). **View** (as
  WhiteoutFlakes' viewer has): the grid, the particles, the bones, the
  attachments and events named where they are (an event lit about its
  frames), the collision shapes; the model's own camera (a portrait's);
  how fast it plays, a non-looping animation held at its end or played
  round; the game's light of a tileset's day (its tilesets from the
  game, its time, the day going round) rather than the view's own. **Layers** (WhiteoutFlakes' tracks): animations
  played over the one shown, each its weight, the bone it's on (and
  what's under it: an attack on the chest over a walk), going round or
  held; mixed as the bones are worked out (`anim::Layer`: translation and
  scaling between, rotation the nearer way round), so the view, its
  still frames and its skeleton all have them; off while editing or
  animating. The events' sounds (View's Sounds, its volume): an `SNDx`
  event (`SNDxDFOO`) is its code's row of the game's
  `UI\SoundInfo\AnimLookups.slk` and `AnimSounds.slk` (its files, volume,
  pitch and its variance), played as the animation passes its frame
  (`viewer::SOUND`: the file read as the game finds it, `.flac`, `.wav`
  ...; WebAudio). The tileset (View) gives a tree's and a cliff's
  replaceable textures as the World Editor has them: a tree's (31 on) a
  destructable's `texFile` of that `texID` (`Units\DestructableData.slk`:
  the tileset's own first), a cliff's (11) its tileset's cliff type's
  (`TerrainArt\CliffTypes.slk`). Graphics (View), as Reforged's setting: the file as it
  is, or the game's SD or HD model of its name (the longest end of its
  path the game has: `Units\Human\Footman\Footman.mdx`), its textures of
  those files too; shown, not edited (Edit and Animate go back to the
  file). **Frames** (its own button, Shift+R; WhiteoutFlakes'
  capture, for previews): a frame set over the view (dragged, its edges
  and corners; nothing cut by itself, as effects fly far), the animation
  recorded inside it from its start at a frame rate (1 to 60), at the
  view's pixels times a scale, multisampled as the view is, round the
  model at 1, 4 or 8 angles, transparent or not: an animated WebP with
  its transparency (lossless or 90/75%: the page encodes each frame, the
  extension makes them an animation, `animatedWebp`), or PNGs, a sheet
  (a row of each angle) or a GIF (`editor/src/capture.rs`,
  `viewer::PACK`). The bar's buttons are icons, named in their tooltips. The MCP
  server's `mdx_frames` records the same way: it asks the extension
  through its bridge (`bridge.js`: a local socket, `WC3_BRIDGE` or
  `bridge.json` in its storage), which opens the model beside, sets the
  animation, the camera and the frame, records and closes it again. **Export**: a glTF binary (`.glb`: geosets,
  materials with their textures as PNGs, the skeleton with the
  attachments named, the skin, every animation; `editor/src/gltf.rs`),
  or a Reforged model saved as classic (version 800,
  `mdx_rs::convert::to_classic`) with its textures beside it as BLP
  (`editor/src/classic.rs`: 1024 a side at most, their paths from the map's
  root folder it's written in, an HD layer's team colour (its ORM's alpha)
  a team colour layer under its diffuse), or a classic model in
  Reforged's format (1100, the legacy shader, as Blizzard keeps its
  classic models there); what was left out said. A
  texture not in the game's files is looked for beside the model. Each is an
  `mdx-rs` operation done by the viewer's process on the text, whose changed lines are replaced: the
  view draws the text again, VS Code's undo takes it back, saving saves
  the model. The work is `wc3 model`'s (`editor/src/viewer.rs`), one
  process for the window; a `.mdl` is the language `mdl` by
  itself. Both highlighted by the server (sections and key blocks,
  fields, flags and values, numbers, strings, comments) and checked: what
  stops the text being a model is an error at its line, and such a text
  isn't saved. **Convert Model (MDX ⇄ MDL)** (the editor's title bar,
  the explorer's menu) writes a `.mdx` as the `.mdl` beside it and a
  `.mdl` (as it is now, saved or not) as the `.mdx`.
- **Explore the Game's Files** (a `wc3.bni`'s menu, the palette), as
  WhiteoutFlakes' storage explorer: a project's game files (its game
  folders' archives or Reforged's storage, its roots; the SD or HD ones)
  as folders of tiles, each texture and model pictured as it comes into
  view (a texture made small by the viewer's process, a model drawn by
  the page with the model viewer's renderer, cut to what it draws), a
  search over every name (`*` any letters). A file opens read-only
  (`wc3game:`, the game's files as a file system: a model as MDL in the
  model viewer, its textures and SD or HD found as for the project's own;
  a texture in the texture viewer), and is copied into the project to be
  changed (`viewer::LIST`, `READ`, `THUMB`).
- JASS syntax highlighting (`.j`, `.pld`, `.ai`): comments, string/rawcode
  literals, bracket matching, indent-on-keyword rules for
  `function`/`if`/`loop`/`globals` blocks.
- Zinc syntax highlighting (`.zn`): keywords, declarations, line/block
  comments, literals, operators, brace-based indentation.
- Lua (`.lua`, the Warcraft III Reforged script language; VS Code's
  built-in Lua grammar plus our icon) and AngelScript (`.as`, own grammar):
  semantic highlighting and diagnostics from [`lua-rs`](https://github.com/WarRaft/lua-rs) /
  [`as-rs`](https://github.com/WarRaft/as-rs).
- Semantic highlighting for all four languages, using VS Code's standard
  token types and modifiers: functions and natives (`defaultLibrary`),
  parameters, locals, globals and constants (`readonly`), types and
  primitives, libraries (`namespace`), structs, interfaces, methods,
  fields (`static`), assignments (`modification`), plus keywords,
  literals, operators and comments. It works on half-typed code too,
  because classification runs on an error-tolerant token stream rather
  than the AST.
- Per-file dialects. A `.j` file is vJASS unless its settings turn it
  off: the project's `[vjass] enable=0`, or a header's `// @vjass.enable=0`
  (see the repository README, "Languages"). A vJASS file gets vJASS
  keywords, `/* */` comments, and `//! zinc` … `//! endzinc` blocks,
  which are parsed, linted and highlighted as Zinc with file-accurate
  positions. One project can mix both.
- BNI (`.bni`, including `wc3.bni`; the game's BNI `.txt` files by name,
  `HumanUnitFunc.txt`, `WorldEditStrings.txt`, `TriggerData.txt` ...; a
  map's `war3map*.txt`) via [`bni-rs`](https://github.com/WarRaft/bni-rs):
  semantic highlighting, syntax errors and lint.
- Projects: a `wc3.bni` file marks a project root and holds its settings,
  such as the default JASS dialect. Every file of the project is analyzed,
  open or not, so its problems are listed right away (see the repository
  README).
- `wc3.bni` paths: `game=`, `sources=`, `exclude=` and `root=` complete from the disk as you
  type, and each folder along a path is a link that reveals it.
- Maps: the scripts inside a `.w3x` / `.w3m` that's a project's `[map] root=` (or that its `[code] sources=` matches) are project
  files too (`war3map.j`, `war3map.lua`, ...), analyzed and searchable
  like any other.
- A map file opens as a page of what the game's lobby shows of it: its
  `HM3W` header (the name, in the game's colours, the players, the
  flags), all the game reads of a map until it's started (the rest of
  `war3map.w3i` then, and the players and forces as its script's `config`
  sets them). It counts the map's files without a name (a protected map
  drops or falsifies its `(listfile)`); **Restore (listfile)** (on the
  page, or the Explorer's menu of a map or a map's folder) finds their
  names again (`storm_rs::archive::names`: what the map's files mention,
  the game's names, what the nameless files say) and writes them as its
  `(listfile)`, safely as any change to a map; the names found are listed
  on their own, with how many files are still without one. **Deep
  search** tries every string the map's files hold with every extension
  a file may have too (slower; a path the script builds or hides isn't
  found). A map's folder and the search take the names of every layer of
  its project as one listfile (the game's archives' listfiles, the root
  folders' files): a file moved out of the map into a root folder names
  its twin left in it, so a map can be emptied of the files that have a
  name, keeping the rest.
  **Convert to Folder** (on the page, or the Explorer's menu of a map or
  a map's folder) writes the map's named files into the folder beside it
  (`A/Map.w3x` into `A/Map`; a folder there that isn't empty: written
  over, or another place), and its project takes that folder as its root
  in the map's place; while some of its files have no name the map stays
  a root under the folder, for them, unchanged. With every file named it
  has nothing the folder hasn't: it's moved to the trash, out of the
  roots (and of the workspace's folders).
- Maps as folders: **Open Map as Folder** (in the Explorer's context
  menu of a `.w3x` / `.w3m`, on the page a map file opens in, or from the
  WC3 Maps list) adds the map to the workspace as a folder. Its files are
  then listed, opened, edited and saved, copied, dragged in from disk,
  renamed and deleted like any others, written into the map itself. A
  `war3map.j` the game doesn't run (there's a `Scripts\war3map.j`) is
  dimmed. The game's `.mpq`s and maps whose layout can't be written
  (some protected ones) are read-only. Search (Ctrl+Shift+F, Ctrl+P)
  doesn't look inside maps: VS Code only offers that to its own file
  systems.
- New Project… and New Project from Map…: a `wc3.bni` that says what
  each section is for, the folders it names; from a map, the map kept
  as the root or made a folder.
- Every window's buttons (the image viewer, the World Editor, the
  model viewer, SLK tables, triggers, AI, storage, a map's page …) have
  one kind of tooltip: the name, the key, what it does (VS Code's
  webviews show no `title`); most have a key (`webview/kit.js`).
- Pictures: every image (on disk or inside a map) opens in one viewer:
  the game's textures — `.blp` decoded with
  [`blp-rs`](https://github.com/WarRaft/blp-rs), every kind Warcraft III
  and World of Warcraft use (JPEG, palette, DXT1/3/5, raw), `.dds`,
  `.tga` — and PNG, JPEG, GIF, WebP, BMP, TIFF, ICO and PSD. Pick a mip; show RGBA, RGB or the alpha alone, on a checkerboard,
  black or white; zoom (Fit, 1:1, +/−, Ctrl/Cmd + wheel, keys `0` `1`
  `+` `-`, `[` `]` for the mips), read the pixel under the cursor, save
  the mip as PNG. It reloads when the file changes. A pathing map
  (`.wpm`) and a shadow map (`.shd`) open there as pictures.
- As Icon (the viewer's): every icon set's variants of the picture
  (classic's BTN, DISBTN, PASBTN …, Reforged's, the project's own sets
  from the icons folder), the set and its parameters picked there and
  written into the picture's `.bni` of the same name.
- Grid Cut (the viewer's, G): a sheet of icons cut into cells — the
  grid over the picture, its lines dragged by their triangles (the first
  the offset, the others the cell's size), guessed first, the cells
  beside it, empty ones left out — saved into a folder as PNG, BLP or
  TGA; Grid Cut… in the Explorer on any sheets and folders.
- Edit (the viewer's): crop to a part you drag, trim, make square,
  rotate, flip, resize (powers of two, 64/128/256), undo/redo; saved
  into the file in its format or as another.
- Remove Background (the viewer's: the picture cut as you set it — the
  network, how strict, a hard edge, a sticker's outline — redrawn as you
  move a slider, then saved; or the Explorer's on pictures and
  folders, with those settings): each written without its background beside it
  (`.nobg.png`) by a network you pick (U2-Net, IS-Net, BiRefNet, BEN2 …
  or your own `.onnx`), on your machine: ONNX Runtime and the network
  downloaded once, their hashes checked; WC3: Background Removal
  Networks… downloads, updates, deletes and picks them.
- Convert Images… (the viewer's Convert…, or the Explorer's menu on any
  number of pictures and folders): each picture written beside itself as
  BLP (JPEG at a quality, every mip or as many as asked), PNG, TGA or
  JPEG; what's already there written over or skipped, asked once; with a
  progress that can be cancelled.
- File icons: every kind of Warcraft III file has its own, in one style
  (`icons/`, see `icons/README.md`): scripts, data tables, object data,
  a map's parts, maps and campaigns, images, models, sounds, replays.
- Object data: a `.w3a`, `.w3b`, `.w3d`, `.w3h`, `.w3q`, `.w3t` or
  `.w3u` (on disk or inside a map) opens as text, in BNI, with
  highlighting and live errors, and saving writes the file back. Every
  file goes to text and back to the same data (but the `end` ids, which
  the game doesn't read and saving writes as 0). With the project's
  `game=` folders, each field gets its World Editor name and type as an
  inlay hint (shown, not part of the text; asked for the lines in view
  only), and the fields are checked against the game's metadata as you
  type (types, limits, unknown fields, levels, whose field it is), with
  quick fixes. Hovering over a field shows its name, type, limits, levels,
  data column and whose field it is.
- String tables (`.wts`, `war3map.wts`): highlighting of headers, numbers,
  comments, text and color codes (`|cffff0000`, `|r`, `|n`), with live
  errors. Hovering over `TRIGSTR_<n>` in any file of a map shows the
  string's text, in its colors, and what uses it.
- SLK tables (`.slk`): open as a table to edit: frozen header row and
  column A, find, keyboard editing, copy and paste. **Open as Text** (title
  bar) shows the highlighted text with live errors, **Open as Table** goes
  back. Both are the same document.
- Triggers of their own (`.trg`, one trigger per file, its folder its
  category) open as World Editor shows them: Events, Conditions and
  Actions as the editor's phrases, blocks of if/then/else and loops, a
  disabled line dimmed. Turn lines on or off, delete, move (Alt+Up/Down
  or drag), copy, cut and paste them, and edit the name, comment,
  Enabled and Initially On. **Open as Text** and **Open as Trigger**
  switch; both are the same document.
- A map's GUI triggers (`war3map.wtg`) open the same way, with the tree
  of their categories, triggers and variables on the left: pick a
  trigger there and edit it as above; make, rename and delete
  categories, triggers and variables (globals, as World Editor's), and
  drag triggers between categories; custom script is one line there,
  as World Editor's; saving writes `war3map.wtg`.
  **Open as Text** and **Open as Triggers** switch; **Extract
  Triggers…** takes them out as `.trg` files.
- Symbol navigation across the whole project, in every language: go to
  definition, find references, hover with the declaration, outline, go
  to symbol in workspace, and rename (F2), which refuses with a reason
  when the rename wouldn't be safe, and asks before changing files
  inside maps (Rename, Rename Outside Maps, Cancel). Parameters and locals resolve within their
  function; everything else across all project files.
- Formatting (Format Document, Format Selection) for JASS, vJASS, Zinc
  and AngelScript that only moves lines left or right to their level:
  no line is ever added, removed or joined, so line numbers stay.
- Live diagnostics: parse errors and lint warnings
  shown in the Problems panel as you type, with quick fixes where a rule
  offers one (Remove empty 'else') —
  - JASS via [`jass-rs`](https://github.com/WarRaft/jass-rs): duplicate declarations, unused
    locals, `loop` without `exitwhen`, missing `return`, ...
  - Zinc via [`zinc-rs`](https://github.com/WarRaft/zinc-rs): duplicate libraries/members/
    locals, unused locals, `while (true)` without `break`/`return`,
    `break` outside a loop, empty `if`/`else`, missing `return`, ...
- The map's other parts as text, checked as you type and written back on
  save: cameras (`.w3c`), regions (`.w3r`), sounds (`.w3s`), the
  terrain's header (`.w3e`), map info (`.w3i`), the custom script
  (`.wct`), GUI triggers (`.wtg`), imports (`.imp`), minimap icons
  (`.mmp`), placed doodads and units (`.doo`).

- The World Editor, its beginning: **Open World Editor** (the button
  over a `wc3.bni` beside Build, its Explorer menu, the palette, or a
  project in the **WC3 Editors** list beside WC3 Maps) opens a page for
  the project's map, one per project (across windows too), with the
  map's name, size and tileset, and its terrain: ground textures with
  their variations and blends, heights, animated water by depth,
  boundaries, cliffs and ramps (the game's models), doodads,
  destructables, units and items in their models (a click picks one and
  says what it is, with its regions); the pathing, regions, cameras and
  bounds over it, each a button, and a minimap; right drag moves, Ctrl +
  right drag turns, the wheel zooms, G shows the grid. The terrain is
  edited with brushes (raise, lower, plateau, smooth, texture, cliff
  level, water), undone and redone, and saved where its file came from
  (Ctrl+Z, Ctrl+Shift+Z, Ctrl+S); doodads, destructables, units and
  items are placed from a palette with a search and icons, dragged,
  turned (Q, E), deleted, and saved the same way; regions are drawn,
  moved, resized, renamed and deleted, and the pathing painted. Its
  process (`wc3 editor`) reads the map through the project's roots and
  works out everything drawn. A text form of war3map.doo,
  war3mapUnits.doo or war3map.w3r open beside it is in step with it both
  ways; what changes on disk is read again; the pathing is made again on
  every save. Models play their Stand, their particles (with their
  tails) and ribbons too (the Animate button). Its light is the game's
  day and night (a time of day, or the day going round), with the map's
  shadows and fog. Its Map… panel makes the map bigger or smaller and
  sets its playable area, its tiles (the tile setter) and their pathing
  (the tile pather) (the repository README, "World Editor").

## Architecture

All language logic lives in Rust; the extension is a thin shell with no
dependencies besides the VS Code API.

- `../server`: the `wc3-server` binary, over a library (`wc3_server`) that
  other tools such as `wc3-mcp` use too. It wraps `jass-rs`, `zinc-rs`,
  `lua-rs`, `as-rs` and `bni-rs`, all built on the shared
  [`parser-rs`](https://github.com/WarRaft/parser-rs), so one code path
  turns their errors and lint into diagnostics.
- **Protocol.** stdio, binary, the same framing both ways:
  `u32 body length | u8 kind | body` (little-endian fields, length-prefixed
  UTF-8 strings). It's specified in `server/src/protocol.rs`;
  `protocol.js` is its JavaScript twin. Unknown kinds are skipped, so
  either side can add messages.
- **The editor only reports**: workspace folders (`init`), and what
  happens to documents: `open`, `edit` (incremental changes), `lang`
  (language changed, text kept), `close`. It never asks for anything.
- **The server keeps every project file in memory**, open or not, and
  answers each change with one `file` message per affected file:
  everything it knows about it at that version (diagnostics, plus semantic
  tokens for open documents). Project files that were never opened are
  reported too, so their problems show up right away. A burst of edits
  is analyzed once. It sends the token legend first, and watches the disk
  itself (`notify`): source files and `wc3.bni`.
- **Ids.** A document is identified by its path on disk (`fsPath`) when
  it's a file, so it matches the files the server finds itself, and by its
  URI otherwise.
- **Textures.** The viewer (`webview/texture.js`) reads the file through
  VS Code (so a map's file system works too) and sends its bytes in a
  `texture` message; the server decodes it with `blp-rs` (decoding only,
  no C code, so cross-compiling is unaffected) and answers with the
  header and every mip as RGBA.
- **Object data.** A `.w3a` ... file opens through the `wc3obj:` file
  system, at the file's path: reading it reads the file (through VS Code,
  so inside maps too) and has the server convert it to text (`objects`
  message), and writing it has the server convert the text back, then
  writes the file. The text's language is the file's (`w3a` ...), which
  the server reads as BNI; the text is opened with the file's path, so
  the server reads it with the file's project and its game.
- **SLK tables.** The table is a custom *text* editor (`wc3.slkTable`,
  priority `default`, so a `.slk` opens as the table): the document stays the
  text. The page (`webview/slk.js`) draws the grid on a canvas, only what's
  in view; the sheet comes from the server (`QUERY.SLK_TABLE`), and a
  written cell goes back as text edits (`QUERY.SLK_SET_CELL`) applied as a
  workspace edit, after which the page gets the new sheet.
- **Triggers.** The view of a `.trg` is a custom text editor too
  (`wc3.trigger`, priority `default`: the view opens first). The page
  (`webview/trg.js`) draws the tree the server reads from the text
  (`QUERY.TRIGGER_VIEW`), and every operation goes back as one edit of
  whole lines (`QUERY.TRIGGER_EDIT`), with the line to select after it.
  A `.wtg`'s text opens in the same editor (`wc3.wtgTriggers`, priority
  `option`; `wc3.objects` opens the file's text in it), with
  `webview/wtg.js` drawing the map's tree beside: the queries carry
  which trigger is picked, and the server cuts it out of the text and
  puts it back.
- **Restored tabs.** `wc3obj:` and `wc3map:` exist only while the
  extension runs, so it activates on them (`onFileSystem:wc3obj`,
  `onFileSystem:wc3map`): a tab of either that VS Code restores after a
  reload opens instead of failing with "no file system provider".
- **Queries.** Only what depends on the cursor is asked (`query` →
  `answer`): definition, references, hover, document and workspace
  symbols, rename, answered from the server's symbol index after every earlier
  change is analyzed.
- **What the server is busy with.** The server's model is one thread, so
  while it loads projects, reads maps or analyzes files every request
  about code waits; a map's folder in the Explorer and a texture are
  answered on a thread of their own (`serve_files` in
  `server/src/server.rs`), so the Explorer lists every folder at once.
  A workspace folder with a project is badged `W3` in the Explorer (VS
  Code gives an extension no folder icons of its own), dimmed while the
  server loads it and yellow once it has: the answer to a query sent
  after the folders (`QUERY.LOADED`, which the server doesn't know and
  answers empty, after everything before it is analyzed;
  `loading-badges.js`). Work that may take long holds a step
  (`server/src/status.rs`: a guard, the steps nest); a thread of the
  server sends the steps (`status`, kind 134) when they change, only for
  work that has lasted 300 ms. The status bar shows the innermost step
  and how long the work has gone on, its tooltip every step and how many
  requests wait (`server-status.js`); the output **WC3 Server** (WC3:
  Show Server Log, or a click on the item) logs each piece of work and
  each step that took a second or more, with the server's stderr.
- `extension.js` applies diagnostics as they arrive and serves
  highlighting from the last tokens received. If VS Code asks for a
  version the server hasn't answered yet, it waits for that answer (up to
  a second). The server exits when its stdin closes.

This is otherwise a fresh extension — it does not share JASS-parsing code
with the older `JASS-Tree-sitter-Rust` extension (only the TextMate
grammar, language configuration, and file icon were carried over from it,
verbatim).

## Running it locally

```sh
# 1. Build the backend (quick, host-only, for iterating)
cd ../server && cargo build

# 2. Open extension/ in VS Code and press F5
#    (Run and Debug → "Extension Development Host")
```

The extension ships one binary per system, `wc3` (`../cli`), with a mode
a run: `wc3 server` is the language backend, which the extension spawns;
`wc3 mcp` the MCP server, which `registerMcp()` registers with VS Code as
the `wc3` MCP server definition provider. `serverBinaryPath()` in
`extension.js` looks for it in this order:
1. `./bin/wc3-{macos,linux,windows.exe}` — the packaged, cross-compiled
   binary produced by `server/build.sh` / `server/build-mac.sh` (same
   naming as the older `JASS-Tree-sitter-Rust` extension's own `bin/`).
   It lives inside `extension/`, because `vsce` only packages files under
   the folder that holds `package.json`.
2. `../cli/target/release/wc3`
3. `../cli/target/debug/wc3` — the plain `cargo build` output in `cli/`.

### Producing a packaged binary

One-time environment setup — installs the cross-compilation toolchain
(rustup targets/components, `jq`, `mingw-w64`, `musl-cross`):

```sh
cd ../server && ./build-conf.sh
```

Then, either:

- `./build.sh` — ported from the older extension's own `build.sh`.
  Cross-compiles a universal macOS binary plus Linux (musl) and Windows
  (gnu) builds of `wc3` (`../cli`: the server, and `../../wc3-mcp`, which
  must be checked out next to this repository) into `extension/bin/`. See `server/.cargo/config.toml` for
  the linkers it expects.
- `./build-mac.sh` — quick host-only debug build of `wc3` (current Mac
  target only) into `extension/bin/`, for local iteration without the full
  cross-compile.

```sh
cd ../server && ./build.sh       # full cross-compile
cd ../server && ./build-mac.sh   # quick local mac build
```
