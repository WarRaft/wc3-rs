# wc3-rs
The ultimate high-performance Rust ecosystem for Warcraft III map development, modding, and asset parsing.

<a href="https://send.monobank.ua/jar/7uKvD6jK8T"><img src="extension/images/donate.svg" alt="Donate via monobank jar" width="200" height="52"></a>

## Open tasks

What's known to be next, so work can pick up where it stopped (each
item's details are in its section below):

- **Now: editing models** (`.mdx`, `.mdl`), after Retera's Model Studio
  (`../ReterasModelStudio-master`), aimed at MCP: tools a model (an AI
  agent) edits them with. Done (2026-11-29): `mdx-rs`'s `edit` (one
  operation at a time, as Retera's actions: a model's name and blend
  time, a texture's path and replaceable id and wraps, a material's
  priority plane, a layer's filter mode, texture, alpha, unshaded and
  two-sided, an animation's name, interval, speed, rarity, looping and
  its deletion, a node renamed, a geoset deleted with what refers to it,
  the whole model scaled or moved, the extents recalculated; what can't
  be done changes nothing), and wc3-mcp's `mdx_edit` (those, in order)
  and `mdx_write` (MDL text, whole or lines of the model's replaced:
  everything else, vertices and keys included). Then the keys (a node's
  translation, rotation in Euler degrees or a quaternion, scaling: one
  set or deleted at a frame, a track's interpolation and global
  sequence, a track deleted: `mdx_edit`'s `set_key` ...), and the
  editor's text mode: a `.mdx` opens as MDL (the server's `models`, the
  objects' scheme: saved back as the model), a `.mdl` as itself, both the
  language `mdl` (highlighted, its errors at their lines), and **Convert
  Model** both ways. Then bones added (`add_bone`, `set_parent`,
  `set_pivot`) and vertices rigged to them (`rig`: all, by index, in a
  box, or a bone's; matrix groups, Reforged's skin weights), and a
  geoset or an animation taken from another model (`import_geoset`,
  `import_sequence`, as its `ImportPanel`; visibility not yet), a
  geoset split, team colour added under it (or some of its triangles),
  normals flipped or made again (`split_geoset`, `add_team_color`,
  `flip_normals`, `recalculate_normals`). And the model viewer: a
  `.mdx` opens drawn (`wc3 model`, `editor/src/viewer.rs`: the World
  Editor's `placed::load_parsed` of the model with the animation picked
  as its only one, its textures through the file's project, up to 1024
  pixels a side; the page `webview/model.js` over `editor/objects.js`
  and `particles.js`), following its MDL text live; and edited there (Edit: the bind pose,
  vertices picked by a box, moved, turned, scaled by a drag, deleted,
  split off, team colour, normals, rigged to a bone; each an `mdx-rs`
  operation the viewer's process does on the text, `viewer::EDIT`, the
  changed lines replaced, VS Code's undo taking it back). Then bones in
  the viewer (picked, their pivots moved, added, put under another) and
  keys (Animate: an animation at a frame, the bones there from
  `anim::Skeleton` in the view's JSON, `skeleton`; a drag a key of the
  frame: `key_move`, `key_turn`, `key_scale` worked out in the parent's
  space by `viewer::pose_key`, `key_delete`). Then materials and
  textures in the viewer (its Materials panel; `mdx-rs`'s `AddTexture`,
  `AddMaterial`, `AddLayer`, `DeleteLayer`, `SetGeosetMaterial`), its
  animation smooth (baked 60 a second, the shader between two frames,
  the World Editor's too) and a still frame exact (`viewer::VIEW`'s
  frame: `anim::Rate::At`, one frame sampled within the animation).
  Then geosets' visibility: keyed in the viewer (its Materials panel:
  shown at the frame, a key, the first in the animation with one at its
  start as it was), brought by `import_geoset` (its keys by the
  animations' names); and the viewer's first line its name and what's
  in it, the controls under it. Then, of WhiteoutFlakes
  (`../WhiteoutFlakes-master`, a renderer and viewer: its
  `tools/basic_viewer`), the viewer's View: grid, particles, bones,
  attachments and events named (`mdx-rs`'s `Model::extras`), collision
  shapes, the model's cameras (`Model::cameras`), speed, non-looping held
  or looped, the game's light of a tileset's day and its time. Next, the
  rest of the best of the two:
  - Done: export to glTF (`editor/src/gltf.rs`, the viewer's Export,
    wc3-mcp's `mdx_export`), Save As classic (`mdx_rs::convert`; every
    HD model of the storage converts), with its textures as BLP
    (`editor/src/classic.rs`: beside it, their paths from the map's root
    folder; team colour from the ORM's alpha a layer under the diffuse:
    Reforged's Footman saved so is drawn as the game's units are). A fix
    on the way, the World Editor's too: a material's layers at one depth
    drawn over each other (`depthFunc(LEQUAL)`; a classic model's
    texture over its team colour was lost). And Save As Reforged from
    classic (`convert::to_reforged`: 1100, the legacy shader, as
    Blizzard's SD models in Reforged; every classic model converts and
    comes back);
  - Done too: animations layered (the viewer's Layers: each its weight,
    on a bone and what's under it; `anim::Layer`, mixed where the bones
    are worked out);
  - Done too: events' sounds played (`SNDx` through the game's
    `AnimLookups.slk` and `AnimSounds.slk`, as the animation passes them);
  - Done too: the trees' and cliffs' replaceable textures of the tileset
    picked (`viewer::replaceables`: `DestructableData.slk`'s texFile by
    texID, `CliffTypes.slk`);
  - Done too: SD and HD (the viewer's Graphics: the game's model of the
    file's name of Reforged's SD or HD files, `viewer::game_name`);
  - Done too: frames exported (PNGs, a sheet, a GIF; angles, transparent,
    cut: `editor/src/capture.rs`);
  - Done too: the storage explorer (`extension/storage-explorer.js`:
    the game's files as tiles with pictures, `wc3game:` read-only, copied
    into the project): everything of WhiteoutFlakes' for Warcraft III
    taken but its renderer's own lighting (IBL, shadows, bloom, depth of
    field) and its other games;
  - Done too: particle and ribbon emitters edited (the viewer's
    Particles; `SetEmitter`, `AddEmitter`, `SetRibbon`, `AddRibbon`);
  - Done too: texture animations drawn and edited (Materials;
    `*TextureAnimation*` ops);
  - Done too: lights edited (Effects; `SetLight`, `AddLight`); colours
    read as the game does (a static one red, green, blue, keys blue
    first: Waric's);
  - Done too: attachment points edited (Effects; `SetAttachment`,
    `AddAttachment`);
  - Done too: cameras edited (Effects; `SetCamera`, `AddCamera`,
    `DeleteCamera`);
  - Done too: animations added, empty or copied (Animations;
    `AddSequence`, `Model::copy_frames`), their extents measured from
    their frames (`editor::extents`, `measure_extents`; about Blizzard's
    own: the Footman's Decay Bone theirs bigger, something of the flesh
    counted);
  - nodes deleted with the rest renumbered (`DeleteNode`; the edit
    mode's picked bones, the Effects' items).
  - Reforged's skin read right: its bones places in the geoset's
    matrices (`MATS`), not node ids (mdx-rs `Geoset::skin_of`); the HD
    models drawn, exported (glTF, classic), rigged and their nodes
    deleted by it.
  Everything after this item is **low
  priority** (the user, 2026-11-29): AngelScript in the game, Wine's
  slowness, the research items, vJASS's leftovers, the natives' base,
  the campaign editor.

- **The build** (see [Building a map](#building-a-map)).
  - Of JassHelper's manual (its every example run by `wc3-build`'s
    `tests/manual.rs`): all of it is read and built (`//! external` runs
    its tool on the map: `[external]`); what its examples still fail on
    is the manual's own (typos, errors shown on purpose, fragments).
    Gone through again (2026-11-29): 92 of 121 blocks clean, each of the
    29 others the manual's (an undeclared `pair`, `B.msg()` for `A`, `set
    B.deleg`, `return s=`, a Zinc `;` left out, a `globals` of a struct's
    `.create()` it calls illegal ...); interfaces' and `stub` operators and
    index space past 8190 (`struct X[10000]`, `extends array [20000]`,
    Zinc's `struct[20000]`) built. Fixed then: a `constant key` needs no
    value (`constant-without-value`), and an instance's array field
    without a size is said as JassHelper says it (`Expected [size].`:
    it needs one), not as something not built yet.
  - The code checked over the real projects (2026-11-29): a map's own
    script (`war3map.j` in a map: World Editor's or a build's) has its
    style left unsaid (`empty-branch`, `unused-local`: thousands of
    World Editor's empty `else`s, CruiserCommand's 1254), what's wrong
    still said; a Reforged storage's frame files found by the path a
    map's names (`file_at`: the `:` after `War3.w3mod` a separator), and
    the game's `.fdf` files under `UI\FrameDef` the list doesn't name
    read too (a map's may include them: `InfoPanelTemplates.fdf`).
  - Lua runs in the game (2026-11-29: Diablo Reforged's Lua map loaded
    in Reforged on macOS, Test Map); AngelScript not yet (UjAPI: the
    lowest priority, below). JassHelper's own manual is in
    `../JassHelper-manual/Writerside/topics`: what's left of vJASS is
    checked against it.
- **The World Editor** (see [World Editor](#world-editor)): its steps,
  in order; the first not done is next. Done: 1 (the shell), 2 (terrain), 3 (cliffs), 4 (doodads and units),
  5 (overlays), 6 (editing: terrain brushes, things placed, regions,
  pathing, cameras, a thing's properties, sounds, the object
  editor's first part), 7 (in step with the rest), 8a (animation), 8b (particles),
  8c (light), 8d (the map's size and tiles), the leftovers; Reforged HD
  a (the storage), b (the game's layers), c (`.dds`), d (its
  models), e (the HD shaders), f (2.0's mods and HD terrain).
  What's left of it, beyond the steps:
  - Test Map with the classic game on macOS: 1.26a in wc3-run (Wine
    dropped, 2026-12-01); Reforged on macOS runs (a Lua map loaded:
    Diablo Reforged); AngelScript (UjAPI) at the lowest priority;
  - done: the AI editor, in steps: (1) done: `../wai-rs` reads and writes
    `.wai` (Blizzard's two byte for byte; the community's layout
    corrected on them); (2) done: its text form, as the other files
    have (`wai_rs::text`: BNI, a condition's test as a trigger's line;
    the server's `ai.rs`, the functions' parameter counts from the
    layers' `TriggerData.txt` and `AIEditorData.txt`, `Names::
    ai_functions`; VS Code shows and saves it, e2e `wai`; MCP
    `wai_text`, `wai_write`); (3) done: the AI Editor (`wc3.ai`,
    `extension/ai-editor.js`, `webview/ai.js`): a `.wai` opens in it
    (WC3: Open in AI Editor over its text), World Editor's tabs over its
    text form: General (name, race, workers and buildings, the options),
    Heroes (three, the chances of their orders, skills), Conditions,
    Building, Harvesting, Targets, Attacking (minimum forces, delay,
    repeat, waves, groups and their units); every change written back
    into the text as `wai_rs::text` writes it (the page's own reading and
    writing give Blizzard's two back unchanged), the text's own changes
    on the page at once; objects named beside their ids (the server's
    `OBJECT_NAMES` query, the project's game and map), the AI's heroes
    (`1HIA`) by theirs. A condition's test is the trigger editor's
    phrase: its values clicked to pick a preset, an object, a call or a
    value typed, `ƒ` another condition function, `✎` its line as text;
    through the trigger editor's own machinery (`ai::condition`, the
    `AI_CONDITION` query: the test as a trigger of one condition, viewed,
    its choices, edited, the condition line it then has), with the AI
    editor's functions among the calls (`Names::ai_ui`:
    `[AIFunctions]`, `[AIFunctionStrings]`, `wai_rs::trigger_data_with_ai`,
    `trigger_strings_with_ai`); objects' ids in it named. Export AI
    Script: the `.ai` World Editor exports of the text as it is now
    (`ai::condition`'s `op::SCRIPT`, `wai_rs::script`, the date local
    time as World Editor writes it), saved where the user picks (beside
    the file by default). e2e `ai-editor` (the export as World Editor's
    byte for byte but the date); (4) the script
    it makes (`.ai` over `common.ai`), as World Editor's Export: done
    in `wai_rs::script` (byte for byte as World Editor 1.26 exported
    Blizzard's two, the user's exports in `../wai-rs/tests/blizzard`,
    but the date; `Names::ai_words`; MCP `wai_script`); what neither
    export has is made as the rest suggests (`../wai-rs` README).
- **Languages as sections** (see [Languages](#languages)): done. The
  sections (`[jass]`, `[vjass]`, `[zinc]`, `[cjass]`, `[lua]`, `[as]`,
  `enable`, `[jass] strict` and `file=`), a file's header settings, lint
  in comments; one engine for macros and includes with every token's
  source (`parser-rs`'s `expand`); `//! import` and cJass's `include` as
  text put in place (units); cJass's features each switched by name, a
  feature off a file uses an error with its fix; cJass's library as
  AdicHelper ships it; JassHelper's preprocessor as its source
  (`../vjass`, 0.A.2.B) reads.
- **Every real map built** (2026-11-29, `../maps`'s eleven projects, each
  built from a project of its own beside it): none has an error, and
  each `war3map.j` the build makes checks clean as strict JASS over the
  game's `common.j`, `Blizzard.j` (UJAPI's for The Castle). A map with
  no triggers and no project's code (a protected one: LastGuards, LiA,
  Edemium, Castle Revival and Diablo Reforged in Lua) keeps its own
  script, the `war3map.wct` left in it not built; Edemium's own has its
  author's return-bug casts.
- **Extended declarations of functions** (`jass-rs`'s `doc`). A function's declaration says more than its types: what its
  arguments mean, so the editor helps where they're written.
  - **Typed rawcodes**: a function that takes a unit's, an ability's, an
    item's id doesn't take any rawcode (`CreateUnit(p, 'hfoo', ...)`):
    checked against the object data, completed, linked to the object.
  - **Colors**: a function that takes a color as three (or four)
    arguments (`SetUnitVertexColor(u, r, g, b, a)`) gets a color picker
    over them.
  - **Strings**: what a string argument is, a path to a file
    (`BlzLoadTOCFile`), a frame's name (`BlzCreateFrame`), a frame's
    type, a key: linked, checked and completed as such. Today strings
    link softly, by their text alone (see
    [Frame definitions](#frame-definitions-fdf)); a declaration will
    pin what a literal means.
  - **Where it's written** (decided, 2026-11-29): a doc comment above
    the declaration, jassdoc's format with our tags (`@param unitid
    @rawcode unit`, `@param path @file`, `@frame`, `@frametype`,
    `@color red green blue alpha`), for the game's natives and a map's
    own functions alike; `jass-rs`'s `doc` reads them (`comment_above`,
    `parse`; it was the crate `native-rs`, 2026-12-04). The game's
    natives are described by jassdoc, read from the user's own copy
    (`[project] jassdoc=`, the server's `jassdoc.rs`; jassbot's page
    says its data is free, but the repository has no license file),
    till the base is the site's (below).
  - done: a JASS declaration's doc comment shown in its hover (the
    server's `index::hover`, `jass_rs::doc::Doc::markdown`): description,
    arguments with their meanings, notes, bugs, patch, async; a game's
    native or function (its scripts have no comments) by its name in
    the project's jassdoc (`index::jassdoc`, read once while its
    `common.j` is unchanged), MCP `jass_natives` too;
  - done: a rawcode literal passed where a declaration's doc comment
    says an object's id goes (`@param t @rawcode unit|item`): its hover
    the object's name and kind, the game's or the map's, or that no
    object of those kinds has it (`index::rawcode_argument`, the call
    and argument found on the line; `rawcode_hover` with the project's
    objects' names, read only then); a warning, `unknown-object`, for
    one no object of those kinds has (the workspace's `check_objects`,
    with the names' check: `index::rawcode_arguments` over the file, each
    callee looked up once; a code check of CruiserCommand as fast as
    before); typing one (after `'`) completes it with the objects of
    those kinds, each its id and name (`index::rawcode_typed`,
    `rawcode_completion`). As the names' check, a file that doesn't
    parse isn't checked, and the objects changed are seen when the code
    is checked again. e2e `rawcodes` (the Diablo map: Footman, 899
    units);
  - done: colors: a call's arguments its callee's doc comment says
    make a color (`@color r g b a`, alpha optional), each a number
    written (0-255; `$ff`, `0xff` too), side by side in their order:
    VS Code's color square on them (the `Colors` query, `code_colors`),
    a color picked written back as many numbers as there were. e2e
    `colors`;
  - done: strings: a path passed where a declaration's doc comment says
    a file goes (`@param path @file`) that neither the project nor its
    layers have (`missing-file`: a resource as the game looks it up, its
    kind by its extension, every kind's for none; the layers opened once
    per lookup, `Workspace::layers`, till they change on disk), and a
    name where a frame goes (`@frame`) that nothing declares, where the
    game's frame files are seen (`unknown-name`): the workspace's
    `check_arguments`, with the objects' ids'; `index::string_arguments`.
    A code check of CruiserCommand as fast as before. e2e `strings`.
  - done: a link on an object's id there (`file_links`:
    `object:<kinds>`) to the object in the World Editor's object editor:
    the file's project's editor opened (`wc3.showObject`), the object of
    the first kind that has it picked and scrolled to
    (`Panel::showObject`). e2e `rawcodes`.
  - The game's natives say nothing of rawcodes, colors, files or frames
    yet: jassdoc has no such tags; they come with the user's own base of
    the natives (low priority, above).
- **MCP: what the editor can do and the agent can't yet** (see
  [MCP](#mcp); navigation, `code_definition` / `code_references` /
  `code_symbols`, is done). In order:
  - done: `obj_values`, an object's every field as the game sees it (the
    game's tables and profiles with the map's object data over them:
    `wc3_editor::objdata::rows`, the object editor's own), not only what
    the map changes (`obj_get`); `obj_find`, the objects (the game's and
    the map's) by name or a field's value (the units with more than 1000
    hit points);
  - done: `map_derive`, what World Editor makes again on save after the
    terrain or what's placed changed (`w3e_brush`, `w3e_tiles`,
    `doo_new` ...): `war3map.wpm` (`wc3_editor::pathing`, made anew:
    what a brush painted can't be told from the files), the minimap's
    `war3mapMap.blp` and `war3map.mmp` (`wc3_editor::minimap`), through
    `Session::derive` (save's own code). On three Blizzard maps: the
    icons byte for byte, the pathing 99.3–99.6% of cells;
  - done: `game_read` / `game_find`, a file as the project's layers find
    it (`game=` and roots, last found wins: `game::Lookup`; with a kind
    as the game looks a resource up, `resource::find`), whether paths
    are there and where from, the names matching a mask; `game_missing`,
    the paths a map names that neither its files nor the game's have:
    the object data's models, icons and textures (a doodad's or
    destructable's model of variations its first, `Name0`; `.mdl`
    alone, the "no model" way, not a path), the sounds' files, the
    script's string literals with a resource's extension. On the
    projects' maps what it finds is missing indeed (Diablo's stripped
    imports; `null.mdl`, `dammi.mdl`: a model left out on purpose);
  - done: `code_format`, a file formatted as the editor does
    (`format::edits`, the project's dialect), written or shown;
  - done: `blp_image` (BLP, DDS, TGA, `.shd` to PNG, by the server's
    `texture` decoder; from disk, a map, or the layers as the game finds
    a texture) and `blp_write` (PNG, JPEG, GIF, TGA, BLP, DDS to a BLP1
    JPEG, blp-rs with libjpeg-turbo; alpha when there is any, mips);
  - done: `trg_jass` in Lua and AngelScript (`language`: the server's
    `triggers::converted`, as `TriggerLua` / `TriggerAngelScript`, over
    the layers' common.j and Blizzard.j);
  - done: FDF, `fdf_frames` (a file's frames as a tree: kind, type,
    name, what it inherits; or a frame by name in every `.fdf` the
    layers have, with its text) and `code_check` saying it checks frame
    files too (the workspace's `check_frames`: the sources' `.fdf` and
    `.toc`);
  - done: `test_map` (`test_map::run`, as `wc3 test`; its description
    tells the model to run it only when the user asks: it starts the
    game).
- **vJASS's names, what's left** (`jass-rs`'s Symbols, `names`):
  - done: a struct's members are its struct's (two structs' `path` two
    symbols, in navigation and rename alike), by the type a use is on
    (a local's, a parameter's, a global's, a field's declared type,
    `this`); after a call (a method's `returns`) the type isn't told and
    the member is matched by its name;
  - done: a `public` name is one symbol wherever it's spelled, alone in
    its library, `Lib_name` outside (`Occurrence::public`); a rename
    changes its own part (`Lib_Start` to `Lib_Go`);
  - done: a module's methods see the members of the structs implementing
    it, any file's (`jass_rs::Around`, the workspace's `module_around`;
    a change to such a struct reads the files declaring modules again),
    in navigation and the names' check alike.
- **Low priority: the natives' base on warraft.org** (decided
  2026-12-04). The natives are posts on the site, uploaded by the user:
  the truth for their descriptions and tags (`@rawcode unit` ...);
  translated by the site's translations (website-rs README
  "Translations"), commented on there. The editor will read them by the
  site's API (a local copy kept for offline), and then the server's
  `jassdoc.rs` and `[project] jassdoc=` go.
- **Low priority, needing research.** What World Editor makes on save
  by a way of its own that isn't known; each needs that way found out
  (from Blizzard's maps in the game's folder, not maps edited by hand)
  before more work is worth it:
  - **the shadow map** (`war3map.shd`): not made, left as it is. No one
    has its algorithm (the best fitted model known agrees on 67% of the
    cells); see "The shadow map" in [World Editor](#world-editor);
  - **the minimap's picture** (`war3mapMap.blp`): 19 of 255 off World
    Editor's on average (Blizzard's 108 melee maps), most on Northrend's
    snow, bluer there: how World Editor lights the ground it renders;
  - **the minimap's icons** (`war3map.mmp`): World Editor's exactly in
    96 of the 108 maps, the rest a pixel off here and there on a
    shorter side: its rounding there. Looked into (2026-11-29): the 12
    are off only along the playable area's shorter side (y on wide maps,
    x on SavageStorm and ScorchedBasin), only near its ends, World
    Editor's a pixel nearer the middle. Tried and worse: one scale for
    both sides, the shorter side centred unrounded (86 alike); its size
    rounded down (93) or to the nearest (90) instead of up.
- **UjAPI (the AngelScript output, its maps in the game): the lowest
  priority** (decided 2026-12-02). The players it's for haven't taken to
  it; by the time they do, our own host bot and our own JASS VM
  ([Running the script ourselves](#running-the-script-ourselves-planned))
  give what it gives, inside a sandbox. What's built of it stays.
- **The campaign editor: the lowest priority.** The work is aimed at
  multiplayer; today's maps make campaigns for several players, and
  tools to carry data between maps exist already. Not before everything
  else.
- **Tests in the editor** ([below](#tests-in-the-editor)): only the work
  in hand has steps in `extension/e2e/suite.js`; a step goes when its
  work is done.
- **Data**: the real maps tested are in `../maps` (Diablo III beta, The
  Castle, CruiserCommand, LastGuards, three-corridors, Edemium; NewKa, a
  cJass map saved by an AdicHelper newer than 1.4.1.5, built clean into
  strict JASS; LiA, protected like LastGuards, its `war3map.j` alone of its
  code; Castle
  Revival and Diablo Reforged, Reforged 2.0 maps: `w3i` 39, `doo` 13,
  `w3r` 7, `w3c` 3, read; their files over 90 MB not in the repository: GitHub's
  limit), each a project of its own (`wc3.bni`). Edemium's dummy units
  name models nowhere (`1.mdx`, `null.mdx`), Castle Revival imports text
  models (`.mdl`): read as Reforged reads them, a `.mdx` not found taken
  as the `.mdl` of its name (`mdx-rs`'s MDL; a broken one's error at its
  line), `placed::tests`. three-corridors'
  custom script is vJASS and Zinc as real libraries write them (95
  textmacros, 13 Zinc blocks, 43 libraries: Nestharus', Bribe's,
  BPower's) and builds clean (`wc3-build`'s README, Tests); none uses
  hooks or Zinc's arrays of several dimensions, which only tests
  cover. The
  build's and the server's tests on real maps take their paths from
  environment variables (`WC3_PROJECT`, `MAP`, `EXTRACT_MAP` ...: see
  each test).

## Projects

A project is made from a folder or from a map, both on the Explorer's
right click (`extension/project-new.js`):

- **New Project…** (a folder; also the command, the WC3 Maps view's
  title and its welcome): `wc3.bni` saying what each section is for,
  `root/` its root (the map's files, made by the World Editor, offered
  at once).
- **New Project from Map…** (a `.w3x` / `.w3m`): the project in the
  map's folder; the map as it was kept in `.backup/`, the project's own
  copy `map.w3x` (`map.w3m`) the lowest root, `root/` over it (what
  Convert Map to Folder takes out of the map goes there). A map in
  `.backup/`, or in a folder that's a project already, makes none.

A map's copy in `.backup/` is named by when it was made:
`YYYY-MM-DD_HH:MM:SS_<its name>` (`2026-12-06_05:34:12_map.w3x`, local
time; on Windows, which takes no `:` in a name, `HH-MM-SS`).

Both make `.gitignore` or add the lines it lacks: `.DS_Store`, `build/`,
`.wc3/`; from a map `.backup/`, and `map.w3x` itself when it's over
90 MB (GitHub refuses files over 100 MB). Both ask for the game's
folder: one remembered between runs (each one a project was made with,
while it's still a game's folder), one another project of the workspace
names, another (checked: War3.mpq, War3x.mpq, War3Patch.mpq or
`.build.info` in it), or later. The MCP server's `project_new` makes the
same.

A map's page (a `.w3x` / `.w3m` opened) gives each action a section of
its own (a heading, what it does, its button under it: World Editor,
Files, Names of the files, Map as a folder) and says what the map lacks
to be worked on, a titled notice with what to do under it: in no project
(Create Project: the page of its `map.w3x` then), a project with no
game's folder or one that isn't (Choose the Game's Folder…: written as
`[project] game=`; Open wc3.bni), a project whose roots it isn't one of
(Add It as a Root), roots that are wrong (one missing, given twice,
holding another: Open wc3.bni). Until it has them every action is off
(Open as Folder too): without a project and its game nothing is done.
Nothing watches for changes: the page
checks again when it shows and before every action. Open in World
Editor, Restore (listfile), Deep search and Convert to Folder, clicked
while something's lacking (the game's folder deleted since, say), do
nothing and show the notice again; a notice's own button checks first
too (the game chosen meanwhile: nothing asked, the notice gone).

- **Restore (listfile)** and **Deep search** never change the map: the
  names found go into the project's `(listfile)`, a file root right over
  the map (`root="(listfile)"`, made with the file beside `wc3.bni`
  when it has none), added to what it has. A file root is a layer of
  itself under its name, and the layers' names are what each layer has
  and what every `(listfile)` among them names (the map's own, a file
  root, one in a folder root): the map's files it names are found.
- **Convert to Folder** (and the MCP server's `map_to_folder`) writes a
  map's named files into the project's folder root over it (file roots
  between them passed over); with none, `root/` is made and written as
  `root=root` right under the map (under its `(listfile)`). It asks in
  the map's page, in a dialog of its own (the editor stays usable; a map
  right-clicked has its page opened for it): what will be done, then
  each file the folder already has (Overwrite, Skip; "do the same for
  the others"): one skipped keeps the folder's and still leaves the map.
  What was done is said under its button. A copy of
  the map as it was goes into `.backup/` first. The files are taken out:
  those written leave the map and their names its `(listfile)`; the map
  stays under the folder with only its files without a name. A
  `(listfile)` left empty goes (the file and its `root=`); a map left
  empty goes too (to the trash), its `(listfile)` with it.

A folder with a **`wc3.bni`** file in it is a **project**, the way a folder
with `Cargo.toml` is a Rust package. Every file in that folder and below
belongs to the project and is read with its settings.

- **Finding the project.** For each file, the nearest `wc3.bni` in its
  folder or any folder above it wins. So a nested `wc3.bni` starts its own
  project, and a file with no `wc3.bni` above it has no project and uses
  the defaults.
- **The format** is BNI (see [`bni-rs`](../bni-rs/README.md)), so `//`
  comments, quoted values and comma-separated lists work as in any other
  BNI file. Section and key names are case-sensitive.
- **Every setting is optional.** An empty `wc3.bni` is a valid project
  that only marks its root: its settings apply below it, but it has no
  files until `[code]` or `[map]` names them.
- **Three sections, three things.** `[project]` is the game the project
  is for (`game=`), `[code]` its code (`sources=`, `exclude=`), `[map]`
  its map (`root=`). Code is found by masks and relative paths; the map
  by its roots, whose top is the map's top.

```ini
// wc3.bni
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
root=scripts

[build]
name=debug

[build]
name=release
out=release/map.w3x
uglify=1

[vjass]
enable=0
```

| section     | key       | value                                    | meaning                                                                 |
|-------------|-----------|------------------------------------------|-------------------------------------------------------------------------|
| `[project]` | `game`    | one path per line, absolute or relative to the project root | a game folder; repeat for more, each over the ones before |
| `[project]` | `jassdoc` | a path, absolute or relative to the project root | a copy of [jassdoc](https://github.com/lep/jassdoc) (`common.j`, `Blizzard.j`, `common.ai` with doc comments): the game's natives and functions described by it, in a hover and MCP `jass_natives` (`native_rs::Base`) |
| `[code]`    | `sources` | masks (a plain path too), comma-separated, relative to the project root | the project's code |
| `[code]`    | `exclude` | masks, comma-separated, relative to the project root | what isn't code, even inside `sources`; the roots aren't touched |
| `[map]`     | `root`    | one path per line, absolute or relative to the project root: a folder or a map (`.w3x`, `.w3m`) | a layer of the map: its top is the map's top; repeat for more, each over the ones before |
| `[build]`   | `name`    | a name, unique in the project            | a build scenario (debug, release ...), a `[build]` each: see [Building a map](#building-a-map); one without a name is the default (one at most), built when none is named, its map `build/map.w3x` |
| `[build]`   | `out`     | a path, relative to the project root     | where the map is written; `build/<name>.w3x` without it; never inside a `[map]` root or the `[code] sources` (an error: the next build would read it) |
| `[build]`   | `uglify`  | `1` or `0`                               | the script's names made short (see "Shorter names" below); `0` without it |
| `[build]`   | `inline`  | `1` or `0`                               | one-line functions' calls inlined, as JassHelper does (see "What a build does to the script" below); `0` without it |
| `[build]`   | `dead_code` | `1` or `0`                             | the functions and globals nothing reachable uses left out; `0` without it |
| `[build]`   | `string_hash` | `1` or `0`                           | `StringHash("text")` of a literal worked out as the game does; `0` without it |
| `[jass]` `[vjass]` `[zinc]` `[cjass]` `[lua]` `[as]` | `enable`, `strict`, `file`, cJass's features | see [Languages](#languages) | the languages read, strict JASS and its program, cJass's features; a file's header sets the same keys |
| `[jass]`    | `string_limit` | a number of bytes, 0 for none | `long-string`'s limit of a string literal: 1023 without it (vanilla; UjAPI and Reforged keep more) |
| `[jass]`    | `concat_limit` | a number of bytes, 0 for none | `long-string`'s limit of a concatenation of literals: 4092 without it |
| `[lint]`    | a rule or group id | `off`, `warning` or `error`     | turn a lint rule (or every rule of a group) off or on, at that level (see [Lint](#lint)) |
| `[external]` | a tool's name | its program and first arguments, comma-separated BNI strings (`"wine","tools/ObjectMerger.exe"`; a program with a `/` relative to the project root) | the tool JassHelper's `//! external NAME` runs on the map built (see below) |
| `[test]`    | `build`   | a `[build]`'s name                       | the build Test Map runs; the default without it |
| `[test]`    | `game`    | a path, relative to the project root     | the game's folder Test Map copies the map into and runs the game in: 1.26a (wc3-run on macOS) or Reforged; the last `[project] game` with the game without it |
| `[test]`    | `window`  | `1` or `0`                               | the game in a window (`-window`; Reforged's `-windowmode windowed`); left out, a window on macOS and Linux (wc3-run, Reforged on a Mac), the whole screen on Windows |
| `[test]`    | `command` | its program and arguments, comma-separated BNI strings; `{exe}` (the game's `War3.exe`), `{game}` (its folder), `{map}` (what `-loadfile` gets: `Maps\Test\WorldEditTestMap.w3x`, the `.wgc`, `map=`) filled in | what runs the game with the map instead: on Windows `{exe} -loadfile {map}` without it, elsewhere wc3-run (1.26a) |
| `[test]`    | `map`     | a map as the game's folder has it (`Maps\Melee\(2)HillsOfGlory.w3m`) | run instead of the build (nothing built): the game's melee maps with computers |
| `[test]`    | `player1` … `player24` | comma-separated, any order: `user`, `computer` or `observer`; `human`, `orc`, `nightelf`, `undead` or `random`; `easy`, `normal`, `hard`; `team:N`, `color:N` (from 1), `handicap:N` (50–100), `script:"AI\my.ai"` (a computer's own AI) | the game's slots (a `.wgc`, below): `player1=user,human`, `player2=computer,orc,hard`, `player3=observer` |
| `[test]`    | `speed`   | `0` paused, `1` 100%, `4` 400% …         | the game's speed (a `.wgc`) |
| `[test]`    | `fog`, `victory` | `1` or `0`                        | the fog of war, victory and defeat; `0` off (a `.wgc`) |
| `[features]` | `wc3run`, `replacements` | `1` or `0`                  | what the map asks of wc3-run beyond the original game (`WC3RunVersion`; every proven replacement on), built into the map as `war3map.bni` |
| `[graphics]` | `shadows` | `1` or `0`                               | wc3-run's sun shadows in this map (`0`: a map whose light isn't a sun's); `war3map.bni` |
| `[graphics]` | `shadow_strength` | a number from `0.2` to `0.8`     | how much of the sun a shadow takes; `0.5` without it; `war3map.bni` |
| `[graphics]` | `reflections` | `1` or `0`                           | wc3-run's reflections on the water (what stands at its edge mirrored in it); `0`: none (lava, slime); `war3map.bni` |
| `[graphics]` | `ssao`    | `1` or `0`                               | wc3-run's ambient occlusion (the sky's light less where things close a place in: between rocks, under trees); `0`: the game's flat sky light; `war3map.bni` |
| `[graphics]` | `contact_shadows` | `1` or `0`                       | wc3-run's contact shadows, with its shadows (a short way towards the sun closed: feet, grass, stones' bases); `war3map.bni` |
| `[graphics]` | `contact_shadow_length` | `8` to `64` (`32`)         | how far towards the sun they look, world units; `war3map.bni` |

- **`[external]`: JassHelper's tools.** A build runs each `//! external
  NAME args` and `//! externalblock [extension=x] NAME args` ... `//! i
  line` ... `//! endexternalblock` of the code on the map it wrote, in
  order, as JassHelper does: the program `[external] NAME=` names, its
  arguments there, then the map's path, the lookup paths (`;` between,
  `/` for `\`: the project's folder, its roots, its game folders) and
  the directive's own arguments (`"..."` one); a block's `//! i` lines
  are the tool's input, or the file `$FILENAME$` names (with its
  `extension=`), run in the project's folder. A tool that ends with
  other than 0 fails the build, with what it said at its line; what it
  says otherwise is a note. Code alone (no `[map]`) makes no map: an
  error.
- **`[test]`: Test Map.** As World Editor's: the map built (`[test]
  build`, else the default), copied into the game's folder (the last of
  `[project] game=` with `War3.exe`) as `Maps\Test\WorldEditTestMap.w3x`,
  where World Editor puts it, and the game run with it, the game's own
  command line (`War3.exe -loadfile Maps\Test\WorldEditTestMap.w3x`,
  run in its folder, not waited for). A script with errors isn't run.
  Reforged (a game folder with `_retail_/x86_64/`) runs on macOS and
  Windows itself: its program (`Warcraft III.app` on macOS, `Warcraft
  III.exe` on Windows) with `-launch -loadfile <map>` (`-windowmode
  windowed` for `window=1`), the map in the user's own maps
  (`~/Library/Application Support/Blizzard/Warcraft III/Maps/Test` on
  macOS, `Documents\Warcraft III\Maps\Test`) as `WorldEditTestMap.w3x`
  (`test_map::reforged_in`, `map_path`). Run for real on macOS
  (2026-11-29, Diablo Reforged, a Lua map): built, copied, the game
  started with it (its log opens the map); it asks for a Battle.net
  login first (and, the game on an external drive, macOS's leave to
  read it), the user's to give.
  **A game configuration** (`.wgc`, `server/src/wgc.rs`; ChiefOfGxBxL's
  WC3MapSpecification `GameConfiguration/1.md`, XGM's "wgc file
  format"): World Editor's AI testing gives the game the slots instead of
  a lobby. Any of `[test] player<N>`, `speed`, `fog`, `victory` given,
  Test Map writes `Maps\Test\WorldEditTestGame.wgc` beside the map (the
  map, `map=` or the test map; Reforged's by its whole path) and loads it
  instead (`-loadfile`, `{map}`); without slots Player 1 is a user of a
  random race. Run for real (2026-12-01, 1.26a in wc3-run):
  `(2)HillsOfGlory.w3m`, two computers, an observer at 400%: the game
  started with no lobby, the observer's view, both building.
  `wc3 test [name] [--project <path>]`, the extension's Test Map (the
  button over `wc3.bni`; the World Editor's Test map, which saves
  first). The game's folder is checked first, and simply: Warcraft III
  1.26a (`Game.dll` 1.26.0.6401, its `VS_FIXEDFILEINFO`) runs, on macOS
  and Linux in wc3-run (WarRaft's: the original `Game.dll` in a native
  host, `wc3-run War3.exe -loadfile <map> -window`), on Windows itself;
  another version is said, not run ("Game.dll 1.27.0.52240; Test Map
  runs Warcraft III 1.26a"); Reforged runs itself. No folder: the
  extension asks for one (Choose Folder…), checks it the same way
  (`wc3 settings`, below) and writes it only when it's the game:
  `[project] game=` when the project has none, else `[test] game=`.
  wc3-run is found as `WC3_RUN`, `wc3-run` on the `PATH`,
  `/usr/local/bin`, `/opt/homebrew/bin`, else
  `~/Library/Application Support/wc3/wc3-run` (macOS) or
  `~/.local/share/wc3/wc3-run` (`test_map::find_wc3_run`). Wine, its
  finding and the setup page that told how to install it are gone
  (the user's call, 2026-12-01: no installers' windows, the launch
  simple); `command=` still runs the game any other way.
  Run for real (2026-12-01): a melee map runs, and the Diablo map of the
  e2e tests. It first fell (SIGSEGV some 20 s in): its build had
  TriggerData's backquoted presets escaped twice
  (`"ReplaceableTextures\\\\CameraMasks\\\\White_mask.blp"`), so the game found
  no texture; wtg-rs now quotes them as they are, as World Editor does.
- **All Settings** (`wc3.allSettings`: the list over `wc3.bni`): the
  project's `wc3.bni` with every setting in it, beside it, read only
  (`wc3 settings`' `full`, `manifest_keys::full`): each section's keys
  in their order (the languages', `[lint]`'s every rule, `[external]`
  too), those `wc3.bni` sets as it writes them, the rest at their
  defaults; a default that isn't a value (`locale`: the installed one)
  and a key written once per value commented out. Which lines are
  defaults is said by inlay hints, not in the text: a BNI line has no
  comment after its value. It follows `wc3.bni`'s text as it's typed.
- **Project Settings** (`wc3.projectSettings`: the gear over `wc3.bni`,
  the palette; `extension/project-settings.js`, `webview/settings.js`):
  every setting of `[project]`, `[map]`, `[code]`, each `[build]`,
  `[test]` and `[icons]` on one page, each with what it does and what
  it is when left out, edited there (folders by a dialog, flags and
  choices by a list, lists of values added and removed, builds added
  and removed), and Test Map's state over it: the game's folder, its
  version, what runs it, ready or what's wrong, Choose Folder…, Test
  Map. The page is another way to edit the text: a change goes into
  `wc3.bni` as it's made (the file dirty; the rest of it, comments and
  order, as it was: `extension/manifest-edit.js`), and the page follows
  the text as it's typed. What each setting is is said once,
  `server/src/manifest_keys.rs`: the page's help and the hover over a
  section or key in `wc3.bni`; `wc3 settings [--project <path>] [-]`
  gives it with Test Map's state (`test_map::status`) as JSON, from the
  text on stdin (`-`: unsaved). The languages' sections, `[lint]` and
  `[external]` stay in the text. e2e step `settings`.
- **Languages.** A file's language and dialect come from the language
  sections, its header's settings over them (see [Languages](#languages)):
  a `.j` file is vJASS by default. **Code the game runs as it is is
  strict JASS, whatever any setting says** (the game knows no header:
  to it, a comment), read with
  the game's files only (no neighbour sees it, it sees none: the game has
  no imports): a map's script, `war3map.j` and `Scripts\war3map.j` at
  the top of any map (a root, however deep the project keeps it:
  `A/B/C/Models` as a root has its `war3map.j` at `A/B/C/Models/war3map.j`;
  any `.w3x`, a root or not), a build's own (`build/war3map.j`, inside
  `build/<name>.w3x`), and a map's `.ai` and `.pld` files. A map's
  script is **generated**: an earlier build's (World Editor's,
  JassHelper's, ours), the triggers and the custom script in it already;
  the next build makes it anew. The editor says so in a lens over its
  first line and a mark (⚙) in the explorer; it can still be edited (a
  hotfix), the change lost on the next build. A rename in it changes it
  alone, and one elsewhere never reaches it. Strict JASS and jass-vm
  are in the [`jass-rs` README](../jass-rs/README.md#strict-jass-and-jass-vm).
- **`[code]` and `[map]`: code and the map.** The two say different
  things, and it's worth keeping them apart:
  - **`root`** is the map: everything the map is made of (models,
    textures, icons, `war3map.w3i`, the object data, the tables, the
    scripts that go into it as they are). Anything that has to know where
    the map's top is (an asset at `war3mapImported\icon.blp`, a table at
    `Units\UnitFunc.txt`) is in a root, and is found through the
    project's lookup (see "Finding a file" below).
  - **`[code] sources`** is code: the scripts the build compiles into
    the map's script, in any folders, at any paths (relative paths are
    all code needs).
  - The roots are part of the project as well as the code: what's in
    them is analyzed, checked and shown with hints. So `sources` names
    only what's outside the map.
  - Maps a developer keeps in the repository to take things from are
    neither: they aren't the project's map, and needn't be named
    anywhere. A file opened from one is read with the project's settings
    and that map alone over the game (see "Inside a map: two cases"
    below).
  - `sources`, `exclude` in `[project]` (where they used to be) are an
    error that says to move them to `[code]`.
- **`sources`** is the project's code (see the project model below):
  every value is a **mask**, and a file is code when a mask matches it
  or a folder or map it's in. A plain path is a mask without wildcards:
  `src` is everything in `src`, `.` the whole project folder,
  `**/*.j` every `.j` outside maps. Without `sources` the project has no
  code (its roots are still its, and its settings still apply to files
  opened from under it). `./src` and `a/../src` mean `src`. Quote a path
  that contains a comma: `sources="my, folder"`.
- **Masks** (`server/src/glob.rs`): `*` is any part of a name, `?` one
  character, `**` any number of folders (none included). They're
  relative to the project folder unless absolute, case doesn't matter,
  and `/` and `\` both separate folders. A mask matching a folder or a
  map covers everything in it: `**/old` and `**/old/**` both drop every
  `old` folder, and `**/war3map.lua` a file inside every map.
- **`exclude`** drops what its masks match from the code:
  `exclude=test.j,**/old/**`. It wins over `sources`, and leaves the
  roots alone: everything in a root is the map's. Repeat the line to add more. An excluded file
  that's opened is still read with the project's settings.
- **`game`** is the folder Warcraft III is installed in, and each further
  `game=` line adds a folder on top of it, to replace some of the game's
  files (a custom `Scripts/common.j`, say). A game file (`Scripts\common.j`,
  any case, `/` or `\`) is looked up from the top: within each folder,
  the folder itself first, then its archives in the reverse of the order
  the game opens them (`War3.mpq`, `War3x.mpq`, `War3xLocal.mpq`,
  `War3Patch.mpq`; any case on disk, missing ones skipped); then the
  folder below. So with the manifest above, `Scripts\common.j` comes from
  `../ujapi/Scripts/common.j` if it's there, and `Scripts\Blizzard.j` from
  the game's `War3Patch.mpq`. These, and `common.ai` for AI scripts, are
  part of the project's model (see below), so natives and `Blizzard.j` functions
  resolve: go to definition, hover and references reach them. Each value
  is one path, so quote it if it contains a comma. A folder that doesn't exist is only a warning and the
  setting is kept, so a manifest shared between machines still loads.
- **One project, one map.** `[map]` lists the map's **roots**: folders
  and maps whose top is the map's top (`war3map.w3i`,
  `Units\UnitFunc.txt`, `war3mapImported\icon.blp`). Folders are the
  way to work: the aim is a map kept as files in folders, with no `.w3x`
  while it's made; a `.w3x` root is there for a base map, or a protected
  one that only gets scripts written in. A map can be put together from
  several: a base map, a folder shared by projects, the project's own
  icons and scripts. Each `root=` goes over the ones
  before. **No root may hold another**: they're read from the top
  down, and one that meets a root above (inside it, holding it, the
  same; a map inside a folder root too) is left out, an error. Else a
  file would be in two maps' layers, a `war3map.j` both a map's script
  and a file of the map above. What's in a root is part of the project, so `[code] sources`
  is needed only for files outside the map (scripts the build compiles).
  Code may live in a root beside what it goes with (a package: a hero's
  model, textures and code; a library with its textures), the root also
  among `sources`: a build doesn't put code (`.j`, `.zn`, `.lua`,
  `.as`) from a root into the map, the script is made of it. Only what
  the game reads from a map as it is goes in: `.ai`, `.pld`, the map's
  own `Scripts\common.j` and `Scripts\Blizzard.j`. A map's script in a
  root is never a source. A build puts the roots' files together into
  the map in a place of its own (`[build] out=`): a copy of the first
  root when it's a map, with the rest and the script written in, else a
  map made of the files (see [Building a map](#building-a-map)). Campaigns, several maps at once, will be a project above
  projects.
- **Finding a file.** Every file the server reads for a project
  (`UI\WorldEditStrings.txt`, `TerrainArt\Weather.slk`, the metadata
  tables) is looked up the same way (`server/src/game.rs`, `Lookup`):
  through the `game=` folders, then the `[map]` roots, in order, and the
  **last** one that has it wins, the way the game loads a map's files
  over its own. So any layer can replace (shadow) any file below it: a
  root with its own `UI\WorldEditStrings.txt` renames what the editor
  shows. Names are matched in any case, `/` or `\`. Nothing the game's
  files say is built into the server: the names shown for weather
  effects and tilesets come from them (`server/src/names.rs`). The one
  exception is a file inside a map that isn't a root: the game's folders
  and that map alone (see "Inside a map: two cases").
- **Finding a resource.** A texture, a model or a sound is found as the
  game finds it (`wc3-build`'s `resource`, `Game::find_resource`): the
  extension written dropped (or none written: `Textures\Some`), its
  kind's tried in order, **the first found** the file: a texture
  `.dds`, `.tga`, `.blp`; a model `.mdx`, `.mdl`; a sound `.ogg`,
  `.flac`, `.wav` (where `.ogg` goes no source says: by how many of each
  Reforged 3.0.1 has, 64013, 6610, 14). Unlike the layers, among the extensions the first wins,
  whatever layer each is in (a `.dds` of the game's over a root's
  `.blp`); for one name the layers' rule stands (the last wins). The
  editor's textures, models, cliffs and the trigger editor's icons, the
  sound editor's check of a sound's file, and the build's sound
  durations (a FLAC's from its `STREAMINFO`, an Ogg's from its last
  page, each cut down to the millisecond as Reforged's World Editor does)
  read so.
- **Patches: changing an editor file instead of replacing it.** Some
  BNI files are read with patches: `UI\TriggerData.patch.txt` in any
  layer changes `UI\TriggerData.txt` by meaning instead of shadowing it
  whole (`Game::read_patched`, applied by
  [`bni_rs::patch`](../bni-rs/README.md#patches)): a key it has replaces
  that key's lines (all of them: a function's name and phrase in
  `TriggerStrings.txt` go together), a new key goes to the end of its
  section, a new section to the end of the file. So a map made with a
  modified editor (a JNGP with natives added to the GUI) needs only a
  root with its additions, not a copy of the editor's whole files.
  - **Which patches:** those in the layer the file comes from and in the
    layers over it, lowest first, each over the ones before. A patch
    below that layer was a change to a file that layer replaces, so it's
    shadowed with it. With no file anywhere, the patches go on an empty
    one.
  - **Which files: the ones a reader asks for, not every file.** The
    editor's data and strings, the files a modified editor extends
    (`server/src/names.rs`, `PATCHED`): `UI\TriggerData.txt`,
    `UI\TriggerStrings.txt`, `UI\WorldEditStrings.txt`,
    `UI\WorldEditGameStrings.txt`, `UI\WorldEditData.txt`, wherever
    they're read: names and triggers (`names.rs`) and object data's field
    names (`objects.rs`). Tables,
    binary files and scripts are read as they are: code that needs more
    natives declares them in its own files (a map script can declare a
    `native`).
  - **The name:** `.patch` before the extension, so the file keeps its
    highlighting: a patch to a BNI file opens as BNI
    (`TriggerData.patch.txt`, as `TriggerData.txt`). A patch is the editor's data, for the project's tools:
    the game never reads one, so a build leaves them out of the map.
- **Settings apply below the manifest.** A file under the project folder
  but outside `sources` isn't loaded as part of the project, but when it's
  opened it's still read with the project's settings.

**Paths in the editor.** In `game=`, `sources=`, `exclude=` and `root=` values, every folder
along the path is a link (Cmd/Ctrl+click) that reveals that folder: in
the Explorer when it's in the workspace, in the system's file manager
otherwise. Typing a path completes it from the disk: folders for `game`,
folders and files for `sources`, `exclude` and `root`, starting from the project
folder for a relative path; picking a folder goes straight on to its
entries. In a mask, the part before the first wildcard links and
completes the same way. Both
come from the server (`server/src/paths.rs`). In every path, `\`
separates parts like `/`.

**Checks.** In the editor, `wc3.bni` gets BNI's own syntax errors and lint
plus checks of its settings, at the exact name or value:

- an unknown section or key (a warning, so a typo like `[jas]` doesn't
  go unnoticed);
- an unknown dialect, or `dialect` with no value or several (an error);
- `dialect` set twice (a warning; the first one is used);
- a `sources` path that doesn't exist, a mask that matches nothing, or
  an empty one (a warning); an empty `exclude` mask (a warning; one that
  matches nothing isn't reported, as there may be nothing to exclude
  yet);
- `game` with no value or several on one line (an error), a `game` path
  that doesn't exist or isn't a folder (a warning);
- `root` with no value or several on one line (an error), a root that
  doesn't exist or is listed twice (a warning; a file that isn't a map
  is a layer of itself, under its name: a `(listfile)`), a second `[map]` (a warning: its roots are added);
- a `[build]` with two `name`s, a name another build has, or a second
  one without a name (the default is one) (an error); repeated
  `[build]` sections are no problem, each is a build; a build whose map
  would be written inside a `[map]` root or among the `[code] sources`
  (an error, at its `out=` or its `[build]`; a build won't run either);
  `uglify` that isn't `1` or `0` (an error);
- an unknown lint rule or group (a warning), or a setting that isn't `off`,
  `warning` or `error` (an error). A rule set twice takes the last value.

**The project model.** `wc3-server` keeps every file of every project in
memory (`server/src/workspace.rs`) and analyzes them all, so the
Problems panel shows the whole project's errors without opening anything.

- **Which projects.** Every `wc3.bni` under the workspace folders, and
  the project of any file opened from elsewhere (even a `wc3.bni` above
  the workspace folders).
- **Which files.** What the project's `[code] sources` match, less what
  `exclude` matches, everything in its `[map]` roots, plus
  `wc3.bni` itself, and the strict program's files (`[jass] file=`).
  Only known extensions count (`.j`, `.pld`,
  `.ai`, `.zn`, `.lua`, `.as`, `.angelscript`, `.bni`, `.slk`, `.wts`, `.trg`),
  and the `.txt`
  files that are BNI: a map's `war3map*.txt` (`war3mapSkin.txt`,
  `war3mapMisc.txt`, `war3mapExtra.txt`) and the game's own by name
  (`Units\HumanUnitFunc.txt`, `UI\WorldEditStrings.txt`, ...; the list
  is `BNI_FILES` in `server/src/document.rs`, the same as `package.json`).
  The game's `.txt` files that aren't BNI (`HelpStrings.txt`, the
  captions, the licenses) and `config.txt`, too common a name, aren't;
  hidden folders
  (`.git`, `.idea`, ...) are skipped; a nested project owns its own files.
  `sources` may point outside the project folder (`sources=src,../shared`).
- **Game files.** The game's `Scripts\common.j`, `Scripts\Blizzard.j` and
  `Scripts\common.ai`, looked up like any other file (see "Finding a
  file": the `game=` folders, then the `[map]` roots, the last one wins),
  at the path they're found at: on disk (`../ujapi/Scripts/common.j`) or inside an archive
  (`War3Patch.mpq/Scripts/Blizzard.j`, opened read-only: the game's
  archives are never written). They get no diagnostics, being the game's, and a rename that
  would change them is refused. Projects with the same `game=` folders
  and roots share them.
- **The game's scripts follow the same lookup, on purpose.** The game
  loads `common.j` and `Blizzard.j` under every map script, and `common.j`
  and `common.ai` under every AI script, by themselves. A map script
  that wants a `common.ai` function declares it as a `native` in its own
  code, so nothing about these three needs a lookup of their own: a root
  with its own `Scripts\Blizzard.j` (an optimized one, say) replaces the
  game's for the whole project, as any file in it would replace the
  game's. If a map maker breaks something that way (a `common.j` missing
  natives the code uses, a `Blizzard.j` without functions it calls), the
  build is where it's caught, not the lookup. Settled: don't add special
  cases here.
- **One file per game path.** Game paths ignore case, and a file in a
  later `game=` folder replaces the file at the same path below it, so a
  project sees exactly one `common.j`, one `Blizzard.j` and one
  `common.ai`. An empty `Scripts/blizzard.j` in the last folder takes all
  of `Blizzard.j`'s functions away. A game file that projects with
  different `game=` folders share (the stock `Blizzard.j` under both the
  stock and a custom `common.j`) is read with the game files of the
  project the last go to definition, references or hover came from, so
  from it too every name leads to one file: the one that project sees.
- **Visibility.** A file sees the files of its own project and the game
  files the game runs it with: a map script `common.j` and `Blizzard.j`,
  an AI script (`.ai`) `common.j` and `common.ai` (the game loads neither
  `Blizzard.j` for AI nor `common.ai` for maps). An AI script runs on
  its own, so of the project's files it sees only itself, and map
  scripts don't see AI scripts. Names resolve there, references are found there,
  and two projects with different `game=` folders (one with a custom
  `common.j`) don't see each other's declarations. A file outside every
  project sees all files, AI scripts kept apart the same way.
- **Maps.** A map (`.w3x`, `.w3m`) that's a root (`root=Main.w3x`), or
  in a folder that's a root, or one `[code] sources` matches, is
  read like a folder: its scripts are project files at paths inside the
  map's, `Main.w3x/war3map.j`. Those are every file the map's
  `(listfile)` names with a known extension, plus the map script under
  the names the game looks for (`Scripts\war3map.j`, `war3map.j`,
  `war3map.lua`; a `war3map.j` beside `Scripts\war3map.j` is never run, so
  it isn't loaded), which protected maps often leave out of the list,
  and the game's own files the map carries, found by name from the
  game's full file list (`server/src/war3.listfile.txt`). The tree of
  maps also finds the files the editor keeps at the top of a map
  (`war3map.w3i`, `war3mapMisc.txt`, ...) the same way. Maps
  are MPQ archives, read with [`storm-rs`](../storm-rs). A map saved
  again is re-read; a map that can't be read adds nothing. The files no
  name opens (a protected map's) are shown at the top of its tree in
  `_unknown`, as `File00000123.mdx`: the block and the kind its data
  looks like (`.mdx`, `.blp`, `.wav`, `.j`, `.txt` ... `.bin`), read by
  the block (an encrypted one with the key found from its data).
  Read-only: without its name a file can't be written back or taken
  into a folder; Restore (listfile) may find it one.
- **Inside a map: two cases.** A project is one map, so a `.w3x` or
  `.w3m` in it is one of two things, and a file inside it is read
  accordingly (`Workspace::lookup`, `Workspace::scope`):
  1. **The map is a `[map] root`.** It's part of the project's map, and
     its files go through the **whole chain**: the `game=` folders, then
     every root in order, the last one that has a file wins. Its
     `Scripts\Blizzard.j` (or `common.j`, `common.ai`) is the project's
     own, for every file of the project, code in `src` included, unless
     a later root replaces it in turn; the names its hints show come
     from the files the whole chain gives.
  2. **The map isn't a root** (a map kept in the repository to take
     things from, named nowhere or matched by `[code] sources`; known by
     its path, a file inside a `.w3x` or `.w3m`). It isn't the project's
     map, so
     its files see a **short chain**: the `game=` folders, then that map
     alone; the roots don't apply to it, and it doesn't apply to anything
     else. Its own `Scripts\Blizzard.j`, `Scripts\common.j` and
     `Scripts\common.ai` (maps often carry an optimized `Blizzard.j`, which
     the game loads instead of its own) replace the game's for that
     map's scripts only; they get no diagnostics, and no other file sees
     them. Hints and checks of its other files (its regions' weather, its
     object data's fields) read the game's files with the map's own
     over them the same way.

  A rename may change a map's files either way (see Rename below).
- **Maps as folders** (`server/src/mapfs.rs`). The editor shows a map as
  a folder under the `wc3map:` scheme, every file in it (found as
  above), and the server carries out what's done there: read, write,
  rename, delete, make a folder. A write goes to a copy of the map
  beside it, which replaces the map only once it reads back right: the
  old files' bytes where they were, the new ones equal to what was
  written, none missing. A map whose tables come before its files (some
  protectors do that; `storm-rs` appends after the files) and the
  game's `.mpq`s are read-only. MPQ has no folders, so an empty one made
  in the editor lasts until the server stops. Writing one file of a map
  doesn't make the editor think its other files changed on disk.
- **Text.** An open file uses the editor's text; any other file its text
  on disk, read as UTF-8 with invalid bytes replaced (old maps often use a
  legacy code page). Closing a project file goes back to its disk text.
- **Disk.** The server watches the workspace folders and every project's
  folders, sources and `game=` folders itself. A changed, created or
  deleted source file is re-read and re-analyzed (unless it's open), and
  so is a changed map. In a game folder, a change to one of its archives
  (`War3.mpq`, `War3x.mpq`, `War3xLocal.mpq`, `War3Patch.mpq`) or to its
  `Scripts/common.j`, `Blizzard.j` or `common.ai` reads the game files
  again, so a new or deleted override takes effect at once; anything else
  there (its `Maps`, say) is ignored. A changed `wc3.bni` reloads the
  projects and re-analyzes everything, since its settings and `sources`
  apply to all files.
- **Cost.** Files are analyzed in parallel: 25 MB of JASS (60 copies of
  `Blizzard.j`) loads in about 0.2 s.

## Languages

One rule for every language: a section of `wc3.bni` per language, its
keys set for the project there and for one file in its header, and
nothing else to learn. **Built**: the sections and their keys, headers'
settings, a file's language and dialect, `enable` (an editor's; a build
still builds), strict JASS and its program of `file=`
(`parser_rs::settings`, `Project::file_settings`, `jass_rs::Dialect::of`),
the settings tokenized (`settings::highlight`, `settings::stray`), lint
in comments (`settings::suppressions`, `analysis::suppress`), the
expansion engine with every piece's source (`parser_rs::expand`), which
the build's JassHelper preprocessor runs on (`wc3-build`'s `preprocess`:
`Expanded::map`), and the editor reading a vJASS file through its
textmacros with it (`analysis::textmacro_expansion`, `Expanded::back`):
what they make is code its neighbours see, and a problem in it is said
back in the file, at the argument that causes it, else at the macro's
name where it's used with "in the expansion of textmacro X (file:line)";
a file declaring textmacros changed, their users are read again; a
problem the macro's body alone causes (every character of it the body's,
none an argument) said once at the body, "(in what textmacro X makes)",
with each place it's used as related information (the protocol's
`related`, VS Code's `DiagnosticRelatedInformation`).
Hover on a `//! runtextmacro`: the macro, where it's defined, the lines
it makes; WC3: Expand Macros (the button over a JASS file): the file as
its textmacros make it, beside it, read-only, following its edits
(`wc3expanded:`, `QUERY.CONTENT` "expanded").
What a project's JASS imports (JassHelper's `//! import "path"`, found
as a build finds it: beside the file, else at the project's root) is a
file of the project wherever it is: its folder watched, what it imports
followed; a new import (typed or on disk) grows the model; one that
leads nowhere is a warning (a build looks in the game's files too). Its
text is put in the importing file's place, as JassHelper does and as a
build reads it (in a library, the library's): the importing file is a
unit, as cJass's includes make one (Includes below), the imported file
isn't read alone, its problems are said in it with where it's imported,
what it declares is the unit's; open, its text as it's edited goes in.
cJass's preprocessor (`wc3-build`'s `cjass`, each construct its
feature's) runs first when cJass is on for a file, then JassHelper's
textmacros, the two maps seen as one (`Mapped::compose`), in the editor
and the build alike: `include` puts a file's text in place (a **unit** is
a file nothing includes; an included file isn't read alone: its problems
are said in it, with where it's included, and what it declares is the
unit's; the build leaves it out alone), `#guard` puts one in once, an
**include cycle** is an error naming it (`c.j → d.j → c.j`), each file
of it a unit of its own saying it; `define`, `setdef`, `undef`
(arguments, overloads, `<names>`, blocks, `` `a` ``, `##`), the
predefined macros, `#if`/`#elseif`/`#else`/`#endif`, `#error`, `enum`.
For now `define private` is the file's, not its library's alone.
cJass's syntax is written as jass-vm and vJASS by the same
preprocessor, after the macros (a macro may make it), as AdicHelper
translates it (`wc3-build`'s `cjass_syntax`, each construct its
feature's): `;` and `\`, `{ }` blocks (`if` without `then`, `else`,
`else if`, `loop`, vJASS's blocks, functions, methods), `whilenot` and
`do { } whilenot`, `type name(args) { }` functions (methods in a struct),
`++`/`--` (set before a statement or after it), `*=`/`/=`, several
variables in one declaration; a `//! zinc` block left as it is. The
parser and the build read what it makes, every piece where it's written:
a problem is said there. A file read through cJass or textmacros has its
names as they make them, each where it's written (`written_symbols`:
cJass's `nothing F() { }` declares `F`), so navigation, rename and a
call's overload (`Workspace::called_overload`, `declared_params`) work
through them; a macro's body's names are the macro's.

### Sections

`[jass]`, `[vjass]`, `[zinc]`, `[cjass]`, `[lua]`, `[as]`. Each has
`enable=1/0`; any of them can be off, all of them too (a project that
relies on a build while moving to another language turns its old one
off). Off, a language isn't analyzed: its files say nothing but their
header's problems, a block of it inside another (`//! zinc`) is an
error; a build still builds its code (that's relying on the build). vJASS, Zinc and cJass are built on JASS: with `[jass] enable=0`
they're off too, and an `enable=1` of theirs is an error.

`[jass] enable=0` turns off the project's JASS *sources*, never the
game's: `common.j` and `Blizzard.j` still declare the natives Lua and
AngelScript call, and a map's `war3map.j` is still the game's file
(read strictly when it's read at all, never a source to turn back on).

| section   | key | scope | default | meaning |
|-----------|-----|-------|---------|---------|
| any       | `enable` | file, project | `1`; `[cjass]` `0` | the language is read |
| `[jass]`  | `strict` | file, project | `0` | strict JASS: exactly the game's (see the [`jass-rs` README](../jass-rs/README.md#strict-jass-and-jass-vm)); off, jass-vm |
| `[jass]`  | `file` | project | — | with `strict=1`, one per line: the files of the one program the game runs, glued in this order (`jass_rs::strict::check`); `strict=1` without any is an error, and so is `[vjass]`, `[zinc]` or `[cjass]` on with it |
| `[jass]`  | `vm` | project | — | how wc3-run runs the map's JASS: left out or `1`, by its own VM (jass-vm), of the map's program `war3map.jvm` built beside `war3map.j` (of the map's code, a map of `script=jass`; of its own script kept as it is, as the game reads it; one that can't be made: a note left out, an error with `1`, and wc3-run compiles `war3map.j` as it loads it); `0` by the game's VM, `vm=0` in `war3map.bni` |
| `[as]`    | `natives` | project | `Scripts\common.j`, `Scripts\common.ai` | one per line: JASS files of the map (its roots, then the game) whose natives and globals AngelScript's compiler sees in `Jass::` (UjAPI's way; its natives too: `AS\Native\common.j`, `AS\Native\UjAPI.j`). The map's `war3map.as` (else `Scripts\war3map.as`) is built by AngelScript's own compiler ([as-cpp](../as-cpp): AngelScript 2.40 built here, the same on every system) as its files are edited, their unsaved text too: each file's problems said in it (rule `as-compiler`); as-rs's lint beside them, at once, as-rs told the map's types (its natives', the add-ons', its AngelScript files') where AngelScript's parser asks them (a declaration of a type that's none: "identifier 'b' is not a data type"; a file's types changed, its map's other files read again). An error of the compiler's on a line where as-rs says one is left out: the same problem said once, as-rs's; an error of the compiler's alone is a case as-rs doesn't catch. The compiler runs in a process of its own, one per map (`wc3 as-worker`, as rust-analyzer's flycheck runs `cargo check`): it keeps the natives registered (~0.2 s for UjAPI's 3900) while their files stay the same, registers them again when one changes (on disk or in the editor), is killed when a newer text comes while it builds (a build can't be stopped otherwise) and started again; one that crashes says so in `war3map.as` and takes nothing else down. Its results come when they're made: the server isn't kept waiting |
| `[jass]`  | `string_limit`, `concat_limit` | file, project | 1023, 4092 | as today |
| `[cjass]` | a feature's name (below) | file, project | `enable`'s value | that feature on or off |
| `[lint]`  | a rule or group id | file, project | the rule's | as today, and per file (below) |

A key has a **scope**: `file` keys can be set in a file's header too,
`project` keys only in `wc3.bni` (`[jass] file=`, `vm=`, `[map] root=`,
`[build]`, `game=` mean nothing for one file: in a header, an error that
says so). As `mypy` keeps some options global.

### A file's language

The extension says the language: `.j` JASS's family, `.zn` Zinc, `.lua`
Lua, `.as` AngelScript (the game's `.ai` and `.pld` are JASS too). No
extension of vJASS's own: vJASS is written in `.j`, as everywhere
(JassHelper, JNGP, World Editor's custom script). A `.j` file is read in
the richest JASS enabled for it: strict JASS when `[jass] strict=1`;
else vJASS when `[vjass] enable=1` (the default: vJASS is the standard,
and Reforged's World Editor has JassHelper built in);
else jass-vm. A project whose plain JASS names something
`library` or `scope` turns vJASS off (`[vjass] enable=0`), for all its
files or, in a header, for one. Zinc is on by default too
(`[zinc] enable=1`, JassHelper's): `.zn` files and `//! zinc` blocks.
cJass's features apply over JASS, vJASS and Zinc alike when on. Code
the game runs as it is (a map's `war3map.j`, `Scripts\war3map.j`,
`.ai`, `.pld`, a build's output) is strict JASS by its path, whatever
any setting or header says: the game knows none.

### Headers

A file's settings are the defaults, under its project's `wc3.bni` (the
nearest above it; a nested `wc3.bni` is how a folder differs), under its
own **header**: the comments at its top, before its first line of code,
one setting a line, `@section.key=value`, in the file's own comment
(`// @vjass.enable=0`, `-- @lua.enable=0`); the values as `wc3.bni`'s
(`1`/`0`, its strings). They're known **before the file is parsed** and
don't change while it is: the comment's form comes from the extension,
so the language is known first; files are parsed in parallel and in any
order, so nothing one file says can change how another reads; and a
setting in the middle of a file would change the meaning of what's
above it. Code that needs other settings goes in a file of its own.

- `// @jass.enable=0` in a header leaves that file out (as TypeScript's
  `@ts-nocheck`); `// @vjass.enable=1` lets one file of a project
  without vJASS be vJASS.
- An unknown section or key, a bad value, a project key, or a key set
  twice in one header is an error at its line.
- One function gives a file's settings, and the server, the build and
  MCP all ask it: they never read a file differently.
- The header's settings are **tokenized**: `@jass.enable=1` in a header
  is shown as a setting (`@section` a decorator, the key a property, `.`
  and `=` operators, the value a number or an enum member), checked as
  above. The same text below the first line of code is a comment, shown
  as one, with an inlay hint that it sets nothing. A setting's value is
  one word; a comment may follow it. JASS's own directives (`//! import`,
  `//! zinc`, `#include`) stay the language's tokens, not settings.

### Lint in comments

Settings change how a file is read, so they live in its header.
Turning a diagnostic off changes nothing about reading: it filters what
the analysis found, and may stand anywhere, as in grown-up languages
(ESLint's `eslint-disable-next-line`, Python's `# noqa`, clang-tidy's
`NOLINT`):

- in a header, `// @lint.unused-local=off`: the file's;
- `// @lint-ignore rule[,rule]` at the end of a line: that line's;
  alone on a line: the next line's;
- a suppression that suppresses nothing (no such diagnostic there) is a
  warning, `unused-lint-ignore`, as ESLint's
  `--report-unused-disable-directives`, so they don't pile up; a name
  that's no rule or group, a warning too;
- a group's name suppresses each of its rules; a parse error isn't
  suppressed; a suppression acts on a problem the file's neighbours tell
  (an unknown name) as on its own;
- the file's settings come first: a header's `@lint.rule` over its
  `@lint.group`, over the project's `[lint]` rule and group, over the
  rule's default.

They're tokenized wherever they stand, since they act wherever they stand.

### Includes

`//! import` (vJASS) and `include` (cJass) work anywhere in the code,
inside a function too: many projects rely on it, so the text is put in
where it's named, as C's `#include` does, not linked by name.

- **A unit** is a file that nothing includes: it's read with its
  includes in place, and a diagnostic in an included part is said at
  that file's own line. A file included in two places is read in both,
  as clangd reads a header in its includer's flags; their diagnostics
  are said once each.
- An included file is read in its includer's settings. Its own header's
  reading settings (`*.enable`, `jass.strict`, cJass's features) must
  agree with them, else an error at the include ("says `vjass.enable=0`,
  included in vJASS"); its lint settings stand for its own lines.
- Includes make a graph: an included file changed, every unit that
  includes it is read again; a cycle is an error; cJass's `#guard` and
  `include` once follow their rules.
- What an included file declares (functions, globals, cJass's
  `define`s) is seen after the include, as its text would be.

### Macros

cJass's `define` (`setdef`, `undef`, arguments, overloads, `` `x` ``,
`##`, the predefined `COUNTER` ...) and vJASS's `//! textmacro` /
`//! runtextmacro` expand before parsing; includes are the same text
put in place. **One engine** does all of it, in `parser-rs`, for the
editor and the build (`wc3-build`) alike: the lint reads exactly what
the build writes.

- **Every token knows where it's from**: where its text is written (a
  `define`'s body, or an argument where the macro is used) and the
  chain of expansions that made it, as clang's spelling and expansion
  locations, rust-analyzer's token maps.
- **A diagnostic in expanded code is said where it's caused**: all its
  tokens from a macro's body (it doesn't depend on the arguments): once,
  at the `define`, with where it's used as related information, not a
  hundred times; any token from an argument: where the macro is used,
  with "in the expansion of `FOOTMAN`, defined at file:line" as related
  information (VS Code's `DiagnosticRelatedInformation`).
- **A macro is checked as written**: its `define`'s syntax and body as
  tokens, parameters it doesn't use, a use of no macro, a redefinition
  and an ambiguous overload, recursion, and cJass's scoping (`private`
  in a library or a scope, `setdef`/`undef`, `#if` blocks).
- **In the editor**: a `define`'s body highlighted; hover on a use shows
  its expansion; Expand Macro shows the code expanded; definition,
  references and rename of a macro.
- Limits on nesting and on expanded size: a diagnostic, not a hang.

### cJass's features

cJass ([`CJASS.md`](CJASS.md), its manual) puts itself into every
dialect, so `[cjass] enable=0` by default; on, every feature below is on
unless its own key turns it off (a feature's key wins over `enable`, as
a lint rule over its group). What jass-vm already reads has no
key: keywords left out (`call`, `set`, `local`), locals anywhere, `!`,
`&&`, `||`, `+=`, `-=` (2.1, 2.2, 2.3.2's first two, 2.3.3). A feature
used while off is an error naming it, with a quick fix that turns it on
(as rustc's feature gates): a file that doesn't read is read through
cJass with every feature on (`wc3_build::cjass::features_used`, each
construct noting its feature where it does something), and each feature
off it uses is said where it's first used, with how many times, the fix
putting `// @cjass.enable=1` (or `// @cjass.<feature>=1`) in its header;
with cJass off, its first one alone.

A map's custom script with cJass on is read through it as one text, the
header and each enabled trigger's custom text in the trigger editor's
order, as AdicHelper reads the map's script whole (a macro or an `enum`
of the header is the triggers'); what's wrong is said in the piece it's
in.

| key | manual | what |
|-----|--------|------|
| `declarations` | 2.2 | several variables in one declaration (`integer i = 7, j, k`) |
| `increment` | 2.3.1 | `++`, `--`, prefix and postfix |
| `assignment` | 2.3.2 | `*=`, `/=` |
| `blocks` | 2.4 | `{ }` for `loop`, `if` (no `then`), `else`, `elseif` and vJASS's blocks |
| `whilenot` | 2.5 | `whilenot`, `do { } whilenot`, `do` for `loop` |
| `functions` | 2.6 | `type name(args) { }` functions and methods |
| `line_end` | 2.7 | `;` between statements, `\` joining a line to the next |
| `macros` | 3.1–3.6, 3.8 | `define` (its block forms, `<names>`), `private`, `setdef`, `undef`, arguments, overloads, `` ` `` and `##` |
| `predefined` | 3.7 | `DATE`, `TIME`, `COUNTER`, `DEBUG`, `FUNCNAME`, `WAR3VER` |
| `include` | 4.1 | `include "file"`, `#guard` |
| `conditional` | 4.2 | `#if`, `#elseif`, `#else`, `#endif` |
| `error` | 4.3 | `#error "message"` |
| `enum` | 5.1 | `enum { }`, `enum (name) { }`, `enum ... endenum` |
| `stdlib` | 6 | cJass's library found by `include` (`cj_types`, `cj_typesEX`, `cj_order`, `cj_print`; not `cj_antibj_base`) |

Each feature says which bases it applies to and what it can't stand
with (Zinc's braces are its own; `include` and `//! import` are two
ways to the same); each is tested over each base it applies to, not
over every combination of switches.

### cJass's library

`include "cj_types.j"` and the rest of section 6 find the project's own
file of the name first, else the library (feature `stdlib`):
AdicHelper's own files, as it ships them in its `lib` (`wc3-build`'s
`src/cjass_lib/`: `cj_types`, `cj_types_priv`, `cj_typesEX`,
`cj_typesEX_priv`, `cj_order`, `cj_print`), read by the preprocessor as
any file. `cj_antibj_base.j` is left out, and including it is an error
saying why: its replacements of `Blizzard.j`'s names are written in, not
read from the code, so a project's own `Blizzard.j` makes them wrong (a
project may still have the file of its own). They are the reference for what the
preprocessor reads: each of them goes through it without a problem
(`every_library_file_reads_clean`), and what it took is AdicHelper's:

- comments and empty lines in a `define { }` block; a space before a
  macro's parameters (`F (a) = ...`); `<text>(a, b) = ...`, overloaded by
  the number of arguments as a name's; a value going on past `\`, a `//`
  comment after it;
- `define private` in a `library`, `scope`, `struct`, `module` or
  `interface` (closed by its `end...` or its `}`): the name's macros
  outside it hidden there, back after it (3.6);
- `type array a, b`: both arrays;
- `/* */` comments' lines left as they are, by the preprocessor and by
  the translation of cJass's syntax;
- AdicHelper's string formatter, which `cj_print.j`'s macros make the
  text for: `!@@s"format"!@@a"types"..."@arg@arg... !@@e`, as
  `AdicHelper.asm` reads it. Each `%` or `^` of the format is the first
  type its name starts with, of `^name^=template` (the library's, then
  `cj_sprintf_argTyp_User`'s, then the error types, whose empty name
  fits any); `\%` and `\^` the character itself; a template's `<` and
  `>` a string's end and start, each `$` the next argument. What it
  makes is read for macros again (AdicHelper's `#s` mark). Literals
  joined are then one (`"a" + "b"` is `"ab"`, an empty one left out:
  the manual's "an immediate value glues to its source"). An unknown
  type, or an argument missing, is an error at the call, with the text
  AdicHelper leaves in the code (`(***unknown type***)`).

What a map saved by an AdicHelper newer than 1.4.1.5 (its source) has,
read as its `war3map.j` shows it was built: `enum{` with no space;
`type name[]` an array (`unit Hero[]` is `unit array Hero`); an
element's or a member's increment (`a[i]++`, `list[i].key--`, a comment
after it); `type name[N]` vJASS's sized array, `type array name[]` its
brackets left out; `thistype this` a local, `local` left out; `if c`
alone on its line with `then`
put in (`f(x)then` and a `/* */` before it seen as `then`). And as
JassHelper reads it: an interface method's parameter its type alone
(`takes agent returns nothing`), any of `endstruct`, `endinterface`,
`endmodule` ending a type.

A user's kinds are the manual's 6.3.2, the picture's syntax being the
library's own (`cj_sprintf_artTyp_Const`):

```jass
setdef cj_sprintf_argTyp_User = "^u^=<GetUnitName($)>^xy^=(<R2S(GetUnitX($))>, <R2S(GetUnitY($))>)"
s = sprintf("%u at %xy", a, b, b)   // GetUnitName(a) + " at (" + R2S(GetUnitX(b)) + ", " + R2S(GetUnitY(b)) + ")"
setdef cj_sprintf_argTyp_User =
```

### No compatibility kept

The extension is at version 0: the project's own settings keep no
compatibility while one view of the work is being formed. `[jass]
dialect=` and `// @dialect` go away with this design, not deprecated:
after it they're unknown keys like any other (an error and a
`// @dialect` line a plain comment).

## Building a map

A build makes the map's script and the map out of everything a project
has: `wc3 build [name] [--project <path>]`, **WC3: Build Map…** in the
editor, or `wc3-mcp`'s `project_build` (`server/src/build.rs`). What follows is the plan, what's
decided about it, and how far it's come.

### One model, several outputs

Every source goes into one model of the code (the IR, in a crate of its
own, `wc3-build`, which the server and `wc3-mcp` use as a library), and
each output is made from it:

```
 this toolchain's JASS ─┐
 vJASS ─────────────────┤                          ┌─▶ JASS, as the game reads it
 Zinc ──────────────────┼─▶ the IR ─▶ checks ─▶ ───┼─▶ AngelScript (UjAPI)
 triggers (.wtg, .trg) ─┤                          └─▶ Lua
 custom script (.wct) ──┤
 the map's data ────────┘
```

- **The IR keeps what's object-oriented**: libraries, structs, methods,
  interfaces. Only the JASS output turns structs into arrays and an
  allocator; AngelScript gets classes. Lowered early, AngelScript
  couldn't be had.
- **The map's data is code too, made into the IR's nodes, not into JASS
  text** (so every output gets the same tree, and converts it):
  the players, forces, alliances and start locations of `war3map.w3i`,
  its fog, sky, weather and music; what `.doo` places (units, items and
  what they drop, the destructables code names); the regions of `.w3r`
  with their weather and sounds; the cameras of `.w3c`, the sounds of
  `.w3s`; the variables and triggers of `.wtg` and `.trg`; the custom
  script of `.wct`, its header and the triggers of custom text. So every
  output gets it the same.
- **One set of checks** for the editor, the build and MCP: the same
  rules, the same `[lint]` settings, the same messages.

### Outputs

- **JASS, as the game reads it.** The functions sorted so that none
  calls one below it (by their calls, a graph sorted topologically).
  Calls that can't be sorted (A calls B, B calls A) go through
  `TriggerEvaluate`, as JassHelper's `.evaluate`: the arguments and the
  result through globals of the function's own. JASS runs one thing at
  a time and an evaluated function takes no arguments, so two calls
  can't race for those globals. `main` and `config`, declared any number
  of times, are merged into one each, and the triggers of map
  initialization run after every `main` (as World Editor's
  `RunInitializationTriggers`). `set`, `call`, `local` and `takes nothing
  returns nothing` are written; locals go to the top of their function,
  globals into `globals`. What it makes passes the rules of the group
  `strict`: each build reads its `war3map.j` back as strict JASS (the
  game's, with the game's `common.j` and `Blizzard.j`, nothing of the
  project's) and says what doesn't read so among its errors, as the
  build's own mistakes (`server/src/build.rs`'s `strict_check`).
- **Which one: `[build] script=jass|lua|as`** (`jass` without it). Every
  source (JASS, vJASS, Zinc, the triggers) goes through the IR to the
  one asked for: all of a map's JASS is transpiled, nothing is written
  twice. A map built as `lua` gets `war3map.lua` and the Lua flag of its
  `war3map.w3i`.
- **AngelScript, for UjAPI** (decided with UjAPI's author, 2026-11-24):
  the natives of `common.j` are in the namespace `Jass` (`Jass::CreateUnit`);
  every type extending `handle` is a global type of its own and is a
  `uint` (a number, not a reference), its empty value `nil` (not
  `null`); `'hfoo'` is written as in JASS. UjAPI ships no `Blizzard.j`,
  so the build takes the functions and globals of it the code uses (and
  what they use: tree-shaking) and writes them in AngelScript too.
  Classes for structs. `integer`, `real`, `boolean`, `string` are `int`,
  `float`, `bool`, `string`; AngelScript has no `code`: UjAPI's two
  funcdefs, `void CallbackFunc()` and `bool BoolexprFunc()` (`Condition`,
  `Filter`), `function F` `@F` (`TimerStart(t, 1.0f, false, @F)`,
  `Condition(@F)`). The script runs after the natives are set up, so a
  global's initial value may call them. The map's
  script is `war3map.as`, its entries `void main()` and `void config()`.
  An array (AngelScript's `array<T>` has a size, a JASS one none) is a
  class of the namespace `WC3` the build writes for each type of element
  used (`WC3::int_array`), indexed as JASS's (`a[i] = x`): any index
  read, what's never set its type's empty value, growing as it's set.
  A struct is a class and its value a handle (`S@`, decided 2026-11-25);
  where vJASS takes it as an integer (`SaveInteger(ht, k, 0, this)`,
  `S(LoadInteger(...))`) its number goes and comes back through its
  family's table, `0` is `null`, so instance 0 is no object
  (`thistype(0).next` is an error). AngelScript has no `ExecuteFunc`:
  `ExecuteFunc(name)` is a call of the function named when the name can
  be worked out before the game runs (literals, `+` of them, constants
  made of them); else it's left as it is and is an error the build
  reports, the map written all the same (`wc3 build` exits with 2; the
  editor says so; `project_build`'s `errors`).
- **Lua** (UjAPI runs it too): the natives and `Blizzard.j`'s functions
  as the game gives them (its own Lua has `Blizzard.j`, so it isn't
  written again: its `bj_` globals are the game's state).
- **A project of code alone** (no `[map] root`): a build writes the
  script only, `build/war3map.j` (`.lua`, `.as` by `script`), with no
  map's part: `main` and `config` are the code's.
- **A trigger in each**: Show JASS, Show Lua and Show AngelScript, live
  from the text as it is (not saved). Done: see Show JASS below.

### vJASS and Zinc

The most used of each first, not all of JassHelper: libraries and
scopes with `requires` and initializers, `private`/`public`, structs
with methods, `static` members, `create`/`destroy`/`onDestroy`,
interfaces, `.evaluate`/`.execute`, `static if` on constants. The rest
(`textmacro`, `hook`, operators, `delegate`, `stub`, modules ...) when
a map needs it. Zinc's parser is complete; it goes into the same IR.

### In order

0. **Names and types.** Every name resolved: the game's `common.j` and
   `Blizzard.j` (through the project's lookup) and the project's files.
   An unknown function, variable or type is an error, and so is a call
   with too many or too few arguments; then types, the `handle` tree
   from `common.j`. In the editor, the build and MCP (`code_check`; the
   natives: see `wc3-mcp`'s README). Done: names and types in the
   editor and in `code_check`, the natives in `jass_natives`.
1. **This toolchain's JASS into the game's.** The output above, for
   the triggers and hand-written JASS: the first thing that runs. Done
   (`wc3-build`'s `jass`; `wc3-mcp`'s `jass_build`): the three maps'
   scripts build as they were, and The Castle's 752 triggers, variables
   and custom script build into one script that lacks only the map's
   data.
2. **The map's script out of the map's files** (the table above). Done
   (`wc3-build`'s `map`, made as the IR's nodes): `config`, the players
   and forces, the setting up in `main`, the sounds (how long each plays
   worked out as World Editor does), regions, cameras, `InitGlobals`,
   the triggers of map initialization, upgrades, the tech tree, random
   groups and item tables (`tables`), and what's placed (destructables,
   items, units and buildings, random ones too, what each drops when it
   dies; `placed`, the types read by `objects` from the game's tables
   and the map's object data). World Editor's call for call on The
   Castle and CruiserCommand (The Castle's whole `main`, 1475 calls) and
   on 104 of Blizzard's 108 melee maps; the other four are World
   Editor's for what their files don't say (`wc3-build`'s README).
   Saving a `.w3x` makes its `war3map.j` again, and so does a build.
   Checked against the `war3map.j` of real maps by what each part does
   (its calls), not byte for byte; taking a file out of a map into a
   folder doesn't change what's built.
3. **vJASS and Zinc into the IR**, the most used first. Done: the IR has
   libraries and scopes, structs, interfaces, modules, function
   interfaces and who owns each item; `jass-rs` reads vJASS's grammar
   (libraries, scopes, structs, methods and operators, interfaces with
   `defaults`, modules, `a.b`, `.x`, `this`, `thistype`, `super`,
   `static if`), and its lint, names and the editor's tree know it;
   `wc3-build` reads it and Zinc into the IR (Zinc's loops, `+=` and
   anonymous functions into JASS's forms). JassHelper's preprocessor
   is run over all the code first (`wc3-build`'s `preprocess`:
   `textmacro`/`runtextmacro`, `novjass`, `import`), what's said of the
   code said of the lines written; `hook` (`h__Name`, the game's
   natives' signatures from `common.j` and `Blizzard.j`); Zinc's arrays
   of several dimensions (one array). In the editor a textmacro's body
   and `novjass` are a comment. `//! inject`, `dovjassinit`,
   `loaddata` are built (`loaddata` as JassHelper's `loadStructs`: each
   value as its field's type takes it, `wc3-build`'s `loaddata`; an
   `//! import` its file's text in place, JassHelper's `doImport`);
   `external` runs its tool on the map built
   (`[external]` in Projects above).
4. **Their objects in JASS**: structs as arrays and an allocator,
   interfaces through `TriggerEvaluate`, libraries in the order of
   `requires`. Done so far (`wc3-build`'s `lower` and `structs`):
   libraries and scopes (order, private and public names, initializers),
   `static if`, `%`, structs with fields, static members, methods,
   `create`/`allocate`/`destroy`/`onDestroy`, `onInit`, modules, casts;
   interfaces, a struct extending another, `stub` (by the instance's
   type, through a trigger of each type, the arguments in globals),
   `super`, `typeid`, `.evaluate`/`.execute` through triggers;
   function interfaces (`I.f` a number, run through a trigger of
   each), operators (`x`, `x=`, `[]`, `[]=`, `<`), `delegate`; what's
   built checks clean as the game's JASS; operators of interfaces and
   `stub` ones by the instance's type, and more index space than an array
   (split into the game's arrays). Everything of JassHelper's manual
   (`wc3-build`'s README).
5. **AngelScript and Lua** past their stubs (see Outputs above for
   what's decided): the build of code alone and `script=` first, then
   Lua, then AngelScript with `Blizzard.j` tree-shaken, then Show Lua and
   Show AngelScript for a trigger. Done: `script=` (`wc3_build::jass::Script`,
   `jass::Options::script`); a project of code alone builds
   `build/war3map.<ext>`; Lua (`wc3-build`'s `lua`, after the same steps
   as JASS, the types told by the declarations: integer division cut
   toward zero, strings' `+` as `..` with a null one empty, `and`/`or`
   in parentheses where they bind otherwise, arrays as tables with their
   empty value, `'hfoo'` a number, `return` as `do return ... end`):
   Diablo III beta's whole map builds as Lua that `luac -p` reads, and a
   test runs a script in `lua` to see it does what the JASS did. A map
   built as Lua gets `war3map.lua` and its `war3map.w3i` the Lua flag
   (from 1.31's layout; an older one is told so). AngelScript
   (`wc3-build`'s `angelscript`, as decided above; `Blizzard.j`
   tree-shaken): Diablo III beta's whole map builds as 27064 lines that
   `as-rs` reads, every call a function written or a native of `Jass::`;
   structs and interfaces as classes (`wc3-build`'s README); Show Lua and
   Show AngelScript of a trigger (below, Show JASS).
6. **The map**: `[build]` scenarios, the roots' layers, the `.w3x`
   written (`storm-rs`); optimizations (dead code) after. Done
   (`server/src/build.rs`, `wc3-build`'s `whole`):
   - a `[build]` says where the map goes (`out=`) and whether its names
     are short (`uglify=`); `wc3 build` without a name builds the
     default (the `[build]` without a name), else the first, and a
     project without a `[build]` as `build/map.w3x`; never into a root
     or the code;
   - **the map's files** are the roots', the last that has a file
     winning, less what's the project's: the patches (`X.patch.txt`),
     `.trg` files, the project's code, `wc3.bni`, maps inside a root
     folder, and the script, made anew (`war3map.j`, and a
     `Scripts\war3map.j` dropped: the game would take it first);
   - **the script**: the map's part of the files the lookup finds; the
     triggers, the project's `.trg` files when it has any (in the order
     of their paths; the map's globals declared by `InitGlobals`, a
     file's private ones by the file), else the roots' `war3map.wtg`; the
     map's custom script (`war3map.wct`: its header, and a custom text
     trigger's code found by the trigger's name in the roots'
     `war3map.wtg`), and the project's code (`.j`, `.zn`), each in the
     dialect its settings give, as the editor reads it (a language off
     isn't analyzed, but a build still builds its code);
   - **the archive**: when the first root is a map, a copy of it with the
     rest written in, so the files of a protected map nobody knows the
     names of stay; else a new one, behind a map's header (`HM3W`: its
     name, flags and players from `war3map.w3i`). Written beside `out`
     first, so a build that fails leaves the last map as it was.
   Diablo III beta (238 `.trg`), The Castle (753 `.trg`) and
   CruiserCommand (its `war3map.wtg`, a root of JNGP's patches) build;
   their scripts have no problem their own `war3map.j` hasn't, and every
   file of their maps comes out the same (`build`'s test
   `a_real_project_built`, `WC3_PROJECT`). Diablo's map built from a
   copy of it and from its files taken out into a folder is the same,
   file for file, its script too. A copy is compacted after
   (`storm_rs::archive::compact`): the space of the files it replaces
   given back, the files nobody knows the names of kept (moved by the
   hash table, an encrypted one encrypted again for its place); one that
   can't be is left as it is, with a note. A build from `.trg` files
   gives the map `war3map.wtg` and `war3map.wct` made of them. A map
   with no triggers (a protected one, its script only `Scripts\war3map.j`)
   in a project with no code keeps its own script as it is: made of its
   files alone it would have none of its code, and the game would run
   that one first (LastGuards); with code, the script made replaces it,
   and a note says so. CruiserCommand and LastGuards built so: 0
   problems.

**In the editor**: **WC3: Build Map…** (the command palette: the project
of the active file, else the workspace's; the Explorer's menu of a
`wc3.bni`), the ▶ button over an open `wc3.bni`, and a lens over each of
its `[build]`s (**Build debug**, **Build (default)**). Run with no
build named (the palette, the button): the default; with several and no
default, it asks which. The project's files open with changes are saved first (the build
reads the disk); the build runs as a process of its own (`wc3 build`,
the binary the extension ships), so the editor goes on answering, and
what it says goes to the output **WC3 Build** (shown when it fails; a
map built offers to reveal it; one built with errors in its script, as
an AngelScript `ExecuteFunc` that can't be worked out, says so: `wc3
build` exits with 2). For AI assistants: `wc3-mcp`'s
`project_build`.

**What a build does to the script**, each by its own name in `[build]`
(none without it), in this order, before names are shortened, for every
output (`wc3-build`'s modules of the same names); the build says how
much of each in a note. There's no `optimize` (a project that still
says it is warned with these names):

- `string_hash=1`: `StringHash("text")` of a literal is the number the
  game gives, worked out as the game's `SStrHash2` does (pjass's
  `sstrhash.c`, taken from the game: Jenkins' lookup2, seed 0, `a`-`z` as
  `A`-`Z`, `/` as `\`), so the game hashes nothing as it runs. Only an
  ASCII literal shorter than 1024 bytes (the game's hashing of what isn't
  ASCII changed with versions); `StringHash` of anything else is the
  game's to work out.
- `inline=1`: as JassHelper's (its manual, Script optimization), a call
  of a one-line function is what its line does, only where nothing can
  change (each parameter read once, in order, any call after them; not a
  `set` of a parameter; not where the caller has a local named as a name
  the line reads).
- `dead_code=1`: the functions nothing reachable from `main`, `config`,
  `ExecuteFunc("name")` (any of a name told only as the game runs keeps
  them all) or a class's methods calls or names as code, and the globals
  nothing reachable reads or sets, are left out. Diablo III beta with
  `inline=1` and `dead_code=1`: 53 functions and 66 globals of its JASS
  left out, its script checking clean as before.

**Shorter names (uglify).** The finished tree knows every name and every
reference to it, so a build can rename everything that isn't the game's
(not a native, nor a function, global or type of `common.j`,
`Blizzard.j` or `common.ai`) to the shortest names free: `a`, `b`, ...,
`a1` ... A function's locals and parameters take the shortest names again
in each function. A name the code gives as text is renamed with it where
the text is a literal (`ExecuteFunc("Name")`, the variable of
`TriggerRegisterVariableEvent`); where it isn't, what it may name keeps
its name, and the build says why. Done (`wc3-build`'s `uglify`,
`wc3-mcp`'s `jass_build` with `uglify`): three maps' scripts keep their
problems rule by rule at 64% to 76% of their size.

## Running the script ourselves (planned)

Two stages, decided 2026-12-02. Stage 1's plain JASS is made
(2026-12-05): a map's `[jass] vm=1`, wc3-run's README "Our JASS
VM" (how it goes in, what it keeps of the game's, what's left). The first runs the
code maps have (JASS, vJASS, Zinc) in a VM of ours in wc3-run; the
second, a language of our own, comes long after and runs on the same VM.
The first makes all the second needs at run time (the VM, the natives
called, the game calling back, coroutines, saving, determinism), proven
on the maps that exist.

### Stage 1: JASS, vJASS and Zinc run by wc3-run

- **A VM of ours instead of the game's** (wc3-run, in Rust): the map's
  script run by it, the game's natives called directly (their functions
  and signatures as the game registers them), the game's calls back into
  the script (a `code` value: a timer's, a trigger's action, a filter)
  sent to it. Faster than the game's (bytecode of ours, registers), and
  ours to debug (breakpoints, a stack on an error, the editor's).
- **vJASS and Zinc run as they are, not compiled to JASS**: from the IR
  ([One model, several outputs](#one-model-several-outputs)), structs
  real objects, methods called directly, interfaces and stub methods
  dispatched by the object, no arrays of fields, no `TriggerEvaluate`
  for calls out of order, no 8190 limit. What code relies on stays:
  a struct as an integer (`SaveInteger(ht, k, 0, this)`,
  `S(LoadInteger(...))`, `thistype(0)`) through each family's table of
  numbers to objects (as the AngelScript output does).
- **In order**:
  1. plain JASS (the map's `war3map.j` as the game would run it);
     proven by replays: a game played back by our VM must keep every
     turn's checksum the recorder wrote (`WC3RUN_DESYNC`); then the
     game's own `.ai` scripts;
  2. vJASS and Zinc from the IR, the map carrying its code for wc3-run
     (beside `war3map.j`, which the game still needs: its `main` and
     `config`): made 2026-12-06, `war3map.jvm` built with
     `[jass] vm=1` and run by wc3-run in place of `war3map.j`
     (`ExecuteFunc` the game's, of the function's name);
  3. debugging from the editor.
- **Which runs is the map's** (`war3map.bni`'s `[features]`), never the
  player's: every player of a game must run the same VM, or they desync.
  A map that doesn't ask is run by the game's VM, as it is.
- **Saving a game**: the game saves its VM's state in the save; ours
  (every value, every waiting thread with its locals) goes in it too,
  and comes back on loading. Laid down from the first, not added later.
- **Deterministic**: reals as the game computes them (wc3-run's
  softfloat), tables iterated in a fixed order, nothing of the host's
  time or addresses.
- **A sandbox, memory hacks impossible** (decided 2026-12-02). The
  game's VM can be left by a map's script: the memory hack (the return
  bug's casts between types, `code` and integers, arrays and bytecode
  read and written as numbers) gives a map any address of the process,
  reading and writing, and running code of its own: what a map is, a
  program off the internet, gets the player's machine. Ours has no way
  out by its making, not by a check put in later: every value of its
  type (a handle a handle, a `code` a function of the script, never an
  integer made into one), no conversion the game's natives don't make,
  arrays bounded, no bytecode or address a script can name. What a map
  tries outside (a function returning another type than it says, the
  known memory hack libraries' patterns) is refused when the map loads,
  with what and where, and the map isn't run. Maps living on the memory
  hack (extra natives through it) get what they need as wc3-run's
  natives, a feature a map asks for. Since the game's VM can't be made
  safe, ours is the sandbox for every map in the end, not only those
  asking.
- **Our own host bot** (planned): games hosted by a bot of ours (as
  GHost++ hosts the game's), knowing wc3-run's features: a game whose
  map asks for them takes only clients that have them (the lobby's
  check, [above](#stage-1-jass-vjass-and-zinc-run-by-wc3-run)'s
  "which runs is the map's").

### Stage 2: a language of our own

A language to write maps in instead of JASS, on stage 1's VM, its
compiler this toolchain's. Put off: made once stage 1 runs real maps.

- **C-like, declarations as C's**: the type in place of the name's
  keyword, `int i = 0;`, `unit u = CreateUnit(...);`, `int f(int x)`;
  `var i = 0;` where the compiler knows the type. Not `var i: int`: a
  name with a type after it mixes the two ways (`var` and the type at
  once) and costs a character for nothing. As in C, the parser must
  know a name is a type (`a * b;`, `list<int> x`): the program's types
  gathered first, the bodies read after.
- **Strictly typed, and the compiler writes what it knows**: no `as`
  where nothing's lost. Implicit: what converts without loss (`int` to
  `real`, `unit` to `widget`, its parents). Explicit, by a function
  saying how: what loses something (`trunc`, `round` from `real`). A
  check narrows: after `if (w is unit u)` `u` is a `unit`; a value that
  may be none is `unit?`, used once it's checked.
- **No magic access**: nothing found by a name in a string
  (`ExecuteFunc("f")`), no hashtables keyed by numbers standing for
  objects; functions are values (closures), data on an object typed
  (`map<unit, Data>`).
- **No garbage collector: ownership, simpler than Rust's.** What a
  script makes and must destroy (a timer, a group, an effect, a trigger,
  a location) is owned by one variable and destroyed where it goes out
  of scope, or when dropped; given away by a move. Lent (`&`) only to a
  function's parameters, never kept in a struct: no lifetimes to write.
  What lives by the game's rules (units, items, destructables: they die
  on their own) is a reference, checked for being alive, not owned.
- **Coroutines**: a spell waits (`wait(1.0)`, `await` of an event)
  inside its function, its locals kept. A coroutine owns what it holds
  (nothing lent across a wait); after a wait, a unit must be checked
  alive again before it's used (the compiler knows where the waits are:
  "the unit died while the spell waited" is a compile error).
- **JASS once, then never**: a transpiler of JASS (and vJASS, Zinc,
  through the IR) into the language, run once on a map's code, its
  output the source from then on. Who owns a handle can't be told from
  JASS in general (a `location` never removed: a leak, or given away?),
  so the language has raw handles (unowned, destroyed by hand, marked as
  unsafe): converted code uses them, and is rewritten to ownership bit
  by bit. No output back to JASS: what JASS can't say (closures,
  coroutines, ownership) isn't lowered into it.
- **Open**: its name and files' extension; structs' methods, interfaces
  or traits, generics; the natives' types (which of `handle`'s family
  are owned: made by `Create*`, ended by `Destroy*`); events, a trigger
  and its conditions as a function and its closures.

## Hex editor

Any file opens in the hex editor (`wc3.hex`, its right click: Open in
Hex Editor): offsets, the bytes in hex and as text, drawn on a canvas at
the screen's pixel ratio, only the rows in view (no element per byte: a
map of 100 MB scrolls as one of 1 KB). A byte is picked by a click or
the arrows (Tab: hex or text), typed over in hex or as text, an undo
each, saved as the file (one no name opens, in `_unknown`, is
read-only). Shift with a click, the arrows, Home or End (or a drag)
selects a range; Cmd+A all, Escape none, Cmd+C copies it (in hex, or as
text from the text pane). The side's table gives how many bytes are
selected and every number they're enough for, little endian and big:
int8, uint8; int16, uint16; int32, uint32, float32; int64, uint64,
float64; and them as text (a single byte: read from it on, 8 bytes at
most). The bar under it gives the byte's offset; Go to takes an offset
(`0x1F` or `31`). Save As… (right click) copies any file,
one inside a map too, elsewhere.

A file its editor can't read (a model whose text can't be written, a
file whose reader fails) opens in the hex editor instead, the error over
it, what was read before the byte the reader stopped at in another
colour, that byte in the error's, picked. The server says the byte in
its error (`(at byte 0x16C)`: `parser_rs::bin::BinError`'s offset; a
model's text writer, `mdx_rs::mdl::stops_at`, in the file's own bytes).

## Icons

An icon is kept as its source alone: a picture in the project's icons
folder (`[icons] source=`, `icons` by default; never built into a map)
and, when it isn't made the default way, a `.bni` of the same name
beside it (`Fireball.png`, `Fireball.bni`: `[icon]` `set=` and the set's
parameters). A set makes its variants from it (`server/src/icons.rs`):
the built-in `classic` (64×64 BLP with the frames drawn in: `BTN`,
`DISBTN`, `PASBTN`, `DISPASBTN` as the game names them, `ATC`, `DISATC`;
the disabled ones as the game's are, half the colour and half as bright,
checked on its buttons) and `reforged` (256×256, no frame, in the map's
`_hd.w3mod`: not yet checked in the game), and a project's own, folders
with a `set.bni` in the icons folder. A set names its variants, each its
path in the map and its steps (`fit`, `resize`, `crop`, `key`, `mask`,
`overlay`, `underlay`, `desaturate`, `brightness`, `contrast`, `opacity`,
`tint`), declares parameters its icons set (`%param%` in paths and the
steps' files), and may extend another: its variants and parameters,
then its own, a file of its own in the other's place (so frames alone
make a set). `[icons] set=` is the default set, `quality=` BLP's.

The image viewer's As Icon shows every set's variants of a picture, and
changes its `.bni` (`[icon]`'s lines, in its editor when it's open),
the preview following the text (`ClientMsg::Icons`, kind 11, answered
by `Icons`, 136).

The variants are made when they're looked up (`icons::Catalog`): a
project's lookup has them as a layer over the game's files and under the
roots (`icons::Store`; a root's own file of the name wins), so the World
Editor and every tool reading the project's files see them; each is kept
made in `.wc3/icons/` beside `wc3.bni` (`.wc3/.gitignore` is `*`), made
again when its source, its `.bni`, its set or the quality change. A build
puts in the map the ones a file of the map or its script names (a path in
any case, `/` or `\`, `\\` in a string, any picture extension) and each
one's disabled button, which the game asks for by itself
(`CommandButtonsDisabled\DIS…`); the icons' folder is never built, even
inside a root.

## Background removal

Remove Background (the image viewer's, the Explorer's on pictures and
folders) writes each picture without its background beside it
(`<name>.nobg.png`), on the user's machine, by a network the user picks
(`extension/rmbg.js`, [`rmbg-rs`](../rmbg-rs/README.md)). Nothing of it is
in the extension but the list (`extension/rmbg-models.json`):

- ONNX Runtime: the official build for the system, the library of PyPI's
  `onnxruntime` wheel (1.32; 1.23.2 for Intel Macs, its last), taken out
  of the wheel by the extension, its SHA-256 checked;
- the networks: U2-Netp, Silueta, U2-Net (and human), IS-Net (and
  anime), BiRefNet (lite, general, portrait, massive), BEN2; each
  downloaded when first used or in Background Removal Networks…, its hash
  checked (rembg's MD5, Hugging Face's SHA-256), offered again when the
  list's hash changes; the user's own `.onnx` in
  `wc3.rmbg.customModels`, with how it's fed;
- both kept in the extension's global storage (`rmbg/`).

The viewer's Remove Background shows the picture cut as it's set — the
network, how strict its mask, a hard edge, a sticker's outline (width,
feather, colour, the canvas made bigger: `rmbg_rs::outline`) — again as a
setting changes: its own `wc3 rmbg` keeps the picture's mask (`key`), so
the network runs once and a cut again takes milliseconds. Save writes
`.nobg.png` and makes those settings `wc3.rmbg.*`, which the Explorer's
Remove Background cuts with.

`wc3 rmbg` (`cli/src/rmbg.rs`) does a run: requests over stdio, the
network opened once; cancelling kills it. `wc3.rmbg.model`,
`wc3.rmbg.threshold`, `wc3.rmbg.binary` say which network and how its
mask cuts.

## Textures

The viewer's Grid Cut (G): a sheet of pictures (icons drawn on one image)
cut into cells: on each side an offset and a cell's size, set by
dragging the grid's lines over the picture by their triangles (the
first line the offset, any other the cell's size: its distance from the
first over how many cells it's past it) or typed; square cells when
asked; guessed first (no network finds a
grid: the corner's colour the background, the runs of something between
lines of it, their pitch first to last, smaller when as many cells don't
fit, the offset centring what's in a cell; Shift+G guesses again); the
grid over the picture, its cells beside it, the empty ones (clear, or the
corner's colour) left out; saved into `<name>_cells/` as
`<name>_<row>_<column>` in PNG, BLP or TGA. Grid Cut… in the Explorer
does it to any sheets and folders, each one's grid guessed, the last
the viewer saved with, or one typed. The arithmetic is one file for the
page and the extension (`extension/webview/grid.js`). The MCP server's
`image_grid_cut` does the same.

The viewer's Edit: crop to a part dragged over the picture, trim edges
that are all alike (clear, or the corner's colour), make it square,
rotate, flip, resize (to a size, the nearest powers of two, an icon's
64/128/256), undo and redo; saved into the file in its format (BLP, PNG,
TGA, JPEG, by the server's conversion) or as another. The bar's tools are
icons (FontAwesome), named in their tooltips.

Every picture opens in one viewer (`extension/images.js`), from disk or
from inside a map: a `.blp`, a `.dds`, a `.tga`, and PNG, JPEG, GIF,
WebP, BMP, TIFF, ICO and PSD (`blp-rs`'s `AnyImage`, the first frame).
Convert Images… writes pictures as BLP (JPEG at a quality, the mips
asked), PNG, TGA or JPEG beside themselves, one or many (a folder's at
any depth): `texture::convert`, `ClientMsg::Convert` (kind 10) answered by
`Converted` (135) on the files' thread. A `.tga` (map previews, loading screens, model
textures: read as the game reads them, by the server's own reader:
color-mapped, true-color and grayscale, plain or RLE, a run going on
past a row's end, either corner the origin; the descriptor's alpha bits
don't decide alpha (maps' palette previews say 8 over a 24-bit palette),
a color past the color map is black. Every one of 1594 reads: 1.26's
archives and maps, Reforged's storage, the maps in `Work/maps`;
`server/examples/tga_check.rs` checks a set again). The server decodes it with [`blp-rs`](../blp-rs/README.md)
(`server/src/texture.rs`; its encoder, libjpeg-turbo, writes BLP): every BLP1 and BLP2 kind (JPEG, palette with 0/1/4/8-bit alpha,
DXT1/3/5, raw BGRA) and every mip, each on its own, so a damaged or
missing mip leaves the others viewable. BLP0, the Warcraft III beta's
format, keeps its mips in separate `.b00`… files, and isn't shown.

A map's pathing, `war3map.wpm`, has no text: it opens in the same viewer
as a picture ([`wpm-rs`](../wpm-rs/README.md)). A pixel is a cell (32
world units, four to a terrain cell), north up, drawn as the game's
pathing textures draw pathing: red where units can't walk, green where
they can't fly, blue where nothing can be built, so white forbids all
three. **Show** switches to one flag at a time (no walking, no flying,
no building, blight, no water, boundary, the two unused bits), white
where it's set; under the cursor, the cell (from the bottom left, as the
file counts) and its flags by name. Save PNG saves the picture.

A map's shadow map, `war3map.shd`, opens there too ([`shd-rs`](../shd-rs/README.md)):
the file has no header, so its size comes from the terrain beside it
(`war3map.w3e`, on disk or in the same map; 16 pixels to a terrain
cell). Dark where trees and buildings cast shadow.

## Object data

Object data (`.w3a` abilities, `.w3b` destructables, `.w3d` doodads,
`.w3h` buffs, `.w3q` upgrades, `.w3t` items, `.w3u` units) opens as text,
from disk or from inside a map, and saves back into the file. The text is
BNI, written and read by [`w3abdhqtu-rs`](../w3abdhqtu-rs/README.md)
(`server/src/objects.rs`):

```ini
[w3a]
version=2

[ACwe]
reqLevel=6                          Required Level: int

[A000]
_parent=AHbz
Name="Blizzard"                     Name: string
Ubertip[2]="Line one"\n"Line two"   Tooltip - Normal - Extended: string
DataA[3]=12                         Number of Waves: int
DataB[3]=0.25                       Damage: unreal
Cool[3]=6.0                         Cooldown: unreal
```

`[ACwe]` is a changed standard object, `[A000]` a custom one with the
object it's based on. The names and types on the right aren't in the
text: they're inlay hints, shown after each field but not part of what
you edit (`QUERY.INLAY_HINTS`, `objects::hints`). The editor asks only for
the lines in view, and as many again above and below for scrolling: a
whole file's hints at once would slow it down.

A field's key is its name in the game's data tables (`Cool`, `DataA`,
`HP`: the metadata's `field` column; a shared one with its `index` as a
letter, `ButtonposA` and `ButtonposB` for `abpx` and `abpy`), or its
four-character id where nothing tells the field apart or there's no
metadata; then `[level]` for abilities, upgrades and doodads, and, after
an id, `.column` (`Data A` is `.A`). Both forms read; the hover shows the
id. A number takes
its field's type (integer, real, unreal) from the game's metadata, shown
in the inlay hint and the hover; only a value of another type, or an unreal
without metadata, says it (`unreal 0.25`). The `end` id after each field,
which the game doesn't read, is left out, and saving writes 0. The
format and its rarer parts (sets) are in the `w3abdhqtu-rs` README.

The hint after a field is the name World Editor gives it and its type, from the
game's metadata tables (`Units\AbilityMetaData.slk` ...) and its strings
(`UI\WorldEditStrings.txt`), found in the `game=` folders of the file's
project, over each other in order, like the game's scripts: the project
whose `sources` take the file in, else the nearest `wc3.bni` above it (a
map next to its `wc3.bni` is that project's, `sources` or not). They're
looked up only in the game folders, never in the project or the map,
which may legally replace them with their own. The game's version decides
the fields, so there's no guessing: a file with no `wc3.bni` above it, or
in a project without `game=`, gets no names and no checks. They're read once per set of
`game=` folders and kind, and again when an archive or one of the tables
changes on disk.

While the text is edited, its fields are checked against the same
metadata: a value stored as the wrong type (an error: the game misreads
it), a number past World Editor's limits, an unknown field, a level or
data column that doesn't fit, a field of another object. Each is a lint
rule (`object-...` below), so the project's `[lint]` switches it.

Hovering over a field's key shows what the metadata says about it: its
name and id, its type and how it's written, World Editor's limits,
whether it has levels and which data column it is in, and whose field it
is (`Data of AHbz, ACbz`; `AIbz has the data of AHbz`, by its code).

The editor reads the
text as BNI, so it's highlighted and checked like any BNI, plus what
would stop it from saving (a value that isn't one, a level on a unit
field). Saving such text fails with the reason, and the file stays as it
was. Comments and spacing aren't kept: the file has no room for them, so
the next time it's opened the text is as the server writes it.

A map's object data file also reopens (Reopen Editor With… > Object
Editor) in the object editor, the World Editor's of the file's project,
on its kind's tab (`wc3.objectEditor`, `wc3.showObject` without an id).
The text one opens is the same file's: picking "as Text" from its text
changes nothing. A file not in a map has no editor of its own: the panel
says so.

A collection (`.w3o`: World Editor's File > Export All Object Data)
opens as text too ([`w3o-rs`](../w3o-rs/README.md)): a `[w3o]` section,
then each kind's text form as its own file's, from its section (`[w3u]`,
`[w3t]` ...). Each block gets its kind's names, hints, hover and checks.

## Cameras

A map's cameras, `war3map.w3c`, open as text the same way, from disk or
from inside a map, and save back into the file. The text is BNI, written
and read by [`w3c-rs`](../w3c-rs/README.md) (`server/src/cameras.rs`): a
`[w3c]` section, then a section per camera named after it (the script's
`gg_cam_<name>`), its fields in file order.

```ini
[w3c]
version=0

[Close Arthas]
target_x=-2728.98
target_y=1922.12
z_offset=0
rotation=83.74
angle_of_attack=330.62
distance=830.11
roll=0
field_of_view=90
far_z=2500
near_z=100
```

The file doesn't say its layout: since 1.31 a camera also has
`local_pitch`, `local_yaw` and `local_roll`. The map's `war3map.w3i` next
to the file says which game it's for (its first four bytes, the format
version: 28 and later is 1.31 and later); without one, it's 1.27a's. A
field left out takes World Editor's default; a field the layout doesn't
have, a value that isn't a number, an unknown or repeated field are
errors while the text is edited, and saving refuses them.

## Regions

A map's regions, `war3map.w3r`, open as text the same way
([`w3r-rs`](../w3r-rs/README.md), `server/src/regions.rs`): a `[w3r]`
section, then a section per region named after it (the script's
`gg_rct_<name>`).

```ini
[w3r]
version=5

[RegionDust]
index=12
left=4544
bottom=4000
right=4608
top=4992
weather=WNcw
sound="gg_snd_N06Furion30"
color=255,255,255,255
```

`weather` is an effect's id, `0x00000000` for none; its name (`Wind
(Heavy)`, `none`) shows after it as an inlay hint, from the game's files
through the project's layers (`TerrainArt\Weather.slk` and
`UI\WorldEditStrings.txt`; see "Finding a file"). `color` is red, green,
blue, alpha: a swatch before it opens the color picker, and a picked
color is written back as the four numbers. `sound` is a sound variable,
quoted. A field left out takes its default (no weather, no
sound, white, the next index); a value that isn't one, an unknown or
repeated field are errors while the text is edited, and saving refuses
them.

## Sounds

A map's sounds, `war3map.w3s`, open as text the same way
([`w3s-rs`](../w3s-rs/README.md), `server/src/sounds.rs`): a `[w3s]`
section, then a section per sound named after its variable
(`gg_snd_<name>`).

```ini
[w3s]
version=1

[gg_snd_ArthasSummon]
file="Abilities\Spells\Undead\DarkSummoning\DarkSummoningTarget1.wav"
eax="SpellsEAX"
flags=0x00000006
fade_in=10
fade_out=10
volume=default
pitch=default
channel=default
...
```

`default` is World Editor's "use default" (the game's own value). As
inlay hints: the EAX setting's name (`Spells`, from
`UI\SoundInfo\EAXDefs.slk`; an empty one is the default setting's), the
channel's (`Combat`, from `UI\WorldEditData.txt` `[SoundChannels]`) and
the flags' (`3D sound, stop when out of range, imported`, World Editor's
strings for them), all from the game's files through the project's
layers (see "Finding a file"), so in the game's language. Channels and
flags are built into the game, so `w3s-rs` has them too
(`w3s_rs::CHANNELS`, `w3s_rs::FLAGS`), with English names that show
without the game's files. A field left out takes World Editor's value for a
new sound; a value that isn't one, an unknown or repeated field are
errors while the text is edited, and saving refuses them.

## Terrain

A map's terrain, `war3map.w3e`, opens as text too, but only its header:
version, tileset, the ground and cliff textures, the grid's size, its
position ([`w3e-rs`](../w3e-rs/README.md), `server/src/terrain.rs`). The
points (heights, textures, cliffs, water) aren't text. What the values
mean shows after them as inlay hints: the tileset's name, each ground
and cliff texture's name with how many points use it (the server reads
the file's points once, on disk or in the map, and again when it
changes), the map's size in cells, where it spans in world coordinates,
which games write the version. Names come from the game's files
(`UI\WorldEditData.txt` `[TileSets]`, `TerrainArt\Terrain.slk`,
`TerrainArt\CliffTypes.slk`).

```ini
[w3e]
version=11
tileset=L
custom_tilesets=0
ground=Ldrt,Ldro,Lgrs
cliffs=CLdi
width=97
height=97
offset_x=-6144
offset_y=-6144
```

Saving puts the header onto the file as it is now, on disk or in the map,
its points kept. So the size can't change, and a texture list only so
that every point still finds its texture at its place: replacing a code
retextures its points, removing one some point uses is refused with how
many use it. A new version (11 ↔ 12) moves every point's flags. A field
left out keeps the file's value.

## Custom script

A map's custom script, `war3map.wct` (the trigger editor's custom
script, and the triggers converted to custom text), is code, and it's
treated as code ([`wct-rs`](../wct-rs/README.md),
`server/src/customtext.rs`). A disabled trigger's piece (the map's
`war3map.wtg` says, `enabled=0`) is no code: World Editor builds the
enabled ones only, and a disabled one's text is often notes. It's read
as empty lines (`Workspace::custom_script_read`): no problems, no names said
there; a change to `.wtg` reads the script again. Its text form is the
code, one piece after another, each after a marker line (a comment, so
the text is a valid script):

```jass
// @wct version=1
// @wct comment ""
// @wct header
function Helper takes nothing returns nothing
endfunction
// @wct trigger
function Trig_Init_Actions takes nothing returns nothing
    call Helper()
endfunction
// @wct trigger none
```

- **In the model.** A `war3map.wct` the project has (in a `[map]` root,
  folder or map, or matched by `[code] sources`) is a document of the
  model in that text form: JASS, or Lua when the map's `war3map.w3i`
  says the map is Lua. It's analyzed, indexed and seen like any other
  script, so the project's code finds the map's custom script's
  functions, and go to definition leads into it.
- **In the editor.** It opens as that text (`wc3obj:`), checked as JASS
  (with the project's dialect) and highlighted, each `trigger` marker
  with its number as an inlay hint. While it's open, the text stands for
  the file in the model: its code is there once, as edited. Saving turns
  it back into the file's bytes (`\r\n` line breaks, as World Editor
  writes them); a wrong marker is an error while editing, and saving
  refuses it.

## Map info

A map's info, `war3map.w3i` (the Scenario menu: name, description,
players, forces, tech tree, random tables ...), opens as text too
([`w3i-rs`](../w3i-rs/README.md), `server/src/mapinfo.rs`): a `[w3i]`
section, then a section per player, force, upgrade, tech, random unit
table and random item table, in file order.

```ini
[w3i]
version=25
name="TRIGSTR_001"
flags=0x0001DC68
tileset=C

[player]
number=0
type=1
race=1
name="TRIGSTR_005"

[force]
flags=0x0000000B
players=0x000001FF
name="TRIGSTR_004"
```

What a value means shows after it as an inlay hint, not in the text:
the tilesets' names, the flags set, a player's number, type and race,
the players of a mask, a force's flags, an upgrade's availability, a
random table's columns, the fog style, what a list's numbers are. The
words are the game's where it has them (World Editor's strings, through
the project's layers, so in the game's language; the keys are in
`w3i-rs`'s tables), English otherwise. The version
(18 Reign of Chaos, 25 The Frozen Throne, 28 1.31, 31 1.32) decides which
fields there are: one it doesn't have is an error while the text is
edited, and saving refuses it. A field left out takes its default. A
file a map optimizer cut short says so (`cut=forces`) and saves back the
same.

## Imports and minimap icons

A map's list of imported files, `war3map.imp`, opens as text
([`imp-rs`](../imp-rs/README.md), `server/src/imports.rs`): `[imp]
version=1`, then a `file=<flags>,"path"` line per file. Where the file
is in the map (`war3mapImported\` and its name, unless the flags say a
custom path) and the flags' names show as inlay hints.

Its minimap icons, `war3map.mmp`, too ([`mmp-rs`](../mmp-rs/README.md),
`server/src/minimap.rs`): an `[icon]` per icon with `kind`, `x`, `y`
and `color=r,g,b,a`; the kind's name is a hint, the color has a swatch
and the color picker.

## Replays

A replay (`.w3g`, the game's `Replay\` folder) opens as text
([`w3g-rs`](../w3g-rs/README.md), `server/src/replays.rs`): `[w3g]` the
header and the game (its name, the random seed ...), `[settings]` its
settings and map, a `[player]` per player (the host first), a `[slot]` per
slot, then `[game]`, a line a record: `turn=<ms>`, in it `player=<id>` and
that player's actions a line each (`select=`, `order_target=` ...: a kind's
name, then its fields; `raw=` the bytes of a kind not known), then
`checksum=`, `chat=`, `leave=`. The game's time at the end of a turn, who a
`player=` is, an action's fields' names, a slot's race and status and a
message's mode show as inlay hints. Saving writes the replay again (its
header's CRC and its blocks' checksums computed as the game's are): the
text gives back the exact data, so a replay can be edited (its name,
players, chat) and still plays. An edited action plays too, but differs
from the recorded checksums from there (the game doesn't check them while
viewing; wc3-run's desync check does).

## Doodads and units

What a map places, `war3map.doo` (doodads, destructables, the doodads
cliffs place) and `war3mapUnits.doo` (units, buildings, items, start
locations), opens as text ([`doo-rs`](../doo-rs/README.md),
`server/src/placement.rs`): a header section, then a `[doodad]`,
`[special]` or `[unit]` per thing placed, in file order, with its type,
position, angle, scale, owner, hit points, items, abilities, item drops
and how it's random. Since 1.32 everything placed has a skin: the
`war3map.w3i` beside the file says which layout it is (without one, the
layout the file reads in).

A thing's `id=` has its name as a hint (`server/src/hints.rs`,
`Names::placed`): its object's, or what a random object is
(`doo_rs::RandomType`: `YYU:` "Random Unit, Level 10", `YkI/` "Random
Item, Power Up, Any Level", `YYB/`, `uDNR`, `bDNR`, `iDNR`), in World
Editor's words (`WESTRING_RANDOM_UNIT`, `WESTRING_ITEMCLASS_*`,
`WESTRING_LEVEL`, `WESTRING_ANYLEVEL`). The World Editor names it so
and draws it as World Editor does: `[WorldEditArt]`'s
`RandomUnitModel` (a question mark) scaled by `[WorldEditMisc]`'s
`RandomUnitScale`, `RandomBuildingScale`, `RandomItemScale`
(`placed::random_art`); MCP's `doo_list` gives that name and model.

## Triggers

A map's GUI triggers, `war3map.wtg`, open as text ([`wtg-rs`](../wtg-rs/README.md),
`server/src/triggers.rs`): `[wtg]`, then a section per category,
variable and trigger, and a trigger's events, conditions and actions as
lines of calls:

```ini
[trigger]
name="Hint Draenei"
description=""
category=1
event=MapInitializationEvent()
action=IfThenElseMultiple()
>condition:0=OperatorCompareBoolean($DraeneiUsed, OperatorEqualENE, "false")
>action:1=TriggerSleepAction("30.00")
>!action:2=DoNothing()
```

`!` marks one disabled; `>` and `:block` one inside another (an
if/then/else's condition 0, then 1, else 2). How many parameters each
function takes isn't in the file but in World Editor's
`UI\TriggerData.txt`, found like every game file (see "Finding a file"):
a modded editor's in a root replaces the game's. Opening needs it, and
saving checks every function's name and parameter count against it.

The file opens as World Editor shows it (`wc3.wtgTriggers`, over that
text: **Open as Text** and **Open as Triggers** switch, both the same
document): on the left the tree, drawn by the view since there are no
files to show it (each category with its triggers, a disabled one
dimmed, a comment in italics, then the variables); on the right the
trigger picked in it, as a `.trg` shows (below), and edited the same
way. The tools above the tree make a new category, a new trigger (in
the category selected, after its last), a new variable, and rename
(F2) or delete (Delete, after asking) what's selected: a category with
its triggers, a trigger, a variable. A trigger moves by dragging it:
onto a trigger, before it, in its category; onto a category, to its
end; Alt+Up and Alt+Down move the selected one in its category. A
variable opens World Editor's dialog of it, without a scope: **a map's
variables are globals**, private and local ones are a `.trg`'s. And
**custom script is one line there**, as World Editor's: its dialog has
a line to type, not lines, an edit that would make one of more lines is
refused, and the text with one is a problem at its line and doesn't
save; custom script of many lines is a `.trg`'s.

The server cuts each trigger's `[trigger]` out of the text, without its
`category=`, and to what's done the triggers are a project of trigger
files of their own: the picked one is seen and edited as a `.trg`, a
rename retargets the other triggers' references to it, a variable's
change renames its uses in all of them and lists what it breaks, at
their lines in the text. What changed is put back: every edit is of the
text, so undo and save are the text's, and saving writes `war3map.wtg`
as before (`triggers::wtg_view`, `triggers::wtg_edit`,
`triggers::map_op`). A trigger is picked by its place among the
triggers, not its line, so typing in the text above it doesn't pick
another. **Show JASS** shows the picked trigger's JASS, as a `.trg`'s
(below), and follows the picking (`war3map.wtg.j`,
`triggers::wtg_jass`): the map's variables are its globals. A comment
(`comment=1`) is set apart, in the tree and in the view: its text
alone, no events, conditions or actions.
A trigger's `category=` shows its category's name as an inlay hint.

### A trigger of its own: `.trg`

**Triggers live in one of two places, and a map moves from the first to
the second in small steps.** Nobody starts by turning a whole map into
folders: that's a lot of work to do before seeing anything come of it,
and it's frightening. So the first step is nothing more than opening a
`.w3x` and editing its triggers; the rest comes one file at a time,
when it's worth it, and no step is one that can't be taken back.

- **In the map, `war3map.wtg`: World Editor's triggers.** They're edited
  in the map itself, and the view draws their tree (categories,
  triggers, variables) on its own, since there are no files to show
  it. Only what World Editor's trigger editor can do is offered here:
  `war3map.wtg`'s layout (and `UI\TriggerData.txt`'s rules) can't hold
  any more, and what can't be stored would be lost. Saving writes
  `war3map.wtg` and makes the map's script, `war3map.j`, again from
  the map's files, as World Editor does: the game runs the script,
  `war3map.wtg` is only World Editor's storage of the triggers. The
  script behaves as World Editor's would; it isn't World Editor's
  text (its conditions, for one, are written plainly).
- **In files, `.trg`: the triggers of their own.** **Extract
  Triggers…** takes all of the map's `war3map.wtg` out at once (not
  some triggers here and some there), a file per trigger and a folder
  per category, and each trigger of custom text's code beside it, in a
  `.j` of its name (one that's off: commented out, as World Editor
  leaves it out of the script; it's often no code), read as vJASS
  (`// @vjass.enable=1` first: World Editor's custom text is JassHelper's,
  whatever the project's `.j` files are): the project's code, standing for that
  trigger's piece of the map's `war3map.wct` (the project's file over
  the map's, as everywhere). The map's own custom script stays in
  `war3map.wct`, which a build reads while the map has it, whatever the
  triggers are; a trigger of custom text with neither is an error. From
  then on the files are the triggers, and
  everything this editor has beyond World Editor is theirs: local and
  private variables, custom script of many lines, and what comes next.
- **A map open is a project of one layer**, the map itself (see
  "Projects": the project's own files win over the map's). Moving to folders is taking files out of the map into that
  layer, one by one: the triggers, the object data, the rest.
- **Development is hybrid, and stays so as long as one likes**: a map's
  binary files and the project's files of their own work together in
  one project and one build. The triggers as `.trg` while `war3map.wct`,
  the object data and the terrain are still the map's; a root folder
  holding `war3map.w3u` as it is beside text files of other kinds; a
  base `.w3x` under folders. Every file is read where it is, in the
  layers' order, and none needs another to have moved first. Nothing
  changes its meaning by what else is there (no file is a sign to read
  others differently): what's in the project is what's built, and what
  isn't needed is deleted by hand. A folder of extracted triggers that
  isn't to be built (kept to look at, say) stays out of `[code]
  sources`, or goes in `exclude`: then the map's `war3map.wtg` is the
  triggers. **Taking
  a file out doesn't change the script a build makes**, byte for byte:
  the map's script and a project's are made by the same build, only
  the files come from different places. That's what makes each step
  safe, and what a test checks.
- **And back:** a `.trg` that uses nothing World Editor lacks can be
  written into a map's `war3map.wtg` again, so a map is never held in
  this tool; one that does use more is told what (a local here, a
  private global there). The triggers' order hardly matters to them,
  so little is lost going either way.

**A map's triggers and its custom script go together.** The code of a
trigger of custom text isn't in `war3map.wtg` but in `war3map.wct`, and
by the trigger's place, not its name (each trigger has a piece there,
`// @wct trigger`, most of them `none`). So the two are one thing to
edit, kept as the two files they are (each keeps its own text form, and
the code stays JASS, with everything the editor does for JASS):

- **Opening either opens the triggers**: `war3map.wtg` or
  `war3map.wct` (when a `war3map.wtg` is beside it) opens the trigger
  editor with the tree. The custom script is opened beside it as a
  document, so what's edited and not saved in it counts.
- **The code is the custom script's text, a piece at a time**: **Map
  Script** at the top of the tree, and a trigger of custom text picked
  (or double clicked, or **Open Code**), open that code alone beside, as
  a document of its own (`wc3code:…/war3map.wct/<trigger>.j`), so the
  other triggers' code is out of reach. It's a view of those lines of
  `war3map.wct`, not a file: typing in it changes the custom script's
  text at once (a piece that stored none gets its marker's `none`
  dropped), a change there comes back to it, and saving it saves the
  custom script (and with it the triggers). The server never gets it (its
  functions would be declared twice): its diagnostics, highlighting,
  hover, go to definition, references, outline and rename are the custom
  script's, their lines moved. A trigger of custom text shows no events,
  conditions or actions, only a line saying where its code is. **Open as
  Triggers** over the custom script's whole text goes back to the tree.
- **The tree's changes move the code with the triggers**: a new trigger
  gets an empty piece in its place, deleting one (or a category) takes
  its piece out, moving one moves its piece; one edit of both files,
  undone as one (`triggers::wtg_edit`'s `wct`,
  `customtext::reorder`). A custom script whose pieces don't go with the
  triggers (as many as there are) is said so once, and left alone.
- **Maps of 1.31 and later** open the same: their `war3map.wtg` (a tree
  of elements with ids) is the same text with the tree's own keys
  (`tree=1`, each section's `id=`, a category's `parent=`; see wtg-rs),
  its sections in the tree's order; a trigger's view leaves `id=` out as
  it does `category=`, and a category new in it gets a category's id.
  Saved, it's 1.31's again, the ids kept, new ones of their type. Its
  `war3map.wct` (`@wct magic`) has a piece only for each trigger that
  isn't a comment, and the pieces go with those
  (`customtext::Pieces::of_triggers`, `order`). The MCP's `wtg_` tools
  read and write it so too; the build reads its triggers as the classic
  ones and writes World Editor's classic layout back.
- **A trigger renamed, its names in the code follow**: what World
  Editor's script makes of a trigger of custom text is its variable
  (`gg_trg_<name>`) and the call of `InitTrig_<name>`; its functions
  are its code's. So renaming one renames those two names wherever the
  custom script writes them (whole names: `gg_trg_AB` isn't `gg_trg_A`'s;
  `triggers::rename_trigger_in_code`), in the same edit, and a piece of
  its code open is reopened as its new name's where it was. Its other
  functions (`Trig_<name>_Actions` ...) are its code's own: they keep
  their names.
- **Saved together**: saving one saves the other, so the files on disk
  never put code to the wrong trigger.
- **Read as code as World Editor builds it**: the custom script is vJASS
  unless its settings turn vJASS off (`[vjass] enable=0`); the code of a trigger
  that's off, or a comment, isn't code (often it's a readme), and its
  lines are read as empty; and it sees what World Editor's script
  declares for it, the triggers' `gg_trg_` and the variables' `udg_`,
  and what the map's other files place and name, as a build names them
  (the triggers the editor's open text of `war3map.wtg`, else the map's
  file itself, read from the disk or the map with the project's
  `UI\TriggerData.txt` and read again when it changes: MCP's
  `code_check` and a map whose triggers aren't open see them too)
  (`wc3_build::map::declared_names`: regions `gg_rct_`, cameras
  `gg_cam_`, sounds `gg_snd_`, destructables `gg_dest_`, and what
  `war3mapUnits.doo` places as `gg_unit_` or `gg_item_`, which it is as
  a build tells (`wc3_build::objects::Objects`: the game's tables, an
  item's in `Units\ItemData.slk`, and the map's object data over them;
  both names only without the game's files), read again when those
  files change. A name the map hasn't is unknown, as any other.

Of this, the view of `.trg` files, Extract, and editing a map's
`war3map.wtg` in place (its tree: new, renamed and deleted categories,
triggers and variables; a trigger picked in it edited as a `.trg`;
moved between categories; saved back), making `war3map.j` from a map's
files, **Convert to Custom Text**, and the way back are done. Convert to
Custom Text (the trigger's tools, `</>`; asked first) makes the trigger
custom text, its events, conditions and actions the game's JASS World
Editor's script has of it (`triggers::custom_text_code`: the build's,
`InitTrig_<name>` making `gg_trg_<name>`, a trigger run at map
initialization `run_on_init=1`): a map's in its piece of
`war3map.wct`, a `.trg`'s in the `.j` beside it (its locals and private
variables declared in it); its code shown after. One undo takes it back. The way back is the build's: a map
built from `.trg` files gets a `war3map.wtg` and a `war3map.wct` made of
them (`wtg_rs::text::from_files`), so World Editor opens it with the
triggers it runs: the custom script's header the map's, a trigger of
custom text's code the `X.j` beside it (else the map's), a comment's
text the map's. What World Editor's files can't hold (a variable
private or local to its file, a trigger outside a category ...) leaves
the map's own two as they are, and a note of the build says why.
Taken out of Diablo III beta and The Castle and built back, the triggers
are the map's again (the categories numbered anew), the custom script's
code too (server test `triggers_taken_out_with_their_code_build`).

The `.trg` format is free to grow: a new field, a new kind of line,
more than `UI\TriggerData.txt` describes, with nothing to keep in
step with World Editor's binary layout. **A new field is optional,
and its absence means what World Editor's trigger would be**: a
`[variable]` without `scope=` is a public global, as every one of
World Editor's is; so a file written before a field existed, or
extracted from a map, reads the same. A file holds one `[trigger]`:
a second is an error, not ignored, so nothing typed by hand is lost
without a word.

`war3map.wtg` itself still opens as its text and saves back exactly
(above).

A `.trg` is one trigger, kept as a file: the map as files in folders has
a file per trigger, and a folder per category. Its text is one
`[trigger]` of the text above, without `category=` (the folder is the
category), always of The Frozen Throne's version (lines inside others):

```ini
[trigger]
name="Spawn"
description="Creates footmen"
event=MapInitializationEvent()
action=CreateNUnitsAtLoc("1", "hfoo", Player00, GetRectCenter(GetPlayableMapRect()), RealUnitFacing)
action=ForLoopAMultiple("1", "10")
>action:0=DisplayTextToForce(GetPlayersAll(), "Hello")
```

A `.trg` may also declare the map's global variables, `[variable]`
sections as above (before or after its `[trigger]`); a file of them
alone holds the map's, `_variables.trg` at the top of the triggers'
folder. The view lists them (name, type, array size, initial value);
One project is one map, so its globals are the map's: every trigger
file of the project sees every variable any of them declares. A
variable's `scope=` narrows that:

| `scope=` | what it is | seen |
|---|---|---|
| (none) | a global of the map | by every trigger file of the project |
| `private` | a global of this file | by this file only; a build names it so that no other file's clashes |
| `local` | a local of this trigger's actions, which are one function | in the actions, every block inside included; not in the events and conditions |

```ini
[variable]
name="i"
type="integer"
scope=local
size=1
initial="0"
```

The actions are one function, every block too: a build makes the
blocks World Editor runs as functions of their own loops of it
instead (`ForGroupMultiple`: over a copy of the group, `FirstOfGroup`
and `GroupRemoveUnit`; `ForForceMultiple`: over the player slots,
`IsPlayerInForce`; `Enum...Multiple`: the items or destructables
gathered first, then a loop over them), so a local is seen in them
too, and *Picked unit* and the like are the loop's.

A local needs its file's `[trigger]`, and `scope=` is a `.trg`'s own (the
text of `war3map.wtg` has globals only). A parameter's dialog offers
what's seen where the parameter is (of its type), and a `$name` not seen
there shows as unknown, with a problem at its line: one no trigger file
declares, or a local outside its actions. **New variable** declares one in the file (name, type, scope, array
and size, initial value; a local brings the file's `[trigger]` when it
has none), after its last variable, and **Delete** on one removes
it. The trigger always shows: an empty file (a new one) is fine, and a
file without a `[trigger]` gets one with the first thing put in it.

**Extract Triggers…** (the button in the title of a `war3map.wtg`'s
text, or the Explorer's context menu of a `.wtg`) asks for a folder and
puts the map's triggers there as files: a folder per category (empty
ones too), a `.trg` per trigger, the variables in `_variables.trg`. The
game builds them top to bottom, so the order is in the names: a folder
is its category's number and name (`000_Init`), a file its trigger's
number in the category and name (`000_Spawn.trg`); the trigger's name
stays in its `name=`. Names a file can't have are made safe (`a/b?` is
`a_b_`); files already there are replaced after asking. It splits the text as it is in the editor, saved or not
(`wtg_rs::text::to_files`).

It opens as World Editor shows it (**Open as Text** and **Open as
Trigger** switch, as Reopen Editor With does): Events, Conditions and
Actions, each line its phrase from the editor's files
(`UI\TriggerData.txt`, `UI\TriggerStrings.txt` and its strings, found
like every game file, so in the game's language, and a modded editor's
in a root replaces them), each line with its category's icon and the
headings and blocks with the editor's own (World Editor's textures,
`ReplaceableTextures\WorldEditUI\*`, found the same way: the
categories' in `UI\TriggerData.txt`, the rest in
`UI\WorldEditData.txt`'s `[WorldEditArt]`), parameters colored by what they are (a preset,
a variable, a value, a call), what's inside an if/then/else or a loop in
its blocks (If - Conditions, Then - Actions, Else - Actions, Loop -
Actions), a disabled line dimmed. A function the files don't have shows
as its call, marked.

**Custom Script is read as the trigger's code it's part of**
(`triggers::script_code`): the server builds the trigger into JASS as a
build does (`wtg_rs::jass::compile`), each line of custom script marked
(`// @cs <line> <k>`), and reads the JASS whole: each line gets the
tokens and the parse error found on it there, at its own columns. So a
construct over several actions (an `if` in one, its `endif` in another,
the trigger's actions between) reads as one, a local one declares is a
local in the others, and a missing `endif` is an error on the last line
of custom script before where it's found. A line the build changes (a
local declared again) or leaves out (a disabled action) is read alone.

**One way of coloring**: the parameters' values and custom script's
tokens are classes of the same names (`tok-<type>`, `tok-<modifier>`:
code's semantic token types, a variable of the phrases a `variable` as
`udg_hero` in custom script is), and their colors are the current color
theme's (`theme-tokens.js`): its file (and what it includes) read as VS
Code reads it for semantic highlighting, a `semanticTokenColors` rule
else the TextMate scopes a type stands for, with the user's
`editor.semanticTokenColorCustomizations` and
`editor.tokenColorCustomizations` over them; sent to the page again when
the theme or those settings change. The page's own colors stand in
without them. A theme of the old `.tmTheme` format (a property list) is
read, as is a JSON theme's `tokenColors` naming one. Semantic colors
count as in the editor: `editor.semanticHighlighting.enabled` on or off,
else (`configuredByTheme`) the user's `enabled` in
`editor.semanticTokenColorCustomizations` (the theme's own over the
general), else the theme's `semanticHighlighting` (a theme that doesn't
say: off; VS Code's own themes all say on); off, each token takes its
TextMate scope's colors. (e2e `theme-colors`: a theme extension of the
tests' own, a `.tmTheme` one and a JSON one.)

The view is the same document as the text, as the SLK table is: the text
stays what's saved, and what's done in the view the server turns into
edits of the text (`server/src/triggers.rs`), so undo, save and the
dirty mark are the text's. In the view:

- the name, the comment (`description`), **Enabled** and **Initially
  On** edit the trigger's fields. The name and the comment go into the
  text as they're typed, as any edit of a line does: it shows changed,
  and the text, the JASS and everything else follow it at once, saved or
  not (**Enter** leaves the name, **Escape** puts back what it was).
  The name isn't the file's: the file's name is only what an empty one
  means (shown in the empty box), and an empty name or comment leaves
  its field out; renaming either doesn't rename the other. What the
  map's script names the trigger by (`gg_trg_...`, in the name's
  tooltip) is World Editor's name of it, made of its name alone: `_`
  for each byte that can't be in a JASS name, so a Cyrillic letter is
  two, and a `u` after a `_` at the end (`wtg_rs::jass::ident`);
- references to triggers (`$gg_trg_<name>`) are checked and kept true.
  One that means no trigger of the project, or several (`Шляпа` and
  `Кепка` are both `gg_trg_` and ten `_` and `u`), is marked, and so is
  a trigger the script names as another. Once a name is done (**Enter**,
  or the focus gone; typed, it's in the text at once), the references
  that meant the trigger by its name before say its new one:
  `$gg_trg_...` in every trigger file, names in **Custom Script** (the
  JASS lexer's tokens, not in its comments or strings), and in the
  project's code (the names its index found), each file an edit of its
  own; nothing found by searching text. When the script names another
  trigger as it now, they're left as they are (marked, then) and it
  says so: never moved to mean another;
- **Ctrl+E** turns a line on or off, **Delete** deletes it (with what's
  inside), **Alt+Up** / **Alt+Down** move it in its block, and dragging
  moves it before or after another line, or to the end of a heading or a
  block; an action can't go where a condition goes;
- **Shift** with a click or **Up**/**Down** selects several lines, those
  beside each other in one heading or block from the line selected
  before (a far end in another block stops at the first's); **Ctrl**
  (**Cmd** on a Mac) with a click adds a line or takes it out, from
  anywhere. Copy, cut, delete and enable/disable take them all (enabled
  or disabled as the first becomes), paste goes after the last; dragging
  one of them drags them all, which land together in the text's order;
  **Alt+Up**/**Down** moves them a step when they're in one heading or
  block. A plain click on one of them selects it alone;
- **Ctrl+C**, **Ctrl+X** and **Ctrl+V** copy, cut and paste lines with
  what's inside them, through the clipboard as lines of the text (so
  they paste into a text editor too, and back): after the selected line,
  or at the end of the selected heading or block;
- a click on a parameter opens World Editor's dialog for it, of the
  parameter's type: a **Preset**, a **Variable** (the globals the
  project's `.trg` files declare), a **Function** (a call, filtered as
  you type; it comes with its default parameters, which are links in
  turn) or a **Value**, whichever the type has; an empty value shows its
  name (`Value`) so it can be clicked. A value of objects (a unit type,
  an ability, an item ...: `unitcode`, `abilcode`, `heroskillcode` (a
  hero's), `buffcode`, `destructablecode`, `doodadcode`, `itemcode`,
  `techcode` (a unit or an upgrade); `names::OBJECT_TYPES`) shows as its
  object's name (`hfoo`: Footman), and its **Value** is the objects to
  pick, by name with the id beside, filtered as you type (an id typed
  that none has is taken as it is). The names are World Editor's, from
  the game's tables and profile (`w3abdhqtu_rs::ObjectNames`), with the
  map's object data over them (its custom units by their names, a
  `TRIGSTR_` from `war3map.wts`), colors left out. **Custom Script**'s value is lines
  of JASS (a box with Tab and **Ctrl+Enter** for OK): one line of the
  text still, the lines `\n` in its string, and a build writes each
  indented as the action is (World Editor's is one line; there's no way
  back to it, so it needn't be);
- **New** (+, **Ctrl+Shift+N**) adds an event, condition or action
  after the selected line or at the end of the selected heading or
  block: a category, then a function, its hint below; it comes with its
  default parameters (`UI\TriggerData.txt`'s `_Defaults`);
- a click on a line selects it, a double click (or **Enter**) opens its
  dialog, as World Editor's does (a click on a parameter is the
  parameter's, at once): the function it calls, picked as for **New**; another
  one comes with its default parameters, keeps the line's place and
  whether it's on, and keeps what's inside only in the blocks it has
  (an if/then/else's Then - Actions don't survive becoming a loop). A
  double click on a variable opens its own: name, type, scope, array and
  size, initial value, rewritten in place. A double click on a heading
  or a block folds it. **Show in Text** in either dialog shows the line
  in the text;
- changing or deleting a variable is safe where it can be and asks where
  it can't. Its uses are the `$name`s that mean it: in its file (a
  local's in the actions only) and, for a global, in every other trigger
  file of the project that has no variable of that name of its own.
  Renamed, they're renamed with it, in every file; a size or an initial
  value changes nothing else. Nothing is found by searching text: a use
  is a `$name` the trigger reader parses (`wtg_rs::text`'s tokens, so a
  string or a comment that says `$name` isn't one), and a name in code
  is a name token, the JASS lexer's in a `scriptcode` parameter, the
  index's (each language's parser) in the project's files. What
  breaks a use is shown first, each place with why, and done only once
  confirmed: deleting a used variable, a narrower scope (a private one
  isn't seen by other files, a local by the events and conditions),
  another type where a parameter takes the old one (or `SetVariable`
  gives it a value of the old one), becoming an array or no longer one,
  and custom script (a **Custom Script** in a trigger file, the
  project's JASS, Zinc, Lua ...) that names it in the map's script (`udg_<name>`,
  a private one's `udg_<trigger>__<name>`, a local's `<name>`) when that
  name changes or goes. After, **Show Places** goes to them one by one.
  A new name or scope that clashes is refused: another file's global of
  that name, or a private or local one that would hide a project's
  global;
- arrows move and fold, and the problems count goes to the first one.

**Show JASS**, **Show Lua**, **Show AngelScript** (the view's buttons,
each its language's icon with a tooltip of the page's own, styled as the
editor's hovers; the editor's title; the Explorer's context menu of a
`.trg`) show what the trigger is built into, each beside it (`<name>.j`,
`.lua`, `.as`; a map's `war3map.wtg.j` ... of the picked trigger),
analyzed in its language. Lua and AngelScript are that JASS made by
`wc3-build` as a build makes it (`triggers::converted`; AngelScript with
the project's `common.j` in `Jass::`), the trigger's own code only (the
`Blizzard.j` functions it calls a build writes once, for the whole map);
what's wrong with it (an `ExecuteFunc` that can't be worked out) is said
at its top. Show JASS shows the JASS the trigger is built into,
beside it and read-only, following the text as it changes, saved or
not (the text is the one truth; the view is only another way to edit it)
(`wtg_rs::jass`). It's this toolchain's JASS, which the build makes the
game's of (`jass-rs`'s README): no `set`, `call` and `local`, no
`takes nothing returns nothing`, globals at the top level. Functions are named as World
Editor's (`Trig_<name>_Conditions`, `Trig_<name>_Actions`; the `<name>`
World Editor's, see above and `wtg_rs`'s README); its `InitTrig_<name>`
is a `main` of the trigger's own, which the build merges with every
other, and the trigger is made where it's declared:

```jass
trigger gg_trg_Gate1 = CreateTrigger()

function main
    TriggerRegisterDeathEvent(gg_trg_Gate1, gg_dest_B000_0261)
    TriggerAddAction(gg_trg_Gate1, function Trig_Gate1_Actions)
endfunction
```

The file's globals are declared (`udg_<name>`, a private one
`udg_<trigger>__<name>`) and its locals at the top of the actions; a
preset as its code (`bj_UNIT_FACING`), a function by its script name
(`_Name_ScriptName`), an object's id in single quotes (`'hfoo'`); the
loops of `ForGroupMultiple`, `ForForceMultiple` and `Enum...Multiple`
inside the actions, *Picked unit* and the like the loop's (a
`ForGroupMultiple`'s loop takes `FirstOfGroup` until it's `null`: the
group's first unit that's still there, so a removed one doesn't end it
early). What's disabled isn't in it. It isn't a file of the project,
but the server analyzes it as JASS without a file: its highlighting
and its diagnostics (lint: an unused local, say), in the Problems panel
while it's open.

While it's edited, the text gets its errors (a field that isn't there,
a call that doesn't read), and the view counts them with what
`UI\TriggerData.txt` says (a function it doesn't have, a parameter too
many).

## txt2

XGM's markup (`.txt2`, the site's articles) is
highlighted by the server with [`txt2-rs`](../txt2-rs/README.md): bold
as bold, accents in their colors, headings, links, code, block tags.
Unclosed blocks (`((cut` or `((кат` without `))`, `>>` without `<<`) are
errors. The site's keywords are Russian; each has an English twin
(`((code`, `((layout` …), read the same.
**Open Preview to the Side** (the button in the editor's title,
`Cmd+K V`; `Cmd+Shift+V` in place) shows the page as the site would,
updated as you type; the preview and the text follow each other's
scrolling, a double click in the preview puts the cursor on that line,
and links open in the browser.

## Frame definitions (FDF)

The game's interface layouts (`UI\FrameDef\*.fdf`: frames, their
textures and strings, the `StringList`s of the UI's text) are parsed
and highlighted by the server with [`fdf-rs`](../fdf-rs/README.md), as
they're typed: one grammar for every statement (a name, its values, an
optional `{ }` block), nothing in it knowing `Frame` from `Width`, so
any statement the game reads parses. Colors follow a statement's shape:
a name with a block as a keyword (`Frame`, `Texture`, `StringList`),
one without as a property (`Width`, `SetPoint`, a string's key),
strings, numbers (`-0.002f`), bare words (`TOPLEFT`, `INHERITS`),
comments. Problems: a statement without its `,`, a `{` not closed, a
`}` without `{`. The game's 84 files have none. The editor's game
interface reads the `StringList`s with the same parser.

**Names.** A block declares a frame, the last string of its header
before a bare word (`Frame "BACKDROP" "Name" INHERITS "Template" {`
declares `Name`); a table at the top of a file (`StringList {`) its
keys; every other string refers to what's declared by its text
(`INHERITS "Template"`, `ControlBackdrop "Name"`, `SetPoint TOPLEFT,
"Parent", ...`, `Text "ACCEPT"`); see
[`fdf-rs`](../fdf-rs/README.md#names). So, across the frame files the
file sees (its project's, and the game's: the files
`UI\FrameDef\FrameDef.toc` lists and the `.fdf` paths their strings
name, read with the project's `game=` like its scripts):

- go to definition (to the game's template inside its archive), find
  references, hover (the declaration's line, where it is, the frame it's
  in), rename (a frame or key of the project's, not the game's);
- the outline a tree, each frame in its parent; workspace symbols;
- in a string, completion of every frame and key (`"` starts it);
- a string that's a file's path a link to it (`IncludeFile
  "UI\FrameDef\UI\EscMenuTemplates.fdf"`);
- a frame a block inherits that's declared nowhere an error
  (`unknown-name`), checked once the game's frame files are seen.

**From code: soft links.** A string literal in any language of code
(JASS, vJASS's Zinc blocks, Zinc, Lua, AngelScript) whose text is a
name the frame files declare (a frame, a key) is a reference to it,
whatever it's passed to: `BlzCreateFrame("EscMenuButtonTemplate", ...)`,
`BlzGetFrameByName("Name", 0)`, a map's own function's argument, a
table's value. No function is named anywhere: the names are a set
built once per project (what its files see), each string looked up in
O(1), again when the code or the frame files change. Such a string goes
to its frame (F12), is among its references, is renamed with it, and
Ctrl+Space in any string of code offers the frames and keys (not on
`"`: every string would offer them). `"` closes itself in JASS. What a
literal means by where it's passed (an extended declaration of a
function saying so) is for later.

**Lists (`.toc`).** A `.toc` lists the frame files the game loads, one
path a line: the game's `UI\FrameDef\FrameDef.toc` (in the model with
the files it names), a map's own (`BlzLoadTOCFile("war3mapImported\\Menu.toc")`,
which may list the game's files too). Its lines are colored, each a
link to its file (the project's over the game's, in its archive), and
warned of: a file that's neither the project's nor the game's
(`missing-file`, an FDF string naming a `.fdf` too), a last line
without a line break after it, which the game doesn't read
(`toc-last-line`). A path in any string of code that names a file the
project sees is a link to it (`BlzLoadTOCFile`'s).

## SLK tables

A `.slk` (the game's data tables: `Units\UnitBalance.slk`, the
`*MetaData.slk`, ...) opens as a table to edit. **Open as Text** (the
editor's title bar, or Reopen Editor With) shows the text, highlighted and
checked by [`slk-rs`](../slk-rs/README.md): records, cell values, formulas,
comments; parse errors and lint as you type. **Open as Table** (the title
bar, the Explorer's context menu) goes back.

The table is the same document: the text stays what's saved, so undo,
save and the dirty mark are the text's. The server reads the sheet from
the text and turns a written cell into the fewest text edits
(`server/src/sheet.rs`, `slk_rs::set_cell`): the cell's `K` changes, a new
cell gets a record in reading order, a cleared one loses its record, and
the records around keep their place (`X` and `Y` carry over from record to
record). Typed input becomes a number, `TRUE` / `FALSE`, an error like
`#VALUE!`, or text; a text cell stays text, and `"quoted"` input is always
text.

In the table:

- the column letters, row 1 (the field names; **Row 1 as header**), the
  row numbers and column A (**Freeze column A**) stay in view;
- **Find rows** keeps the rows with a match and marks it;
- arrows, Page Up / Down, Home / End (with Ctrl / Cmd: the edges) move;
  Enter, F2, a double click or typing edits; Enter / Tab write and move,
  Escape cancels; Delete clears;
- copy and paste a cell, or a tab-separated block from a spreadsheet;
- numbers are right-aligned, `TRUE` / `FALSE` and errors colored, a cell
  with a formula italic, one with a comment marked; hovering shows a cell's
  whole text, formula and comment.

It's drawn on a canvas, only what's in view (`webview/slk.js`), so a table
of 50,000 cells scrolls like a small one.

## World Editor

The map's world (terrain, cliffs, water, doodads, units, regions,
cameras, pathing) seen and edited in a page of VS Code, the way World
Editor and [HiveWE](../HiveWE-main) show it. HiveWE (C++, Qt, Vulkan) is
the reference for *what* to compute (tile variations, cliff meshes,
water colours, the camera); none of its code is taken as is.

### Shape

- **Rust does the work, the page draws.** A process per editor, `wc3
  editor --project <root>` (a mode of the one binary, see "One binary" under MCP),
  holds the map open: it reads every file through the project's lookup
  (`game::Lookup`: game folders, then the roots, last wins), decodes
  textures (BLP) and models (MDX), works out what is drawn (corner
  heights, each tile's ground layers, cliff and doodad instances) and
  applies every edit (brushes, placement, undo). The page
  (`extension/webview/editor/`) is WebGL2 and input: it uploads what it
  is sent and sends back what the user does (a brush stroke at a
  point), never edits the map itself.
- **The editor protocol.** The same framing as `server/src/protocol.rs`
  (`u32` length | `u8` kind | body, little-endian), its own kinds,
  documented in its Rust module, its JavaScript twin in the page. The
  extension passes frames between the process and the page as bytes,
  without reading them: big arrays (heights, RGBA, vertices) go to the
  page as they come, with no JSON on the way.
- **One project, one map, one editor.** An editor is per project
  (`wc3.bni`): opening it again shows the one open. Across VS Code
  windows too: a lock (the process's pid) under the system's temp
  folder, keyed by the project's path; a second window says where it is
  open.
- **The files are the truth.** The editor reads the files the build
  reads (development is hybrid, see Triggers): a file in
  a folder root and the same file inside a `.w3x` root are layers like
  anywhere else. An edit is written to the layer the file comes from
  (a folder root: the file; a map root: inside it). The editor always
  works with one map, and a project's folder may be taken for one: a
  file none of the roots has (only the game has it, or nothing) isn't
  written anywhere by itself; the editor says so and offers where
  (`Missing`, `SaveInto`): the first root, another, or a folder or map
  made a root (added to `wc3.bni`). A project without a root, or whose
  roots have no `war3map.w3e`, is asked a root the same way, and opened
  again; or a new map is made in a folder root (`NewMap`,
  `editor/src/newmap.rs`; in development a map is files, for version
  control, not an archive): World Editor's, as HiveWE's New Map with its
  values checked against Blizzard's maps: of the tileset picked (its
  ground tiles those `UI\WorldEditData.txt` `[TileSets]` lists, else
  `TerrainArt\Terrain.slk`'s of its letter in the table's order, its
  cliffs `CliffTypes.slk`'s on them: Lordaeron Summer's as World Editor's
  `Ldrt Ldro Ldrg Lrok Lgrs Lgrd`, `CLdi CLgr`), flat, of the tile picked
  at layer 2 with World Editor's ground variations, the boundary of 6, 6, 4 and 8 cells marked
  the map's edge, its info's playable area and camera bounds inside it,
  one player and one force, its strings, no doodads or units; `w3i` 25
  for the classic game, 31 for Reforged; the pathing, shadows and minimap
  made as it saves). A change on disk (VS Code, git, the
  language server) is read again. The editor's unsaved state and an
  open text form of the same file (`war3map.doo` as text ...) stay in
  step: what that means exactly is decided at step 7.
- **Code.** The editor's state and protocol: a package of this
  repository, `editor/` (lib `wc3_editor`, over `wc3_server`'s project
  model), run by `cli` as `wc3 editor`. MDX models: a crate of their own,
  `../mdx-rs` (`/Volumes/TrascendSSD/Work/mdx-rs`), a repository like
  every other format's.
- **MCP tools where they make sense.** What the editor works out that an
  assistant can use without the page (a model's summary, a picture of
  the terrain, what stands at a point, a brush applied to the files)
  becomes a tool of `wc3 mcp` too, over the same Rust code; each step
  says which ones it adds.

### In the extension

- A view **WC3 Editors** beside **WC3 Maps**: every project (`wc3.bni`)
  in the workspace, its folder's name, and whether its editor is open; a
  click opens it or shows it; a menu closes it.
- A button over an open `wc3.bni` (beside Build), the Explorer's menu of
  a `wc3.bni`, and the command palette (the active file's project):
  **Open World Editor**.
- The page: a line with the map's name (its size, tileset, author),
  then a line of icon buttons with tooltips of their own (name, key,
  what it does): the edits (undo, redo, save, reload), Test map, the
  windows (Tools, Map, Triggers, Info, Constants, Interface, Imports,
  Objects), the layers, the time of day (dragged while the day goes
  round, it goes on from there), then the controls' window (F1) and
  Donate. Under the view one line: what was said, and where the mouse is
  on the ground (the game's X, Y, Z, the cell). The view follows the
  page's size at once (a `ResizeObserver`). The minimap: at the view's
  top left at first; the left button, pressed and held, moves the
  camera where it is; the right one drags the minimap about the view
  (kept inside it), where it's left kept with the map's view.
- The windows: one open at a time, its button lit, a second click
  closing it; one close, a cross over the top right corner of the one
  open (the controls' window has the same). None open at first. The
  tools (the brushes, placing, regions, cameras, sounds, pathing, what's
  picked) and Map open on the right, 12 px in, over the view; the others
  over all of it, 12 px in. A panel closing itself (Triggers' "show on
  the map") turns its button off too.
- The object editor's kinds (Units ... Upgrades) and its buttons (New,
  Copy, Paste, Delete, Export, Import, Raw data, Ctrl+D) are icons with
  the page's tooltips; Raw data a toggle, lit while it's on.
- The camera, moved (a right drag, WASD, the arrows): the map follows
  the mouse both ways (the vertical was the wrong way round, and W went
  back). Two cameras, the Game camera button (V) between them, kept with
  the map's view. The height either looks at is a function of where it
  looks and how far it is, never of the time: nothing goes on after a
  move, and back over a place it's the same. The game's: the ground's
  there (HiveWE's and Waric's: `interpolated_height`,
  `CM_GetHeightAtPoint`, neither smoothed; a cliff a jump). The
  developer's (the default): the ground seen at its scale, the heights
  convolved with a Gaussian of deviation distance / 8, read from their
  Gaussian pyramid (`HeightPyramid` in `terrain.js`: Burt and Adelson's,
  the binomial kernel [1 4 6 4 1] / 16; level k a deviation of
  sqrt((4^k - 1) / 3) cells; a continuous level between two, as a
  texture's trilinear mip; against a true Gaussian of a step, within 7%
  of its height); never so low that the camera itself would be under
  the ground. Over the Diablo map's length its steepest step is a cell
  against the game camera's ten. A height given (a thing looked at, a
  camera looked through) is kept till the camera's moved.
- A button let go outside the page (outside VS Code even) is let go on
  the next move over the page without it, or when the page loses the
  focus: a drag (the view's, a brush's, a thing's, a box, the minimap's)
  doesn't go on by itself.
- The view of each map (the layers shown, the camera, the time of day,
  the minimap's place) is kept by
  the extension (`globalState`, by the project's folder; in this run
  its own copy too, globalState's update being late for an editor
  opened again at once) between runs.
- One editor per project (its process holds a lock on it). Opened
  again just after it's closed, the editor waits for the last process to
  end; a project still held after that (a window closing or reloading)
  is tried again for 5 seconds before the page says another window has
  it.
- The work in hand gets a step in `extension/e2e/suite.js` (only it).

### Steps

Each step ends working: built, tested (Rust tests on `../maps`, an e2e
step), this list updated.

1. **The shell** (done). `wc3 editor` with the editor protocol: open the
   project, answer what the map is (name from `war3map.w3i`, size,
   tileset) or why it can't be opened; errors as messages, never a
   crash. The extension: the WC3 Editors view, the commands and the
   button, one panel and one process per project (closing the panel ends
   the process; a crashed process is said in the panel with a way to
   reopen), the cross-window lock. The page: an empty canvas and the
   map's name. As built: `editor/` (`lock.rs`: an OS file lock, so a
   crash leaves none; `session.rs`; `protocol.rs`: `Hello`, `Map`,
   `Error`), `extension/world-editor.js`, `extension/webview/editor/`;
   no MCP tool (nothing yet that the files' tools don't give).
2. **Terrain** (done). `war3map.w3e` through the lookup; the tileset's ground
   textures by `TerrainArt\Terrain.slk` (never a hardcoded list), BLPs
   decoded in Rust, each sent once and cached by the page; per tile up
   to four ground layers with their variations (HiveWE's
   `get_tile_variation` and blending order), corner heights with the
   layer height; the camera (HiveWE's `camera.ixx`: pan, zoom, rotate,
   the game's angle); a grid. Water: the flat surface at its height,
   colours from `TerrainArt\Water.slk`. Boundary and blight flags shown.
   As built: `editor/src/tileset.rs` (the tables), `terrain.rs` (heights,
   each tile's four layers as `u32` texture | cell << 16, corner and tile
   flags: a cliff tile, a ramp's foot), `textures.rs` (every ground
   texture cut into its cells, one array of layers of the biggest cell's
   size; the water's frames), messages `Terrain`, `Ground`, `Water`; the
   page's `camera.js` and `terrain.js` (WebGL2: heights and layers in
   textures read with `texelFetch`, a quad per tile drawn instanced). A
   cliff tile is still drawn as a slope of ground until step 3 puts its
   model there and leaves its ground out (`tile::CLIFF`,
   `RAMP_ENTRANCE` say where). MCP: `w3e_image`, the terrain from above
   (`editor/src/picture.rs`), in `wc3-mcp`.
3. **Cliffs** (done). `../mdx-rs` reads geosets and textures (enough for a
   static mesh); `TerrainArt\CliffTypes.slk`; each cliff tile's model
   picked by its corners' layers (`Doodads\Terrain\Cliffs\Cliffs<ABCD><n>.mdx`,
   as HiveWE's `terrain.ixx`), ramps, the cliff texture per tile.
   As built: `mdx-rs` reads every chunk (geosets, materials' layers,
   textures, sequences; the rest as bytes) and writes each model back
   byte for byte (all 3320 of 1.26a); `editor/src/cliffs.rs` places
   ramps and cliffs as HiveWE's `update_cliff_meshes` does (column by
   column, a ramp marking its tiles `tile::ROMP` first), each model in
   its cliff type's folder (`cliffModelDir`, `rampModelDir`: `Cliffs`,
   `CityCliffs` ...), a variation the game has (its files say which, no
   table); the `Cliffs` message: the cliff types' textures, each
   model's first geoset and where it stands; the page draws them
   instanced (a quarter turn round, each vertex on the ground under it,
   HiveWE's `cliff.vert`) and no ground under them. MCP: `mdx_info`.
4. **Doodads and units** (done). `war3map.doo` and `war3mapUnits.doo`; their
   models from the game's tables with the map's object data
   (`.w3d`/`.w3b`/`.w3u`, the obj pipeline the server already has);
   drawn instanced, at their first `Stand` frame; picking and selection
   (Rust answers what is under a point).
   As built: `editor/src/types.rs` (a type's fields: the game's
   tables and `Units\ItemFunc.txt`, the map's object data over them,
   each change under its field's key by the metadata), `placed.rs`
   (each thing's model as HiveWE finds it, `placed::model_of`: a
   doodad's variation after its name, a destructable's in place of the
   extension, its `texFile` for its replaceable texture; a unit's or
   item's `file`; geosets hidden at the start of `Stand` left out, as
   `mdx-rs`'s `GEOA` says; textures at 256 or less; team colour the
   average of `TeamColor<nn>.blp`; units on the ground, doodads at their
   height; `Objects::pick`, a ray against each thing's box), messages
   `Objects` and `Pick`/`Picked`; the page's `objects.js` (instanced,
   the game's filter modes, the picked one lighter, said under the
   view). Models are drawn as the file has their vertices: no bones,
   so no animation and no pose (step 8); start locations (`sloc`) have
   no model in the tables: World Editor's own (`UI\WorldEditData.txt`
   `[WorldEditArt] StartLocation`, `placed::world_edit_art`; done after
   the pathing), in its player's colour, picked as
   `WESTRING_STARTLOCATION` says; HiveWE leaves them out. MCP:
   `doo_list` names each thing and its model with the game's files
   (`wc3_server::names::with_objects`).
5. **Overlays** (done). Pathing (`war3map.wpm`), regions (`war3map.w3r`),
   cameras (`war3map.w3c`), the map's bounds (`war3map.w3i`), a
   minimap.
   As built: `editor/src/overlays.rs`: the pathing (`war3map.wpm`, a
   byte a cell) and the regions (`war3map.w3r`, a picture of four
   pixels a cell, filled and outlined) laid on the ground and the
   cliffs by their shaders; the bounds (`war3map.w3i`: the camera's,
   the playable area) and the cameras (`war3map.w3c`: from where each
   is to where it looks) as lines on the ground; the minimap
   (`picture::paint`, units in their owners' colours); `ground_hit`,
   where a ray meets the ground: a click there says the point and its
   regions, a thing picked says its regions too. The page's
   `overlays.js` and buttons (and keys P, R, C, B, M), the minimap a
   click moves the camera on. MCP: `w3e_image`'s `show` (regions,
   units, bounds: `picture::mark`).
6. **Editing.** In three parts:
   - **6a, terrain brushes** (done): raise, lower, plateau, smooth,
     ground texture, cliff level up and down, water and dry, each laid
     in Rust (`editor/src/edit.rs`) where the mouse's ray meets the
     ground, a step at a time while the button is held (the next once
     the last is answered); undo and redo, a stroke each; save
     (`Session::save`): `war3map.w3e` into the layer it came from (a
     root folder's file, inside a root map through `MapFs`), one none of
     the roots has where the editor is told (`Missing`, `SaveInto`). The `Brush`, `StrokeEnd`, `Undo`,
     `Redo`, `Save` messages; `Palette` (the tileset's ground textures,
     `[TileSets]` after its name and blight, with pictures; the
     terrain's cliff types), `State` (unsaved, undo, redo, what a save
     said); after an edit the terrain's messages again (`Cliffs`
     without textures keeps the page's). The page's tool panel, the
     brush's ring, Ctrl+Z, Ctrl+Shift+Z, Ctrl+S, the tab's `●`; closing
     it with changes not saved says they're lost. What the terrain
     changes doesn't follow yet: the bounds' lines,
     the minimap, and the files World Editor makes with the terrain
     (`war3map.wpm`, `war3map.shd`): step 7. The whole terrain is
     worked out again after each step (fast enough for 193 by 129;
     the changed rectangle alone, when a bigger map needs it). MCP:
     `w3e_brush`. Ramps (the Ramp tool, as HiveWE's
     `CliffOperator::update_ramp`): from each corner under the brush
     toward its middle, down a layer: three corners across, up or the
     nine both ways, where the two after it are a layer lower and
     nothing beside it higher (the brush on the low side of an edge,
     between two rows: World Editor's ramp, `CliffTrans<ABCD>0`); a
     cliff brush takes a corner's ramp off when it changes its layer.
     The cliff brush pulls the corners around it to within two layers,
     and theirs in turn (HiveWE's `check_nearby`, `edit::pull_nearby`:
     a step of three layers has no model), those pulled no ramp's,
     its cliff type on them and its corners' neighbours. Shallow and
     deep water (HiveWE's `shallow_water`, `deep_water`): the cliff a
     layer or two down, its water's surface a layer (shallow) or two
     (deep) over the ground's layer; on the other water the cliff a
     layer the other way, the surface kept (which water it is told by
     the cliff's layer, the ground's height under it left out); a cliff
     brush raising a corner over its water dries it. Blight (HiveWE's
     blight texture): set where no cliff is near (a corner of the 3 by 3
     around it a cliff's, `edit::cliff_corner`); a texture laid takes it
     off, and a cliff brush off its cliffs' corners. Boundary + and
     Boundary − (HiveWE's `add_boundary`, `remove_boundary`): a cell
     brush, the cells whose middle is under it (their bottom left
     corner's flag); drawn darker, nothing passes it in the pathing
     made on save. Variations (a Variation choice for the texture
     and the cliff and water tools): Random as World Editor gives them
     (its maps read: every corner's cliff variation 0, 1 or 2 alike;
     the ground's 0, 4, 8, 12, 16 and 17 alike, each whole one's three
     after it ever less, `edit::ground_variation`: HiveWE's table has
     0 twice where 17 is), a texture's only where it is new and a
     cliff's where the layer changes, so a stroke's steps don't change
     them again; or a number: the ground's 0-17, the cliff's 0-7 on
     the corners under the brush and around (a cliff's piece has its
     cell's bottom left corner's; the game's highest below it when a
     shape has fewer). Noise (World Editor's Apply Height Noise, after
     the object data's export): each corner up or down at random, as
     far as the strength's step at most (the falloff's). Ripple, our
     own (World Editor's isn't known, HiveWE has none; the user's
     memory of it: ground made rough while dragged): rings of waves
     around the middle, a wave every half of the radius, the step high
     in the middle and less to the edge; MCP `w3e_brush` `ripple`. The brush's
     shape (World Editor's Circle and Square): a square `size` across
     (`Brush::distance`: the larger of the two), for every tool, the
     ring drawn square (its half size negative). The tests' `brush`
     message takes `cells` (from above) for exact places, `corner` asks
     a corner of the terrain (its height, water, wet, blight, boundary);
     the `cliffs` report counts the pieces by variation.
   - **6b, things placed** (done): the object palette (every type of
     doodad, destructable, unit and item, the game's and the map's
     object data's, named as World Editor names them, with its group:
     a unit's race, a doodad's category, an item's class; those it
     hides left out), a search, the owner of a unit; Place lays the
     type where a click meets the ground (facing 270°, a doodad's
     variation by chance, a number no other has); a doodad or
     destructable as World Editor's doodad palette places it (as
     HiveWE, and the game's tables, have it): its type's `fixedRot`
     when that's 0 or more, a quarter turn at a time when its pathing
     texture isn't square or one colour, sized its `defScale`; the
     palette's buttons Random Rotation and Random Scale (symmetric, Z
     only, XY only: one at most; World Editor's `DP_RandomRotation`,
     `DP_RandomScale...`) face it anywhere by chance and size it by
     chance between `minScale` and `maxScale` where `canPlaceRandScale`
     isn't 0 (`session::Random`, a byte of `Place`); the thing picked is
     dragged to move it, Q and E turn it, Delete takes it away; each
     an undo (a drag one), with the terrain's in one list
     (`edit::Snapshot`: the terrain, the doodads, the units); Save
     writes each file changed (`war3map.w3e`, `war3map.doo`,
     `war3mapUnits.doo`) into its layer. The session keeps the files
     (`placed::Files`) and the models read: an edit places everything
     again (some 30 ms for 13 000 things) and sends where each model
     stands (`Instances`) and only the models the page hasn't
     (`Objects` from `first_model`); so units stand on the ground as a
     brush leaves it. Messages `Place`, `Move`, `Rotate`, `Delete`,
     `Instances`, `ObjectPalette`; `Picked` says the thing's file and
     index. MCP: the `doo_*` tools already place, change and delete in
     the files. Copy and paste (after the variations): Ctrl+C copies
     the thing picked (`Copy`: the editor keeps it as it is then, so
     Ctrl+X, a copy and a delete, doesn't lose it), Ctrl+V lays it
     anew where the mouse meets the ground (`Paste`: on the ground
     there; all else as it was, a unit's owner, items, abilities and
     drops, a doodad's variation and scale; a number no other has; an
     undo), picked (`Pasted` says its file and index). A start
     location isn't copied: a player has one. Several picked together
     (after copy and paste): a click with Shift adds one (or lets it
     go), a drag of nothing picked or with Shift draws a box, and what
     stands in it is picked (the page puts each instance's place
     through the camera, `objects.inside`; drawn as the one picked is:
     the instances' last float, the page's); the first the one whose
     fields show. A drag moves them all as far as the mouse goes from
     where it went down (`GroupMove`: a doodad on the ground where it
     comes), Q and E turn each where it stands (`GroupRotate`),
     Delete takes them away (`GroupDelete`), Ctrl+C copies them and
     Ctrl+V lays them anew, their middle under the mouse, each as far
     from it as it was; each an undo, of both files when they're in
     both (`Snapshot::Many`).
   - **6c, regions and pathing** (done): the Regions tool (a click
     picks the region drawn last over the point; a drag on the ground
     draws one, `Region 000` ... in a colour of its own; inside the one
     picked moves it; with Shift moves its nearest corner; edges on
     World Editor's grid of 32 units; its name changed as it's typed;
     Delete), `war3map.w3r`; the pathing brushes (Pathing +, Pathing −:
     no walking, no flying, no building set or cleared on the cells,
     four a terrain cell), `war3map.wpm`; both with undo
     (`Snapshot::Regions`, `Snapshot::Pathing`) and saved into their
     layers; a tool of a layer shows the layer. Messages `Region`,
     `RegionRename`, `RegionDelete`; `Brush` with its pathing flags;
     `Picked` with the region. The object palette's icons too, lazily:
     the page asks for the rows it shows (`Icons`, 64 at most), the
     editor reads each `Art` (a unit's, an item's; the map's object
     data over the game's: `Units\*UnitFunc.txt`) at 32 pixels or less,
     once (some 20 ms for 64); doodads and destructables have none.
     Names shown without the game's colours (`names::plain`).
   - **6d, cameras** (done after 8d): the Cameras tool (it shows their
     layer): the list of the map's cameras; a click picks the one whose
     target or eye is nearest on the screen (drawn white over the rest),
     a drag from it moves its target over the ground (its height over
     the ground kept); New from view makes one looking as the view does
     (`Camera 001` ..., the next number: its target the point the view
     looks at, its distance, rotation 90° − the view's horizontal angle,
     angle of attack its vertical one, field of view the view's: 70,
     World Editor's, the game's field of view, which the view turns into
     its picture's height as the game does, 2 atan(tan(fov / 2) / 1.66),
     45.8° for 70 (Waric's reading of the game; the view's was HiveWE's
     50° high); roll the view's, positive turning the picture clockwise,
     as Waric turns it), Set
     to view sets the one picked so (its field of view and roll the
     view's too; its height over the ground kept: it looks exactly as
     the view does, from the same eye along the same line, its target
     where that line is its height over the ground, nearest the view's,
     `overlays::at_height`); a camera's height is over the terrain,
     the water left out (`placed::terrain_at`, as Waric reads the game;
     Waric's target is a further 128 lower, unexplained and unchecked
     against the game, not taken; HiveWE draws no cameras), Look through it (a double
     click in the list) puts the view where it looks from, at its field
     of view and roll (the picture turned clockwise by it; Home: 70 and
     no roll again; the view's rays and billboards turned with it); its height (z offset), rotation, angle
     of attack, distance, roll and field of view set in the panel as they're typed (`CameraSet`:
     any of `w3c_rs::Camera`'s fields by name; a distance over 0, a
     field of view 1 to 179); its name changed as it's
     typed; Delete. Undo (`Snapshot::Cameras`), saved into its layer; a
     map without `war3map.w3c` gets one in its `war3map.w3i`'s layout (a
     2.0 map's version 3). Its text form in step as the regions' is.
     Messages `Camera`, `CameraView`, `CameraRename`, `CameraDelete`,
     `CameraSet`;
     `Overlays` says each camera's rotation, angle of attack, distance,
     field of view, height and roll. MCP: the `w3c_*` tools already change the file.
   - **6e, a thing's properties** (done after 6d): the Select tool's
     panel shows the fields of the thing picked that it has
     (`Session::thing`, asked by `ThingAsk` when it's picked and after
     every edit, so an undo or its text form typed shows too): where
     (`x`, `y`, a doodad's `z`, the game's units), facing (degrees),
     scale x, y, z; a doodad's variation (below its type's `numVar`) and
     state (its flags: normal, visible and walkable, invisible and
     walkable), a destructable's life (percent); a unit's, building's or
     start location's owner (Player 1 to 24, the four neutrals); a
     unit's hit points (percent, -1 its type's, as `wc3-build` writes
     them into the script) and mana (-1 its type's), acquisition range
     (-1 normal, -2 camp), colour (-1 its owner's); a hero's (an id of a
     capital letter first, as the game tells them) level, strength,
     agility, intelligence (0 its type's); a gold mine's (its
     `abilList`, `Units\UnitAbilities.slk`, has `Agld`) gold. Each set
     as it's typed (`ThingSet`), in its range or said and put back; an
     undo each. Messages `ThingAsk`, `ThingSet`, `Thing`. MCP: the
     `doo_*` tools already change them. Its lists (done after 6h,
     `thinglists.js`): a hero's inventory (six slots, an item id each),
     a unit's or hero's abilities changed (id, level, autocast), a unit's
     or destructable's item drops (sets of items and their chances, a
     set's 100% at most) and the map's random item table it drops from
     instead (`item_table`, -1 none); each named by the object editor's
     lists, as text to the editor (`Thing`'s texts: `ratc,,ckng,,,`,
     `AHhb:2:0`, `ratc:50,ckng:50;sreg:100`; `ThingSetText`), read and
     checked there, an undo each. A random unit or building (`uDNR`,
     `bDNR`) or item (`iDNR`): how it's random (`random`: `any:<level>`,
     an item's `any:<level>:<class>`, level -1 any, class 0 to 7;
     `group:<group>:<column>` of the map's random groups, `war3map.w3i`'s,
     sent as `random_groups`; `table:hfoo:50,hkni:50`, 100% at most);
     a thing without a model (a random one) stays picked: the editor
     says when it's gone. The map's item table checked against
     `war3map.w3i`'s.
   - **6f, sounds** (done after 6e): `war3map.w3s` a piece of the
     session as the cameras are (read with the rest, taken in when
     changed on disk, saved, its text form in step; `Snapshot::Sounds`).
     The Sounds tool: the list of the map's sounds; New of a file (a path
     in the game's files or the map's; one neither has is made and
     said), as World Editor makes one (`w3s_rs::Sound::new`: 3D,
     stopping out of range, the rest its label's defaults), its variable
     `gg_snd_` and the file's name (`_2` ... when taken); the one picked's
     variable (`gg_snd_` and a name, no other sound's), file, EAX label,
     flags (looping, 3D, stopping out of range, music), channel, volume
     (0 to 127), pitch (over 0), fades, distances, cone, each set as it's
     typed (`SoundSet`, as text: empty is "use default"), in its range
     or said; Play (its file's bytes, `SoundPlay`: a `.wav` the game has
     as `.flac` or `.mp3` too, decoded and played by the page's
     `AudioContext`); Delete. An undo each. Messages `SoundNew`,
     `SoundSet`, `SoundDelete`, `SoundPlay`, `Sounds`, `SoundData`.
     Browse… (done after 6j): the game's and the map's sound files
     (`Session::sound_files`: every name the layers know, `Game::names`,
     `storm_rs::archive::Layers::names`: an archive's listfile, a folder
     walked, a Reforged storage's root without its mods' prefixes; and
     the files to be imported), searched, a click taking one as the new
     sound's file and playing it; 6198 in 1.26a. MCP: the `w3s_*` tools
     already change the file.
   - **6j, the map's info** (done after 6i): the page's Info… panel
     (`mapinfo.js`, as World Editor's Scenario menu has it): the
     description (name, author, suggested players, description), loading
     screen and prologue, options (`w3i_rs::FLAGS` as checkboxes), The
     Frozen Throne's environment (fog: style, start, end, density, colour
     as `r,g,b,a`, stored blue first; weather by name; lighting by
     tileset; sound environment; water tint), each player (name,
     controller, race, a fixed start) and force (name, flags, players);
     each set as it's typed (`InfoSet`: `Session::info_set` reads and
     checks it), an undo each (`Snapshot::Info`, `edit::Target`'s `info`
     now); a text that's a string of the map's (the Diablo III beta map's
     name: `TRIGSTR_`) sets it in `war3map.wts`; the map's name and author
     follow on the bar and the tab. Messages `InfoAsk`, `InfoSet`,
     `Info`. Players added (`player.add`: a slot of its own, 12, 24
     since 1.32; World Editor's defaults, its start at its start
     location's) and taken out (`player.<i>.remove`: out of the forces
     too), forces too (`force.add`, `force.<i>.remove`). `war3map.w3i` a
     piece of the session now: its text form (`server/src/mapinfo.rs`) in
     step, taken in when changed on disk. The random groups (each its
     name, its columns: a unit, a building or an item; its rows: a chance
     and an id a column, 100% at most; `unit_table.<i>.columns`,
     `.rows`: `60:hfoo,ratc;40:hkni,`, an empty id none; a column taken
     out cuts its rows) and The Frozen Throne's item tables (each its
     name and sets, as a thing's drops: `item_table.<i>.sets`), added
     (the next number) and taken out. The tech tree: what's unavailable
     and to whom (`techs`: `hfoo:3`, the players a bit each by their
     numbers, the map's players' checkboxes), and the upgrades: a level
     each unavailable, available or researched, to whom (`upgrades`:
     `Rhme:0:2:1`, the level from 0, shown from 1); each named by the
     object editor's lists (units, items, abilities, upgrades: asked for
     when the panel opens). The flags that use them (custom tech tree,
     upgrades) stay the options' checkboxes. MCP: `w3i_text`,
     `w3i_write`.
     Camera bounds (after the water brushes): a section of the Info…
     panel, World Editor's Modify Camera Bounds: each side typed
     (`camera.left` ... in the game's units; its corners kept a
     rectangle within the map, `camera.extent`), or From the playable
     area (`camera.reset`: `resize::camera_bounds`, four cells in on the
     sides, two at the bottom and top); the bounds' lines follow (the
     overlays sent again, after an undo too).
   - **Gameplay constants** (done after the things picked together):
     World Editor's Advanced > Gameplay Constants, the page's
     Constants… panel (`constants.js`). `editor/src/constants.rs`: the
     fields of `Units\MiscMetaData.slk` (an id, its key and section,
     its type, its limits, its name a `WESTRING_`), each the game's
     value (`Units\MiscData.txt`, `Units\MiscGame.txt`,
     `Units\ItemFunc.txt`'s `[TWN1]` ..., each over the one before)
     unless the map's `war3mapMisc.txt` changes it. The file a piece
     of the session (`placed::Files::misc`, its text whole;
     `Snapshot::Misc`; read again when changed on disk; its own text
     form, as `war3map.wts` is). Use Custom Gameplay Constants: the
     map's own file (`[Misc]`, empty) or none (the game's again: the
     file taken out on save). Each constant by its name, sorted,
     searched; set as it's typed (`ConstantSet`: checked by its type,
     `bool`, `int`, `real`, `unreal`, the lists, and its limits; said
     and kept when it isn't), on its line of the file, the rest as it
     was (`constants::set`; World Editor's `\r\n`), its line taken out
     when it's the game's again (`1` and `1.0` alike); the ones the map
     changes marked, ↺ the game's. An undo each. Messages
     `ConstantsAsk`, `ConstantSet`, `Constants`. The game interface
     (after the constants): World Editor's Advanced > Game Interface,
     the Interface… panel, the same code (`constants::Book`: which,
     its file, its metadata): `war3mapSkin.txt` over
     `UI\SkinMetaData.slk`'s 854 fields, the game's values its
     sections' own: `[FrameDef]` the frames' strings (the
     `StringList`s of the frame files `UI\FrameDef\FrameDef.toc`
     names, `GlobalStrings.fdf`, `InfoPanelStrings.fdf` ...;
     `constants::string_list`), `[CustomSkin]` the race skins
     (`UI\war3skins.txt`'s `[Default]`, `[Human]` over it), `[Errors]`
     (`Units\CommandStrings.txt`), `[Categories]`
     (`Units\UnitGlobalStrings.txt`). A value that's a string of the
     map's (`TRIGSTR_1409`, as World Editor writes them) shows its
     text, and what's typed sets that string in `war3map.wts`; its
     panel follows the strings (an undo, a change on disk). Keys
     the metadata hasn't (`LOADING_LOADING`) stay in the file as they
     are. Named as World Editor names them: a text by its kind and the
     game's text (`Text - General - 'Agility'`, `Text - Message - ...`:
     `WESTRING_SKINVAL_FRAMEDEF_DEFAULT`, `..._ERROR_DEFAULT`); an
     icon's picture beside it (`Icons` of kind 255, as the object
     editor's); a field a row.
   - **The triggers** (done after the sounds' Browse…): the trigger
     editor is one code, `webview/triggers.js` (with `triggers.css`): a
     map's triggers and a `.trg` alike, the tree of a map's beside its
     trigger by a flag (the root's class `wtg`), mounted on a root
     (`TriggerEditor.mount(root, host)`: its markup `trigger-markup.js`,
     everything it looks up in that root, its CSS `@scope (.trg-root)`;
     `host` how it talks to the extension; what the extension posts to
     the `receive` it gives back). Its own tab mounts it on its page; the
     World Editor's Triggers panel mounts the same code (the first time
     it's opened), the extension serving it with the same logic
     (`registerTrigger`'s `host`) through a stand-in of its tab
     (`openTriggers`, then `trg` messages both ways); the page's own
     styles `@scope (:root) to (.trg-root)`, so the class names they
     share don't meet.
     There, a parameter of a unit, item, destructable, region or camera
     is picked on the map (its dialog's On the map: Pick…, where the host
     can: `host.pickOnMap`): the panel hidden, the layer shown, a click
     asks the editor the name the map's script gives what it meets
     (`MapName`: `gg_unit_hfoo_0012` by its type and number,
     `gg_rct_`/`gg_cam_` and the name as an identifier, World Editor's
     `_u` after a last `_`; the region drawn last over the point; another
     kind said, still picking; Esc none), written as a variable. And
     back: Show on the map (`host.showOnMap`, `MapFind`, `MapFound`) puts
     the view over what a name is and picks it with its tool. The
     What uses what's picked (a thing with Select: `Thing`'s
     `script_name`; a region, a camera: `gg_rct_`/`gg_cam_` and the name as
     World Editor makes an identifier of it): Used by triggers, below the
     tools (`usedBy`; the trigger editor's `usesOf`): each line of
     `war3map.wtg`'s text naming it (`$gg_...`) by its trigger, as World
     Editor's phrase (`Unit - Order gg_unit_n00I_0096 to Attack-Move To
     (Center of gg_rct_Rect_093)`: the trigger's view, `QUERY.
     TRIGGER_VIEW`, its line by `at`), and each line of the custom script
     (`war3map.wct`) naming it, by the trigger whose code it's in
     (`wct.code`) or the map script's header; a click opens that trigger
     in the Triggers panel (one of custom text with its code beside). The
     trigger editor's keys are its own in the panel (the World Editor's
     Delete, Ctrl+Z aren't); Save saves its documents (`war3map.wtg`,
     `war3map.wct`) too.
   - **6i, the import manager** (done after 6h): `war3map.imp` a piece
     of the session (read, taken in when changed on disk, its text form
     in step), with the files to write into the map on save or take out
     of it (`placed::Files::import_files`), undone with the list
     (`Snapshot::Imports`). The page's Imports… panel (`imports.js`): the
     imported files, each its path in the map (`imp_rs::Import::
     path_in_map`), whether the map has it (! when not), whether it's to
     be written on save (•); typed: the file moved there on save (the flags
     a custom path's unless it's `war3mapImported\` and a name); Add…
     (VS Code's dialog, files from disk at `war3mapImported\` and their
     names), Delete; the one picked looked at (`ImportPreview`: a
     texture's picture, 256 pixels at most; a sound played, through
     `SoundPlay`, which reads a file to be written too; what else it is,
     its size). Save writes the files, takes out the ones gone, then the
     list; into a root folder with its folders made (`Sound\Custom\`:
     `write_file` now makes them). Messages `ImportList`, `ImportAdd`,
     `ImportSet`, `ImportDelete`, `ImportPreview`, `Imports`. MCP:
     `imp_*` already change the list.
   - **6g, the object editor** (done after 6f; a first part): the
     map's object data (`war3map.w3u`, `.w3t`, `.w3b`, `.w3d`, `.w3a`,
     `.w3h`, `.w3q`) pieces of the session (read with the rest, taken in
     when changed on disk, saved, their text forms in step;
     `Snapshot::Objects`, a kind's file whole). `editor/src/objdata.rs`:
     the game's values of its standard objects from its tables
     (`Units\UnitData.slk`, `UnitBalance.slk` ...) and its profile files
     (`Units\*UnitFunc.txt`, `*Strings.txt` ...), kept apart (a field the
     metadata reads from `Profile` the profile's first: `UnitUI.slk`'s
     `name` is `footman`); a field by its metadata's key (`HP`; `DataA1`
     at level 1; a list's item by its level or `index`). The page's
     Objects… panel (`objecteditor.js`): World Editor's tabs (units,
     items, destructables, doodads, abilities, buffs, upgrades); a kind's
     objects (the game's in its table's order, changed ones marked, then
     the map's own), searched; the one picked's fields (`Metadata::
     applies`: an ability's by its code, items' and units' by their
     columns), by category, a row a level (as many as its levels field
     says, a doodad's variations), each its value (the map's change, else
     the game's) set as it's typed in World Editor's limits (`minVal`,
     `maxVal`; a bool 0 or 1), ↺ or empty the game's again (a standard
     object's last change out: no entry); New (a custom object based on
     the one picked, World Editor's next id: a unit's base's first
     letter, `I`, `B`, `D`, `A`, `R` and `000` counting up in `0-9A-Z`;
     its base's changes copied, as World Editor copies them), Delete (a
     custom one; a standard one's changes). An undo each. A new file
     takes the map's other files' version, else 2. Messages
     `ObjectList`, `ObjectAsk`, `ObjectSet`, `ObjectNew`,
     `ObjectDelete`, `ObjectFields`. A unit's fields a unit's, a hero's
     or a building's (`useUnit`, `useHero`, `useBuilding`: a hero's id a
     capital first, as the game tells them; a building by its `isbldg`):
     a footman 196, the paladin 219 with a hero's. A change to a kind
     that's placed takes effect at once: the types (`Types::apply`: the
     game's tables read once, the map's object data as the editor has it
     over them) and everything placed again (a unit's model, scale), the
     palette's names (the map's own objects) sent again; so too after an
     undo, the text typed, a change on disk. A field that names a string
     of the map's (`TRIGSTR_298`) shows its text, and what's typed into
     it sets that string in `war3map.wts` (`wts_rs::set_string`), the
     field still naming it, as World Editor does: `war3map.wts` a piece
     of the session too (`Snapshot::Strings`, the file's text whole, its
     byte order mark kept; saved; taken in when changed on disk; open in
     VS Code, on disk or inside the map, in step as a text form is: the
     file its own). Fields by their types (6h, after 6g): the values
     World Editor offers a type (`UI\UnitEditorData.txt`: a section per
     metadata type, `01=pierce,WESTRING_...`, their names World Editor's;
     `ObjectEnums`, once a page) as a choice, or a list's (`targetList`,
     `pathingList...`, `unitClass`) as checkboxes, a `bool` a checkbox;
     an id list's (`abilityList`, `unitList`, `techList` ..., `abilCode`)
     objects named under it (`Adef,Aihn`: Defend, Unit Inventory
     (Human)); an icon's picture beside it (`Icons` of kind 255, a
     path). The list in World Editor's tree: a unit under melee (first)
     or campaign (`campaign`), its race (the `unitRace` names), units,
     buildings (`isbldg`), heroes or special (`special`); an item under
     its class; an ability under units, heroes (`hero`) or items (`item`)
     and its race; a buff or upgrade under its race; a doodad or
     destructable its category; the map's own under Custom. An id
     field's … picks from the objects of its kinds (`abilityList`
     abilities, `techList` units, upgrades, items ...: their lists asked
     for once), searched: a click adds an id to a list or takes it out,
     or sets one id. Copy and Paste: a new object, a copy of the one
     copied (one of the game's: its base and the map's changes to it; one
     of the map's: its base and its changes), each string of the map's
     it names copied to a new one (the next number, the same text: the
     copy's own, renamed apart), undone as one (`Snapshot::Many`). MCP:
     the `obj_*` tools already change them. Raw data (after the game
     interface): World Editor's View > Display Values as Raw Data, Raw
     beside the buttons or Ctrl+D in the panel: each field by its id
     (`uhpm`; a level's `Hbz1 (2)`), every value as text as it's
     stored (no choices, checkboxes or names: `Adef,Aihn`), the list
     by id (`hfoo (Footman)`); off: as before. Export… and Import… (after
     Test Map's setup): World Editor's File > Export and Import of a
     kind's object data, through VS Code's dialogs (`ObjectExport`,
     `ObjectImport`: a path on disk): its file written (`.w3u` ...), a
     string of the map's as its text (another map's strings aren't
     these); a file read in place of the kind's (another map's
     units, say), an undo.

7. **In step with the rest** (done). Decided with the user: a text form
   open in VS Code and the editor are one (the text is the truth, as
   with `.trg`), and the pathing is made again on every save, as World
   Editor does.
   - **Text forms**: the editor says where its pieces with a text form
     are (`Follow`: `war3map.w3e`, `war3map.doo`, `war3mapUnits.doo`,
     `war3map.w3r`, `war3map.w3c`);
     the extension sends what's typed in their documents (`Text`,
     `TextClosed`; debounced), the editor takes it in with the server's
     converters (an undo; an error in the text said, nothing taken), and
     gives its changes to the open document (`TextOut`: then the
     document has them unsaved, not the editor); its Save has VS Code
     save those documents (`SaveDocs`) and writes the rest itself. What
     comes back as the editor gave it is an echo, left. The terrain's
     text form is its header alone (tilesets, the lists, position,
     version; no points), in step too (done after the ribbons): typed,
     put onto the terrain as the editor has it (`w3e_rs::text::Header::
     apply`: another size, or a tile a point uses taken out, refused and
     said), undone as one, the tileset's tables read again when it
     changes; the editor's changes (the tile setter, an undo) given to
     the document. Its points aren't in it, so the editor keeps saving
     them while it's open; the document saved after puts the same
     header back on them.
   - **The disk**: the process watches the project's roots (`notify`:
     a folder and what's in it, a map's file), gathers a save's changes
     (200 ms), reads its pieces again through the layers and takes in
     each that changed and has no changes of the editor's (the terrain,
     what's placed, the regions, the pathing; the page gets what changed
     of it); one with changes of the editor's is kept, and said, and
     Reload (`Reload`) drops the editor's changes and reads the map
     again. Its own saves aren't changes on disk (each piece's bytes
     hashed). A frame of the page's that comes while a change is
     gathered waits its turn (it was dropped at first).
   - **What follows the terrain**: the bounds' lines and the minimap
     after a stroke (`StrokeEnd`) and an undo; what's placed after every
     step (6b).
   - **The pathing** (`editor/src/pathing.rs`): made on every save that
     changes the terrain, what's placed or the pathing, from the
     terrain and the doodads' and destructables' pathing textures, as
     HiveWE makes it; what a pathing brush painted kept over it
     (`pathing::Manual`, against what the files made when they were in
     step); 0x80 where nothing walks on land (`wpm-rs` calls it
     "boundary": every map has it so). On the Diablo III beta map 97 to
     100% of each flag's cells as its own file has them at first; then
     (after the terrain's text form), measured against the map's file
     cell by cell: only solid doodads (flags 2) lay their pathing
     texture, no destructable does (blockers, barrels, trees' walls,
     bridges: the game lays theirs when they stand; the "rims" were
     these, the cliffs themselves were right), green is no flying;
     water is deep water (over 0.4 layers) at the nearest point or
     water over every corner of the cell, shallower at the nearest point
     a shore (dry, no building); the edge has no water. Now 99.45 to 100%
     (walking 99.86, building 99.46, water 99.45); LastGuards and
     CruiserCommand no worse, what's left there and here painted by
     hand, kept as a brush's paint is. Measured by `pathing::tests::
     as_the_map_has_it` (`WC3_PROJECT`, `WPM_DIFF` for pictures); all
     five maps of `../maps` open and measure (their `wc3.bni` fixed).
     The destructables' pathing, a layer of its own (done after the
     start locations; HiveWE's "dynamic" pathing): what they lay when
     they stand (`pathing::destructables`: each solid one's `pathTex`,
     a dead one's `pathTexDeath`, a walkable one's cells without red its
     deck, `DECK` 1) in `Overlays`; the page's Destructables (O) puts it
     over the pathing shown, a bridge's deck walked on over the water
     under it. On the Diablo III beta map 12572 cells, 2320 of them
     bridges' decks.
   - **The minimap's picture and icons** (`war3mapMap.blp`,
     `war3map.mmp`; after the Noise brush) are made again on save when
     the terrain, the doodads, the units or the map's info changed, as
     World Editor makes them (`editor/src/minimap.rs`), over the
     playable area (the map less its `camera_complements`), fitted in
     256 by 256 as World Editor fits it, worked out from Blizzard's
     maps' files (`minimap::fit`: its larger side 256 pixels, the other
     its size rounded up, centred, each side's own scale). The icons:
     a gold mine (its type's abilities have `Agld`), a Neutral Passive
     building its type marks (`nbmmIcon`), then each start location in
     its player's colour (World Editor's: red 255,3,3 ...), in their
     file's order; an icon's x rounded down, its y up, from the top.
     The same as World Editor's in 96 of Blizzard's 108 melee maps
     (`minimap_icons_as_world_editors_in_blizzards_maps`, ignored: its
     maps and game by `MAPS`, `WC3_GAME`), the rest a pixel off here and
     there on a shorter side. The picture: the terrain from above
     (`picture::paint`, the editor's own minimap), its shape kept
     (a playable area 180 by 116 a band across the middle, black above
     and below), outside the camera bounds darker,
     each doodad and destructable the game's tables show on the minimap
     a dot in its colour (`showInMM`, `useMMColor`, `MMRed` ...: a tree
     dark green), no units (the game draws them). Written as World
     Editor writes it: a JPEG BLP1, one mip, its header's (no alpha,
     picture type 5), by blp-rs's encoder (libjpeg-turbo, built from
     source for each target: `server/build-conf.sh` installs cmake),
     the game's own format over a build of Rust alone. Its water (and the
     editor's minimap's), as the game draws it: the tileset's water
     texture's colour tinted by its `Water.slk` colour, not the tint
     alone (Icecrown's near white tint over a blue texture: blue, as
     World Editor's). Its colour by its depth as the game's (HiveWE's
     water shader: shallow from `Smin` to `Smax` 10 to 64 of 128 deep,
     deep from `Dmin` to `Dmax` to 72): shallow water nearly clear, as
     on World Editor's. Measured against World Editor's pictures of
     Blizzard's 108 melee maps (`minimap_pictures_near_world_editors_
     in_blizzards_maps`, ignored): a pixel off by 19 of 255 on average
     (21.4 before the water by depth, 20.0 before the filters). Filtered
     as World Editor filters it, its own settings
     (`UI\WorldEditData.txt` `[MinimapGeneration]`: `MedianRadius=2`,
     `BlurRadius=.5`; `minimap::Filter`), its `NoisePercent` left out (a
     random noise moves a picture further from World Editor's own). No
     colours a table gives the ground: World Editor renders it. Tried
     and left: the tileset's day light at any hour (no colour bias left,
     but further off: 21.4), a texture's first cell for its colour
     (20.1), its median colour (19.1).
   - **The shadow map** (`war3map.shd`) isn't made: HiveWE keeps the
     file as it is, and how World Editor bakes it (which doodads, which
     direction) isn't known here; a guess would be wrong on every save.
     Left as it is, until its algorithm is.

8. **Later.** In parts:
   - **8a, animation** (done): `mdx-rs` reads the skeleton (`BONE`,
     `HELP`: nodes and their tracks, written back byte for byte, all
     3320 models still); `editor/src/anim.rs` bakes each model's `Stand`
     (or first sequence) into its bones' matrices, 20 frames a second
     and 120 at most (a node moved, turned and scaled about its pivot,
     under its parent; keys as the game interpolates them, its own way
     past the last key; global sequences in their own loops), and each
     vertex's bones and weights (its matrix group, four at most, the
     same weight each); the page puts the matrices in a texture once and
     moves the vertices on the GPU, each thing at its own place in the
     loop (no work a frame); the Animate button (N) turns it off. On the
     Diablo III beta map 85 of 298 models move (2.5 MB of matrices).
     Billboards (done after 8c): a node flagged 0x8 faces the camera,
     0x10, 0x20, 0x40 turn about its x, y or z alone; a bone under one
     (or one itself) is baked within it (`anim::BONE`, 16 floats a bone:
     its matrix the node's inverse times the bone's, scaled by the
     node's size, about its pivot; then the billboard and where the
     node's pivot is), and the shader turns it to the camera there (its
     x toward the camera, y to the right, z up; the thing's own turn
     taken back), the node's own turn and its parents' left out as the
     game does (Retera's Model Studio's `RenderModel` does it so; its
     axis-locked ones are unfinished there, ours are worked out the
     same way about the model's axes). A model with a billboard is
     baked if nothing moves too; with Animate off its first frame
     stands still, facing the camera. On the Diablo III beta map 31
     models have them (torches' flames, glows). Geosets' animations (done
     after the billboards): each geoset's colour and alpha at every
     frame (`KGAO`, `KGAC` when its flags have 2; stored blue, green,
     red, as Retera's Model Studio reads it) baked after the bones in
     the same row (`anim::geoset_colors`); the shader multiplies the
     layers by it and leaves out what's at alpha 0; a geoset hidden all
     through Stand isn't sent. A model is baked for that alone too (no
     bones then: not skinned). On the Diablo III beta map 64 models
     have such geosets. MCP: `mdx_info` says the skeleton.
   - **8b, particles** (done): `mdx-rs` reads the particle emitters
     (`PRE2`, all 3320 models still written back as they were);
     `editor/src/particles.rs` describes each (speed, variation,
     latitude, gravity, life, size, segments, the head's cells, its
     texture) and, at every frame of `Stand`, where it is (its node's
     matrix at its pivot), whether it's shown (`KP2V`) and how many it
     makes (`KP2E`); the page's `particles.js` keeps no particle: each
     is its number, the shader works out when it was made, where it went
     (a random place, direction and speed from its number and round, as
     HiveWE makes them) and where it is, a square facing the camera, the
     game's filter modes; one draw an emitter of a model for all its
     things. On the Diablo III beta map 137 emitters (waterfalls' spray,
     torches). Tails (`head_or_tail` 1, 2): a second draw, a quad from
     the particle back along its velocity now (`tail_length` seconds
     of it), the tail's cells. Ribbons (`RIBB`, read by `mdx-rs`): at
     every frame where the emitter is (its node at its pivot), shown
     (`KRVS`), its height above and below (`KRHA`, `KRHB`), its alpha
     (`KRAL`); its material's first layer's texture and filter mode;
     the page keeps no segment: a quad between two, each the time it
     was made (one every `1 / rate`, the newest the emitter now), the
     emitter's place then from the baked frames, gravity since, the
     texture along it by age; 390 ribbons of the game's models read and
     written back, Phoenix, Graveyard, Shade's shown in `Stand` (many
     units' only in Attack). Emitters in the model's space (0x80000, done
     after the geosets): a particle is where the emitter is now, the
     rest (in the world) where it was when the particle was made, its
     visibility and rate then too (made at the emitter's most a second,
     thinned to its rate at the time), as HiveWE and Retera's Model
     Studio do. `KRCO`/`KRTX` animated (done): a ribbon's frame
     (`particles::RIBBON_FRAME`, 20 floats) has its colour and texture's
     cell too, each segment drawn with its own, as when it was made.
     The frame of a loop is worked out in whole numbers
     (`loopFrame` in the shaders): a float `mod` on the GPU came out
     past the texture's last row now and then, its texels 0, the model
     gone for a frame (the e2e counts blinks over 150 frames: 258 with
     `mod`, none now). MCP: `mdx_info` says the emitters and
     ribbons.
   - **8c, light** (done): `mdx-rs` reads lights (`LITE`; of every
     version since the Reforged check: Reforged's day and night models,
     1800, have their sun so, shadows, falloff and damping besides, as
     HiveWE reads them);
     `editor/src/light.rs` finds the day and night models of the tileset
     whose light the map uses (`war3map.w3i`'s, else its terrain's) in
     `UI\WorldEditData.txt` (`[TerrainLights]` for the ground and cliffs,
     `[UnitLights]` for what's placed) and bakes their sun through a day
     (`Stand`, midnight to midnight) every half an hour: its direction
     (its node's turn), its colour times its intensity, the ambient's
     (the model's colours blue, green, red); a global sequence of no
     length a track doesn't move by (the sun's turn, its first key; the
     game reads it so, HiveWE's default didn't). The `Light` message
     with the shadows (`war3map.shd`, laid on the ground and cliffs) and
     the fog (the map's options' when it uses it: linear by the
     distance); the page's `light.js`: the time of day (noon; the
     slider; Day cycle: eight minutes a day, as the game's), Shadows,
     Fog. MCP: `mdx_info` says the lights. The fog's exponential styles
     are drawn linear for now.
   - **8d, the terrain's size and tiles** (done): `editor/src/resize.rs`
     resizes as World Editor and HiveWE's `Map::resize` do: cells added
     or taken off each side, a new point the nearest old one's (a random
     ground variation), the corner (0, 0) moved so what's placed stays
     where it is; the pathing and the shadows the same way (four cells a
     cell, new shadows none); `war3map.w3i`'s margins grow with it (cut
     into, the playable area set again); what's off the terrain removed,
     regions cut to it, special doodads moved; nothing to undo over it.
     The playable area set: the points outside it the edge's, the
     bounds and camera bounds worked out (four cells in from the sides,
     two from the bottom and top). `editor/src/tiles.rs`: the tile
     setter (the list, at most the version's 16 or 64, each a row of
     `Terrain.slk`; a tile taken out goes to the one picked; the cliffs
     follow the tiles' `CliffTypes.slk` `groundTile`, at most 15; the
     tileset, `war3map.w3i`'s too, its tables read again), undone as
     one (`Snapshot::Whole`); the tile pather (a tile's walking, flying,
     building where it lies, no cliff over it: the pathing worked out
     with it, its three flags put on those cells, the rest kept; undone
     as a pathing brush; kept on save as a brush's paint is). The page's
     Map… panel (`mapsettings.js`); `war3map.w3i` and `war3map.shd`
     saved when they changed. MCP: `w3e_tiles`, `map_resize`. The
     cameras (`war3map.w3c`, now a piece of the session as the regions
     are: read with the rest, taken in when changed on disk, saved when
     changed) looking at a point off a cut terrain removed.
   - **Reforged HD** (a Reforged install is at hand: 3.0.1, a CASC
     storage), in parts:
     - **a, the storage** (done): `../casc-rs` (its own repository,
       WarRaft/casc-rs) reads a local CASC storage (`.build.info`, the
       build's configuration, the local indices, BLTE raw and zlib, the
       encoding file, Warcraft III's text root); names as the root has
       them, `War3.w3mod:` the game's, `War3.w3mod:_HD.w3mod:` the HD
       ones, locales and tilesets as mods; all 93777 files on disk
       read. MCP: `casc_list`, `casc_read`.
     - **b, the game's layers** (done): a Reforged install as a
       `[project] game=` folder (`server/src/casc.rs`: a `.build.info`
       and `Data`), its storage one layer of `game::Game`
       (`storm_rs::archive::Store`, `Layers::push_store`; `Source::
       Storage`), its mods in the order the game reads them: with
       `[project] hd=1` `_HD.w3mod:_Locales/<locale>`, `_HD.w3mod:`; then
       `_Locales/<locale>`, then `War3.w3mod:` (the locale `locale=`, else
       the one installed); a storage opened once is kept. The Diablo
       III beta map with Reforged as its game: its tables read, its
       pathing worked out the same (99.86 / 99.46 / 99.45%); textures
       (`.dds` where `.blp` is asked for: 94 of 112) and Reforged's
       models (32 of 103: `GEOS` past its vertices) are c and d. MCP:
       `project_info` says `hd`, `locale`.
     - **c, `.dds`** (done): Reforged's textures are DXT5 (BC3), DXT1
       (BC1), ATI2 (BC5, normal maps), a few DX10 (BC1 sRGB: the
       environment maps); `blp-rs`'s `dds` reads the header (and
       `DX10`'s), every mip, BC1 to BC5 (BC5's z worked out) and 8-bit
       RGBA by masks, its blocks the BLP2 DXT decoder's; `wc3_server::
       texture::decode` takes a DDS by its `DDS `; the storage's layer
       reads a `.blp` it hasn't as its `.dds`, as the game does.
     - **d, Reforged's models** (done): 3.0.1's are MDX 1800 (15088;
       one 1600, one 1700); `mdx-rs` reads and writes back all of them
       byte for byte: from 1400 a skin's entries are `u16`
       (`Geoset::skin_of`: four bones, node ids, four weights), a
       layer's textures by slot after its emissive gain, fresnel and
       shader (`Layer::textures`, `diffuse`; as HiveWE and Retera's
       Model Studio read them). The editor skins a vertex by its skin
       when it has one (the skeleton's bones those it names too), draws
       a layer with its diffuse slot's texture, reads an HD model's
       `.tif` as its `.dds`. Since 1.32 a type's art is in its skins'
       files (`Doodads\DoodadSkins.txt`, `Units\UnitSkin.txt` ...:
       `file`, `numVar`, `vertR` as lists, `file:hd` taken with HD):
       `editor/src/types.rs` reads them over the tables. The Diablo III
       beta map with Reforged HD: all 13221 things placed, 103 models
       and 326 textures read, none failing (`E2E_HD=1`). Its trees (FTtw, Lordaeron's fall trees:
       autumn's by their `texFile`) came out red: an HD layer's
       replaceable texture (all three of a tree's, diffuse, normal, ORM,
       are 31) was the stand-in itself in every slot, the ORM's alpha
       team colour over all of it; now, as HiveWE does, the stand-in
       with the slot's suffix (`LordaeronFallTree_Diffuse`, `_Normal`,
       `_ORM`, `_Emissive`).
     - **e, the HD shaders** (done): an HD layer (its textures by slot,
       more than a diffuse one) sends its normal map, ORM, emissive and
       team colour textures (`placed::Layer`), its geoset its tangents
       (`TANG`); the page's `objects.js` skins the tangents as the
       normals and, as HiveWE's `skinned_mesh_hd.frag` does: team colour
       where the ORM's alpha says, the normal map's x and y (z worked
       out) about the tangent (its w the bitangent's sign), the emissive
       added after the light; the normal taken to the world rather than
       the light to the tangent's space, so HD models take the map's day
       and night as the rest. A slot a layer hasn't: a flat normal, an
       ORM with no team colour, no glow. The highlight as Retera's
       Model Studio draws it (HiveWE draws none): about the half vector,
       as strong as the surface is smooth (the ORM's G) and metal (B),
       its colour the reflections' (slot 5, an environment map at the
       pixel's place on the screen) or, the rougher, the surface's; a
       layer without an ORM none.
     - **The whole editor with Reforged** (`WC3_GAME=<a Reforged
       install> E2E_HD=1 node e2e/run.js`: every step passes): what it
       found and was fixed: the day and night models' sun (`LITE` of 1800
       unread: no light); the object editor's art and words since 1.32 in
       the skins' files (`Units\UnitSkin.txt`, `...SkinStrings.txt`,
       `Doodads\DoodadSkins.txt`, `war3mapSkin.txt` ...; `key:hd` with
       HD); the trigger editor's phrases since 2.0 in `UI\TriggerData.txt`
       (`_Name_DisplayName`, `_Name_Parameters`; `UI\TriggerStrings.txt`
       its hints alone), a call's objects by name even without its words;
       sounds that are `.ogg` there; the steps' names of the game's
       language (Пехотинец, not Footman); a Reforged model's parts at
       four levels of detail (a geoset's `lod`: all four were drawn over
       each other, now LOD 0 alone, as HiveWE). What the blink check
       finds in HD isn't one: the ambient bird (AObd, Reforged's) flies
       through a block of the view in a frame (its pictures before, at
       and after: `E2E_BLINK_AT=x,y`, `blink-*.png`), said in the log as
       `KNOWN (HD)`, not failed.
     - **f, 2.0's mods and HD terrain** (done): the mods in HiveWE's
       order (`casc::prefixes`): the graphics mod's tileset, locale and
       itself, then the game's tileset, locale and itself, then
       `_Deprecated.w3mod`; the tileset the map's (its `war3map.w3e`,
       `Lookup::open`). `[project] de=1`: 2.0's Definitive graphics
       (`_DE.w3mod`) in `_HD.w3mod`'s place, drawn as HD. In HD a ground
       or cliff texture is its `_Diffuse.dds` first (2.0's Lordaeron
       Capital and Undercity have no other).

## MCP

`.mcp.json` registers [`wc3-mcp`](../wc3-mcp/README.md) with Claude Code in
this repository: an MCP server that reads, queries and edits the game's
SLK tables, from disk or from inside an MPQ archive or a map, and looks
into and changes MPQ archives and maps (list, read, extract, verify, add,
remove, rename), object data (list, read, text, check, set, add and
remove objects; `TRIGSTR_<n>` names as their text) and string tables
(`war3map.wts`: list, read, resolve, set), on the same `slk-rs`,
`storm-rs`, `w3abdhqtu-rs` and `wts-rs` as the editor. It runs the
binary the extension ships, `extension/bin/wc3-macos mcp`, so it's the
same as the editor's: build it first (`server/build-mac.sh`, or
`server/build.sh` for every system; on Linux or Windows point `.mcp.json`
at `wc3-linux` or `wc3-windows.exe`), and restart Claude Code after a
build to have the new one. Claude Code asks once whether to use it.

**One binary.** The extension ships one binary per system, `wc3`
(`cli/`, over the server's library and `wc3-mcp`'s), a mode a run:
`wc3 server` is the language backend the extension spawns, `wc3 mcp` the
MCP server. `server/build.sh` cross-compiles it into `extension/bin/`
(`wc3-{macos,linux,windows.exe}`), and the extension registers `wc3 mcp`
with VS Code (`contributes.mcpServerDefinitionProviders`, id `wc3`,
`registerMcp` in `extension.js`), so chat agents in VS Code get its tools
with nothing to install. VS Code starts it in the first workspace folder;
without a packaged binary it takes the dev build,
`cli/target/{release,debug}/wc3`. `wc3-server` and `wc3-mcp` still build
alone, for tools and tests.

**Releases.** `server/publish.sh` builds the binaries, puts the version
in `extension/package.json` a patch up, publishes the extension as one
package per platform with its binary alone (`win32-x64`, `linux-x64`,
`darwin-x64` and `darwin-arm64`, the Macs' the same universal one: VS
Code downloads its system's; no package for other systems; its page
`extension/MARKETPLACE.md`, the pictures `extension/images/screens`
from GitHub, made by the e2e step `screens` with `E2E_ZOOM=2`), commits
and pushes that bump as `v<version>`, and makes a GitHub release of that
name on it with the same three binaries, for MCP clients
without the extension: `wc3-<os> mcp` from
`https://github.com/WarRaft/wc3-rs/releases/latest/download/wc3-{macos,linux,windows.exe}`.

Its tools read the game's files (names, `UI\TriggerData.txt`, metadata)
the way the editor does for the same file: through `game` and `roots`
when a call gives them, else through the settings of the project the file
is in (the nearest `wc3.bni` above it, or `project`), with the same rule
for a map that isn't a root (`game::Lookup::for_file`, shared with
`Workspace::lookup`). `project_info` shows a project's settings, problems
and where the editor's files and their patches come from;
`project_write` checks a `wc3.bni` as the editor reads it before writing
it.

Its code tools use the server as a library (`wc3_server`,
`server/src/lib.rs`: the workspace, `index`, `rename`, analysis, the
game's files), in process, so they answer as the editor does:
`code_check` (problems), `jass_rename`, `jass_natives`, and navigation,
`code_definition`, `code_references` and `code_symbols` (`index::at` and
`index::matches`, Go to Definition's, Find All References' and the
outline's): see the [`wc3-mcp` README](../wc3-mcp/README.md#code).
Navigation knows what the symbol index knows (`jass-rs`'s Symbols
table): vJASS's libraries, structs, methods and fields, a library's
private names its own; a struct's members are its struct's, as the
editor matches them (by the type a use is on, or by name where that
isn't told).

## String tables

A `.wts` (`war3map.wts`, `war3campaign.wts`: the text a map's object data,
triggers and info name as `TRIGSTR_<n>`) is highlighted and checked by
[`wts-rs`](../wts-rs/README.md): `STRING` headers and their numbers,
World Editor's comments, the text, and its color codes (`|cffff0000`,
`|r`, `|n`); parse errors and lint (`duplicate-string`) as you type. A
map's `war3map.wts` is one of the project's files like its scripts.

**Hovering over `TRIGSTR_<n>`**, in any file (`war3map.j`, the text of
object data, ...), shows string `n`'s text from the map's
`war3map.wts`: the one next to the file, in the same folder or inside the
same map. The text shows its colors (`|cffffcc00...|r`) and line breaks,
and under it World Editor's comments say what uses the string. A table
the editor has open is read as it is, unsaved edits and all
(`server/src/trigstr.rs`).

Files are read without their byte-order mark (World Editor writes one in
`.wts` and other files), as the editor holds them, so positions agree.

## Lint

Every lint diagnostic names its **rule**, shown as the diagnostic's code
in the Problems panel. A rule has one id in every language that checks
the same thing, so one setting covers all of them. A project switches
rules in `wc3.bni`:

```ini
[lint]
infinite-loop=warning     // on, as a warning (it's off by default)
unused-local=off          // off
empty-branch=error        // on, raised to an error
```

Without a setting, a rule is on at its own level (the level it reports
in each language) unless the table says it's off by default.

**Names and types are checked across the project** (`unknown-name`,
`argument-count`, `type-mismatch`, `array-access`,
`constant-assignment`, and `array-struct`'s calls; `jass_rs::names`): each JASS file against what every
file it sees declares, its project's and the game's scripts it runs with
(`common.j`, `Blizzard.j` or `common.ai`, through `game=` and the
roots; see [Projects](#projects)), and the names other languages declare
project-wide (a public Zinc function is known, its arguments not
counted). When a file's declarations change, every JASS file is checked
again, so a problem between files shows and goes as it's typed. Only
where the game's `common.j` is found: without it every native would be
unknown. The game's scripts and a map's own copies of them aren't checked; a map's `war3map.j` (strict JASS) is, over the game's files alone.
`wc3-mcp`'s `code_check` gives the same for a whole project.

A **group** switches several rules at once: `strict=error` sets every rule
of the group `strict`. A rule set by name wins over its group, wherever
the lines are, so `strict=error` with `implicit-signature=off` keeps that
one rule off. In strict JASS (a file read with the dialect `strict`) the
group `strict` is always errors, whatever `[lint]` says: such a file is
what the game runs.

| group  | rules                | for |
|--------|----------------------|-----|
| `strict` | `implicit-signature`, `implicit-keyword`, `merged-function`, `function-overload`, `call-before-declaration`, `declaration-after-function`, `global-outside-globals`, `local-after-statement`, `reserved-name` (off in jass-vm: a build takes care of them); `missing-return`, `hidden-type`, `uninitialized-variable`, `return-conversion`, `constant-function`, `recursive-local`, `native-as-code`, `too-many-arguments`, `unsafe-in-globals`, `code-array`, `array-initializer`, `constant-without-value` (on: mistakes in any JASS) | what breaks the game's compiling or running the script (pjass's checks, `../pjass-master`). Always errors in strict JASS |
| `warnings` | `unsafe-rawcode`, `shadowed-name`, `long-string`, `number-overflow`, `long-name`, `filter-returns-boolean` (on); `shadowed-global`, `modulo-operator` (off) | what the game reads and runs, but is likely a mistake or a patch's limit (pjass's flags): warnings, each set on its own, never forced. `global-maybe-uninitialized` and `string-hash-collision` (off) are in no group: a global is often set lazily, and two strings sharing a hash is a hash's way |
 Parse errors
aren't lint: they can't be turned off. The rules are defined in
`parser_rs::RULES` (`parser-rs/src/diagnostic.rs`); this table follows it.

| rule                             | languages                    | default | finds |
|----------------------------------|------------------------------|---------|-------|
| `statement-outside-function`     | JASS, Zinc                   | on      | a statement at the top level, where only declarations belong |
| `modifier-outside-library`       | Zinc                         | on      | `private` / `public` outside a library, where it has no effect |
| `duplicate-declaration`          | JASS, Zinc, AngelScript      | on      | a name declared twice in the same scope (a JASS parameter or local declared again: a warning, legal: a local is a parameter on the function's stack, found from the top, so the last one's found and an earlier one never, a typo) |
| `unused-lint-ignore`             | JASS, Zinc, Lua, AngelScript | on      | a `@lint-ignore` comment naming a rule that suppresses nothing on the line it acts on |
| `unused-local`                   | JASS, Zinc, Lua, AngelScript | on      | a local variable (or Lua local function) that's never used |
| `shadowed-variable`              | AngelScript                  | on      | a local that hides a variable of an outer scope |
| `missing-return`                 | JASS, Zinc, AngelScript      | on      | a function (or `get` accessor) with a return type that may not return a value |
| `infinite-loop`                  | JASS, Zinc, Lua, AngelScript | **off** | a loop with no way out: a JASS `loop` without `exitwhen`, a `while (true)` without `break` or `return` |
| `empty-branch`                   | JASS, Zinc, Lua, AngelScript | on      | an empty `then` / `else` / `if` body; an empty `else` is marked on `else` and has a quick fix that removes it |
| `break-outside-loop`             | Zinc, Lua, AngelScript       | on      | `break` outside a loop (or switch) |
| `continue-outside-loop`          | AngelScript                  | on      | `continue` outside a loop |
| `duplicate-label`                | Lua                          | on      | a label defined twice in the same block |
| `undefined-label`                | Lua                          | on      | a `goto` with no visible label |
| `vararg-outside-vararg-function` | Lua                          | on      | `...` in a function that doesn't take it |
| `item-outside-section`           | BNI                          | on      | a `key=value` before the first `[section]` |
| `empty-section-name`             | BNI                          | on      | a `[]` section header |
| `duplicate-section`              | BNI                          | on      | a section header repeated in the file |
| `ignored-after-header`           | BNI                          | on      | text after a section header's `]`, which the game ignores |
| `comment-in-value`               | BNI                          | on      | `//` after a text value in a file the game reads: to the game it's part of the value (a comment only starts a line; after a number it's harmless) |
| `spaces-in-key`                  | BNI                          | on      | spaces at a key's start or end (`Name = x`): the game looks the key up with them, so `Name` isn't found |
| `unterminated-string`            | BNI                          | on      | a quoted string with no closing `"` |
| `unknown-name`                   | JASS, FDF                    | on      | a function, variable or type declared nowhere: in the file, the files of its project, the game's scripts it runs with (see below); a frame an FDF block inherits that no frame file declares (its project's, the game's) |
| `missing-file`                   | FDF, TOC                     | on      | a frame file a `.toc` lists, or an FDF string names as a `.fdf` (`IncludeFile`), that's neither the project's nor the game's |
| `toc-last-line`                  | TOC                          | on      | a `.toc` file's last line without a line break after it: the game doesn't read it |
| `argument-count`                 | JASS                         | on      | a call with more or fewer arguments than its function takes, or `function F` (a code value) of one that takes some |
| `type-mismatch`                  | JASS                         | on      | a value of the wrong type: an argument, a value set or returned, a condition, an operator's side |
| `array-access`                   | JASS                         | on      | an array used without its index, or an index of what isn't an array |
| `constant-assignment`            | JASS                         | on      | a constant set |
| `array-struct`                   | JASS                         | on      | what a struct `extends array` can't have or do, its instances only numbers that nothing creates or destroys: a member's default value, an array member, `onDestroy` (its own, or a module's it implements: said at the `implement`); `allocate`, `create`, `destroy`, `deallocate` not its own or a module's |
| `implicit-signature`             | JASS                         | **off** | a `function` or `native` without `takes` or `returns`, which the game requires (group `strict`) |
| `implicit-keyword`               | JASS                         | **off** | an assignment without `set`, a call without `call` or a local without `local`, which the game requires (group `strict`) |
| `merged-function`                | JASS                         | **off** | more than one `main` or `config`, which the build merges into one; the game reads one (group `strict`) |
| `function-overload`              | JASS                         | **off** | a function of a name another has with other parameters: an overload, which jass-vm has and the game doesn't (the build names each its own) (group `strict`) |
| `ambiguous-call`                 | JASS                         | on      | a call two overloads fit as well (convert an argument to say which) |
| `declaration-after-function`     | JASS                         | **off** | a global, `globals` block, `native` or `type` after a function; the game reads them only before the first one (group `strict`) |
| `global-outside-globals`         | JASS                         | **off** | a variable at the top level outside `globals ... endglobals`, where the game doesn't read it (group `strict`) |
| `call-before-declaration`        | JASS                         | **off** | a function called (or named by `function X`) above its declaration: the game knows a function only from there down; a function calling itself is fine (group `strict`; a build orders jass-vm's functions) |
| `local-after-statement` | JASS | **off** | a `local` after a function's first other statement; the game reads locals only at its top (a build moves them there) (group `strict`, error) |
| `shadowed-name` | JASS | on | a parameter or a local named as a declared type or a function (`local effect effect`): legal, the context tells them apart, but confusing (a build renames it) (group `warnings`, warning) |
| `hidden-type` | JASS | on | a name the game keeps for a type: a parameter or a local named as a primitive (`local integer integer`), a global named as a type, or a type named after a parameter or a local of its name hid it in a function (group `strict`, error) |
| `reserved-name` | JASS | **off** | a name the game keeps for itself: `alias` (a build renames it) (group `strict`, error) |
| `uninitialized-variable` | JASS | on | a local read before anything sets it, or a global read in `globals` before its value: the game stops the thread (crashes, in `globals`) (group `strict`, error) |
| `return-conversion` | JASS | on | a value returned that the game won't convert: an integer from a function returning real, `null` from one returning integer, real, boolean or code (group `strict`, error) |
| `constant-function` | JASS | on | a `constant function` that sets a global or calls a function that isn't constant (group `strict`, error) |
| `recursive-local` | JASS | on | a function calling itself in a local's value (group `strict`, error) |
| `native-as-code` | JASS | on | `function N` of a native: the game can't run it as code (group `strict`, error) |
| `too-many-arguments` | JASS | on | a call with more than 31 arguments, more than the game passes (group `strict`, error) |
| `unsafe-in-globals` | JASS | on | a call in `globals` the game can't make yet: one that crashes it (`GetObjectName`, `CreateQuest`, `CreateMultiboard`, `CreateLeaderboard`, `CreateRegion` on saving) or always gives null (`OrderId`, `OrderId2String`, `UnitId2String`) (group `strict`, error) |
| `code-array` | JASS | on | an array of `code`, which the game doesn't have (group `strict`, error) |
| `array-initializer` | JASS | on | an array given a value where it's declared, which the game doesn't read (group `strict`, error) |
| `constant-without-value` | JASS | on | a constant declared without its value (group `strict`, error) |
| `unsafe-rawcode` | JASS | on | a rawcode of bytes an editor can't show or keep (a control character, a line break, bytes that aren't UTF-8): the game reads its bytes as they are, an editor saving the file changes them; written as `0x...`, the same number, it's safe (group `warnings`, warning) |
| `long-string` | JASS | on | a string literal longer, in bytes, than the game keeps when a saved game is loaded (1023; a concatenation of literals, 4092), which crashes loading it; `[jass] string_limit` and `concat_limit` set the limits (0: none), for UjAPI or Reforged (group `warnings`, warning) |
| `number-overflow` | JASS | on | a number literal too big for its type: the game cuts it, as its parser does (group `warnings`, warning) |
| `long-name` | JASS | on | a name longer than 3958 characters, more than the game reads (a generator's slip) (group `warnings`, warning) |
| `filter-returns-boolean` | JASS | on | a function given to `Filter` or `Condition` that doesn't return boolean (group `warnings`, warning) |
| `shadowed-global` | JASS | **off** | a local or a parameter named as a global variable, which it hides there (legal; a build renames it) (group `warnings`, warning) |
| `modulo-operator` | JASS | **off** | the `%` operator, which patches before 1.29 don't have (group `warnings`, warning) |
| `global-maybe-uninitialized` | JASS | **off** | a global without a value read in a function: it may not be set yet (often set lazily, so off) (warning) |
| `string-hash-collision` | JASS | **off** | two different strings with the same `StringHash` (a hash's way: off) (warning) |
| `object-value-type`              | Object data                  | on      | a value stored as another type than the game's metadata gives the field (a number for a string, a type written out that isn't the field's: `int 6` for an unreal); an error, the game misreads it. Quick fix: the right type |
| `object-value-range`             | Object data                  | on      | a number outside World Editor's limits for the field, or a flag other than 0 or 1 |
| `object-unknown-field`           | Object data                  | on      | a field the game's metadata doesn't have, like one of a newer game version |
| `object-field-level`             | Object data                  | on      | a level on a field without levels, none on one with, another data column than its own. Quick fix: the right key |
| `object-field-owner`             | Object data                  | on      | a field of other objects: an ability's data of another ability (by its code), a units-only field of an item |
| `duplicate-cell`                 | SLK                          | on      | a cell whose value or formula two records set; the later one wins |
| `cell-outside-bounds`            | SLK                          | on      | a cell past the size the `B` record gives, which readers that trust `B` lose |
| `duplicate-string`               | WTS                          | on      | a string number defined twice in a string table (`war3map.wts`) |

**Why `infinite-loop` is off.** A thread that loops forever and sleeps is
normal Warcraft III code: the game's own AI scripts are full of them (161
such loops in its `Scripts` folder, e.g. `PlayGame` ends in
`SleepForever()`). Turn the rule on to find such loops, say, ones that
forgot to sleep.

## Symbol index

Every file of the project model carries its **symbols**: each name it
declares or references, with its kind and scope (`parser_rs::Occurrence`).
The language crate records them in the same pass that produces the
highlighting, so they agree, and half-typed code is indexed too. Every
language produces them: JASS, Zinc (also inside vJASS `//! zinc` blocks),
Lua and AngelScript; and FDF, its frames and string keys (in a scope of
their own, `Scope::Data`: matched by name across the frame files, apart
from code's names; see [Frame definitions](#frame-definitions-fdf)),
which code's strings with their text refer to.
BNI is data and has none.

**Resolution.** By exact (case-sensitive) name, within the name's scope:

- **Parameters and locals**: their own function, in their own file. In
  Lua every `local` is a binding of its own, following Lua's scoping, so
  a shadowing `local x = x + 1` is two symbols.
- **Zinc library members** are private by default: their own library.
  `public` ones are project-wide, so JASS code can call a public Zinc
  function, but not a private one.
- **Struct and class members** (Zinc, AngelScript) and **table fields**
  (Lua): a separate namespace matched across the project, since `obj.x`
  can't be tied to its struct, class or table without type inference.
  Every `x` field and every `.x` are one symbol. In AngelScript, a bare
  name inside a class that names one of its members is that member
  (implicit `this`).
- **AngelScript namespaces.** A name declared in `namespace A { namespace
  B { ... } }` lives in `A::B`, and a namespace may be reopened in any
  file. A use is looked up as AngelScript does: what's written (`C`,
  `X::C`) from the namespace it's used in, then each enclosing one, out to
  the global namespace, and the first that declares it wins; `::X::C`
  means exactly `X::C`. `Color::Red` and `Red` are the same enum value. A
  name declared nowhere (a native, say) is in the global namespace, which
  is where every other language's names live.
- **Everything else** (JASS functions, natives, globals, constants and
  types; Zinc libraries and anything outside a library; Lua globals;
  AngelScript's namespace members, as above) is project-wide, across
  languages: every file the project sees (its own files and its game
  files, see [Visibility](#projects)) means the same symbol. So with
  `game=` set, go to definition on `CreateTimer`, from JASS, Zinc or Lua,
  lands on its `native` in the game's `common.j`.

**What the editor gets** (`server/src/index.rs`), all asked with one
`query` message and answered after every earlier change is analyzed:

| feature                          | answer                                                       |
|----------------------------------|--------------------------------------------------------------|
| go to definition (F12)           | the symbol's declarations, in any file                       |
| find references (Shift+F12)      | every occurrence, declarations included (unless VS Code asks otherwise) |
| hover                            | the declaration lines, with file, line and namespace; or "not declared in the project" |
| outline (document symbols)       | the file's declarations, except parameters and locals        |
| go to symbol in workspace (Ctrl+T) | declarations (except parameters and locals) whose name contains the text (case-insensitive) |
| rename (F2)                      | every occurrence, in every project file (open or not), or why it can't be renamed |

**Rename** (`server/src/rename.rs`) replaces exactly what find references
finds. It's refused, with the reason shown in the editor, when it can't
be done safely:

- the symbol isn't declared in the project (`print`, or a native whose
  `common.j` isn't part of it), or it's a JASS `native`, the game's API;
- it's a field or method declared in more than one place: members are
  matched by name, so renaming one would rename the others;
- the new name isn't a plain name in **every** language the symbol is used
  in: each language's own lexer decides (a keyword doesn't lex as a name;
  JASS is checked as vJASS), JASS and Zinc names start with a letter, and
  JASS names don't end with `_`;
- the new name is already declared in the same scope (for a project-wide
  name, the same namespace);
- it's used in the game's scripts, or in a map that can't be written (see
  maps as folders above).
- it's a trigger's `InitTrig_<name>` in the custom script (World
  Editor's script calls it by the trigger's name): the trigger is
  renamed instead.

A map's `war3map.j` is strict JASS, a whole program apart: a rename in
it changes that file alone (a hotfix, lost on the next build: `udg_`,
`gg_trg_` ... come back from the triggers), and a rename in the
project's code never reaches it, its copy of the custom script's names
included. The MCP's `jass_rename` is this rename.

When some of the places are inside maps, the editor asks first: renaming
there rewrites the map. **Rename** changes them all, **Rename Outside
Maps** only the files on disk, **Cancel** nothing.

An AngelScript class is renamed together with its constructors and
destructor; F2 on a constructor renames the class.

Nothing is cached beyond the symbols themselves: a query scans what it
needs. On the game's own `Scripts` folder (293 files: `common.j`,
`Blizzard.j`, the AI and campaign scripts) loading takes about 80 ms and a
query about 1 ms.

## Formatting

**Format Document** and **Format Selection** (Shift+Alt+F) in JASS,
vJASS, a map's custom script, Zinc and AngelScript only move lines:
each goes left or right to its level, and no line is ever added,
removed, joined or split, so every line number still means the same
line and the diff is the indentation alone. A level is the editor's
indentation (its tab size in spaces, or a tab). JASS is read in its
dialect (`analysis::jass_dialect`), vJASS's `//! zinc` blocks as Zinc.
A selection formats its lines only, the levels read from the whole
file; a piece of a custom script formats its lines of the script. The
inside of a string stays as it is, the inside of a block comment moves
with its first line. The rules are each language's (`jass-rs`,
`zinc-rs`, `as-rs` READMEs, "Formatting"), the shared engine
`parser_rs::format`; the server answers a `Format` query
(`server/src/format.rs`).

## Tests in the editor

With Reforged: `WC3_GAME=<its folder> E2E_HD=1` (and `E2E_LOCALE`, a
`locale=` for its `wc3.bni`); the steps check what doesn't depend on the
game's language (an object's id, not its name).
`cd extension && npm run e2e` (`node e2e/run.js [map.w3x] [all |
current | step,step...]`) runs every step; `npm run e2e:current` the
work in hand's (`suite.js`'s `CURRENT`), and names those steps. Only the
work in hand has steps: the old ones only took time, so a step goes
when its work is done. Each step of `suite.js`'s `STEPS` has a name,
says whether it works in the World Editor (opened before the first such
step, closed after the last) and the steps it needs, run with it. Now:
`fdf`, a frame definition file (its language, the server's colors by a
statement's shape, a missing comma an error at once, unsaved, and gone
when it's typed back); `fdf-links`, its names (`INHERITS` to the game's
template in its archive, a key, references, hover, the outline a tree,
`IncludeFile` a link, completion in a string, an unknown template an
error; from code, any string with a frame's name to it, JASS's and
Lua's, among its references, Ctrl+Space in a new one); `toc`, a list
(its lines colored and links, the game's file inside its archive, a
file that's nowhere and an unterminated last line warned of, the
warning gone once the line break is typed, `BlzLoadTOCFile`'s path a
link). `run.js`
extension in a VS Code of its own: the one installed (`VSCODE`, else
`/Applications/Visual Studio Code.app`), with a profile and extensions
folder of its own in a temporary folder (no other extension; it opens
a window of its own for the seconds it runs), this extension from its
folder (the language server is `extension/bin/`'s: `server/build-mac.sh`
first), on a copy of a map (Diablo III beta by default) in a folder with
a `wc3.bni` naming the game (`WC3_GAME`). `e2e/suite.js` drives it as a
user would: the trigger editors take the page's messages through the
extension's `test` export (`triggerEditors`), and each step is checked
on the documents, diagnostics and the map on disk (the window fills the
screen, with no chat or tips: its profile's settings); what it says goes to
`<out>/log.txt` (`E2E_OUT`, else a temporary folder), printed at the
end, and screenshots of the screen to `<out>/*.png` (`run.js` takes them,
with macOS's `screencapture`: the terminal needs Screen Recording).
Now: opening `war3map.wct` brings up the triggers, its problems have
none of World Editor's names, a trigger of custom text opens its code
alone, typing there changes its piece of `war3map.wct` and no other,
a diagnostic shows on its line in the piece, moving the trigger moves its
code, saving the piece writes the map. What only the page does is asked
of the page (the editor's `page(message)`, its answer in `state()`): the
line beside the trigger tree is dragged with the pointer's events a mouse
makes (`e2eSplitter`: the tree follows it halfway and at the end, its
width kept with the page, a double click back to its first width).
