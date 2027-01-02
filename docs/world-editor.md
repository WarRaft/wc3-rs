# World Editor

The map's world (terrain, cliffs, water, doodads, units, regions, cameras,
pathing, sounds, info, object data, triggers) seen and edited in a VS Code
page, as World Editor (WE) shows it. The process is `editor/`, the page
`extension/world-editor.js` and `extension/webview/editor/`.

References for *what* to compute (none of their code is taken as is):
[HiveWE](../../HiveWE-main) (C++, Qt, Vulkan: tile variations, cliff meshes,
water colours, camera), Retera's Model Studio (billboards, highlights, geoset
colours), Waric (how the game reads cameras and heights); over them all
worldedit.exe and Game.dll 1.26a, by address where they were read.

## Code

`editor/` is the lib `wc3_editor` over `wc3_server`'s project model, run as
`wc3 editor`. Each module's header says its rules.

| Topic | Rust (`editor/src/`) |
|---|---|
| The open map, undo (`Snapshot`), dispatch | `session.rs`, `lib.rs`, `protocol.rs`, `lock.rs`, `commands.rs` |
| Terrain | `tileset.rs`, `terrain.rs`, `textures.rs`, `cliffs.rs`, `specials.rs`, `edit.rs` |
| Things | `types.rs`, `placed.rs`, `groups.rs`, `symmetry.rs`, `brushes.rs` |
| Over the map | `overlays.rs`, `picture.rs`, `light.rs` |
| Made on a save | `pathing.rs`, `minimap.rs`, `shadows.rs` |
| The map itself | `resize.rs`, `tiles.rs`, `newmap.rs` |
| Data | `objdata.rs`, `constants.rs`; the game's models and icons to choose from `gallery.rs` |

Models are `../mdx-rs`'s (`mdx_rs::view`: `view.anim.rs`, `view.particles.rs`,
`view.lights.rs`), CASC `../casc-rs`'s.

The page: `editor.js`, `camera.js`, `terrain.js`, `objects.js`,
`particles.js`, `light.js`, `overlays.js`, `handles.js`, `keys.js`; panels
`mapinfo.js`, `constants.js`, `objecteditor.js`, `thinglists.js`,
`mapsettings.js`; the trigger editor `webview/triggers.js`.

## Rules

- **Rust does the work, the page draws.** A process per project (`wc3 editor
  --project <root>`) holds the map: reads every file through `game::Lookup`,
  decodes textures and models, works out what's drawn and applies every edit
  (brushes, placement, undo). The page (WebGL2) uploads what it's sent and
  sends back input; it never edits the map.
- **The editor protocol** (`editor/src/protocol.rs`, its JS twin
  `protocol.js`: keep them in step): `server/src/protocol.rs`'s framing, its
  own kinds. The extension passes frames as bytes without reading them: big
  arrays go with no JSON.
- **One project, one map, one editor,** across VS Code windows too (an OS file
  lock keyed by the project path: a crash leaves none; a second window says
  where it's open). Reopened just after closing, it waits for the old process,
  then retries 5 s before saying another window has it.
- **The files are the truth** (the files the build reads). An edit is written
  to the layer the file comes from (a folder root's file, inside a map root).
  A file no root has isn't written anywhere by itself: the editor asks where
  (`Missing`, `SaveInto`: the first root, another, or a folder or map made a
  root in `wc3.bni`). A project with no root or no `war3map.w3e` is asked a
  root the same way, or a new map is made in a folder root (in development a
  map is files).
- **In step both ways with text forms and the disk** (decided with the user):
  an open text form and the editor are one, the text is the truth.
  - The editor says which pieces have one (`Follow`); typed text comes in
    (`Text`, debounced; an undo; an error said, nothing taken); its changes go
    out to the document (`TextOut`: then the document holds them unsaved); its
    Save has VS Code save those documents (`SaveDocs`) and writes the rest. An
    echo is ignored.
  - The process watches the roots (`notify`, 200 ms) and takes in each changed
    piece that has no editor changes; one that has is kept and said (Reload
    drops them). Its own saves aren't changes (bytes hashed). Page frames
    during a gather wait their turn.
- **Derived files are made again on every save** that changes their inputs
  (see [Derived files](#derived-files)); MCP `map_derive` does the same.
- **Heights the camera looks at depend only on where and how far,** never on
  time: nothing drifts after a move; over the same place it's the same.
- **A drag never goes on by itself:** a button released outside the page is
  released on the next move without it or on focus loss.
- **The view of each map is kept** (layers, camera, time of day, minimap
  place, windows' places) in `globalState` by project folder, plus its own
  copy this run (`globalState` updates late).
- **The editor's own aids are never in the map:** `groups.bni`,
  `symmetry.bni`, `brushes.bni` beside `wc3.bni`, written at once, no Save;
  the file goes with its last entry.
- **MCP tools where they make sense:** what the editor computes that an
  assistant can use without the page becomes a `wc3 mcp` tool over the same
  Rust code.
- **Each step ends working:** built, tested (Rust tests on `../maps`, an e2e
  step). Only the work in hand has an e2e step (`extension/e2e/suite.js`).

## The page

- **Opening:** the **WC3 Editors** view beside WC3 Maps (every project, open
  or not; a click opens or shows, the menu closes); **Open World Editor** over
  `wc3.bni` (beside Build), its Explorer menu, the palette. Closing the panel
  ends the process; a crash is said with a way to reopen.
- **Bar:** the map's name (size, tileset, author); icon buttons with the
  page's tooltips (name, key, what): undo, redo, history, save, reload, Test
  map, the windows (Tools, Brush, Map, Triggers, Info, Constants, Interface,
  Objects), layers, time of day (dragged while the day runs, it continues from
  there), controls (F1), Donate. Under the view: what was said, and the game's
  X, Y, Z and cell under the mouse. `ResizeObserver` follows the page size.
- **Windows:** one open at a time (its button lit, a second click or the cross
  closes); Tools and Map on the right 12 px in, the rest over all of it 12 px
  in; none at first; a panel closing itself unlights its button. The brush's
  and the selection's windows are apart from these.
- **Tool strip** under the bar: Select first, then the
  terrain (one button), placing a button a kind (units, items, doodads,
  destructables), regions, cameras, sounds, symmetry; then the brushes saved.
  The panel (A) has only the tool's settings. Esc lets any tool go (Select).
- **Minimap:** top left at first; left button held moves the camera there;
  right drag moves the minimap within the view.
- **Custom only (N)** (`onlySwitch`, `kit.js`): wherever a list mixes the
  map's own with the game's, a switch shows its own alone, with how many what's
  searched has: the object palette, the object editor (Changed only beside it;
  both: either) and its id picker, a trigger parameter's objects (`choices`:
  `true` after one the map adds), the sound files (a root gives them);
  Gameplay Constants and Game Interface have Changed only. A new such list gets
  it too.

### Camera

- Right drag and the arrows move it (the map follows the mouse both ways),
  Ctrl + right drag or a middle drag turns it, the wheel zooms, Page Up /
  Page Down raise and lower it (kept as it's moved, the camera never under the
  ground), Home shows all of the map. WASD doesn't move it: those letters are
  World Editor's.
- A trackpad (`webview/gestures.js`, the model viewer's too): a pinch zooms
  1:1, two fingers move, with Alt turn; told from a wheel by `wheelDelta`'s
  notches; the setting `wc3.view.scroll` when that's wrong.
- **The game's view** (Ctrl+Shift+C as WE's, the command
  `wc3.editor.gameView`: the key is VS Code's external terminal's otherwise):
  the game's angle, turn and distance over the same place (`gameView`,
  `MiscData.txt`'s 304, 90, 1650).
- **Two cameras,** Game camera (C) switching. The game's looks at the ground's
  height there (HiveWE's and Waric's `interpolated_height` /
  `CM_GetHeightAtPoint`, unsmoothed; a cliff a jump). The developer's (default)
  looks at the heights convolved with a Gaussian of deviation distance / 8,
  read from a pyramid (`HeightPyramid` in `terrain.js`; within 7% of a true
  Gaussian of a step), never below the ground at the eye: its steepest step a
  cell is about a tenth of the game camera's. A given height (a thing looked
  at, a camera looked through) is kept till the camera moves.
- **Field of view:** the game's horizontal fov made the picture's height as
  the game does, 2 atan(tan(fov/2)/1.66) (45.8° for WE's 70; Waric's reading;
  HiveWE used 50° high). Roll turns the picture clockwise (Waric).

### Keys

- Every action with a key, or without one yet, is in `editor.js`'s `ACTIONS`
  and `TOGGLES` (its id, its own keys, what it does); a new one goes there,
  never by a `keydown` of its own.
- What the person changed (the controls' window's page Change keys) is VS
  Code's setting `wc3.editor.keys` (ids to keys, only those changed): one for
  every map and window. A key of another action's is asked about, never taken
  in silence. Esc and what's held with the mouse (Shift, Alt, Ctrl) aren't
  changed.
- Keys are by their place on the keyboard (`KeyboardEvent.code`), so any
  layout does. The page has a press first and keeps it from VS Code (a listener
  on the document: VS Code's is on the window); `package.json`'s are for when
  the page hasn't the focus, and give the key (`wc3.editor.key`), not the
  action.
- The page says a key by `data-action` (a tooltip) and `data-keys` (text),
  never written out.
- **The controls** (F1: the command `wc3.editor.controls`, so VS Code's
  palette doesn't open over it): every key and what's done unseen, by part; a
  new key or a hidden rule goes there too.

The defaults are World Editor 1.26a's where it has them, read from
worldedit.exe's table (28-byte records at file offset 0x3afc20: command, 1,
key, modifiers 1 Shift 2 Ctrl):

| Keys | What |
|---|---|
| Space, T D U R M | select; its palettes: terrain, doodads, units, regions, cameras |
| A, Enter | the palette, the properties |
| P S L F B G C | its layers: pathing, shadows, lights, fog, bounds, grid, game camera |
| V | the game view: the map as the game shows it (`GAME_VIEW`: its layers' switches held till it's off) |
| Ctrl+R, Ctrl+M | regions, cameras shown |
| Ctrl+1 … 6 | brush size 1 2 3 5 8 12 (12 and its key ours) |
| Ctrl+F9, F4, F5, F6 | Test Map, triggers, sounds, the object editor |
| Ctrl+D, O, Ctrl+U, I, N, K, J (ours) | doodads, destructables, units shown; the selection's window, Animate, click helpers, Collisions |

The Ctrl and F ones are bound in `package.json` over the editor too: VS Code
has them.

## What's drawn

### Terrain and water

- **Ground:** textures by `TerrainArt\Terrain.slk` (never a hardcoded list),
  sent once and cached; a tile up to four layers with variations (HiveWE's
  `get_tile_variation` and blend order; a tile `u32` texture | cell << 16,
  flags: cliff, ramp's ground or side); corner heights with the layer's;
  `texelFetch`, a quad per tile instanced. Seen through as in the game
  (1.26a `Terrain_DrawTiles` 0x6F751D20, and its picture): the map's first
  tile never, its alpha not read; the others blended by theirs, under 4 of 255
  nothing, not even depth; cliffs too. What the editor lays on the ground is
  drawn there after the things (`drawMarks`), hiding nothing. In HD a ground or cliff texture is
  its `_Diffuse.dds` first.
- **Water** at its height, colours `TerrainArt\Water.slk`'s by depth times the
  map's own (`war3map.w3i` flag 0x10000, Game.dll 0x6F752AB0). Boundary and
  blight are shown.
- **Cliffs:** models `Cliffs<ABCD><n>.mdx` in the type's `cliffModelDir`, a
  variation the game's files have (no table); drawn instanced, a quarter turn,
  each vertex lifted by the ground between the corners under it; no ground
  under.
- **Ramps** as the game has them (Game.dll 1.26a; HiveWE's rule left slits):
  `w3e_rs::ramps` tells each point's part, its rise (1/2, where two meet 1/4 or
  3/4 of a layer) and each cell (`Ramps::cell`): the ramp's own is ground; at
  its sides a `CliffTrans` model of the table's 16 shapes over two cells; no
  such shape: ground.
- **A corner with no cliff texture (15):** `terrain::cliff_texture_at`, as
  worldedit.exe 0x577F90: its cell's, those around, else the first.

### Things placed

- **A type's fields** come from the game's tables and `ItemFunc.txt`, the
  map's object data over them by the metadata's keys; since 1.32 art is from
  the skin files (`DoodadSkins.txt`, `UnitSkin.txt`: `file`, `numVar`, `vertR`
  lists; `file:hd` with HD).
- **The model** as HiveWE finds it (`placed::model_of`; `placed.rs`'s header).
  A `.mdx` not found is the `.mdl` of its name. Textures are ≤ 256; team colour
  is the average of `TeamColor<nn>.blp`. Geosets hidden at `Stand`'s start are
  left out.
- **Tint:** the map's `vertR`/`G`/`B` by variation (`vertr01` …; version 1
  `dvr2`).
- **One-sided:** a layer is one-sided but with 0x10, as the game: a room's
  walls seen through from outside, a mirrored thing (a negative scale) inside
  out.
- **How a thing stands** (`placed::stand`): of its model's animations with
  `Stand` in their name the one with the most of the unit's `animProps`
  (`uani`) and the least besides: one `HumanTower.mdx` is the Scout, Guard,
  Cannon and Arcane Towers; a sea turtle isn't in its `Stand Swim`, a lumber
  mill not in its `Stand Work`.
- **Tilt** (`placed::tilt`): `maxPitch` and `maxRoll` below 0 are a fixed turn
  (`maxRoll=-180.64` is a wall laid down as a floor, 3π/2), above 0 the most it
  leans with the ground. A doodad's and a destructable's are in **radians**
  whatever World Editor's names say, so the tables' 10 limits nothing; a unit's
  in degrees, and a unit without `elevPts` doesn't lean (tried in 1.26a on a
  slope of 45°: limits 10, 0.17, 1.5, 40, 20, -30). Applied after the stretch; turned `Rz·Ry·Rx` (`placed::turn`, the
  page's `placeTurn`, instance floats 16–17).
- **Start locations** are WE's own model (`[WorldEditArt] StartLocation`,
  `placed::world_edit_art`) in the player's colour (HiveWE omits them); random
  things WE's question mark ([Doodads and
  units](map-files.md#doodads-and-units)).

**Scale.** The game scales along the map's axes, after the turn (`S · R · v`,
its tilt too; tried in 1.26a at 0, 45, 90° and with `maxRoll`): at 45° a scale
of 3, 1 skews a thing. So it's drawn and picked, so the handles go, and a turn
by quarters swaps a doodad's x and y scales (`placed::turned_scale`): it keeps
its shape.

- A doodad's size (tried in 1.26a): its file's scale each way kept within its
  type's `minScale` to `maxScale` (object data's too), times `defScale`
  (`placed::doodad_scale`); a scale past them stays in the file, said.
- A destructable's isn't kept in its limits; the game takes the file's x for
  all three ways, and so it's drawn.

**Height.**

- A doodad's is given (`doo` flag 4, `placed::FIXED_Z`) or the ground's, which
  it then follows; put, dragged, pasted or shifted, it's given when it's off
  the ground there (`Session::off_ground`). Reset Height (beside Z, the
  window's and the panel's) puts those picked on the ground: `ThingSet`
  `fixed_z` 0.
- Doodads dragged or pasted together whose height is given go up or down all
  as one, by the lowest of them (`heights_together`: a roof stays on its house
  on uneven ground).
- **What units and items stand on** (`Objects::standing_at`): the ground or,
  over it, the highest triangle of a walkable **destructable** (`walkable`: a
  bridge, a dais), as the game (`Ground_HeightOver` 0x6F0126F0: a vertical
  segment, ±2560): from either side, seen or not (an invisible platform), but
  not a geoset `Unselectable` or hidden now; a doodad's `walkable` does nothing
  to it. Only drawn so: the file has the ground's height, as World Editor
  writes. Put or dragged with the mouse, a unit goes where the ray meets the
  platform (`Session::place_point`).
- **What doodads lie on** (`On::Surface`, `Objects::surface_hit`): put, dragged
  or pasted, a doodad goes on what's walked on under the mouse (`walkable`
  destructables **and** doodads: stairs, bridges), where it's seen (not an
  invisible platform), else on the ground; ours, not the game's rule: the file
  just has its z. Its height over that (`Session::lift`: a lamp on a wall; up
  to 32 sunk is on it still) is kept. Not so: what's walkable itself (stairs go
  along the ground, not onto those beside them), what's moved together (a step
  and the carpet on it stay as they were). Flat always: no tilt.

### Animation

`mdx_rs::view::anim`, `objects.js`: `Stand` baked into bone matrices, 20 fps, ≤
120 frames, in a texture; skinned on the GPU, blended between two frames, each
thing at its own loop phase (Animate, N).

- **Billboards:** 0x8 faces the camera, 0x10/0x20/0x40 about x/y/z alone; a
  bone under one is baked within it (`anim::BONE`, 16 floats), the shader
  turning it to the camera with the node's and parents' turns left out as the
  game (Retera's `RenderModel`; axis-locked ones worked out the same way).
- **Geoset colour and alpha** (`KGAO`, `KGAC` with flag 2; stored BGR as
  Retera reads) baked per frame (`anim::geoset_colors`); alpha 0 dropped; a
  geoset hidden all through `Stand` isn't sent.
- Loop frames are worked out in integers in shaders (`loopFrame`: a float
  `mod` read past the last row and blinked).
- A Reforged geoset's `lod`: LOD 0 alone (as HiveWE).

### Particles and ribbons

`mdx_rs::view::particles`, `particles.js` (its header has the method): the
page keeps no particle: each is its number, the shader derives the rest; one
draw per emitter for all things.

- `PRE2`: random length along x, width along y, as Game.dll's +0x4f1a30 (not
  HiveWE's); the game's filter modes. A particle's size goes by its thing's z
  scale alone (checked against the game).
- Tails (`head_or_tail` 1, 2): a quad back along velocity (`tail_length`).
- Model-space emitters (0x80000): a particle follows the emitter; otherwise it
  stays where born, with that time's visibility (`KP2V`) and rate (`KP2E`).
- **Ribbons** (`RIBB`): per frame place, `KRVS`, `KRHA`, `KRHB`, `KRAL`,
  `KRCO`, `KRTX` (`RIBBON_FRAME`, 20 floats); a quad between segments born
  every `1/rate`, gravity since, the texture along by age, each segment its own
  colour and cell.

### Light and fog

- **Day and night** (`light.rs`, `light.js`): the models of the map's light
  tileset (`war3map.w3i`'s, else its terrain's) from `WorldEditData.txt`
  (`[TerrainLights]` ground and cliffs, `[UnitLights]` things); their sun baked
  every half hour through `Stand` (direction, colour × intensity, ambient;
  BGR). A zero-length global sequence doesn't move a track (the game's reading;
  HiveWE's differs). `LITE` of 1800 is read (Reforged's models). The page picks
  the time: noon, the slider, or Day cycle (8 minutes a day as the game).
- **Shadows** as the game's (`shades.rs`, `terrain.js`): the shadow map (four
  cells a tile) is `war3map.shd`'s cells and, over them, the pictures of
  `ReplaceableTextures\Shadows` that buildings (`buildingShadow`) and
  destructables (`shadow`) stamp on it, a pixel a cell; the more on a cell, the
  darker (the fog of war's colours: `UI\MiscData.txt` `[FogOfWar]`). It is laid
  smooth, 16 cells of texture on each 4 by 4 tiles. Units (`unitShadow`,
  `shadowW` …) and items (`Units\MiscData.txt` `ItemShadow…`) have their picture
  itself on the ground. What's hidden (O, Ctrl+U) casts none; a dead
  destructable neither.
- **Splats** under buildings (`uberSplat`, `Splats\UberSplatData.slk`; `shades.rs`):
  a picture twice its `Scale` wide on the ground, lit as it, the shadows over
  it. Shown and hidden with the units.
- **Sky** (`sky.rs`, off at first, on in the game view): the model the map's
  script gives `SetSkyModel` (the first found in the code, `war3map.j`, the
  triggers; a build whose script is only `jvm` has none to find), read as the
  map opens. As the game: around the eye, behind everything, unfogged, in the
  light its own model has, light and animation going through the day.
- **Fog:** the map's (the info's flag 0x2000), style 0 linear. It and the
  water's colour are told anew when the info changes (`Session::info_changed`).
- **The models' lights** (`mdx_rs::view::lights`, `light.js` `Lamps`; L):
  torches, lamps and light sources (`LITE`, omnidirectional) light the ground,
  cliffs and things by the game's rule (Game.dll 1.26a: `Lights_Near`
  0x6F7B5F20, `GxD3d_SettleLights` 0x6F52E830): strength / (1 + 0.0005 d²), the
  same for every light (a model's attenuation start and end are **not read**:
  only its intensity and colour change how far it's seen, and a thing's scale
  changes nothing); the ground in squares of 1024, each lit by the 8 strongest
  at its middle (the sun one of them; here always). The game works the light
  out at triangles' corners, ours at each pixel, so a lamp over a big triangle
  shows a round pool (as wc3-run's).

### Overlays

`overlays.rs`: pathing (a byte a cell) and regions (4 px a cell, filled and
outlined) laid on ground and cliffs; bounds (camera, playable) and cameras (eye
→ target) as lines; the minimap (`picture::paint`, units in owners' colours);
`ground_hit`.

- **Pathing (P)** shows what a save would write (`pathing_now`) and over it the
  destructables' as the game lays it, of the hidden ones too. It follows what's
  placed once a drag is done (`Footprints`).
- **Doodads, destructables, units hidden** (Ctrl+D, O, Ctrl+U with
  items): not drawn (`Objects::setHidden` leaves them out of the
  instance buffers, their lights too), not picked by a click or a box; their
  pathing is still drawn with the pathing (a pile of rocks hidden to see what it
  blocks). Placing a kind shows it.

## Picking and the selection

- **A click** (`Objects::hits`): the box first, then the model's triangles
  (through an arch's opening what's behind is met; units and items too), only by
  the side drawn (a pillar the camera is in hides nothing) and where the
  texture isn't clear (a glow's square, a leaf's corners: `layer_seen`; the
  page's green of what's picked is weighed the same, `seen` in `objects.js`), a
  click helper's cube; nearest first, but the smaller ones within it before it
  (never one behind a surface met).
- **What's animated is met as it's drawn** (`placed::Posed`, the shader's
  `skinned` and `facing` in Rust: keep the two the same): the click brings a
  `Pose` (the last picture's time, still or not, the camera's axes), a thing's
  place in its loop is its instance's float 18, a geoset hidden now isn't met;
  the box first tried is of the whole animation (`Reach`, made once a model).
- **A click again** at the same place (the camera not moved) picks the next
  there, inner to outer, then the first again (`Pick`'s `after`; the bar says
  `2 of 5 here`); a double click doesn't go on to the next.
- **Several:** Shift click toggles, a drag of nothing or with Shift draws a box
  (`objects.inside`).
- **The Select tool's panel is the filter, the window the settings:** nothing of
  what's picked is set in the panel (it says what is, with a button to the
  window), nothing is picked in the window.
- **The filter** (`show.pickKinds`, a switch each, how many are picked beside
  it): terrain, doodads, destructables, units (start locations too), items. A
  click passes over what's off to what's behind; what's turned off is let go of
  what's picked.
- **The ground** (Terrain on, off at first): a drag from
  beside what's picked goes over the ground, not the screen: the cells it
  touches, and what stands on them of the kinds on (`area`, `pickGround`); a
  click lets it go. Copied and stamped as a block (below).
- **Click helpers** (K, on as World Editor has them): WE's cube
  (`UI\WorldEditData.txt` `ClickHelper`, `ClickHelperScale` 0.4,
  `ClickHelperColor`'s alpha) for the types with `useClickHelper` and, ours,
  whatever has no mesh, is clear all over or whose model isn't found, and what
  lies flat (not thicker than 8: a carpet; its cube a quarter as wide as it,
  `flat`); scaled with its thing, never under its size at scale 1; an instance
  of one has `HELPER_KIND` added to its kind.

### The selection's window

One window (button, I, Enter, a double click; `show.selection`, its place
`selectionAt`, moved by its head, scrolled when it's higher than the view):

- **One thing:** its icon, words (`Thing`'s text `said`), X, Y, Z, facing with
  a dial to drag, a doodad's scale (linked while all three are one), its
  settings (`SETTINGS`) and lists, what triggers use it, and Object Editor: its
  type picked there (`type`, `type_list`). A value that means "its type's" is an
  empty field that says so (`none`), not a -1.
- **Several:** zeros; what's typed is added to where each is (`GroupShift`; a
  doodad's scale times it), live, from where they were when the typing began,
  zeros again on Enter or leaving the field, one undo. Or set for all
  (`show.typed`, the window's choice): height, facing, scale; the settings
  always are.
- **The ground:** its corner and size in cells, which parts of it are copied
  (`show.groundParts`).
- **None:** it says so.
- Several are turned (Alt and a drag, the dial, a number, Q/E) and scaled
  around their common centre, the mean of where they stand, or each in place
  (`show.around`, the window's choice). Around it, each stands on the floor of
  its new place (as dragged: ground, steps, not the others picked; up to 96
  over its floor, `STEP_UP`: under a bridge it stays under it), its height over
  it kept, or scaled; units only move.
- A field's mark (X, Y, Z, °, ×) dragged changes it live (`scrub`).

### The frame of handles

`handles.js`, over what's picked with the Select tool, no mode of its own:

- A side pulled scales along that axis of the map, the other side stays (Alt:
  from the middle); a corner its whole size; the top its height, its foot on
  the ground; the arrow over the top raises and lowers it (Z; keys Shift + Page
  Up, Page Down, by 16); the ring turns it (as Alt and a drag).
- **Shift:** the scale by tenths, the facing by 15°, a side to the edges of the
  doodads beside it, the arrow by 16 or its foot to the edges of what's beside
  it. A drag from the thing goes by the grid (`GroupMove`'s `snap`: the first to
  a multiple of 64, the rest as far).
- The mouse over a handle: what it does is said. The scale and the length are
  said beside the mouse, and why it stops (`ThingFrame`: the type's limits). One
  undo a pull (`GroupShift`).
- A destructable has the corners, the arrow and the ring, a unit and an item
  the ring; what has a footprint is scaled in place and is on its own grid
  always.
- The box is of the model's vertices (`reachOf`), so edges meet.
- **Several things** have one frame round them all, scaled as one, or each in
  place (`show.around`); it stops when one of them is at its type's limit
  (`things_frame`: the times all may be scaled); with a destructable among them
  the corners alone; what has a footprint goes to the grid's nearest place.

### A thing's properties

`ThingAsk` / `ThingSet`; several picked: a setting goes to all that have the
field, one undo.

- **Any:** x, y, facing. **A doodad's:** z, scale xyz (`scale_xyz`: all three),
  variation (< `numVar`), state. **A destructable's:** one `scale`, life %
  (several of both kinds: each kind its own scale field). A unit's and an item's
  scale is their type's, the file's not shown.
- **A unit's:** owner (Players 1–24, four neutrals), HP % and mana (−1 the
  type's), acquisition (−1 normal, −2 camp), colour (−1 owner's); a hero's
  (capital-letter id) level and stats (0 the type's); a gold mine's (`Agld` in
  `abilList`) gold.
- **Lists as text** (`ThingSetText`, `thinglists.js`): inventory `ratc,,ckng,,,`,
  abilities `AHhb:2:0`, drops `ratc:50,ckng:50;sreg:100` or a map item table
  (`item_table`, −1 none); random units/items: `any:<level>[:<class>]`,
  `group:<g>:<column>`, `table:hfoo:50,hkni:50` (100% at most).
- A model-less thing stays picked until said gone.

## Editing

Every edit is an undo (`edit::Snapshot`: terrain, doodads, units, regions,
pathing, cameras, sounds, info, misc, objects, strings, whole; `Many` for
several files at once); Save writes each changed file into its layer. After an
edit the affected messages are sent again (everything placed again, only new
models sent). MCP tools that change the same files: `w3e_brush`, `w3e_tiles`,
`map_resize`, `doo_*`, `w3r_*`, `w3c_*`, `w3s_*`, `w3i_*`, `imp_*`, `obj_*`,
`wts_set`.

- **History** (`History`, `HistoryGo`): the clock button or Ctrl+H (⌘Y) opens
  the list, the next undo under Now, redo's greyed above; a click goes back to
  before a step or forward through it. `Edits`' steps are named (`edits.label`)
  by the dispatcher from the message (`label_of` in `lib.rs`), commands "By
  command: …". A step of several snapshots of one file (`Many`) is redone in
  their order.
- **By commands** (`commands.rs`, its header lists them; frames `Command` /
  `Answer`; MCP `editor_do`): what the mouse and keys do, as JSON in the game's
  coordinates; refs `d12`/`u5` by number. One command is one undo
  (`Edits::join`); undo says what it took back, `history` lists the steps. A
  refusal says the room's own reason. Through the bridge (`editor.do`,
  `editors.command`) into the editor open on the project, the page showing each
  change, not saved; with none open, wc3-mcp opens a session of its own under
  the project's lock and saves.

### Terrain brushes

`edit.rs` (its header has each tool): raise, lower, plateau, smooth, noise (WE's
Apply Height Noise), ripple (ours), ground texture, cliff up/down, water, dry,
blight, boundary, the pathing; a stroke one undo.

- **The terrain window** (T), as World Editor's palette:
  height, cliffs and water, other, the pathing (Replace, Add, Remove; Walk, Fly,
  Build under them while one's picked; Import/Export), each an icon over its
  name; the textures its last part, each variation a square, Random first (a
  ground's: the cell of its texture that variation shows,
  `PaletteEntry::variations`, 18 of 24 px by `terrain::variation`; a cliff's 8:
  the game's piece of that number seen from its low side, the highest below
  where it has none, `cliffs::pictures`).
- **The brush's window** (the button after Select's; `show.brushWindow`; at the
  right, or left of the tools', the map's or the history's while one's open,
  `showBrushWindow`): one for the terrain, the pathing and what's
  placed (`BRUSHES` in `editor.js`: each its own size, buttons, most and step; a
  new thing laid by a brush is a line there): size (buttons, a number, a slider,
  `−` / `=`), one shape for all (`edit::Shape`: circle, square, diamond, drawn;
  commands and tools read it by `Shape::read`), the terrain's strength, Save brush and the brushes saved.
- **A shape drawn by cells** (`Shape::Mask`, `Brush::mask`): a
  grid of 1 to 16 cells across painted in the brush's window, stretched over the
  brush's size (the pathing's, the placing one's too); rows from the south, on the wire `u8` n and
  n × n bytes; its cells laid alike, no falloff (`Brush::reach`); shown on the
  ground by the shader (`u_mask`, a row a `uint`); in `brushes.bni` `mask=` rows,
  the north first, `#` on, `/` between (the `brush` command and `w3e_brush` take
  the same).
- **Brushes saved** (`brushes.rs`, `BrushEdit` / `Brushes`; the commands
  `brushes`, `brush`'s `saved`): the tool and its settings under a name, a
  button on the strip, 1 to 9 its key.
- **The brush drawn** (`drawBrush`, `terrain.js`): the squares it takes, by the
  rule of `Brush::reach` (a square round each corner; the cells for the
  boundary), not its ideal shape; size 1 is the nearest corner.

**What the tools do:**

- **Cliffs:** a cliff brush removes a corner's ramp when it changes layer and
  pulls neighbours to within two layers (`edit::pull_nearby`: a three-layer step
  has no model); Neighbours within two levels (`Brush::pull`, on at first) off:
  only the brush's own change, holes where a step has no model.
- **Ramps** as HiveWE's `update_ramp` (from each corner toward the middle, down
  a layer); one that leaves a cell the game has no model for isn't laid, as
  World Editor (`Ramps::broken`).
- **Water:** shallow and deep as HiveWE's: the cliff one or two layers down, the
  surface one or two over the ground layer; raising a corner over water dries
  it.
- **Blight** only where no cliff is in the 3×3 (`edit::cliff_corner`); a texture
  removes it. **Boundary** +/− is a cell brush; drawn darker, unpassable in the
  pathing.
- **Variations:** Random as WE (cliff 0, 1, 2 alike; ground 0, 4, 8, 12, 16, 17
  alike, each's next three rarer: `edit::ground_variation`; HiveWE's table has 0
  where 17 is), only where a texture is new or a layer changes (a switch under
  the textures, off at first: over the same texture too, each corner once a
  stroke, `Brush::again`); or a fixed number (ground 0–17, cliff 0–7).
- **Pathing** (as HiveWE's Pathing Palette): Replace, Add or Remove of no walk /
  fly / build, sized in pathing cells (1–64, four a terrain cell; presets 1, 3,
  5, 7, 9, 11), snapped to the 32-unit grid and previewed cell by cell on ground
  and cliffs; `0x80` kept in step with `NO_WALK` on dry land (1.26a amphibious
  pathing); Export / Import as a north-up PNG picture (`PathingExport`,
  `PathingImport`, water and blight kept).

**How a stroke is laid.** A step costs next to nothing, working the terrain out
for the page more, so steps pile up between updates: the page gathers the
mouse's way (`lead`, a step each quarter of the brush, the rest when the button
is let go; 20 a second held still) and sends it once the last is answered; the
process lays every brush frame waiting, of one stroke or many
(`Editor::frames`, `Session::lay`), and shows them once (`Session::show`).

**Only what changed is worked out** (`Session::terrain_part`): the points are
compared with those last shown (`terrain::changed`), each piece cut out with
`terrain::REACH` corners round it (as far as anything drawn follows a point) and
put through the same `Draw::new` and `Cliffs::with` as the whole map, so there's
one set of rules; things on it settle (`Objects::settle`). The page is told the
pieces (`TerrainPart`, `CliffsPart`, `InstancesPart`). All of it again when most
changed, a ground texture was added, or a special doodad is by. The pathing, the
minimap and the bounds' lines follow at the stroke's end. A new rule that looks
further than `REACH` shows in the test
`a_brushs_pieces_worked_out_alone_are_what_the_whole_is`; on real maps:
`STROKES=<maps> WC3_GAME=<game> cargo test -- --ignored strokes_shown`.

### Placing

- **The palette:** every type, the game's and the map's, WE's names, hidden ones
  left out; all of the list, its rows made as it's scrolled (`kit.js`
  `rowsByScroll`, 300 at a time); icons lazily (64 a request, ≤ 32 px),
  `names::plain` without colours. Its groups to choose from (`groupChoice`, each
  kind's choice kept): a unit's race, an item's class, a doodad's or
  destructable's category (`[DoodadCategories]`, `[DestructibleCategories]`), in
  the game's words. The object editor's right click gives the Place tool its
  type. What's to be placed is drawn under the mouse (`GhostAsk` / `Ghost`:
  `Objects::ghost`) and, turning, in a window under the brush's
  (`Objects.portrait`: drawn in the view's own canvas before the view, copied
  from it; turned, moved and brought nearer as the model viewer's: `turnable`).
- **What's put:** facing 270°, a variation by chance or the one chosen under the
  preview (`Spread::variation`, kept by type; pointed at, it's shown; `Ghost` says
  how many the type has and its scales), a free number; a
  doodad as WE's palette: its `fixedRot` when ≥ 0, quarter turns when its
  pathing texture isn't square or uniform, scale 1; Random Rotation / Random
  Scale (symmetric, Z only, XY only) between `minScale` and `maxScale` where
  `canPlaceRandScale`.
- **By a brush** (`spread.rs`, as WE's doodad palette, 0x5218D0): doodads and
  destructables, size n (1 to 8; WE's 1, 2, 3, 5, 8) is 2n - 1 rows of 2n - 1,
  square, or a circle with every other row half a place aside; a diamond and a
  drawn shape (ours) the rows' places they reach. Apart: the
  pathing texture's longer side, else the model's extent. Each its own chances
  (variation, facing, scale), what has no room left out (its cells red), a ghost
  each. Size and shape: the brush's window, its keys (-, =, Ctrl+1 …), kept with
  a brush saved, `editor_do`'s `place`. Units, items and special doodads one.
- **By a stroke** (`place_step`): the button down puts one, held it puts one at
  every free spot on the mouse's way (tried each 32), one undo; what has no
  footprint a cell from the stroke's others (a brush's as it lays them), a unit
  the width of its `collision`. While what's placed has a footprint, what the
  others cover shows (orange) and what it would (green, red with no room: `PlaceSpot`, `Spot`).
- **Start locations** (`place_start`, `starts_follow`): first of the palette's
  units, put for the player picked there (1 to 12, 24 since 1.32): the one it
  has moves; a player the map hasn't is added to `war3map.w3i`, said, the same
  undo. A player's start in `war3map.w3i` (what the script is built of) follows
  its start location however that's moved.

### Moving, copying, groups

- Drag to move; Alt and a drag turns after the mouse (with Shift by 15°); Q/E
  turn by 15° (Shift 90°); Delete. Each one undo, across files.
- **Copy:** Ctrl+C keeps the things as they were then (so Ctrl+X loses
  nothing), Ctrl+V pastes around the mouse with everything else as it was (not
  start locations: a player has one).
- **The stamp** (as Factorio's blueprints; a landscaper's ask): Ctrl+C/X, or a
  group's stamp button, holds the things by the mouse, their ghosts drawn
  (`objects.js` `setGhosts`); Q/E turn it, a click a copy (`Paste`'s `turn`:
  offsets, facings and footprints turned around their middle), again and again;
  Esc or another tool lets go; Ctrl+V pastes once, turned as the stamp.
- **A block of the ground** (`block.rs`, its header has the rules; `Copy`'s
  area, `editor_do`'s `stamp` with `area` and `parts`): held as the stamp with
  what's picked on it, drawn as lines on whole cells, as high as it'll be; Q/E
  turn it by quarters. Put as high as it was, not over what's there; its things
  where they were on it; what stands there stays. The cliffs around are pulled
  to within two layers, a ramp cut in half is none. The parts: height, cliffs,
  texture (with the blight), water, pathing (what was painted, and the
  boundary). One undo; with no room for the things none of it is put. A cut takes
  the things, never the ground.
- **Groups** (`groups.rs`, `GroupEdit`, `Groups`; a landscaper's ask: a building
  of many pieces picked again in a crowded place): the Select tool's panel: New
  of picked, a group's name picks its things, + and − the things picked added
  and taken out, rename, delete (pressed twice; its things stay). Kept by number,
  not place: a thing deleted is counted in its group, back by undo it's in it
  again. No undo of its own.
- **Symmetry** (`symmetry.rs`, `SymmetryEdit`, `Symmetry`; `editor_do`'s
  `symmetry`): areas of the grid (the Symmetry tool's drag), each vertical (left
  and right), horizontal (top and bottom) or quad (the four quarters), on or
  off. Mirrored: brush strokes (same stroke), placing (facing mirrored), paste
  and stamp (its ground too), deleting with twins (same type within half a cell of the mirror),
  facing and scale sets; one undo. A copy is never mirrored again; a point in
  several areas is mirrored by the last on (⚠ in the panel). Special doodads
  aren't mirrored.

### The grid and the room

`pathing::Footprint`, `Room`, `Meet`; worldedit.exe 0x53FED0, 0x5395F0,
0x544510.

- **Grid:** placed, dragged or pasted, any destructable (with no `pathTex` too),
  a doodad with a `pathTex`, a building and a start location stand on the 64
  grid, between its lines where half the texture's side is odd (all but a few
  things on Blizzard's 501 maps); a doodad of category C (Cliff/Terrain) with a
  `pathTex` on one of 128; what's dragged with them goes as far as the first of
  them.
- **Room:** a building has none on another, on a solid doodad or destructable
  (any colour of both textures), on ground its `preventPlace` names or out of
  the map's bounds; nor has a doodad or a destructable with a footprint on a
  building or on another of them, unless Shift is held (placing, dragging,
  pasting: Ctrl+Shift+V), when their middles 25.6 apart will do (0x534880).
  Refused and said; a drag stays where there last was room.
- **Collisions** (J, on at first) off: nothing of this is asked, the grid stays;
  a stroke's own still don't pile up. (Placed so all the same, the game moves
  the buildings itself.)
- It's asked only where a thing is put: what stands on others stays, and a tree
  with its `pathTex` taken away, put there and given it back stands on them (map
  makers do so). Numbers typed (x, y, Move by) are taken as they are.
- **How a thing faces** (`pathing::Facing`; 0x5395F0): a type with a `fixedRot`
  of 0 or more (every tree, the walls, the gates) never turns, said; one whose
  pathing texture isn't square and of one colour turns by quarters (Q/E: one a
  press), put on the grid as it lies then; the rest anyhow. So by keys, a drag,
  the facing typed, a stamp, a mirror. The game holds destructables to the same
  whatever their file says, doodads not (tried in it, 2026-12-24): a
  destructable is drawn, and its pathing laid, as the game does it.

### Special doodads

`specials.rs` (its header has World Editor's rules by address): the doodads of
category C (a cliff's caves, collapses, slides, ruined floors) are pieces of the
terrain, kept by their cell in `war3map.doo`'s second list; the main list never
has them (nor has any of Blizzard's 253 maps; in maps edited before our 0.0.49
they're plain doodads of the main list).

- A click puts one (`place_special`; a command's `place` answers `{special,
  cell}`): the ground shaped to it by its pathing texture's alpha, the cliffs
  around pulled within two layers, those it covers gone; it goes when a corner's
  layer under it changes, and isn't picked otherwise.
- Drawn with no ground nor cliff under it (`terrain::tile::SPECIAL`), each vertex
  lifted by the ground, in its cliff's texture.
- Checked in the game and on every one of Blizzard's (the
  ignored test `blizzards_caves_stand_on_their_shapes`).

### Regions, cameras, sounds

- **Regions:** a click picks the last drawn over the point; a drag draws
  `Region 000`… in its own colour; inside moves, Shift moves the nearest corner;
  WE's 32-unit grid; rename as typed; Delete.
- **Cameras:** the list; a click picks the nearest target or eye on screen; a
  drag moves the target (height over ground kept). New from view (`Camera
  001`…: target where the view looks, distance, rotation 90° − the view's yaw,
  angle of attack its pitch, fov 70, roll); Set to view (`overlays::at_height`:
  same eye and line, target at its height over the ground nearest the view's);
  Look through (double click; Home: 70, no roll). Fields as typed (`CameraSet`:
  distance > 0, fov 1–179). A camera's height is over the terrain, water ignored
  (`placed::terrain_at`, as Waric; Waric's further −128 unexplained, not taken).
  A new `war3map.w3c` takes `war3map.w3i`'s layout (2.0: version 3).
- **Sounds:** New of a file (game's or map's; a missing one made and said) as WE
  makes one (`w3s_rs::Sound::new`), variable `gg_snd_<file name>` (`_2` …);
  fields as text (empty = "use default"; volume 0–127, pitch > 0); Play
  (`SoundPlay`: a `.wav` the game has as `.flac`/`.mp3` too, decoded by the
  page's `AudioContext`); Browse… every name the layers know (`Game::names`:
  archive listfiles, folders walked, CASC root names) and files to be imported.

### Map info

`mapinfo.js`, `InfoSet` / `Session::info_set`, as WE's Scenario menu:

- description, loading screen, prologue, options (`w3i_rs::FLAGS`), TFT
  environment (fog style, start, end, density, colour `r,g,b,a` stored BGR;
  weather; lighting; sound environment; water tint);
- players (add: 12, 24 since 1.32, WE's defaults; remove: out of forces too),
  forces;
- random groups (`unit_table.<i>.columns`, `.rows` `60:hfoo,ratc;40:hkni,`),
  item tables (`item_table.<i>.sets`);
- tech tree (`techs` `hfoo:3`, players as bits) and upgrades (`upgrades`
  `Rhme:0:2:1`, level from 0, shown from 1);
- camera bounds (`camera.left` …, kept a rectangle in the map; From the playable
  area: `resize::camera_bounds`, four cells in at the sides, two top and
  bottom).

A `TRIGSTR_` value edits the string in `war3map.wts`. Blocks are one under
another, the list at the left (with counts) going to each; players a table.
Every answer makes all of it anew (`render`), the focus, what's typed there and
the scroll put back: never skipped for the focus (a button keeps it after its
click).

### Gameplay constants and game interface

`constants.rs`, `constants::Book`:

- **Constants:** fields of `Units\MiscMetaData.slk` over the game's
  `MiscData.txt`, `MiscGame.txt`, `ItemFunc.txt`'s `[TWN1]`…, the map's
  `war3mapMisc.txt` over them.
- **Interface:** `war3mapSkin.txt` over `UI\SkinMetaData.slk`'s fields, defaults
  from `[FrameDef]` (the `StringList`s of `FrameDef.toc`'s files:
  `constants::string_list`), `[CustomSkin]` (`war3skins.txt` `[Default]` then
  the race), `[Errors]` (`CommandStrings.txt`), `[Categories]`
  (`UnitGlobalStrings.txt`); named as WE (`WESTRING_SKINVAL_…`); icons beside
  (`Icons` kind 255).
- Use Custom: the map's `[Misc]`, or none (the file removed on save). A value is
  set as typed, checked by type and limits, on its own line, the line removed
  when it's the game's again (`1` = `1.0`), `\r\n`; ↺ the game's. Keys the
  metadata lacks are kept.

### Object editor

`objdata.rs`, `objecteditor.js`; the seven kinds.

- **A model or an icon picked** (the field's …; `gallery.rs`, `openFiles`): the
  map's assets, then the game's, by World Editor's groups: what units, items,
  abilities, buffs, missiles, doodads (each variation), destructables and upgrades
  are drawn with, and `[ExtraModels]`, `[ExtraIcons]` of `UI\WorldEditData.txt`;
  each file once, by the first object that has it, only those there are. Searched
  by name and path. A click takes an icon; a model clicked (or gone to by the
  arrows) turns beside the list (`ModelAsk` / `ModelShown`), a double click, Enter
  or Use takes it.

- **Values:** standard ones from tables and profiles kept apart (a `Profile`
  field from the profile first: `UnitUI.slk`'s `name` is `footman`); a field by
  its metadata key (`HP`, `DataA1`, a list item by level or `index`); only the
  fields that apply (`Metadata::applies`: abilities by code, units by `useUnit`
  / `useHero` / `useBuilding`); by category, a row a level.
- **Setting:** past World Editor's `minVal`/`maxVal` is taken and said
  (`objdata::beyond`; WE takes it with Shift, the game always); ↺ or empty the
  game's (a standard object's last change removes its entry). A file's path is
  kept with `\` however it's typed (`objdata::to_value`): the game doesn't find
  `Building/x.mdx`, a folder root does. `TRIGSTR_` fields edit `war3map.wts`
  (`wts_rs::set_string`, BOM kept; also in step with its open text). A change
  takes effect at once on what's placed (`Types::apply`) and the palette. A new
  file takes the others' version, else 2.
- **Buttons** (icons): New (based on the picked one, WE's next id: the base's
  first letter for units, `I`, `B`, `D`, `A`, `R`, then `000` in `0-9A-Z`; the
  base's changes copied), Copy/Paste (its strings copied to new ones), Delete,
  Export…/Import… a kind's file, Raw data (Ctrl+D): ids (`uhpm`, `Hbz1 (2)`) and
  stored text.
- **Field types:** choices from `UI\UnitEditorData.txt` (`ObjectEnums`), lists as
  checkboxes, id lists named and picked (searched), icons; a model's field
  (`model`, `modelList`: its first) has an eye: the model in the model viewer
  (`wc3.storage.openFile`: the game's files, the project's roots over them; no
  extension: `.mdx`; a doodad's of variations, named without the number: which
  one is asked; a root's own model is its file, as from the Explorer).
- **The list:** WE's tree (melee/campaign, race, units/buildings/heroes/special;
  items by class; abilities by units/heroes/items and race; Custom). Filters
  over it: Melee, Campaign, Heroes, Buildings (units; heroes for abilities too),
  a race each (Human, Orc, Undead, Night Elf, Naga, Neutral: any other; the
  game's button art; units, abilities, buffs, upgrades): one of each kind chosen,
  none all. Each object's race and icon is sent (`Art`, a buff's `Buffart`, its
  own change first). Icons/list: the list as the objects' icons (not doodads,
  destructables). A group closes and opens by its head (how many it has; a button
  for all), kept with the view (`objectsClosed`); a search looks in all of them;
  an object gone to or new opens its own.

### Triggers

- **The panel** is the trigger editor's one code (`triggers.js`,
  `TriggerEditor.mount(root, host)`, `@scope (.trg-root)`), served by the
  extension through a stand-in of its tab (`openTriggers`, `trg` messages). Its
  keys are its own; Save saves its documents. See [triggers.md](triggers.md).
- **Picked on the map:** a unit, item, destructable, region or camera parameter
  (`host.pickOnMap`, `MapName`: `gg_unit_hfoo_0012`, `gg_rct_`/`gg_cam_` +
  identifier with WE's `_u`); Show on the map (`MapFind`).
- **Used by triggers** under the tools: each `war3map.wtg` line naming what's
  picked, as WE's phrase (`QUERY.TRIGGER_VIEW`), and each `war3map.wct` line (by
  trigger or header); a click opens it.
- **Opened in this order:** the tree, then `war3map.wct` as a document (a big one
  keeps the server busy for seconds; edits wait for it).
- **A map with no `war3map.wtg`** (`no-triggers.js`; the panel and the tab
  alike): in a project the editor opens empty, and nothing is on disk until it's
  saved (`wc3obj:` gives the begun text meanwhile); a `.w3x` in no project:
  Create Triggers in it, or Create Project; a folder in none: Create Project
  beside it. A backup: nothing offered. A `war3map.wct` with code and no
  triggers: opened, or its triggers' code taken out (undoable). Each page lists
  the files it will make.

### Size, tiles, a new map

- **Size** (`resize.rs`, as WE / HiveWE's `Map::resize`; its header has what
  follows): (0, 0) moves so things stay, new shadows none; no undo across it;
  the playable area is set there too.
- **Tiles** (`tiles.rs`): the tile setter (≤ 16 or 64 by version; a removed tile
  goes to the picked one; cliffs by `CliffTypes.slk` `groundTile`, ≤ 15; the
  tileset changed in `w3i` too) and the tile pather: what a tile forbids
  wherever it lies without a cliff, now and painted later, in place of
  `Terrain.slk`'s; over what a brush painted there. `war3map.wpm` holds only
  cells, so the rule is in `tiles.bni` beside `wc3.bni` (`[forbids]`,
  `Oaby=0,0,1`: walking, flying, building, 1 forbidden, as the file's bits),
  written with the save (undone with its step; the table's own again: no
  line); changed on disk, taken in as a step to undo. `editor_do`
  `tile_pathing`.
- **A map's own `Terrain.slk` taken away** (its file, its folder, out of an
  archive root) while VS Code is open: the server, which remembers each
  project's table (`server/src/tile_pathing.rs`), sets it against the one that
  counts now (a lower root's, the game's), and VS Code asks whether the tiles
  that forbade otherwise go to `tiles.bni`. A tile already there stays; no
  difference, or no table to compare with: nothing asked.
- **New map** (`newmap.rs`, `NewMap`), as WE's, checked against Blizzard's maps:
  the tileset's ground tiles (`[TileSets]`, else `Terrain.slk`'s of its letter;
  Lordaeron Summer `Ldrt Ldro Ldrg Lrok Lgrs Lgrd`, cliffs `CLdi CLgr`), flat,
  the picked tile at layer 2 with WE's variations; a boundary of 6, 6, 4, 8
  cells; one player, one force, its strings, Player 1's start location in the
  playable area's middle; `w3i` 25 classic, 31 Reforged; pathing, shadows,
  minimap made on save.

## Derived files

- **What can be made of the map's files lives in `.generated` alone**
  (`project::GENERATED`, beside `wc3.bni`, put in its `.gitignore`):
  `war3mapMap.blp`, `war3map.mmp`, `war3map.shd` (`build::GENERATED_NAMES`). The
  editor writes them there, nothing asked (a new map, a repository with none); a
  build makes them anew there each time (`build::DERIVED`, the editor's code
  given by the one binary) and never reads a root's copy (a map saved by World
  Editor has one: it may show what's no more), but for `[build] keep=`.
  `.generated` is a layer over the roots.
- **The pathing isn't one of them:** a brush paints it, it's the map's own (a
  root's `war3map.wpm`), made again on a save.
- **Checked** against World Editor's own save: `wc3 check-we` (`check_we.rs`).

### Pathing

`pathing.rs` (its header has worldedit.exe's rules, by address): World Editor
makes the whole file anew on every save, and ours is the same byte for byte on
Blizzard's maps and the projects'.

- **The game goes by the file alone** (1.26a, checked in it): `Terrain.slk`'s
  `walkable`, `buildable` only say what an editor writes there. A map whose own
  table forbids its tile, or `SetTerrainType` to one that does (the Abyss,
  `Oaby`), changes nothing `IsTerrainPathable` tells. The table is read through
  the layers: a root's `TerrainArt\Terrain.slk` over the game's.
- **No destructable lays its pathing** in the file (the game does when they
  stand), but a walkable one (a bridge) takes the terrain's flags from under it.
- Special doodads are left out, as a map opened and saved loses theirs, till one
  is put or goes (`specials_laid`).
- Kept as its text (`war3map.wpm.bni`, [map-files.md](map-files.md#text-forms-on-disk)),
  only what's painted is on disk, and followed when open in VS Code.
- What a brush painted is kept over it (`pathing::Manual`, against what the files
  made when in step): World Editor loses it. A stroke, an import, a tile's
  pathing and a save first put the two in step (`pathing_in_step`), so a cell is
  painted over what it is now; an undo brings both back (`Snapshot::Laid`).
- Destructables' own (HiveWE's "dynamic"), for the view alone:
  `pathing::destructables` (`pathTex`, a dead one's `pathTexDeath`, a walkable
  one's non-red cells its deck, `DECK` 1).

### Minimap

`minimap.rs`: over the playable area, fitted in 256×256 (`minimap::fit`).

- **Icons** (`icon_at`, worldedit.exe 0x595E50): gold mines (buildings with
  `Agld`, `Abgm`, `Aegm`), Neutral Passive buildings of no player's race marked
  `nbmmIcon`, then start locations in their player's colour (red 255,3,3 …), in
  file order (none placed: each player's of `war3map.w3i`); whole pixels from the
  left and the bottom.
- **Picture:** the terrain from above (`picture::paint`), shape kept (black
  outside), darker outside the camera bounds, doodads and destructables with
  `showInMM` a dot (`useMMColor`, `MMRed` …), no units; water the tileset's water
  texture's colour tinted by `Water.slk`, by depth (HiveWE: shallow
  `Smin`–`Smax` 10–64 of 128, deep to 72); filtered by `[MinimapGeneration]`
  (`MedianRadius=2`, `BlurRadius=.5`, `minimap::Filter`; `NoisePercent` left
  out); a JPEG BLP1, one mip, no alpha, type 5, by blp-rs (as ijl15.dll writes
  it).

### The shadow map

`war3map.shd` (`editor/src/shadows.rs`) is World Editor's, cell for cell, read
from worldedit.exe (`MakeShadows` 0x5A4280; the rest in
[wc3-we](../../wc3-we/README.md)'s `symbols/`); made on a save, by `map_derive`
and by a build. Not for `script=jvm` nor `script=as` without UjAPI
(`build::has_shadows`): the original game can't run those maps, and wc3-run draws
its own shadows; then the map has none, a root's neither, unless `[build]
keep=war3map.shd`.

A cell is in shadow when from its middle toward the sun (`UI\MiscData.txt`
`[Light] Direction`) something's met:

- **The terrain:** a grid of heights, one a cell, of what's drawn there (ground,
  cliffs, ramps' sides, special doodads; not water), walked toward the sun.
- **Doodads with `shadow`** in the doodads' table (not trees, buildings or
  units): their model's triangles in `Stand`'s first frame, at the height the
  file has them. Billboards face the camera World Editor opens with.

Its slips are kept, as they show in the cells:

- a ramp's side is there only in the chunk (4 × 4 tiles) of the tile it's put
  for: over a border its other half isn't;
- of pieces that are over one tile the first put says its height;
- doodads are looked for in chunks from the cell's own toward the sun, the
  number up the map counted from the number *across* it, so away from the map's
  diagonal some are missed;
- a doodad whose nearest triangle along the line is behind the cell casts
  nothing on it;
- `maxPitch` and `maxRoll`, degrees in the table, limit as radians: 10 limits
  nothing;
- `u + v` of a triangle is compared before it's rounded to 32 bits, the rest is
  stored in 32: the last bit decides cells at an edge.

Checked:

- World Editor itself (`wc3-we save --shadows`, then the test
  `world_editors_shadows` with `SHD_GAME`, `SHD_MAPS`, or `wc3 check-we --shadows
  <maps>`): 25 of Blizzard's maps, no cell differs. It has no camera there, so
  billboards are left out of both.
- The files Blizzard shipped (108 maps) aren't the measure: 64 the same, 32 off
  by up to 20 cells, 12 by more; of the 12, those baked anew by worldedit.exe
  1.26a (`Plaguelands`, `IsleOfDread`, `Battleground`, `DustwallowKeys`,
  `TranquilPaths`, `AzureTowerDefense`) came out as ours: it wasn't it that made
  these files, or not of this terrain.

## Reforged

- **Storage** (`../casc-rs`): `.build.info`, configuration, local indices, BLTE
  raw and zlib, encoding, Warcraft III's text root; `War3.w3mod:`,
  `War3.w3mod:_HD.w3mod:`; every file of 3.0.1 read. MCP `casc_list`,
  `casc_read`.
- **As a game layer** (`server/src/casc.rs`, `storm_rs::archive::Store`,
  `Layers::push_store`): a `[project] game=` folder with `.build.info` and
  `Data`; mods in HiveWE's order (`casc::prefixes`): the graphics mod's tileset,
  locale and itself, then the game's tileset, locale and itself, then
  `_Deprecated.w3mod`; the tileset the map's. `[reforged] hd=1` `_HD.w3mod`,
  `de=1` 2.0's `_DE.w3mod` in its place; `locale=` else the installed. A storage
  opened once is kept. A `.blp` it lacks is read as its `.dds`.
- **`.dds`** (blp-rs `dds`): DXT5, DXT1, ATI2 (BC5, z derived), DX10 (BC1 sRGB),
  8-bit RGBA by masks, every mip.
- **Models 1800** (mdx-rs): all of 3.0.1's byte for byte; skins
  (`Geoset::skin_of`: bones as places in `MATS`, weights); layers' textures by
  slot (`Layer::textures`, `diffuse`); `.tif` read as `.dds`.
- **HD layers:** normal, ORM, emissive, team colour textures and tangents
  (`TANG`), as HiveWE's `skinned_mesh_hd.frag`: team colour by the ORM's alpha,
  the normal map's xy (z derived) about the tangent (w the bitangent sign),
  emissive after light; the normal taken to the world so HD takes the map's day
  and night. Missing slots: flat normal, ORM without team colour, no glow.
  - Highlight as Retera's (HiveWE none): half vector, strength by smoothness
    (ORM G) and metal (B), coloured by reflections (slot 5, an environment map at
    the screen place) or the surface's.
  - A replaceable texture's stand-in takes the slot's suffix
    (`LordaeronFallTree_Diffuse`, `_Normal`, `_ORM`, `_Emissive`), else trees
    come out red.
- **Since 2.0:** the trigger editor's phrases in `TriggerData.txt`
  (`_Name_DisplayName`, `_Name_Parameters`); sounds `.ogg`; object words in the
  skin strings (`key:hd` with HD).
- **e2e:** `WC3_GAME=<a Reforged install> E2E_HD=1 node e2e/run.js`; the ambient
  bird (AObd) crossing a block in a frame is logged `KNOWN (HD)`, not a blink.

## Left

- Symmetry: dragging things moves no twins.
- Not done of World Editor's room: units under a building, a town hall within
  750 of a gold mine, doodads on cliffs and water (`onCliffs`, `onWater`).
- Fog's exponential styles are drawn linear.
- A placed model's directional light isn't drawn.
- Low priority, needing research (World Editor's own ways, found from Blizzard's
  maps):
  - the minimap picture `war3mapMap.blp`: 19/255 off on average, bluer on
    Northrend snow (the ignored test
    `minimap_pictures_near_world_editors_in_blizzards_maps`); tried and worse:
    the tileset's day light (21.4), a texture's first cell (20.1), its median
    (19.1);
  - the minimap icons `war3map.mmp`: World Editor's exactly in 96 of 108; the
    rest a pixel off along the playable area's shorter side near its ends; tried
    and worse: one scale, unrounded centring, size rounded down or to nearest.
    Measured before `icon_at` was read from worldedit.exe (2026-12-16): measure
    again first.
