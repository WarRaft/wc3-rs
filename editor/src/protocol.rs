//! The editor protocol: between the World Editor's page
//! (`extension/webview/editor/`) and this process. The extension passes
//! the frames between the two as bytes, without reading them.
//!
//! The framing is `wc3-server`'s (`server/src/protocol.rs`): every message
//! is one frame, the same in both directions,
//!
//! ```text
//! u32 length of the body (little-endian) | u8 kind | body
//! ```
//!
//! and a body is a sequence of fields, all little-endian: `u8`, `u32`,
//! `f32` as they are; a string is a `u32` byte length, then UTF-8; a list
//! a `u32` count, then the items; an **array** (heights, pixels) a `u32`
//! byte length, then its items as they are in memory (`f32`, `u32`
//! little-endian), for the page to view as a typed array. A reader skips frames of a kind it
//! doesn't know, so either side can add messages without breaking the
//! other. The JavaScript twin is `extension/webview/editor/protocol.js`;
//! keep the two in step.
//!
//! Page → editor:
//!
//! | kind | message | body |
//! |------|---------|------|
//! | 1 | `Hello` | nothing: the page (re)loaded; answered by `Map` or `Error` |
//! | 2 | `Pick` | a ray from the camera: `f32` origin x, y, z, direction x, y, z (cells, layers), `u8` 1 the click helpers shown, 2 the next one after the thing that follows: `u8` its file, `u32` its index, a pose ([`Pose`](crate::placed::Pose): `f32` time, `u8` still, `f32` the camera's right, up, forward x, y, z each), `u8` the kinds it picks (bits: 1 doodads, 2 destructables, 4 units, 8 items; none of them: nothing); answered by `Picked` |
//! | 3 | `Brush` | a step of a stroke: `u8` its first, `u8` tool (`edit::TOOLS`), the ray (six `f32`), `f32` size, strength, the texture's tile id (empty for none), `i32` cliff, `u8` pathing flags, `i32` variation (-1 at random), `u8` the corners around a cliff pulled to within two layers, `u8` a variation at random where the texture is already too, `u8` shape (0 circle, 1 square, 2 diamond, 3 drawn), `u8` n and n × n bytes (a drawn shape's cells, rows from the south; 0: none); answered by what changed (`Ground`, `Cliffs`, `Terrain`, or `Overlays`) and `State` |
//! | 4 | `StrokeEnd` | the mouse let go; answered by `State` |
//! | 5 | `Undo` | answered by what changed and `State` |
//! | 6 | `Redo` | the same |
//! | 7 | `Save` | the files changed written where they came from; answered by `State` (where, or why not) |
//! | 8 | `Place` | a step of a stroke that places things (`StrokeEnd` ends it): `u8` its first, `u8` how it meets what's there (`pathing::Meet`: 0 as World Editor, 1 Shift held, 2 not asked), `u8` kind (0 doodad, 1 destructable, 2 unit, 3 item), its type id, `u32` player, `u8` the doodad palette's random buttons (`session::Random`: bit 0 rotation, bits 1-2 scale), its brush (`spread::Spread`: `u8` size, its shape as `Brush`'s, `u8` the variation, 255 by chance; doodads' and destructables'), the ray; answered by `Objects` (new models), `Instances`, `State` |
//! | 9 | `Move` | a thing moved where a ray meets the ground: `u8` a drag's first, `u8` file (0 `war3map.doo`, 1 `war3mapUnits.doo`), `u32` index, the ray; answered the same |
//! | 10 | `Rotate` | `u8` file, `u32` index, `f32` radians; answered the same |
//! | 11 | `Delete` | `u8` file, `u32` index; answered the same |
//! | 13 | `Region` | a region drawn, moved or resized by a drag: `u8` the drag's first, `u8` mode (0 a new one, 1 moved, 2 a corner moved), `i32` its index (a new one's: -1), the rays where the drag started and where it is (six `f32` each); answered by `Overlays` and `State` |
//! | 14 | `RegionRename` | `u32` index, its name; answered the same |
//! | 15 | `RegionDelete` | `u32` index; answered the same |
//! | 16 | `Reload` | the editor's changes dropped, the map read again; answered as `Hello` is |
//! | 17 | `Text` | a piece's text form opened or changed in VS Code: its path, its text; answered by what changed and `State` (nothing when it's what the editor gave it) |
//! | 18 | `TextClosed` | its path |
//! | 19 | `MapAsk` | nothing; answered by `MapSettings` |
//! | 20 | `Resize` | `i32` cells added left, right, bottom, top (fewer than 0: taken off), `u8` margins given, `i32` the playable area's margins left, right, bottom, top; answered by the map and all of it drawn again (as `Hello`), `MapSettings` |
//! | 21 | `Tiles` | the tile setter's: a list of tile ids, the new index of each old tile (an array of `u8`), `u8` the tileset's letter; answered as `Resize` |
//! | 23 | `Camera` | a camera's target dragged: `u8` the drag's first, `u32` its index, the ray where it is (six `f32`): its target moved where it meets the ground; answered by `Overlays` and `State` |
//! | 24 | `CameraView` | a camera made from the view or set to it: `i32` its index (a new one's: -1), `f32` the point looked at x, y, z (cells, layers), distance (cells), the view's horizontal and vertical angles (radians, as the page's camera has them), the view's field of view (degrees) and roll (radians); answered the same |
//! | 25 | `CameraRename` | `u32` index, its name; answered the same |
//! | 26 | `CameraDelete` | `u32` index; answered the same |
//! | 27 | `CameraSet` | a camera's field set: `u32` index, the field's name (`w3c_rs::Camera::fields`': `field_of_view` ...), `f32` its value; answered the same |
//! | 28 | `ThingAsk` | the things picked (as `Copy`'s), the first the one whose fields are asked, the frame of handles of them all; answered by `Thing` |
//! | 29 | `ThingSet` | things' field set, of those that have it: the things (as `Copy`'s), the field's name (`Session::thing`'s: `facing`, `scale_x`, `player`, `hp` ...), `f32` its value; answered as `Move` |
//! | 30 | `SoundNew` | a sound of a file: its path; answered by `Sounds` and `State` |
//! | 31 | `SoundSet` | a sound's field set: `u32` index, the field's name (`name`, `file`, `eax`, `flags`, or one of `w3s_rs::Sound::numbers`), its value as text (empty: "use default"); answered the same |
//! | 32 | `SoundDelete` | `u32` index; answered the same |
//! | 33 | `SoundPlay` | a sound file's bytes asked for: its path; answered by `SoundData` |
//! | 34 | `ObjectList` | `u8` kind (`objdata::KINDS`: units, items, destructables, doodads, abilities, buffs, upgrades; 100, 101: the models, the textures of the map's `assets.bni`, each by the path a field names it by; 102, 103: the game's own models, icons (`gallery`)); answered by `ObjectList` |
//! | 35 | `ObjectAsk` | `u8` kind, an object's id; answered by `ObjectFields` |
//! | 36 | `ObjectSet` | an object's field set: `u8` kind, its id, the field's id, `u32` level, `u32` data column, the value as text (empty: the game's again); answered by `ObjectList`, `State` |
//! | 37 | `ObjectNew` | a custom object: `u8` kind, the id of the one it's based on; answered the same, `ObjectFields` of it |
//! | 38 | `ObjectDelete` | `u8` kind, an id: a custom object taken away, a standard one's changes; answered the same |
//! | 39 | `ThingSetText` | things' list set, of those that have it: the things, its name (`items`, `abilities`, `drops`), its text (`Session::thing_set_text`); answered as `Move` |
//! | 45 | `InfoAsk` | nothing; answered by `Info` |
//! | 46 | `InfoSet` | a field of the map's info set: its name (`Session::info_fields`'), its value as text; answered by `Info`, `Map`, `State` |
//! | 47 | `SoundFiles` | nothing; answered by `SoundFiles`: the game's and the map's sound files |
//! | 48 | `MapName` | the script's name of what's on the map, for a trigger's parameter: its kind (`unit`, `item`, `destructable`, `rect`, `camerasetup`), `i32` a camera's index (-1: by the ray), the ray, a pose (as `Pick`'s); answered by `MapName` |
//! | 49 | `MapFind` | what a name of the map's script is (`gg_unit_hfoo_0012`, `gg_rct_Spawn` ...): the name; answered by `MapFound` |
//! | 50 | `Copy` | things copied (the editor keeps them, so a cut's delete after it doesn't lose them): a list of (`u8` file, `u32` index); `u8` with a block of the ground (`block::Area`), then its cells (`u32` left, bottom, right, top), `u8` its parts (`block::part`); answered by `State` |
//! | 51 | `Paste` | what's copied placed anew (the ground on whole cells, turned by quarters), their middle where a ray meets the ground: the ray, `u8` how they meet what's there (`Place`'s), `f32` radians all turned around their middle (each its facing too: the stamp brush); answered as `Place` is, then `Pasted` |
//! | 52 | `GroupMove` | things moved together by a drag: `u8` its first, the things (as `Copy`'s), the ray, `u8` how they meet what's there (`Place`'s), `u8` by the grid (what has no footprint: steps of 64); answered as `Place` is |
//! | 64 | `PlaceSpot` | what a thing would cover where the mouse is: `u8` how it meets what's there, `u8` kind, its type id, its brush, the ray (as `Place`'s); answered by `Spot` |
//! | 70 | `BrushEdit` | a brush saved changed (`brushes.bni`): `u8` op (0 new, 1 set, 2 deleted, 3 up, 4 down), `u32` the brush, a name, `u32` count of its settings (each a key, a value); answered by `Brushes` and `State` |
//! | 71 | `ModelAsk` | a model's file to be looked at (the object editor's window of the game's models): its path as a field names it; answered by `ModelShown` |
//! | 69 | `GhostAsk` | the Place tool's type picked: `u8` kind (0 doodad, 1 destructable, 2 unit, 3 item), its id, `u32` player, its brush (as `Place`'s); answered by `Ghost` |
//! | 68 | `SymmetryEdit` | a symmetry area changed (`symmetry.bni`): `u8` op (0 new, 1 set, 2 deleted, 3 up, 4 down), `u32` the area, a name, `u8` kind, `u8` on, `u32` ×4 its box; answered by `Symmetry` and `State` |
//! | 67 | `HistoryGo` | the history window's click: `u8` 1 redo (0 undo), `u32` steps; answered as undo is, each step |
//! | 65 | `GroupEdit` | a group of things changed (`groups`): `u8` what (0 a new one of the things, named; 1 the things added to group `u32`; 2 taken out of it; 3 it renamed; 4 it deleted, its things left as they are), `u32` the group, a name, the things; answered by `Groups` and `State` |
//! | 66 | `Command` | commands for an assistant (`commands`): `u32` an id, the commands as JSON text; answered by what they changed, then `Answer` |
//! | 63 | `GroupShift` | things shifted by numbers: `u8` a typing's first (the next ones are in its undo), the things, `f32` x, y, z (the game's units; z a doodad's only), `f32` radians turned, `u8` turned and scaled around their common centre (else each in place), `f32` x, y, z the times a doodad's scale is, `f32` the times a destructable's one; each from where they were at the first; answered the same |
//! | 54 | `GroupDelete` | things taken away: the things; answered the same |
//! | 57 | `ObjectExport` | `u8` kind, a path on disk: the kind's object data written there; answered by `State` |
//! | 60 | `NewMap` | a new map's files made in a root (a folder, or a map that exists): its path, `u32` width and height in cells, the tileset's letter, the ground tile it's of; answered as `Reload` |
//! | 59 | `SaveInto` | the files a `Save` found in none of the roots (`Missing`) saved into this root (a path: a folder or a map); answered as `Save` |
//! | 58 | `ObjectImport` | `u8` kind, a path on disk: object data read from there in place of the kind's; answered by `ObjectList` and `State` |
//! | 61 | `PathingExport` | a path on disk: `war3map.wpm` written there as a PNG picture (red no walking, green no flying, blue no building, north up), or as `.wpm`; answered by `State` |
//! | 62 | `PathingImport` | a path on disk: pathing read from a picture of the map's pathing size (or `.wpm`) onto `war3map.wpm`; answered by `Overlays` and `State` |
//! | 55 | `ConstantsAsk` | `u8` which (0 the gameplay constants, 1 the game interface: `constants::BOOKS`); answered by `Constants` |
//! | 56 | `ConstantSet` | `u8` which, a field's id (`custom`: 1 the map's own, 0 the game's), its value; answered by `Constants` and `State` |
//! | 22 | `TilePathing` | the tile pather's: `u8` a tile's index in the terrain's list, `u8` what it forbids (`wpm` flags: 2 walking, 4 flying, 8 building); answered by `Overlays` and `State` |
//! | 12 | `Icons` | the icons of types the page shows: a list of (`u8` kind, id; kind 255: id a texture's path); answered by `Icons` |
//!
//! Editor → page:
//!
//! | kind | message | body |
//! |------|---------|------|
//! | 128 | `Map`   | the map open: see [`MapInfo`] |
//! | 129 | `Error` | a message: the map can't be opened, or a frame was malformed |
//! | 130 | `Terrain` | the terrain as it's drawn: see [`TerrainMsg`] |
//! | 131 | `Ground` | the ground textures' layers: see [`GroundMsg`] |
//! | 132 | `Water` | the water: see [`WaterMsg`] |
//! | 133 | `Cliffs` | the cliffs and ramps: see [`CliffsMsg`] |
//! | 134 | `Objects` | what's placed: see [`ObjectsMsg`] |
//! | 135 | `Picked` | what a `Pick` meets: see [`PickedMsg`] |
//! | 136 | `Overlays` | pathing, regions, bounds, cameras, minimap: see [`OverlaysMsg`] |
//! | 137 | `Palette` | the terrain palette: see [`PaletteMsg`] |
//! | 138 | `State` | the edits' state: see [`StateMsg`] |
//! | 139 | `Instances` | where every model stands: a list, a model each, of its instances (`f32` array, `placed::INSTANCE` each) |
//! | 140 | `ObjectPalette` | a list of types to place: see [`ObjectEntry`] |
//! | 142 | `Follow` | the pieces that have a text form and where their files are: a list of (name, path); the extension sends their documents' texts |
//! | 143 | `TextOut` | a piece's text form as the editor changed it: path, text; the extension puts it in the open document |
//! | 144 | `SaveDocs` | the documents VS Code saves (their paths), the rest the editor saved |
//! | 146 | `MapSettings` | the map's size, tiles, the game's tiles: see [`MapSettingsMsg`] |
//! | 173 | `Sky` | the model of the sky the map's script sets (`sky`), placed: `Objects`' form, then its own light through the day (an array: `light`'s samples); no models: none |
//! | 145 | `Light` | the light through the day, the shadows, the fog: see [`LightMsg`] |
//! | 147 | `Thing` | a thing's fields: `u8` file, `u32` index, a list of (name, `f32` value), a list of (name, its text: `items`, `abilities`, `drops`); none for no such thing; `u8` 1 and its frame of handles' (`ThingFrame`): `u32` of how many things, `f32` the least each way, the most, `u8` whether it stands on the grid, `u8` whether it turns; 0 without |
//! | 148 | `Sounds` | the map's sounds: a list of (name, file, EAX label, `u32` flags, `f32` array of `w3s_rs::Sound::numbers`' 16) |
//! | 149 | `SoundData` | a sound file: its path, its bytes (an array of `u8`), why not (empty: found) |
//! | 150 | `ObjectList` | a kind's objects: see [`ObjectListMsg`] |
//! | 151 | `ObjectFields` | an object's fields: see [`ObjectFieldsMsg`] |
//! | 152 | `ObjectEnums` | the field types World Editor offers values of: a list of (type, `u8` a list of them, a list of (the stored text, its name)); before the first `ObjectList` |
//! | 155 | `Info` | the map's info: a list of (field, its value as text): `Session::info_fields` |
//! | 156 | `SoundFiles` | the sound files of the game's and the map's layers (`.wav`, `.mp3`, `.flac`, `.ogg`): a list of names, sorted, each with a `u8`: 1 the map's own (one of its roots gives it) |
//! | 157 | `MapName` | its kind, the name (`gg_unit_hfoo_0012`, `gg_rct_Spawn` ...; empty: none), what was picked or why none |
//! | 158 | `MapFound` | the name, `u8` what it is (0 nothing, 1 a thing placed, 2 a region, 3 a camera), `u8` a thing's file, `u32` its index (or the region's, the camera's), `f32` where (the game's units, x, y, z), what it is in words or why nothing |
//! | 161 | `Missing` | what isn't in the map's roots: a list of (what, value): `open` and a file the map can't be opened without (none: it has no root), `save` and a file a `Save` found in none of them (kept unsaved: `SaveInto` puts it in one), `root` and each root, first first; for `open`, `tileset` and each tileset a new map may be of (`newmap::tilesets`): its letter, name and its ground tiles' ids and names, tab-separated |
//! | 160 | `Constants` | the gameplay constants or the game interface: `u8` which, `u8` the map's own (`war3mapMisc.txt`, `war3mapSkin.txt`), a list of (id, name, key, type, value, the game's value, min, max), all text |
//! | 162 | `Footprints` | what's placed having changed (a drag: when it's done): the pathing and the destructables' as `Overlays` has them |
//! | 163 | `Spot` | what a thing would cover: see [`SpotMsg`] |
//! | 164 | `Groups` | the groups of things (`groups`), as they are now: a list of (name, the things there: a list of (`u8` file, `u32` index), `u32` how many of its are deleted); after `Map` and every change to what's placed |
//! | 169 | `Brushes` | the brushes saved (`u32` count; each a name, `u32` count of its settings, each a key, a value): on opening and after each change |
//! | 170 | `TerrainPart` | a brush's: corner `u32` x, y, then `Terrain`'s form for the part from there on (its tiles those all in it); the rest as it was |
//! | 171 | `CliffsPart` | a brush's: `Cliffs`' form without textures, only the models placed otherwise than before; one told already by its path and places alone |
//! | 172 | `InstancesPart` | a brush's: `u32` count of the things raised or lowered with the ground; each `u32` model, instance, `f32` height, lean about y, about x |
//! | 168 | `Ghost` | the Place tool's type under the mouse: `u32` its model (`u32::MAX`: none; its model told before by `Objects`), its instance at (0, 0, 0) (`u32` bytes, `f32`s), where the brush puts each from the mouse (`u32` bytes, `f32` x, y in the game's units), `u32` the type's variations, `f32` ×2 what a random scale is between (both 1: it isn't scaled so) |
//! | 175 | `ModelShown` | the path `ModelAsk` named, `u32` its model (`u32::MAX`: it can't be read; told before by `Objects`) |
//! | 167 | `Symmetry` | the symmetry's areas (`u32` count; each a name, `u8` kind 0 left and right, 1 top and bottom, 2 the four quarters, `u8` on, `u32` ×4 its box: the grid's corners left, bottom, right, top), their lines (`u32` bytes, `f32`s, `overlays::POINT` a point), the pairs that overlap (`u32` count, `u32` pairs): on opening and after each change |
//! | 166 | `History` | the steps undo goes back through, then redo's, the next of each first (`u32` count, names): after every change of them |
//! | 165 | `Answer` | a `Command`'s answers: `u32` its id, JSON text (a list, a `{ok}` or `{error}` a command); the extension gives it to who asked, not to the page |
//! | 159 | `Pasted` | the things a `Paste` made: a list of (`u8` file, `u32` index) |
//! | 141 | `Icons` | a list of (`u8` kind, id, `u32` width, height, RGBA; 0 by 0 for none) |
//!
//! After an edit the terrain's messages come again: `Cliffs` with no
//! textures keeps the ones the page has. `Objects` adds models and
//! textures to the page's (from `first_model`, `first_texture`; 0: all
//! anew); `Instances` says where each model stands, every time.
//!
//! `Hello` is answered by `Map`, then `Ground`, `Water` and `Cliffs`
//! (what the terrain's layers index, and what stands on it), then
//! `Terrain`, then `Objects`, `Overlays`, `Palette` and `State`.

use std::io::{self, Read};

pub use wc3_server::protocol::{HEADER, MAX_BODY};

pub(crate) mod kind {
    pub const HELLO: u8 = 1;
    pub const PICK: u8 = 2;
    pub const BRUSH: u8 = 3;
    pub const STROKE_END: u8 = 4;
    pub const UNDO: u8 = 5;
    pub const REDO: u8 = 6;
    pub const SAVE: u8 = 7;
    pub const PALETTE: u8 = 137;
    pub const STATE: u8 = 138;
    pub const PLACE: u8 = 8;
    pub const MOVE: u8 = 9;
    pub const ROTATE: u8 = 10;
    pub const DELETE: u8 = 11;
    pub const INSTANCES: u8 = 139;
    pub const OBJECT_PALETTE: u8 = 140;
    pub const ICONS: u8 = 12;
    pub const REGION: u8 = 13;
    pub const REGION_RENAME: u8 = 14;
    pub const REGION_DELETE: u8 = 15;
    pub const RELOAD: u8 = 16;
    pub const TEXT: u8 = 17;
    pub const TEXT_CLOSED: u8 = 18;
    pub const MAP_ASK: u8 = 19;
    pub const RESIZE: u8 = 20;
    pub const TILES: u8 = 21;
    pub const TILE_PATHING: u8 = 22;
    pub const CAMERA: u8 = 23;
    pub const CAMERA_VIEW: u8 = 24;
    pub const CAMERA_RENAME: u8 = 25;
    pub const CAMERA_DELETE: u8 = 26;
    pub const CAMERA_SET: u8 = 27;
    pub const THING_ASK: u8 = 28;
    pub const THING_SET: u8 = 29;
    pub const THING: u8 = 147;
    pub const SOUND_NEW: u8 = 30;
    pub const SOUND_SET: u8 = 31;
    pub const SOUND_DELETE: u8 = 32;
    pub const SOUND_PLAY: u8 = 33;
    pub const SOUNDS: u8 = 148;
    pub const SOUND_DATA: u8 = 149;
    pub const OBJECT_LIST: u8 = 34;
    pub const OBJECT_ASK: u8 = 35;
    pub const OBJECT_SET: u8 = 36;
    pub const OBJECT_NEW: u8 = 37;
    pub const OBJECT_DELETE: u8 = 38;
    pub const THING_SET_TEXT: u8 = 39;
    pub const INFO_ASK: u8 = 45;
    pub const INFO_SET: u8 = 46;
    pub const INFO: u8 = 155;
    pub const SOUND_FILES_ASK: u8 = 47;
    pub const SOUND_FILES: u8 = 156;
    pub const MAP_NAME_ASK: u8 = 48;
    pub const MAP_NAME: u8 = 157;
    pub const MAP_FIND: u8 = 49;
    pub const COPY: u8 = 50;
    pub const PASTE: u8 = 51;
    pub const GROUP_MOVE: u8 = 52;
    pub const GROUP_DELETE: u8 = 54;
    pub const GROUP_SHIFT: u8 = 63;
    pub const CONSTANTS_ASK: u8 = 55;
    pub const CONSTANT_SET: u8 = 56;
    pub const CONSTANTS: u8 = 160;
    pub const OBJECT_EXPORT: u8 = 57;
    pub const OBJECT_IMPORT: u8 = 58;
    pub const SAVE_INTO: u8 = 59;
    pub const NEW_MAP: u8 = 60;
    pub const PATHING_EXPORT: u8 = 61;
    pub const PATHING_IMPORT: u8 = 62;
    pub const PLACE_SPOT: u8 = 64;
    pub const GROUP_EDIT: u8 = 65;
    pub const GROUPS: u8 = 164;
    pub const COMMAND: u8 = 66;
    pub const ANSWER: u8 = 165;
    pub const HISTORY_GO: u8 = 67;
    pub const HISTORY: u8 = 166;
    pub const SYMMETRY_EDIT: u8 = 68;
    pub const SYMMETRY: u8 = 167;
    pub const GHOST_ASK: u8 = 69;
    pub const GHOST: u8 = 168;
    pub const MODEL_ASK: u8 = 71;
    pub const MODEL_SHOWN: u8 = 175;
    pub const BRUSH_EDIT: u8 = 70;
    pub const BRUSHES: u8 = 169;
    pub const TERRAIN_PART: u8 = 170;
    pub const CLIFFS_PART: u8 = 171;
    pub const INSTANCES_PART: u8 = 172;
    pub const FOOTPRINTS: u8 = 162;
    pub const SPOT: u8 = 163;
    pub const MISSING: u8 = 161;
    pub const PASTED: u8 = 159;
    pub const MAP_FOUND: u8 = 158;
    pub const OBJECT_LIST_ANSWER: u8 = 150;
    pub const OBJECT_FIELDS: u8 = 151;
    pub const OBJECT_ENUMS: u8 = 152;
    pub const FOLLOW: u8 = 142;
    pub const TEXT_OUT: u8 = 143;
    pub const SAVE_DOCS: u8 = 144;
    pub const LIGHT: u8 = 145;
    pub const SKY: u8 = 173;
    pub const SHADES: u8 = 174;
    pub const MAP_SETTINGS: u8 = 146;
    pub const ICONS_ANSWER: u8 = 141;
    pub const OBJECTS: u8 = 134;
    pub const PICKED: u8 = 135;
    pub const OVERLAYS: u8 = 136;
    pub const MAP: u8 = 128;
    pub const ERROR: u8 = 129;
    pub const TERRAIN: u8 = 130;
    pub const GROUND: u8 = 131;
    pub const WATER: u8 = 132;
    pub const CLIFFS: u8 = 133;
}

/// Page → editor.
#[derive(Debug, Clone, PartialEq)]
pub enum ClientMsg {
    /// Kind 1.
    Hello,
    /// Kind 2.
    Pick { origin: [f32; 3], dir: [f32; 3], helpers: bool, after: Option<(u8, u32)>, pose: crate::placed::Pose, kinds: u8 },
    /// Kind 3.
    Brush { start: bool, origin: [f32; 3], dir: [f32; 3], brush: crate::edit::Brush },
    /// Kind 4.
    StrokeEnd,
    /// Kind 5.
    Undo,
    /// Kind 6.
    Redo,
    /// Kind 7.
    Save,
    /// Kind 8.
    Place { start: bool, meet: crate::pathing::Meet, kind: u8, id: String, player: u32, random: u8, spread: crate::spread::Spread, origin: [f32; 3], dir: [f32; 3] },
    /// Kind 9.
    Move { start: bool, file: u8, index: u32, origin: [f32; 3], dir: [f32; 3] },
    /// Kind 10.
    Rotate { file: u8, index: u32, delta: f32 },
    /// Kind 11.
    Delete { file: u8, index: u32 },
    /// Kind 12.
    Icons(Vec<(u8, String)>),
    /// Kind 13.
    Region { start: bool, mode: u8, index: i32, from: ([f32; 3], [f32; 3]), to: ([f32; 3], [f32; 3]) },
    /// Kind 14.
    RegionRename { index: u32, name: String },
    /// Kind 15.
    RegionDelete { index: u32 },
    /// Kind 16.
    Reload,
    /// Kind 17.
    Text { path: String, text: String },
    /// Kind 18.
    TextClosed { path: String },
    /// Kind 19.
    MapAsk,
    /// Kind 20.
    Resize { sides: crate::resize::Sides, margins: Option<[i32; 4]> },
    /// Kind 21.
    Tiles { ids: Vec<String>, to: Vec<u8>, tileset: u8 },
    /// Kind 22.
    TilePathing { index: u8, forbids: u8 },
    /// Kind 23.
    Camera { start: bool, index: u32, origin: [f32; 3], dir: [f32; 3] },
    /// Kind 24: `view` the point looked at (three), distance, horizontal,
    /// vertical, field of view, roll.
    CameraView { index: i32, view: [f32; 8] },
    /// Kind 25.
    CameraRename { index: u32, name: String },
    /// Kind 26.
    CameraDelete { index: u32 },
    /// Kind 27.
    CameraSet { index: u32, field: String, value: f32 },
    /// Kind 28.
    ThingAsk { things: Vec<(u8, u32)> },
    /// Kind 29.
    ThingSet { things: Vec<(u8, u32)>, field: String, value: f32 },
    /// Kind 30.
    SoundNew { file: String },
    /// Kind 31.
    SoundSet { index: u32, field: String, value: String },
    /// Kind 32.
    SoundDelete { index: u32 },
    /// Kind 33.
    SoundPlay { file: String },
    /// Kind 47.
    SoundFiles,
    /// Kind 49.
    MapFind { name: String },
    /// Kind 50: the things (file, index).
    Copy { things: Vec<(u8, u32)>, area: Option<crate::block::Area> },
    /// Kind 51.
    Paste { origin: [f32; 3], dir: [f32; 3], meet: crate::pathing::Meet, turn: f32 },
    /// Kind 64.
    PlaceSpot { meet: crate::pathing::Meet, kind: u8, id: String, spread: crate::spread::Spread, origin: [f32; 3], dir: [f32; 3] },
    /// Kind 52.
    GroupMove { start: bool, things: Vec<(u8, u32)>, origin: [f32; 3], dir: [f32; 3], meet: crate::pathing::Meet, snap: bool },
    /// Kind 53.
    GroupShift { start: bool, things: Vec<(u8, u32)>, by: [f32; 3], turn: f32, around: bool, scale: [f32; 3], one: f32 },
    /// Kind 54.
    GroupDelete { things: Vec<(u8, u32)> },
    /// Kind 66.
    Command { id: u32, json: String },
    /// Kind 65.
    GroupEdit { op: u8, group: u32, name: String, things: Vec<(u8, u32)> },
    /// Kind 67.
    HistoryGo { redo: bool, steps: u32 },
    /// Kind 69.
    GhostAsk { kind: u8, id: String, player: u32, spread: crate::spread::Spread },
    BrushEdit { op: u8, index: u32, name: String, fields: Vec<(String, String)> },
    ModelAsk { path: String },
    /// Kind 68.
    SymmetryEdit { op: u8, index: u32, name: String, kind: u8, on: bool, cells: [i32; 4] },
    /// Kind 57.
    ObjectExport { kind: u8, path: String },
    /// Kind 58.
    ObjectImport { kind: u8, path: String },
    /// Kind 55.
    ConstantsAsk { book: u8 },
    /// Kind 56.
    ConstantSet { book: u8, id: String, value: String },
    /// Kind 48.
    MapName { kind: String, index: i32, origin: [f32; 3], dir: [f32; 3], pose: crate::placed::Pose },
    /// Kind 45.
    InfoAsk,
    /// Kind 46.
    InfoSet { field: String, value: String },
    /// Kind 39.
    ThingSetText { things: Vec<(u8, u32)>, field: String, value: String },
    /// Kind 34.
    ObjectList { kind: u8 },
    /// Kind 35.
    ObjectAsk { kind: u8, id: String },
    /// Kind 36.
    ObjectSet { kind: u8, id: String, field: String, level: u32, column: u32, value: String },
    /// Kind 37.
    ObjectNew { kind: u8, base: String },
    /// Kind 38.
    ObjectDelete { kind: u8, id: String },
    /// Kind 59.
    SaveInto { root: String },
    /// Kind 60.
    NewMap { root: String, width: u32, height: u32, tileset: String, fill: String },
    /// Kind 61.
    PathingExport { path: String },
    /// Kind 62.
    PathingImport { path: String },
}

/// A tile the tile setter offers: its id, name, tileset's letter (its
/// id's first), `u8` whether it's under a cliff type, `u8` what it
/// forbids (`wpm` flags).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct TileEntry {
    pub id: String,
    pub name: String,
    pub cliff: bool,
    pub pathing: u8,
}

/// Kind 146's body: `u32` the terrain's points across and up, `u8` the
/// map has a `war3map.w3i`, `i32` its playable area's margins (left,
/// right, bottom, top), the tileset's letter, `u32` the most tiles the
/// terrain has room for, a list of tilesets (letter, name), the map's
/// tiles (ids, in order), every tile of the game's ([`TileEntry`]).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct MapSettingsMsg {
    pub width: u32,
    pub height: u32,
    pub info: bool,
    pub margins: [i32; 4],
    pub tileset: String,
    pub max_tiles: u32,
    pub tilesets: Vec<(String, String)>,
    pub map_tiles: Vec<String>,
    pub tiles: Vec<TileEntry>,
}

/// What the page is told of the map: kind 128's body, in this order.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct MapInfo {
    /// The project's folder.
    pub project: String,
    /// The map's name (`war3map.w3i`, its `TRIGSTR_` resolved by
    /// `war3map.wts`), and its author.
    pub name: String,
    pub author: String,
    /// The terrain's points across and up (`war3map.w3e`): one more than
    /// its cells.
    pub width: u32,
    pub height: u32,
    /// The tileset's letter (`L`) and its name from the game's files.
    pub tileset: String,
    pub tileset_name: String,
    /// What was read with a problem, said and gone past.
    pub notes: Vec<String>,
}

/// Kind 130's body, in this order: `u32` width and height (corners),
/// `f32` x and y of corner (0, 0); arrays, a corner each: `f32` final
/// heights, `f32` ground heights, `f32` water levels, `u8` flags
/// (`terrain::corner`); a tile each: `u32` ground layers, four per tile
/// (`terrain::Draw::tiles`), `u8` flags (`terrain::tile`).
pub type TerrainMsg = crate::terrain::Draw;

/// Kind 131's body: `u32` cell size, `u32` layer count, a list of the
/// textures (id, path, `u32` first layer, `u32` layers, `u8` extended,
/// error), then the layers' RGBA (an array).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct GroundMsg {
    pub textures: Vec<crate::textures::GroundTexture>,
    pub layers: crate::textures::Layers,
}

/// Kind 132's body: `f32` frames a second, four RGBA colours (shallow
/// least and most, deep least and most: 16 `u8`), `u32` frame size,
/// `u32` frames, the frames' RGBA (an array), error (what's missing).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct WaterMsg {
    pub rate: f32,
    pub colors: [[u8; 4]; 4],
    pub frames: crate::textures::Layers,
    pub error: String,
}

/// Kind 133's body: the cliff textures, `u32` size, `u32` count, their
/// RGBA (an array), a list of (path, error); then a list of the models:
/// path, `f32` positions (three a vertex, the model's units), `f32`
/// texture coordinates (two), `f32` normals (three), `u16` triangles
/// (three indices each), `f32` where each stands (four: tile x, tile y,
/// layer, texture), error; then notes (the models the game hasn't).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct CliffsMsg {
    pub textures: crate::textures::Layers,
    pub texture_paths: Vec<(String, String)>,
    pub meshes: Vec<crate::cliffs::Mesh>,
    pub notes: Vec<String>,
}

/// Kind 134's body: `u32` first texture, `u32` first model (where these
/// go in the page's lists), a list of textures (path, `u32` width, height, RGBA
/// array, error), a list of models (path, `f32` box min x, y, z, max x,
/// y, z, a list of geosets: `f32` positions, normals, texture
/// coordinates, `u16` triangles, a list of layers: `i32` texture
/// (`placed::texture`), `u32` filter mode, `u32` shading, `f32` alpha,
/// `u8` HD, `i32` its normal, ORM, emissive and team colour textures;
/// the vertices' bones and weights, 8 bytes each (none when no bone is
/// baked), `u32` its index in the model, `f32` tangents (4 a vertex;
/// none without them); then `f32` instances, `placed::INSTANCE` each; error;
/// its animation, `u32` bones, `u32` geosets, `u32` frames, `f32` frames
/// a second, `f32` a row a frame (`anim::BONE` a bone, then 4 a geoset:
/// its colour and alpha), 0 frames when nothing is animated; a list of
/// its particle emitters, each `f32` arrays of its parameters (16), its
/// segments (15), its head's cells (6), its tail's (6), `i32` texture,
/// `f32` frames a second, its frames (`particles::FRAME` each); a list
/// of its ribbons, each `f32` arrays of its parameters (8), its colour
/// (3), `i32` texture, `f32` frames a second, its frames
/// (`particles::RIBBON_FRAME` each); a list of its lights, each `f32`
/// frames a second, its frames (`lights::LIGHT_FRAME` each)), notes.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct ObjectsMsg {
    pub first_texture: u32,
    pub first_model: u32,
    pub textures: Vec<crate::placed::Texture>,
    pub models: Vec<crate::placed::Model>,
    pub notes: Vec<String>,
}

/// A gameplay constant (kind 160): its id, name (World Editor's), key,
/// type, its value as the map has it (its own, else the game's), the
/// game's, its limits (empty: none).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct ConstantMsg {
    pub id: String,
    pub name: String,
    pub key: String,
    pub ty: String,
    pub value: String,
    pub game: String,
    pub min: String,
    pub max: String,
}

/// Kind 135's body: `u8` found (a thing), `u32` model, `u32` instance,
/// `u8` its file (0 `war3map.doo`, 1 `war3mapUnits.doo`), `u32` its index
/// there, `i32` the region over the point (the last of those, -1 none),
/// what it is (a line to show: the thing, else the ground's point
/// and its regions); `u8` on the ground, its point `f32` x, y, z (cells,
/// layers).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct PickedMsg {
    pub found: bool,
    pub model: u32,
    pub instance: u32,
    pub file: u8,
    pub index: u32,
    pub region: Option<u32>,
    pub text: String,
    pub ground: Option<[f32; 3]>,
    /// Which of the things there it is (from 1), and how many there are.
    pub nth: u32,
    pub count: u32,
}

/// Kind 150's body: `u8` the kind (`objdata::KINDS`), its objects: a list
/// of (id, name, group, `u8` 0 the game's, 1 changed, 2 the map's own,
/// its icon's path or empty, its race as the tables have it or empty),
/// the game's in its table's order, then the map's.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct ObjectListMsg {
    pub kind: u8,
    pub objects: Vec<(String, String, String, u8, String, String)>,
}

/// `ObjectList`'s kinds that aren't objects: the models and the textures
/// of the map's `assets.bni`.
pub const ASSET_MODELS: u8 = 100;
pub const ASSET_TEXTURES: u8 = 101;
/// And the game's own models and icons ([`gallery`](crate::gallery)).
pub const GAME_MODELS: u8 = 102;
pub const GAME_ICONS: u8 = 103;

/// Kind 151's body: `u8` the kind, the object's id, the id of the one
/// it's based on (its own for the game's), its name, `u32` its levels,
/// its fields (none: no such object): a list of [`FieldRow`].
#[derive(Debug, Clone, PartialEq, Default)]
pub struct ObjectFieldsMsg {
    pub kind: u8,
    pub id: String,
    pub base: String,
    pub name: String,
    pub levels: u32,
    pub fields: Vec<FieldRow>,
}

/// A field of an object at a level: its id, World Editor's name, its
/// category, its metadata type, `u32` level (0: none), `u32` data column,
/// its value as text, the game's, `u8` changed by the map, what the
/// value names (an id list's objects' names).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct FieldRow {
    pub field: String,
    pub name: String,
    pub category: String,
    pub ty: String,
    pub level: u32,
    pub column: u32,
    pub value: String,
    pub default: String,
    pub changed: bool,
    /// What its value names, shown beside it: an id list's objects
    /// (`Holy Light, Devotion Aura`); empty for none.
    pub hint: String,
}

/// Kind 147's body: a thing placed (`file` 0 `war3map.doo`, 1
/// `war3mapUnits.doo`, its `index` there) and its fields as the panel
/// shows them (`Session::thing`); none for no such thing.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct ThingMsg {
    pub file: u8,
    pub index: u32,
    pub fields: Vec<(String, f32)>,
    /// Its lists as text (`Session::thing`'s: `items`, `abilities`,
    /// `drops`).
    pub texts: Vec<(String, String)>,
    pub frame: Option<ThingFrame>,
}

/// What the page's frame of handles may do with the things picked.
#[derive(Debug, Clone, PartialEq)]
pub struct ThingFrame {
    /// How many it's of.
    pub count: u32,
    /// One: its scale is drawn within these (`placed::scale_limits`), each
    /// way. Several: the times all of them may be scaled and stay within
    /// theirs.
    pub low: [f32; 3],
    pub high: [f32; 3],
    /// One with a footprint: scaled where it stands, not moved off the grid.
    pub on_grid: bool,
    /// The facing of one of them at least isn't fixed.
    pub turns: bool,
}

/// Kind 136's body: the pathing (`u32` width, height, a byte a cell, an
/// array), the destructables' (the same; 1 a walkable one's deck,
/// `pathing::DECK`; 16 a building's footprint, 32 a doodad's or a
/// destructable's), the regions' picture (`u32` width, height, RGBA), a list of
/// regions (name, `f32` left, bottom, right, top, `u8` r, g, b), lines of
/// the bounds and of the cameras (`f32`, `overlays::POINT` a point), a
/// list of cameras (name, `f32` target x, y, z, eye x, y, z, rotation, angle of attack, distance, field of view, height, roll), the
/// minimap (`u32` width, height, RGBA, north up), notes.
pub type OverlaysMsg = crate::overlays::Overlays;

/// Kind 163's body: the pathing cells a thing would cover where the mouse
/// is: `u32` left, bottom, width, height (0: it has no footprint), a byte
/// each (1 covered, 2 covered by one of a brush's that has no room), why it
/// can't stand there, none of the brush's (empty: it can).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct SpotMsg {
    pub x: u32,
    pub y: u32,
    pub width: u32,
    pub height: u32,
    pub cells: Vec<u8>,
    pub why: String,
}

/// A palette's entry: id, name, a picture (`u32` width, height, RGBA),
/// then a list of pictures, one a variation (a ground's: the cell of its
/// texture a whole tile of that variation shows; a cliff's: [`cliffs::pictures`](crate::cliffs::pictures)).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct PaletteEntry {
    pub id: String,
    pub name: String,
    pub icon: crate::textures::Icon,
    pub variations: Vec<crate::textures::Icon>,
}

/// Kind 137's body: a list of ground textures, a list of cliff types
/// (their order the terrain's: a brush's `cliff`), each a [`PaletteEntry`].
#[derive(Debug, Clone, PartialEq, Default)]
pub struct PaletteMsg {
    pub grounds: Vec<PaletteEntry>,
    pub cliffs: Vec<PaletteEntry>,
}

/// Kind 138's body: `u8` unsaved changes, `u8` can undo, `u8` can redo,
/// a message (what a save or a brush said; empty for none).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct StateMsg {
    pub dirty: bool,
    pub undo: bool,
    pub redo: bool,
    pub message: String,
}

/// A type to place (kind 140's list): `u8` kind (0 doodad, 1
/// destructable, 2 unit, 3 item), id, name, group, `u8` the map's own.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct ObjectEntry {
    pub kind: u8,
    pub id: String,
    pub name: String,
    pub group: String,
    pub custom: bool,
    /// One World Editor's palette hides (`Placeable In Editor` off).
    pub hidden: bool,
}

/// A type's icon (kind 141's list).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct IconEntry {
    pub kind: u8,
    pub id: String,
    pub icon: crate::textures::Icon,
}

/// Kind 145's body: the ground's light through the day (`f32` array,
/// `light::SAMPLE` a time, `light::SAMPLES` times from midnight; empty
/// for the view's own), the things', the shadows (`u32` width, height,
/// a byte a cell, rows from the bottom: `war3map.shd`), the fog (`u8` on,
/// `i32` style, `f32` start, end, density, `u8` r, g, b, a), notes.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct LightMsg {
    pub terrain: Vec<f32>,
    pub units: Vec<f32>,
    pub shadows: crate::overlays::Grid,
    pub fog: Option<(i32, f32, f32, f32, [u8; 4])>,
    pub notes: Vec<String>,
}

/// A group of things (`Groups`): its name, its things there (file,
/// index), how many of its are deleted.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct GroupMsg {
    pub name: String,
    pub things: Vec<(u8, u32)>,
    pub missing: u32,
}

/// A brush saved (`Brushes`): its name, its settings (key, value).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct BrushMsg {
    pub name: String,
    pub fields: Vec<(String, String)>,
}

/// A symmetry area: its name, kind (0 left and right, 1 top and
/// bottom, 2 the four quarters), whether it's on, its box (the grid's
/// corners left, bottom, right, top).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct AreaMsg {
    pub name: String,
    pub kind: u8,
    pub on: bool,
    pub cells: [i32; 4],
}

/// Editor → page.
#[derive(Debug, Clone, PartialEq)]
pub enum ServerMsg {
    /// Kind 128.
    Map(MapInfo),
    /// Kind 129.
    Error { message: String },
    /// Kind 130.
    Terrain(TerrainMsg),
    /// Kind 131.
    Ground(GroundMsg),
    /// Kind 132.
    Water(WaterMsg),
    /// Kind 133.
    Cliffs(CliffsMsg),
    /// Kind 134.
    Objects(ObjectsMsg),
    /// Kind 135.
    Picked(PickedMsg),
    /// Kind 147.
    Thing(ThingMsg),
    /// Kind 148.
    Sounds(Vec<w3s_rs::Sound>),
    /// Kind 156.
    SoundFiles(Vec<(String, bool)>),
    /// Kind 158: the name, what it is (0 nothing, 1 a thing, 2 a region,
    /// 3 a camera), a thing's file, its index, where, said.
    MapFound { name: String, what: u8, file: u8, index: u32, at: [f32; 3], said: String },
    /// Kind 159: the things a paste made, each its file and index.
    Pasted(Vec<(u8, u32)>),
    /// Kind 164.
    Groups(Vec<GroupMsg>),
    /// Kind 165.
    Answer { id: u32, json: String },
    /// Kind 166: the steps undo goes back through and redo again, the
    /// next of each first.
    History { undo: Vec<String>, redo: Vec<String> },
    /// Kind 168: the Place tool's type under the mouse: its model (-1:
    /// none) and an instance of it at (0, 0, 0).
    Ghost { model: i32, floats: Vec<f32>, spots: Vec<f32>, variations: u32, scale: [f32; 2] },
    ModelShown { path: String, model: i32 },
    Brushes(Vec<BrushMsg>),
    /// Kind 167: the symmetry's areas, their lines on the ground
    /// (`overlays::POINT` floats a point), the pairs that overlap.
    Symmetry { areas: Vec<AreaMsg>, lines: Vec<f32>, overlaps: Vec<(u32, u32)> },
    /// Kind 162.
    Footprints { pathing: crate::overlays::Grid, destructables: crate::overlays::Grid },
    /// Kind 163.
    Spot(SpotMsg),
    /// Kind 160: whether the map has its own, each constant.
    Constants { book: u8, custom: bool, fields: Vec<ConstantMsg> },
    /// Kind 157.
    MapName { kind: String, name: String, said: String },
    /// Kind 155: each field and its value as text.
    Info(Vec<(String, String)>),
    /// Kind 150.
    ObjectList(ObjectListMsg),
    /// Kind 151.
    ObjectFields(ObjectFieldsMsg),
    /// Kind 152: each type, whether its value is a list, its values and
    /// their names.
    ObjectEnums(Vec<(String, bool, Vec<(String, String)>)>),
    /// Kind 149.
    SoundData { file: String, bytes: Vec<u8>, error: String },
    /// Kind 136.
    Overlays(OverlaysMsg),
    /// Kind 137.
    Palette(PaletteMsg),
    /// Kind 138.
    State(StateMsg),
    /// Kind 139.
    Instances(Vec<Vec<f32>>),
    /// Kind 170: the terrain from corner (`x`, `y`) on is `part` now, the
    /// rest as it was.
    TerrainPart { x: u32, y: u32, part: crate::terrain::Draw },
    /// Kind 171: `Cliffs`' form, only the models placed otherwise than
    /// before, by path; one the page has without its mesh. No textures.
    CliffsPart(CliffsMsg),
    /// Kind 172: things raised or lowered with the ground.
    InstancesPart(Vec<crate::placed::Moved>),
    /// Kind 140.
    ObjectPalette(Vec<ObjectEntry>),
    /// Kind 141.
    Icons(Vec<IconEntry>),
    /// Kind 142.
    Follow(Vec<(String, String)>),
    /// Kind 143.
    TextOut { path: String, text: String },
    /// Kind 144.
    SaveDocs(Vec<String>),
    /// Kind 145.
    Light(LightMsg),
    /// The shadows of what's placed (`crate::shades`): how many stamps
    /// cover each cell (`u32` width, height, a byte a cell), the colour
    /// of each byte of the fog (`u8` r, g, b, a, 256 of them), the pictures', the
    /// pictures laid (`f32`s, six each), the splats (nine each), the textures
    /// of both (`u8` 0: as they were; else `u32` size, count, the layers,
    /// twice).
    Shades(crate::shades::ShadesMsg),
    Sky(ObjectsMsg, Vec<f32>),
    /// Kind 146.
    MapSettings(MapSettingsMsg),
    /// Kind 161: (what, value) rows; see the table.
    Missing(Vec<(String, String)>),
}

/// A frame's body was shorter than its fields, or not UTF-8.
#[derive(Debug, Clone, PartialEq)]
pub struct DecodeError(pub String);

impl std::fmt::Display for DecodeError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "malformed message: {}", self.0)
    }
}

impl std::error::Error for DecodeError {}

/// Reads one frame: `Ok(None)` at a clean end of input (between frames).
pub fn read_frame(input: &mut impl Read) -> io::Result<Option<(u8, Vec<u8>)>> {
    wc3_server::protocol::read_frame(input)
}

/// A [`Pose`](crate::placed::Pose) read and written, as `Pick` has it.
/// A brush's shape: `u8` which, a drawn one's cells: `u8` n, n × n bytes
/// (rows from the south; n 0: none).
fn shape(r: &mut Reader) -> Result<(crate::edit::Shape, Vec<u8>), DecodeError> {
    let shape = crate::edit::Shape::from_byte(r.u8()?);
    let n = (r.u8()? as usize).min(crate::edit::MASK_MAX);
    Ok((shape, (0..n * n).map(|_| r.u8()).collect::<Result<_, _>>()?))
}

fn shape_out(w: &mut Writer, shape: crate::edit::Shape, mask: &[u8]) {
    w.u8(shape as u8);
    let n = (mask.len() as f64).sqrt() as usize;
    w.u8(n as u8);
    mask.iter().take(n * n).for_each(|b| w.u8(*b));
}

/// The placing brush written ([`spread`] reads it).
fn spread_out(w: &mut Writer, s: &crate::spread::Spread) {
    w.u8(s.size as u8);
    shape_out(w, s.shape, &s.mask);
    w.u8(s.variation.unwrap_or(u8::MAX));
}

/// The placing brush: `u8` size, its shape, `u8` the variation (255: by chance).
fn spread(r: &mut Reader) -> Result<crate::spread::Spread, DecodeError> {
    let size = (r.u8()? as u32).clamp(1, crate::spread::MOST);
    let (shape, mask) = shape(r)?;
    let variation = Some(r.u8()?).filter(|v| *v != u8::MAX);
    Ok(crate::spread::Spread { size, shape, mask, variation })
}

fn pose(r: &mut Reader) -> Result<crate::placed::Pose, DecodeError> {
    let (time, still) = (r.f32()?, r.u8()? != 0);
    let mut v = || Ok::<_, DecodeError>([r.f32()?, r.f32()?, r.f32()?]);
    Ok(crate::placed::Pose { time, still, right: v()?, up: v()?, forward: v()? })
}

fn write_pose(w: &mut Writer, p: &crate::placed::Pose) {
    w.f32(p.time);
    w.u8(p.still as u8);
    p.right.iter().chain(&p.up).chain(&p.forward).for_each(|v| w.f32(*v));
}

/// A terrain as `Terrain` and `TerrainPart` have it.
fn write_draw(w: &mut Writer, t: &crate::terrain::Draw) {
    w.u32(t.width);
    w.u32(t.height);
    w.f32(t.offset[0]);
    w.f32(t.offset[1]);
    w.f32s(&t.heights);
    w.f32s(&t.ground);
    w.f32s(&t.water);
    w.bytes(&t.corners);
    w.u32s(t.tiles.as_flattened());
    w.bytes(&t.tile_flags);
}

fn read_draw(r: &mut Reader) -> Result<crate::terrain::Draw, DecodeError> {
    Ok(crate::terrain::Draw {
        width: r.u32()?,
        height: r.u32()?,
        offset: [r.f32()?, r.f32()?],
        heights: r.f32s()?,
        ground: r.f32s()?,
        water: r.f32s()?,
        corners: r.bytes()?,
        tiles: r.u32s()?.chunks_exact(4).map(|c| [c[0], c[1], c[2], c[3]]).collect(),
        tile_flags: r.bytes()?,
    })
}

impl ClientMsg {
    /// Decodes a frame. `Ok(None)` for a kind this side doesn't know.
    pub fn decode(kind: u8, body: &[u8]) -> Result<Option<ClientMsg>, DecodeError> {
        let mut r = Reader { buf: body };
        Ok(match kind {
            kind::HELLO => Some(ClientMsg::Hello),
            kind::PICK => {
                let (origin, dir) = ([r.f32()?, r.f32()?, r.f32()?], [r.f32()?, r.f32()?, r.f32()?]);
                let (flags, file, index) = (r.u8()?, r.u8()?, r.u32()?);
                Some(ClientMsg::Pick { origin, dir, helpers: flags & 1 != 0, after: (flags & 2 != 0).then_some((file, index)), pose: pose(&mut r)?, kinds: r.u8()? })
            }
            kind::BRUSH => {
                let start = r.u8()? != 0;
                let tool = crate::edit::TOOLS.get(r.u8()? as usize).copied().ok_or_else(|| DecodeError("no such tool".into()))?;
                let origin = [r.f32()?, r.f32()?, r.f32()?];
                let dir = [r.f32()?, r.f32()?, r.f32()?];
                let (size, strength) = (r.f32()?, r.f32()?);
                let texture = r.string()?;
                let cliff = r.u32()? as i32;
                let flags = r.u8()?;
                let variation = r.u32()? as i32;
                let pull = r.u8()? != 0;
                let again = r.u8()? != 0;
                let (shape, mask) = shape(&mut r)?;
                let texture = parser_rs::bin::Rawcode::parse(&texture);
                Some(ClientMsg::Brush { start, origin, dir, brush: crate::edit::Brush { tool, size, strength, texture, cliff, flags, variation, pull, again, shape, mask } })
            }
            kind::STROKE_END => Some(ClientMsg::StrokeEnd),
            kind::UNDO => Some(ClientMsg::Undo),
            kind::REDO => Some(ClientMsg::Redo),
            kind::SAVE => Some(ClientMsg::Save),
            kind::PLACE => Some(ClientMsg::Place {
                start: r.u8()? != 0,
                meet: crate::pathing::Meet::from_byte(r.u8()?),
                kind: r.u8()?,
                id: r.string()?,
                player: r.u32()?,
                random: r.u8()?,
                spread: spread(&mut r)?,
                origin: [r.f32()?, r.f32()?, r.f32()?],
                dir: [r.f32()?, r.f32()?, r.f32()?],
            }),
            kind::MOVE => Some(ClientMsg::Move {
                start: r.u8()? != 0,
                file: r.u8()?,
                index: r.u32()?,
                origin: [r.f32()?, r.f32()?, r.f32()?],
                dir: [r.f32()?, r.f32()?, r.f32()?],
            }),
            kind::ROTATE => Some(ClientMsg::Rotate { file: r.u8()?, index: r.u32()?, delta: r.f32()? }),
            kind::DELETE => Some(ClientMsg::Delete { file: r.u8()?, index: r.u32()? }),
            kind::ICONS => Some(ClientMsg::Icons(r.list(|r| Ok((r.u8()?, r.string()?)))?)),
            kind::REGION => {
                let (start, mode, index) = (r.u8()? != 0, r.u8()?, r.u32()? as i32);
                let mut ray = || -> Result<([f32; 3], [f32; 3]), DecodeError> { Ok(([r.f32()?, r.f32()?, r.f32()?], [r.f32()?, r.f32()?, r.f32()?])) };
                let from = ray()?;
                let to = ray()?;
                Some(ClientMsg::Region { start, mode, index, from, to })
            }
            kind::REGION_RENAME => Some(ClientMsg::RegionRename { index: r.u32()?, name: r.string()? }),
            kind::REGION_DELETE => Some(ClientMsg::RegionDelete { index: r.u32()? }),
            kind::RELOAD => Some(ClientMsg::Reload),
            kind::TEXT => Some(ClientMsg::Text { path: r.string()?, text: r.string()? }),
            kind::TEXT_CLOSED => Some(ClientMsg::TextClosed { path: r.string()? }),
            kind::MAP_ASK => Some(ClientMsg::MapAsk),
            kind::RESIZE => {
                let sides = crate::resize::Sides { left: r.u32()? as i32, right: r.u32()? as i32, bottom: r.u32()? as i32, top: r.u32()? as i32 };
                let given = r.u8()? != 0;
                let margins = [r.u32()? as i32, r.u32()? as i32, r.u32()? as i32, r.u32()? as i32];
                Some(ClientMsg::Resize { sides, margins: given.then_some(margins) })
            }
            kind::TILES => Some(ClientMsg::Tiles { ids: r.list(|r| r.string())?, to: r.bytes()?, tileset: r.u8()? }),
            kind::TILE_PATHING => Some(ClientMsg::TilePathing { index: r.u8()?, forbids: r.u8()? }),
            kind::CAMERA => Some(ClientMsg::Camera {
                start: r.u8()? != 0,
                index: r.u32()?,
                origin: [r.f32()?, r.f32()?, r.f32()?],
                dir: [r.f32()?, r.f32()?, r.f32()?],
            }),
            kind::CAMERA_VIEW => {
                let index = r.u32()? as i32;
                let mut view = [0.0; 8];
                for v in &mut view {
                    *v = r.f32()?;
                }
                Some(ClientMsg::CameraView { index, view })
            }
            kind::CAMERA_RENAME => Some(ClientMsg::CameraRename { index: r.u32()?, name: r.string()? }),
            kind::CAMERA_DELETE => Some(ClientMsg::CameraDelete { index: r.u32()? }),
            kind::CAMERA_SET => Some(ClientMsg::CameraSet { index: r.u32()?, field: r.string()?, value: r.f32()? }),
            kind::SOUND_FILES_ASK => Some(ClientMsg::SoundFiles),
            kind::MAP_FIND => Some(ClientMsg::MapFind { name: r.string()? }),
            kind::COPY => Some(ClientMsg::Copy {
                things: r.things()?,
                area: match r.u8()? {
                    0 => None,
                    _ => Some(crate::block::Area { cells: [r.u32()? as i32, r.u32()? as i32, r.u32()? as i32, r.u32()? as i32], parts: r.u8()? }),
                },
            }),
            kind::GROUP_MOVE => Some(ClientMsg::GroupMove { start: r.u8()? != 0, things: r.things()?, origin: [r.f32()?, r.f32()?, r.f32()?], dir: [r.f32()?, r.f32()?, r.f32()?], meet: crate::pathing::Meet::from_byte(r.u8()?), snap: r.u8()? != 0 }),
            kind::GROUP_SHIFT => Some(ClientMsg::GroupShift { start: r.u8()? != 0, things: r.things()?, by: [r.f32()?, r.f32()?, r.f32()?], turn: r.f32()?, around: r.u8()? != 0, scale: [r.f32()?, r.f32()?, r.f32()?], one: r.f32()? }),
            kind::GROUP_DELETE => Some(ClientMsg::GroupDelete { things: r.things()? }),
            kind::CONSTANTS_ASK => Some(ClientMsg::ConstantsAsk { book: r.u8()? }),
            kind::OBJECT_EXPORT => Some(ClientMsg::ObjectExport { kind: r.u8()?, path: r.string()? }),
            kind::OBJECT_IMPORT => Some(ClientMsg::ObjectImport { kind: r.u8()?, path: r.string()? }),
            kind::CONSTANT_SET => Some(ClientMsg::ConstantSet { book: r.u8()?, id: r.string()?, value: r.string()? }),
            kind::PASTE => Some(ClientMsg::Paste { origin: [r.f32()?, r.f32()?, r.f32()?], dir: [r.f32()?, r.f32()?, r.f32()?], meet: crate::pathing::Meet::from_byte(r.u8()?), turn: r.f32()? }),
            kind::COMMAND => Some(ClientMsg::Command { id: r.u32()?, json: r.string()? }),
            kind::GHOST_ASK => Some(ClientMsg::GhostAsk { kind: r.u8()?, id: r.string()?, player: r.u32()?, spread: spread(&mut r)? }),
            kind::MODEL_ASK => Some(ClientMsg::ModelAsk { path: r.string()? }),
            kind::BRUSH_EDIT => Some(ClientMsg::BrushEdit { op: r.u8()?, index: r.u32()?, name: r.string()?, fields: r.list(|r| Ok((r.string()?, r.string()?)))? }),
            kind::SYMMETRY_EDIT => Some(ClientMsg::SymmetryEdit { op: r.u8()?, index: r.u32()?, name: r.string()?, kind: r.u8()?, on: r.u8()? != 0, cells: [r.u32()? as i32, r.u32()? as i32, r.u32()? as i32, r.u32()? as i32] }),
            kind::HISTORY_GO => Some(ClientMsg::HistoryGo { redo: r.u8()? != 0, steps: r.u32()? }),
            kind::GROUP_EDIT => Some(ClientMsg::GroupEdit { op: r.u8()?, group: r.u32()?, name: r.string()?, things: r.things()? }),
            kind::PLACE_SPOT => Some(ClientMsg::PlaceSpot { meet: crate::pathing::Meet::from_byte(r.u8()?), kind: r.u8()?, id: r.string()?, spread: spread(&mut r)?, origin: [r.f32()?, r.f32()?, r.f32()?], dir: [r.f32()?, r.f32()?, r.f32()?] }),
            kind::MAP_NAME_ASK => Some(ClientMsg::MapName { kind: r.string()?, index: r.u32()? as i32, origin: [r.f32()?, r.f32()?, r.f32()?], dir: [r.f32()?, r.f32()?, r.f32()?], pose: pose(&mut r)? }),
            kind::INFO_ASK => Some(ClientMsg::InfoAsk),
            kind::INFO_SET => Some(ClientMsg::InfoSet { field: r.string()?, value: r.string()? }),
            kind::THING_SET_TEXT => Some(ClientMsg::ThingSetText { things: r.things()?, field: r.string()?, value: r.string()? }),
            kind::OBJECT_LIST => Some(ClientMsg::ObjectList { kind: r.u8()? }),
            kind::OBJECT_ASK => Some(ClientMsg::ObjectAsk { kind: r.u8()?, id: r.string()? }),
            kind::OBJECT_SET => Some(ClientMsg::ObjectSet { kind: r.u8()?, id: r.string()?, field: r.string()?, level: r.u32()?, column: r.u32()?, value: r.string()? }),
            kind::OBJECT_NEW => Some(ClientMsg::ObjectNew { kind: r.u8()?, base: r.string()? }),
            kind::OBJECT_DELETE => Some(ClientMsg::ObjectDelete { kind: r.u8()?, id: r.string()? }),
            kind::SAVE_INTO => Some(ClientMsg::SaveInto { root: r.string()? }),
            kind::NEW_MAP => Some(ClientMsg::NewMap { root: r.string()?, width: r.u32()?, height: r.u32()?, tileset: r.string()?, fill: r.string()? }),
            kind::PATHING_EXPORT => Some(ClientMsg::PathingExport { path: r.string()? }),
            kind::PATHING_IMPORT => Some(ClientMsg::PathingImport { path: r.string()? }),
            kind::SOUND_NEW => Some(ClientMsg::SoundNew { file: r.string()? }),
            kind::SOUND_SET => Some(ClientMsg::SoundSet { index: r.u32()?, field: r.string()?, value: r.string()? }),
            kind::SOUND_DELETE => Some(ClientMsg::SoundDelete { index: r.u32()? }),
            kind::SOUND_PLAY => Some(ClientMsg::SoundPlay { file: r.string()? }),
            kind::THING_ASK => Some(ClientMsg::ThingAsk { things: r.things()? }),
            kind::THING_SET => Some(ClientMsg::ThingSet { things: r.things()?, field: r.string()?, value: r.f32()? }),
            _ => None,
        })
    }

    /// The whole frame. The editor never sends these; tests do.
    pub fn encode(&self) -> Vec<u8> {
        let mut w = Writer::default();
        let kind = match self {
            ClientMsg::Hello => kind::HELLO,
            ClientMsg::Pick { origin, dir, helpers, after, pose, kinds } => {
                origin.iter().chain(dir).for_each(|v| w.f32(*v));
                w.u8(*helpers as u8 | (after.is_some() as u8) << 1);
                let (file, index) = after.unwrap_or_default();
                w.u8(file);
                w.u32(index);
                write_pose(&mut w, pose);
                w.u8(*kinds);
                kind::PICK
            }
            ClientMsg::Brush { start, origin, dir, brush } => {
                w.u8(*start as u8);
                w.u8(crate::edit::TOOLS.iter().position(|t| *t == brush.tool).unwrap() as u8);
                origin.iter().chain(dir).for_each(|v| w.f32(*v));
                w.f32(brush.size);
                w.f32(brush.strength);
                w.string(&brush.texture.map(|t| t.to_string()).unwrap_or_default());
                w.u32(brush.cliff as u32);
                w.u8(brush.flags);
                w.u32(brush.variation as u32);
                w.u8(brush.pull as u8);
                w.u8(brush.again as u8);
                shape_out(&mut w, brush.shape, &brush.mask);
                kind::BRUSH
            }
            ClientMsg::StrokeEnd => kind::STROKE_END,
            ClientMsg::Undo => kind::UNDO,
            ClientMsg::Redo => kind::REDO,
            ClientMsg::Save => kind::SAVE,
            ClientMsg::Place { start, meet, kind, id, player, random, spread, origin, dir } => {
                w.u8(*start as u8);
                w.u8(*meet as u8);
                w.u8(*kind);
                w.string(id);
                w.u32(*player);
                w.u8(*random);
                spread_out(&mut w, spread);
                origin.iter().chain(dir).for_each(|v| w.f32(*v));
                kind::PLACE
            }
            ClientMsg::Move { start, file, index, origin, dir } => {
                w.u8(*start as u8);
                w.u8(*file);
                w.u32(*index);
                origin.iter().chain(dir).for_each(|v| w.f32(*v));
                kind::MOVE
            }
            ClientMsg::Rotate { file, index, delta } => {
                w.u8(*file);
                w.u32(*index);
                w.f32(*delta);
                kind::ROTATE
            }
            ClientMsg::Delete { file, index } => {
                w.u8(*file);
                w.u32(*index);
                kind::DELETE
            }
            ClientMsg::Region { start, mode, index, from, to } => {
                w.u8(*start as u8);
                w.u8(*mode);
                w.u32(*index as u32);
                for v in from.0.iter().chain(&from.1).chain(&to.0).chain(&to.1) {
                    w.f32(*v);
                }
                kind::REGION
            }
            ClientMsg::RegionRename { index, name } => {
                w.u32(*index);
                w.string(name);
                kind::REGION_RENAME
            }
            ClientMsg::RegionDelete { index } => {
                w.u32(*index);
                kind::REGION_DELETE
            }
            ClientMsg::Reload => kind::RELOAD,
            ClientMsg::Copy { things, area } => {
                w.things(things);
                w.u8(area.is_some() as u8);
                if let Some(a) = area {
                    a.cells.iter().for_each(|v| w.u32(*v as u32));
                    w.u8(a.parts);
                }
                kind::COPY
            }
            ClientMsg::GroupMove { start, things, origin, dir, meet, snap } => {
                w.u8(*start as u8);
                w.things(things);
                origin.iter().chain(dir).for_each(|v| w.f32(*v));
                w.u8(*meet as u8);
                w.u8(*snap as u8);
                kind::GROUP_MOVE
            }
            ClientMsg::GroupShift { start, things, by, turn, around, scale, one } => {
                w.u8(*start as u8);
                w.things(things);
                by.iter().chain([turn]).for_each(|v| w.f32(*v));
                w.u8(*around as u8);
                scale.iter().for_each(|v| w.f32(*v));
                w.f32(*one);
                kind::GROUP_SHIFT
            }
            ClientMsg::GroupDelete { things } => {
                w.things(things);
                kind::GROUP_DELETE
            }
            ClientMsg::ObjectExport { kind, path } => {
                w.u8(*kind);
                w.string(path);
                kind::OBJECT_EXPORT
            }
            ClientMsg::ObjectImport { kind, path } => {
                w.u8(*kind);
                w.string(path);
                kind::OBJECT_IMPORT
            }
            ClientMsg::PathingExport { path } => {
                w.string(path);
                kind::PATHING_EXPORT
            }
            ClientMsg::PathingImport { path } => {
                w.string(path);
                kind::PATHING_IMPORT
            }
            ClientMsg::ConstantsAsk { book } => {
                w.u8(*book);
                kind::CONSTANTS_ASK
            }
            ClientMsg::ConstantSet { book, id, value } => {
                w.u8(*book);
                w.string(id);
                w.string(value);
                kind::CONSTANT_SET
            }
            ClientMsg::Paste { origin, dir, meet, turn } => {
                origin.iter().chain(dir).for_each(|v| w.f32(*v));
                w.u8(*meet as u8);
                w.f32(*turn);
                kind::PASTE
            }
            ClientMsg::Command { id, json } => {
                w.u32(*id);
                w.string(json);
                kind::COMMAND
            }
            ClientMsg::ModelAsk { path } => {
                w.string(path);
                kind::MODEL_ASK
            }
            ClientMsg::BrushEdit { op, index, name, fields } => {
                w.u8(*op);
                w.u32(*index);
                w.string(name);
                w.u32(fields.len() as u32);
                fields.iter().for_each(|(k, v)| {
                    w.string(k);
                    w.string(v);
                });
                kind::BRUSH_EDIT
            }
            ClientMsg::GhostAsk { kind, id, player, spread } => {
                w.u8(*kind);
                w.string(id);
                w.u32(*player);
                spread_out(&mut w, spread);
                kind::GHOST_ASK
            }
            ClientMsg::SymmetryEdit { op, index, name, kind, on, cells } => {
                w.u8(*op);
                w.u32(*index);
                w.string(name);
                w.u8(*kind);
                w.u8(*on as u8);
                cells.iter().for_each(|v| w.u32(*v as u32));
                kind::SYMMETRY_EDIT
            }
            ClientMsg::HistoryGo { redo, steps } => {
                w.u8(*redo as u8);
                w.u32(*steps);
                kind::HISTORY_GO
            }
            ClientMsg::GroupEdit { op, group, name, things } => {
                w.u8(*op);
                w.u32(*group);
                w.string(name);
                w.things(things);
                kind::GROUP_EDIT
            }
            ClientMsg::PlaceSpot { meet, kind, id, spread, origin, dir } => {
                w.u8(*meet as u8);
                w.u8(*kind);
                w.string(id);
                spread_out(&mut w, spread);
                origin.iter().chain(dir).for_each(|v| w.f32(*v));
                kind::PLACE_SPOT
            }
            ClientMsg::Text { path, text } => {
                w.string(path);
                w.string(text);
                kind::TEXT
            }
            ClientMsg::TextClosed { path } => {
                w.string(path);
                kind::TEXT_CLOSED
            }
            ClientMsg::MapAsk => kind::MAP_ASK,
            ClientMsg::Resize { sides, margins } => {
                [sides.left, sides.right, sides.bottom, sides.top].iter().for_each(|v| w.u32(*v as u32));
                w.u8(margins.is_some() as u8);
                margins.unwrap_or_default().iter().for_each(|v| w.u32(*v as u32));
                kind::RESIZE
            }
            ClientMsg::Tiles { ids, to, tileset } => {
                w.list(ids, |w, id| w.string(id));
                w.bytes(to);
                w.u8(*tileset);
                kind::TILES
            }
            ClientMsg::TilePathing { index, forbids } => {
                w.u8(*index);
                w.u8(*forbids);
                kind::TILE_PATHING
            }
            ClientMsg::Camera { start, index, origin, dir } => {
                w.u8(*start as u8);
                w.u32(*index);
                origin.iter().chain(dir).for_each(|v| w.f32(*v));
                kind::CAMERA
            }
            ClientMsg::CameraView { index, view } => {
                w.u32(*index as u32);
                view.iter().for_each(|v| w.f32(*v));
                kind::CAMERA_VIEW
            }
            ClientMsg::CameraRename { index, name } => {
                w.u32(*index);
                w.string(name);
                kind::CAMERA_RENAME
            }
            ClientMsg::CameraDelete { index } => {
                w.u32(*index);
                kind::CAMERA_DELETE
            }
            ClientMsg::CameraSet { index, field, value } => {
                w.u32(*index);
                w.string(field);
                w.f32(*value);
                kind::CAMERA_SET
            }
            ClientMsg::SoundFiles => kind::SOUND_FILES_ASK,
            ClientMsg::MapFind { name } => {
                w.string(name);
                kind::MAP_FIND
            }
            ClientMsg::MapName { kind, index, origin, dir, pose } => {
                w.string(kind);
                w.u32(*index as u32);
                origin.iter().chain(dir).for_each(|v| w.f32(*v));
                write_pose(&mut w, pose);
                kind::MAP_NAME_ASK
            }
            ClientMsg::InfoAsk => kind::INFO_ASK,
            ClientMsg::InfoSet { field, value } => {
                w.string(field);
                w.string(value);
                kind::INFO_SET
            }
            ClientMsg::ThingSetText { things, field, value } => {
                w.things(things);
                w.string(field);
                w.string(value);
                kind::THING_SET_TEXT
            }
            ClientMsg::ObjectList { kind } => {
                w.u8(*kind);
                kind::OBJECT_LIST
            }
            ClientMsg::ObjectAsk { kind, id } => {
                w.u8(*kind);
                w.string(id);
                kind::OBJECT_ASK
            }
            ClientMsg::ObjectSet { kind, id, field, level, column, value } => {
                w.u8(*kind);
                w.string(id);
                w.string(field);
                w.u32(*level);
                w.u32(*column);
                w.string(value);
                kind::OBJECT_SET
            }
            ClientMsg::ObjectNew { kind, base } => {
                w.u8(*kind);
                w.string(base);
                kind::OBJECT_NEW
            }
            ClientMsg::ObjectDelete { kind, id } => {
                w.u8(*kind);
                w.string(id);
                kind::OBJECT_DELETE
            }
            ClientMsg::SaveInto { root } => {
                w.string(root);
                kind::SAVE_INTO
            }
            ClientMsg::NewMap { root, width, height, tileset, fill } => {
                w.string(root);
                w.u32(*width);
                w.u32(*height);
                w.string(tileset);
                w.string(fill);
                kind::NEW_MAP
            }
            ClientMsg::SoundNew { file } => {
                w.string(file);
                kind::SOUND_NEW
            }
            ClientMsg::SoundSet { index, field, value } => {
                w.u32(*index);
                w.string(field);
                w.string(value);
                kind::SOUND_SET
            }
            ClientMsg::SoundDelete { index } => {
                w.u32(*index);
                kind::SOUND_DELETE
            }
            ClientMsg::SoundPlay { file } => {
                w.string(file);
                kind::SOUND_PLAY
            }
            ClientMsg::ThingAsk { things } => {
                w.things(things);
                kind::THING_ASK
            }
            ClientMsg::ThingSet { things, field, value } => {
                w.things(things);
                w.string(field);
                w.f32(*value);
                kind::THING_SET
            }
            ClientMsg::Icons(list) => {
                w.list(list, |w, (k, id)| {
                    w.u8(*k);
                    w.string(id);
                });
                kind::ICONS
            }
        };
        w.frame(kind)
    }
}

impl ServerMsg {
    /// The whole frame.
    pub fn encode(&self) -> Vec<u8> {
        let mut w = Writer::default();
        let kind = match self {
            ServerMsg::Map(m) => {
                w.string(&m.project);
                w.string(&m.name);
                w.string(&m.author);
                w.u32(m.width);
                w.u32(m.height);
                w.string(&m.tileset);
                w.string(&m.tileset_name);
                w.list(&m.notes, |w, s| w.string(s));
                kind::MAP
            }
            ServerMsg::Error { message } => {
                w.string(message);
                kind::ERROR
            }
            ServerMsg::Terrain(t) => {
                write_draw(&mut w, t);
                kind::TERRAIN
            }
            ServerMsg::TerrainPart { x, y, part } => {
                w.u32(*x);
                w.u32(*y);
                write_draw(&mut w, part);
                kind::TERRAIN_PART
            }
            ServerMsg::InstancesPart(moved) => {
                w.list(moved, |w, m| {
                    w.u32(m.model);
                    w.u32(m.instance);
                    m.to.iter().for_each(|v| w.f32(*v));
                });
                kind::INSTANCES_PART
            }
            ServerMsg::Ground(g) => {
                w.u32(g.layers.size);
                w.u32(g.layers.count);
                w.list(&g.textures, |w, t| {
                    w.string(&t.id);
                    w.string(&t.path);
                    w.u32(t.first);
                    w.u32(t.count);
                    w.u8(t.extended as u8);
                    w.string(&t.error);
                });
                w.bytes(&g.layers.rgba);
                kind::GROUND
            }
            ServerMsg::Water(m) => {
                w.f32(m.rate);
                for c in &m.colors {
                    w.buf.extend_from_slice(c);
                }
                w.u32(m.frames.size);
                w.u32(m.frames.count);
                w.bytes(&m.frames.rgba);
                w.string(&m.error);
                kind::WATER
            }
            ServerMsg::Cliffs(c) | ServerMsg::CliffsPart(c) => {
                w.u32(c.textures.size);
                w.u32(c.textures.count);
                w.bytes(&c.textures.rgba);
                w.list(&c.texture_paths, |w, (path, error)| {
                    w.string(path);
                    w.string(error);
                });
                w.list(&c.meshes, |w, m| {
                    w.string(&m.path);
                    w.f32s(&m.positions);
                    w.f32s(&m.uvs);
                    w.f32s(&m.normals);
                    w.u16s(&m.indices);
                    w.f32s(&m.instances);
                    w.string(&m.error);
                });
                w.list(&c.notes, |w, n| w.string(n));
                if matches!(self, ServerMsg::Cliffs(_)) { kind::CLIFFS } else { kind::CLIFFS_PART }
            }
            ServerMsg::Objects(o) | ServerMsg::Sky(o, _) => {
                // mdx-rs `view`'s form (WarRaft's viewer reads it too).
                w.buf.extend(mdx_rs::view::encode_objects(o.first_texture, o.first_model, &o.textures, &o.models, &o.notes));
                if let ServerMsg::Sky(_, light) = self {
                    w.f32s(light);
                    kind::SKY
                } else {
                    kind::OBJECTS
                }
            }
            ServerMsg::Picked(p) => {
                w.u8(p.found as u8);
                w.u32(p.model);
                w.u32(p.instance);
                w.u8(p.file);
                w.u32(p.index);
                w.u32(p.region.unwrap_or(u32::MAX));
                w.string(&p.text);
                w.u8(p.ground.is_some() as u8);
                p.ground.unwrap_or_default().iter().for_each(|v| w.f32(*v));
                w.u32(p.nth);
                w.u32(p.count);
                kind::PICKED
            }
            ServerMsg::ObjectList(m) => {
                w.u8(m.kind);
                w.list(&m.objects, |w, (id, name, group, state, icon, race)| {
                    w.string(id);
                    w.string(name);
                    w.string(group);
                    w.u8(*state);
                    w.string(icon);
                    w.string(race);
                });
                kind::OBJECT_LIST_ANSWER
            }
            ServerMsg::ObjectFields(m) => {
                w.u8(m.kind);
                w.string(&m.id);
                w.string(&m.base);
                w.string(&m.name);
                w.u32(m.levels);
                w.list(&m.fields, |w, f| {
                    for s in [&f.field, &f.name, &f.category, &f.ty] {
                        w.string(s);
                    }
                    w.u32(f.level);
                    w.u32(f.column);
                    w.string(&f.value);
                    w.string(&f.default);
                    w.u8(f.changed as u8);
                    w.string(&f.hint);
                });
                kind::OBJECT_FIELDS
            }
            ServerMsg::ObjectEnums(list) => {
                w.list(list, |w, (ty, multi, values)| {
                    w.string(ty);
                    w.u8(*multi as u8);
                    w.list(values, |w, (v, name)| {
                        w.string(v);
                        w.string(name);
                    });
                });
                kind::OBJECT_ENUMS
            }
            ServerMsg::Constants { book, custom, fields } => {
                w.u8(*book);
                w.u8(*custom as u8);
                w.list(fields, |w, f| {
                    for v in [&f.id, &f.name, &f.key, &f.ty, &f.value, &f.game, &f.min, &f.max] {
                        w.string(v);
                    }
                });
                kind::CONSTANTS
            }
            ServerMsg::Footprints { pathing, destructables } => {
                for g in [pathing, destructables] {
                    w.u32(g.width);
                    w.u32(g.height);
                    w.bytes(&g.data);
                }
                kind::FOOTPRINTS
            }
            ServerMsg::Shades(s) => {
                w.u32(s.cells.width);
                w.u32(s.cells.height);
                w.bytes(&s.cells.data);
                for c in s.fog.iter().chain([&s.color]) {
                    w.buf.extend_from_slice(c);
                }
                w.f32s(&s.images);
                w.f32s(&s.splats);
                w.u8(s.textures.is_some() as u8);
                for layers in s.textures.iter().flatten() {
                    w.u32(layers.size);
                    w.u32(layers.count);
                    w.bytes(&layers.rgba);
                }
                kind::SHADES
            }
            ServerMsg::Spot(s) => {
                for v in [s.x, s.y, s.width, s.height] {
                    w.u32(v);
                }
                w.bytes(&s.cells);
                w.string(&s.why);
                kind::SPOT
            }
            ServerMsg::Pasted(things) => {
                w.things(things);
                kind::PASTED
            }
            ServerMsg::Answer { id, json } => {
                w.u32(*id);
                w.string(json);
                kind::ANSWER
            }
            ServerMsg::Brushes(list) => {
                w.u32(list.len() as u32);
                for b in list {
                    w.string(&b.name);
                    w.u32(b.fields.len() as u32);
                    b.fields.iter().for_each(|(k, v)| {
                        w.string(k);
                        w.string(v);
                    });
                }
                kind::BRUSHES
            }
            ServerMsg::ModelShown { path, model } => {
                w.string(path);
                w.u32(*model as u32);
                kind::MODEL_SHOWN
            }
            ServerMsg::Ghost { model, floats, spots, variations, scale } => {
                w.u32(*model as u32);
                w.f32s(floats);
                w.f32s(spots);
                w.u32(*variations);
                scale.iter().for_each(|v| w.f32(*v));
                kind::GHOST
            }
            ServerMsg::Symmetry { areas, lines, overlaps } => {
                w.u32(areas.len() as u32);
                for a in areas {
                    w.string(&a.name);
                    w.u8(a.kind);
                    w.u8(a.on as u8);
                    a.cells.iter().for_each(|v| w.u32(*v as u32));
                }
                w.f32s(lines);
                w.u32(overlaps.len() as u32);
                overlaps.iter().for_each(|(a, b)| {
                    w.u32(*a);
                    w.u32(*b);
                });
                kind::SYMMETRY
            }
            ServerMsg::History { undo, redo } => {
                for list in [undo, redo] {
                    w.u32(list.len() as u32);
                    list.iter().for_each(|l| w.string(l));
                }
                kind::HISTORY
            }
            ServerMsg::Groups(groups) => {
                w.u32(groups.len() as u32);
                for g in groups {
                    w.string(&g.name);
                    w.things(&g.things);
                    w.u32(g.missing);
                }
                kind::GROUPS
            }
            ServerMsg::MapFound { name, what, file, index, at, said } => {
                w.string(name);
                w.u8(*what);
                w.u8(*file);
                w.u32(*index);
                at.iter().for_each(|v| w.f32(*v));
                w.string(said);
                kind::MAP_FOUND
            }
            ServerMsg::MapName { kind, name, said } => {
                w.string(kind);
                w.string(name);
                w.string(said);
                kind::MAP_NAME
            }
            ServerMsg::SoundFiles(list) => {
                w.list(list, |w, (n, own)| {
                    w.string(n);
                    w.u8(*own as u8);
                });
                kind::SOUND_FILES
            }
            ServerMsg::Info(list) => {
                w.list(list, |w, (k, v)| {
                    w.string(k);
                    w.string(v);
                });
                kind::INFO
            }
            ServerMsg::Sounds(list) => {
                w.list(list, |w, s| {
                    w.string(&s.name);
                    w.string(&s.file);
                    w.string(&s.eax);
                    w.u32(s.flags);
                    let numbers: Vec<f32> = s
                        .numbers()
                        .iter()
                        .map(|(_, v)| match v {
                            w3s_rs::Value::Int(i) => *i as f32,
                            w3s_rs::Value::Real(r) => *r,
                        })
                        .collect();
                    w.f32s(&numbers);
                });
                kind::SOUNDS
            }
            ServerMsg::SoundData { file, bytes, error } => {
                w.string(file);
                w.bytes(bytes);
                w.string(error);
                kind::SOUND_DATA
            }
            ServerMsg::Thing(t) => {
                w.u8(t.file);
                w.u32(t.index);
                w.list(&t.fields, |w, (name, value)| {
                    w.string(name);
                    w.f32(*value);
                });
                w.list(&t.texts, |w, (name, value)| {
                    w.string(name);
                    w.string(value);
                });
                w.u8(t.frame.is_some() as u8);
                if let Some(f) = &t.frame {
                    w.u32(f.count);
                    f.low.iter().chain(&f.high).for_each(|v| w.f32(*v));
                    w.u8(f.on_grid as u8);
                    w.u8(f.turns as u8);
                }
                kind::THING
            }
            ServerMsg::Overlays(o) => {
                for g in [&o.pathing, &o.destructables, &o.region_picture] {
                    w.u32(g.width);
                    w.u32(g.height);
                    w.bytes(&g.data);
                }
                w.list(&o.regions, |w, r| {
                    w.string(&r.name);
                    r.bounds.iter().for_each(|v| w.f32(*v));
                    r.color.iter().for_each(|v| w.u8(*v));
                });
                w.f32s(&o.bounds);
                w.f32s(&o.camera_lines);
                w.list(&o.cameras, |w, c| {
                    w.string(&c.name);
                    c.target.iter().chain(&c.eye).chain(&c.view).for_each(|v| w.f32(*v));
                });
                w.u32(o.minimap.width);
                w.u32(o.minimap.height);
                w.bytes(&o.minimap.data);
                w.list(&o.notes, |w, n| w.string(n));
                kind::OVERLAYS
            }
            ServerMsg::Palette(p) => {
                for list in [&p.grounds, &p.cliffs] {
                    w.list(list, |w, e| {
                        w.string(&e.id);
                        w.string(&e.name);
                        w.u32(e.icon.width);
                        w.u32(e.icon.height);
                        w.bytes(&e.icon.rgba);
                        w.list(&e.variations, |w, v| {
                            w.u32(v.width);
                            w.u32(v.height);
                            w.bytes(&v.rgba);
                        });
                    });
                }
                kind::PALETTE
            }
            ServerMsg::Instances(list) => {
                w.list(list, |w, i| w.f32s(i));
                kind::INSTANCES
            }
            ServerMsg::ObjectPalette(list) => {
                w.list(list, |w, e| {
                    w.u8(e.kind);
                    w.string(&e.id);
                    w.string(&e.name);
                    w.string(&e.group);
                    w.u8(e.custom as u8);
                    w.u8(e.hidden as u8);
                });
                kind::OBJECT_PALETTE
            }
            ServerMsg::Follow(list) => {
                w.list(list, |w, (n, p)| {
                    w.string(n);
                    w.string(p);
                });
                kind::FOLLOW
            }
            ServerMsg::TextOut { path, text } => {
                w.string(path);
                w.string(text);
                kind::TEXT_OUT
            }
            ServerMsg::SaveDocs(paths) => {
                w.list(paths, |w, p| w.string(p));
                kind::SAVE_DOCS
            }
            ServerMsg::Missing(rows) => {
                w.list(rows, |w, (what, value)| {
                    w.string(what);
                    w.string(value);
                });
                kind::MISSING
            }
            ServerMsg::MapSettings(m) => {
                w.u32(m.width);
                w.u32(m.height);
                w.u8(m.info as u8);
                m.margins.iter().for_each(|v| w.u32(*v as u32));
                w.string(&m.tileset);
                w.u32(m.max_tiles);
                w.list(&m.tilesets, |w, (l, n)| {
                    w.string(l);
                    w.string(n);
                });
                w.list(&m.map_tiles, |w, id| w.string(id));
                w.list(&m.tiles, |w, t| {
                    w.string(&t.id);
                    w.string(&t.name);
                    w.u8(t.cliff as u8);
                    w.u8(t.pathing);
                });
                kind::MAP_SETTINGS
            }
            ServerMsg::Light(l) => {
                w.f32s(&l.terrain);
                w.f32s(&l.units);
                w.u32(l.shadows.width);
                w.u32(l.shadows.height);
                w.bytes(&l.shadows.data);
                let (style, start, end, density, color) = l.fog.unwrap_or_default();
                w.u8(l.fog.is_some() as u8);
                w.u32(style as u32);
                w.f32(start);
                w.f32(end);
                w.f32(density);
                color.iter().for_each(|v| w.u8(*v));
                w.list(&l.notes, |w, n| w.string(n));
                kind::LIGHT
            }
            ServerMsg::Icons(list) => {
                w.list(list, |w, e| {
                    w.u8(e.kind);
                    w.string(&e.id);
                    w.u32(e.icon.width);
                    w.u32(e.icon.height);
                    w.bytes(&e.icon.rgba);
                });
                kind::ICONS_ANSWER
            }
            ServerMsg::State(st) => {
                w.u8(st.dirty as u8);
                w.u8(st.undo as u8);
                w.u8(st.redo as u8);
                w.string(&st.message);
                kind::STATE
            }
        };
        w.frame(kind)
    }

    /// Decodes a frame; for tests (the page decodes them).
    pub fn decode(kind: u8, body: &[u8]) -> Result<Option<ServerMsg>, DecodeError> {
        let mut r = Reader { buf: body };
        Ok(Some(match kind {
            kind::MAP => ServerMsg::Map(MapInfo {
                project: r.string()?,
                name: r.string()?,
                author: r.string()?,
                width: r.u32()?,
                height: r.u32()?,
                tileset: r.string()?,
                tileset_name: r.string()?,
                notes: r.list(|r| r.string())?,
            }),
            kind::ERROR => ServerMsg::Error { message: r.string()? },
            kind::TERRAIN => ServerMsg::Terrain(read_draw(&mut r)?),
            kind::TERRAIN_PART => ServerMsg::TerrainPart { x: r.u32()?, y: r.u32()?, part: read_draw(&mut r)? },
            kind::INSTANCES_PART => ServerMsg::InstancesPart(r.list(|r| Ok(crate::placed::Moved { model: r.u32()?, instance: r.u32()?, to: [r.f32()?, r.f32()?, r.f32()?] }))?),
            kind::GROUND => {
                let (size, count) = (r.u32()?, r.u32()?);
                let textures = r.list(|r| {
                    Ok(crate::textures::GroundTexture {
                        id: r.string()?,
                        path: r.string()?,
                        first: r.u32()?,
                        count: r.u32()?,
                        extended: r.u8()? != 0,
                        error: r.string()?,
                    })
                })?;
                ServerMsg::Ground(GroundMsg { textures, layers: crate::textures::Layers { size, count, rgba: r.bytes()? } })
            }
            kind::WATER => {
                let rate = r.f32()?;
                let mut colors = [[0u8; 4]; 4];
                for c in &mut colors {
                    c.copy_from_slice(r.take(4)?);
                }
                let (size, count) = (r.u32()?, r.u32()?);
                ServerMsg::Water(WaterMsg {
                    rate,
                    colors,
                    frames: crate::textures::Layers { size, count, rgba: r.bytes()? },
                    error: r.string()?,
                })
            }
            kind::CLIFFS | kind::CLIFFS_PART => {
                let (size, count) = (r.u32()?, r.u32()?);
                let textures = crate::textures::Layers { size, count, rgba: r.bytes()? };
                let texture_paths = r.list(|r| Ok((r.string()?, r.string()?)))?;
                let meshes = r.list(|r| {
                    Ok(crate::cliffs::Mesh {
                        path: r.string()?,
                        positions: r.f32s()?,
                        uvs: r.f32s()?,
                        normals: r.f32s()?,
                        indices: r.bytes()?.chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).collect(),
                        instances: r.f32s()?,
                        error: r.string()?,
                    })
                })?;
                let msg = CliffsMsg { textures, texture_paths, meshes, notes: r.list(|r| r.string())? };
                if kind == kind::CLIFFS { ServerMsg::Cliffs(msg) } else { ServerMsg::CliffsPart(msg) }
            }
            kind::OBJECTS | kind::SKY => {
                let (first_texture, first_model) = (r.u32()?, r.u32()?);
                let textures = r.list(|r| {
                    Ok(crate::placed::Texture { path: r.string()?, width: r.u32()?, height: r.u32()?, rgba: r.bytes()?, error: r.string()? })
                })?;
                let models = r.list(|r| {
                    let path = r.string()?;
                    let min = [r.f32()?, r.f32()?, r.f32()?];
                    let max = [r.f32()?, r.f32()?, r.f32()?];
                    let geosets = r.list(|r| {
                        Ok(crate::placed::Geoset {
                            unselectable: false,
                            positions: r.f32s()?,
                            normals: r.f32s()?,
                            uvs: r.f32s()?,
                            indices: r.bytes()?.chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).collect(),
                            layers: r.list(|r| {
                                let (texture, filter_mode, shading, alpha, flags) = (r.u32()? as i32, r.u32()?, r.u32()?, r.f32()?, r.u8()?);
                                Ok(crate::placed::Layer {
                                    texture,
                                    filter_mode,
                                    shading,
                                    alpha,
                                    hd: flags & 1 != 0,
                                    glow: flags & 2 != 0,
                                    normal: r.u32()? as i32,
                                    orm: r.u32()? as i32,
                                    emissive: r.u32()? as i32,
                                    team: r.u32()? as i32,
                                    reflections: r.u32()? as i32,
                                    texture_animation: r.u32()? as i32,
                                    flipbook: r.list(|r| Ok(r.u32()? as i32))?,
                                })
                            })?,
                            skin: r.bytes()?,
                            index: r.u32()?,
                            tangents: r.f32s()?,
                        })
                    })?;
                    let (instances, error) = (r.f32s()?, r.string()?);
                    let anim = crate::anim::Baked { bones: r.u32()?, geosets: r.u32()?, texanims: r.u32()?, frames: r.u32()?, fps: r.f32()?, matrices: r.f32s()? };
                    let anim = (anim.frames > 0).then_some(anim);
                    let emitters = r.list(|r| {
                        let array = |v: Vec<f32>| v.try_into().map_err(|_| DecodeError("an emitter's parameters".into()));
                        Ok(crate::particles::Emitter {
                            params: array(r.f32s()?)?,
                            segments: r.f32s()?.try_into().map_err(|_| DecodeError("segments".into()))?,
                            head: r.f32s()?.try_into().map_err(|_| DecodeError("head".into()))?,
                            tail: r.f32s()?.try_into().map_err(|_| DecodeError("tail".into()))?,
                            texture: r.u32()? as i32,
                            fps: r.f32()?,
                            frames: r.f32s()?,
                        })
                    })?;
                    let ribbons = r.list(|r| {
                        Ok(crate::particles::Ribbon {
                            params: r.f32s()?.try_into().map_err(|_| DecodeError("a ribbon's parameters".into()))?,
                            color: r.f32s()?.try_into().map_err(|_| DecodeError("a ribbon's colour".into()))?,
                            texture: r.u32()? as i32,
                            fps: r.f32()?,
                            frames: r.f32s()?,
                        })
                    })?;
                    let lights = r.list(|r| Ok(mdx_rs::view::lights::Light { fps: r.f32()?, frames: r.f32s()? }))?;
                    Ok(crate::placed::Model { path, min, max, geosets, instances, error, anim, emitters, ribbons, lights })
                })?;
                let msg = ObjectsMsg { first_texture, first_model, textures, models, notes: r.list(|r| r.string())? };
                if kind == kind::SKY { ServerMsg::Sky(msg, r.f32s()?) } else { ServerMsg::Objects(msg) }
            }
            kind::PICKED => {
                let (found, model, instance, file, index) = (r.u8()? != 0, r.u32()?, r.u32()?, r.u8()?, r.u32()?);
                let (region, text) = (Some(r.u32()?).filter(|r| *r != u32::MAX), r.string()?);
                let on = r.u8()? != 0;
                let p = [r.f32()?, r.f32()?, r.f32()?];
                ServerMsg::Picked(PickedMsg { found, model, instance, file, index, region, text, ground: on.then_some(p), nth: r.u32()?, count: r.u32()? })
            }
            kind::OBJECT_LIST_ANSWER => ServerMsg::ObjectList(ObjectListMsg { kind: r.u8()?, objects: r.list(|r| Ok((r.string()?, r.string()?, r.string()?, r.u8()?, r.string()?, r.string()?)))? }),
            kind::OBJECT_FIELDS => {
                let (kind, id, base, name, levels) = (r.u8()?, r.string()?, r.string()?, r.string()?, r.u32()?);
                let fields = r.list(|r| {
                    Ok(FieldRow {
                        field: r.string()?,
                        name: r.string()?,
                        category: r.string()?,
                        ty: r.string()?,
                        level: r.u32()?,
                        column: r.u32()?,
                        value: r.string()?,
                        default: r.string()?,
                        changed: r.u8()? != 0,
                        hint: r.string()?,
                    })
                })?;
                ServerMsg::ObjectFields(ObjectFieldsMsg { kind, id, base, name, levels, fields })
            }
            kind::OBJECT_ENUMS => ServerMsg::ObjectEnums(r.list(|r| Ok((r.string()?, r.u8()? != 0, r.list(|r| Ok((r.string()?, r.string()?)))?)))?),
            kind::FOOTPRINTS => {
                let grid = |r: &mut Reader| -> Result<crate::overlays::Grid, DecodeError> { Ok(crate::overlays::Grid { width: r.u32()?, height: r.u32()?, data: r.bytes()? }) };
                ServerMsg::Footprints { pathing: grid(&mut r)?, destructables: grid(&mut r)? }
            }
            kind::SHADES => {
                let cells = crate::overlays::Grid { width: r.u32()?, height: r.u32()?, data: r.bytes()? };
                let mut fog = vec![[0u8; 4]; 256];
                let mut color = [0u8; 4];
                for c in fog.iter_mut().chain([&mut color]) {
                    c.copy_from_slice(r.take(4)?);
                }
                let (images, splats) = (r.f32s()?, r.f32s()?);
                let layers = |r: &mut Reader| -> Result<_, DecodeError> { Ok(crate::textures::Layers { size: r.u32()?, count: r.u32()?, rgba: r.bytes()? }) };
                let textures = if r.u8()? != 0 { Some([layers(&mut r)?, layers(&mut r)?]) } else { None };
                ServerMsg::Shades(crate::shades::ShadesMsg { cells, fog, color, images, splats, textures })
            }
            kind::SPOT => ServerMsg::Spot(SpotMsg { x: r.u32()?, y: r.u32()?, width: r.u32()?, height: r.u32()?, cells: r.bytes()?, why: r.string()? }),
            kind::PASTED => ServerMsg::Pasted(r.things()?),
            kind::ANSWER => ServerMsg::Answer { id: r.u32()?, json: r.string()? },
            kind::BRUSHES => ServerMsg::Brushes(r.list(|r| Ok(BrushMsg { name: r.string()?, fields: r.list(|r| Ok((r.string()?, r.string()?)))? }))?),
            kind::MODEL_SHOWN => ServerMsg::ModelShown { path: r.string()?, model: r.u32()? as i32 },
            kind::GHOST => ServerMsg::Ghost { model: r.u32()? as i32, floats: r.f32s()?, spots: r.f32s()?, variations: r.u32()?, scale: [r.f32()?, r.f32()?] },
            kind::SYMMETRY => ServerMsg::Symmetry {
                areas: r.list(|r| Ok(AreaMsg { name: r.string()?, kind: r.u8()?, on: r.u8()? != 0, cells: [r.u32()? as i32, r.u32()? as i32, r.u32()? as i32, r.u32()? as i32] }))?,
                lines: r.f32s()?,
                overlaps: r.list(|r| Ok((r.u32()?, r.u32()?)))?,
            },
            kind::HISTORY => ServerMsg::History { undo: r.list(|r| r.string())?, redo: r.list(|r| r.string())? },
            kind::GROUPS => ServerMsg::Groups(r.list(|r| Ok(GroupMsg { name: r.string()?, things: r.things()?, missing: r.u32()? }))?),
            kind::CONSTANTS => ServerMsg::Constants {
                book: r.u8()?,
                custom: r.u8()? != 0,
                fields: r.list(|r| Ok(ConstantMsg { id: r.string()?, name: r.string()?, key: r.string()?, ty: r.string()?, value: r.string()?, game: r.string()?, min: r.string()?, max: r.string()? }))?,
            },
            kind::MAP_FOUND => ServerMsg::MapFound { name: r.string()?, what: r.u8()?, file: r.u8()?, index: r.u32()?, at: [r.f32()?, r.f32()?, r.f32()?], said: r.string()? },
            kind::MAP_NAME => ServerMsg::MapName { kind: r.string()?, name: r.string()?, said: r.string()? },
            kind::SOUND_FILES => ServerMsg::SoundFiles(r.list(|r| Ok((r.string()?, r.u8()? != 0)))?),
            kind::INFO => ServerMsg::Info(r.list(|r| Ok((r.string()?, r.string()?)))?),
            kind::SOUNDS => ServerMsg::Sounds(r.list(|r| {
                let mut s = w3s_rs::Sound::new(r.string()?, r.string()?);
                s.eax = r.string()?;
                s.flags = r.u32()?;
                let numbers = r.f32s()?;
                for ((name, kind), v) in s.numbers().into_iter().zip(numbers) {
                    let v = match kind {
                        w3s_rs::Value::Int(_) => w3s_rs::Value::Int(v as i32),
                        w3s_rs::Value::Real(_) => w3s_rs::Value::Real(v),
                    };
                    s.set_number(name, v);
                }
                Ok(s)
            })?),
            kind::SOUND_DATA => ServerMsg::SoundData { file: r.string()?, bytes: r.bytes()?, error: r.string()? },
            kind::THING => {
                let (file, index) = (r.u8()?, r.u32()?);
                let fields = r.list(|r| Ok((r.string()?, r.f32()?)))?;
                let texts = r.list(|r| Ok((r.string()?, r.string()?)))?;
                let frame = if r.u8()? != 0 { Some(ThingFrame { count: r.u32()?, low: [r.f32()?, r.f32()?, r.f32()?], high: [r.f32()?, r.f32()?, r.f32()?], on_grid: r.u8()? != 0, turns: r.u8()? != 0 }) } else { None };
                ServerMsg::Thing(ThingMsg { file, index, fields, texts, frame })
            }
            kind::OVERLAYS => {
                use crate::overlays::{Camera, Grid, Overlays, Region};
                let grid = |r: &mut Reader| -> Result<Grid, DecodeError> { Ok(Grid { width: r.u32()?, height: r.u32()?, data: r.bytes()? }) };
                let pathing = grid(&mut r)?;
                let destructables = grid(&mut r)?;
                let region_picture = grid(&mut r)?;
                let regions = r.list(|r| {
                    Ok(Region { name: r.string()?, bounds: [r.f32()?, r.f32()?, r.f32()?, r.f32()?], color: [r.u8()?, r.u8()?, r.u8()?] })
                })?;
                let bounds = r.f32s()?;
                let camera_lines = r.f32s()?;
                let cameras = r.list(|r| Ok(Camera { name: r.string()?, target: [r.f32()?, r.f32()?, r.f32()?], eye: [r.f32()?, r.f32()?, r.f32()?], view: [r.f32()?, r.f32()?, r.f32()?, r.f32()?, r.f32()?, r.f32()?] }))?;
                let minimap = grid(&mut r)?;
                let notes = r.list(|r| r.string())?;
                ServerMsg::Overlays(Overlays { pathing, destructables, regions, region_picture, bounds, camera_lines, cameras, minimap, notes })
            }
            kind::PALETTE => {
                let entry = |r: &mut Reader| -> Result<PaletteEntry, DecodeError> {
                    Ok(PaletteEntry {
                        id: r.string()?,
                        name: r.string()?,
                        icon: crate::textures::Icon { width: r.u32()?, height: r.u32()?, rgba: r.bytes()? },
                        variations: r.list(|r| Ok(crate::textures::Icon { width: r.u32()?, height: r.u32()?, rgba: r.bytes()? }))?,
                    })
                };
                ServerMsg::Palette(PaletteMsg { grounds: r.list(entry)?, cliffs: r.list(entry)? })
            }
            kind::INSTANCES => ServerMsg::Instances(r.list(|r| r.f32s())?),
            kind::OBJECT_PALETTE => ServerMsg::ObjectPalette(r.list(|r| {
                Ok(ObjectEntry { kind: r.u8()?, id: r.string()?, name: r.string()?, group: r.string()?, custom: r.u8()? != 0, hidden: r.u8()? != 0 })
            })?),
            kind::FOLLOW => ServerMsg::Follow(r.list(|r| Ok((r.string()?, r.string()?)))?),
            kind::TEXT_OUT => ServerMsg::TextOut { path: r.string()?, text: r.string()? },
            kind::SAVE_DOCS => ServerMsg::SaveDocs(r.list(|r| r.string())?),
            kind::MISSING => ServerMsg::Missing(r.list(|r| Ok((r.string()?, r.string()?)))?),
            kind::MAP_SETTINGS => {
                let (width, height, info) = (r.u32()?, r.u32()?, r.u8()? != 0);
                let margins = [r.u32()? as i32, r.u32()? as i32, r.u32()? as i32, r.u32()? as i32];
                let (tileset, max_tiles) = (r.string()?, r.u32()?);
                let tilesets = r.list(|r| Ok((r.string()?, r.string()?)))?;
                let map_tiles = r.list(|r| r.string())?;
                let tiles = r.list(|r| Ok(TileEntry { id: r.string()?, name: r.string()?, cliff: r.u8()? != 0, pathing: r.u8()? }))?;
                ServerMsg::MapSettings(MapSettingsMsg { width, height, info, margins, tileset, max_tiles, tilesets, map_tiles, tiles })
            }
            kind::LIGHT => {
                let (terrain, units) = (r.f32s()?, r.f32s()?);
                let shadows = crate::overlays::Grid { width: r.u32()?, height: r.u32()?, data: r.bytes()? };
                let on = r.u8()? != 0;
                let fog = (r.u32()? as i32, r.f32()?, r.f32()?, r.f32()?, [r.u8()?, r.u8()?, r.u8()?, r.u8()?]);
                ServerMsg::Light(LightMsg { terrain, units, shadows, fog: on.then_some(fog), notes: r.list(|r| r.string())? })
            }
            kind::ICONS_ANSWER => ServerMsg::Icons(r.list(|r| {
                Ok(IconEntry { kind: r.u8()?, id: r.string()?, icon: crate::textures::Icon { width: r.u32()?, height: r.u32()?, rgba: r.bytes()? } })
            })?),
            kind::STATE => ServerMsg::State(StateMsg { dirty: r.u8()? != 0, undo: r.u8()? != 0, redo: r.u8()? != 0, message: r.string()? }),
            _ => return Ok(None),
        }))
    }
}

#[derive(Default)]
struct Writer {
    buf: Vec<u8>,
}

impl Writer {
    fn u8(&mut self, v: u8) {
        self.buf.push(v);
    }

    fn f32(&mut self, v: f32) {
        self.buf.extend_from_slice(&v.to_le_bytes());
    }

    /// An array of bytes.
    fn bytes(&mut self, b: &[u8]) {
        self.u32(b.len() as u32);
        self.buf.extend_from_slice(b);
    }

    fn f32s(&mut self, v: &[f32]) {
        self.u32((v.len() * 4) as u32);
        for x in v {
            self.f32(*x);
        }
    }

    fn u16s(&mut self, v: &[u16]) {
        self.u32((v.len() * 2) as u32);
        for x in v {
            self.buf.extend_from_slice(&x.to_le_bytes());
        }
    }

    fn u32s(&mut self, v: &[u32]) {
        self.u32((v.len() * 4) as u32);
        for x in v {
            self.u32(*x);
        }
    }

    fn u32(&mut self, v: u32) {
        self.buf.extend_from_slice(&v.to_le_bytes());
    }

    fn string(&mut self, s: &str) {
        self.u32(s.len() as u32);
        self.buf.extend_from_slice(s.as_bytes());
    }

    /// Things placed: a list of (`u8` file, `u32` index).
    fn things(&mut self, things: &[(u8, u32)]) {
        self.list(things, |w, (file, index)| {
            w.u8(*file);
            w.u32(*index);
        });
    }

    fn list<T>(&mut self, items: &[T], mut each: impl FnMut(&mut Writer, &T)) {
        self.u32(items.len() as u32);
        for item in items {
            each(self, item);
        }
    }

    fn frame(self, kind: u8) -> Vec<u8> {
        let mut out = Vec::with_capacity(HEADER + self.buf.len());
        out.extend_from_slice(&(self.buf.len() as u32).to_le_bytes());
        out.push(kind);
        out.extend_from_slice(&self.buf);
        out
    }
}

struct Reader<'a> {
    buf: &'a [u8],
}

impl Reader<'_> {
    fn take(&mut self, n: usize) -> Result<&[u8], DecodeError> {
        if self.buf.len() < n {
            return Err(DecodeError(format!("{n} bytes wanted, {} left", self.buf.len())));
        }
        let (head, rest) = self.buf.split_at(n);
        self.buf = rest;
        Ok(head)
    }

    fn u8(&mut self) -> Result<u8, DecodeError> {
        Ok(self.take(1)?[0])
    }

    fn u32(&mut self) -> Result<u32, DecodeError> {
        Ok(u32::from_le_bytes(self.take(4)?.try_into().unwrap()))
    }

    fn f32(&mut self) -> Result<f32, DecodeError> {
        Ok(f32::from_le_bytes(self.take(4)?.try_into().unwrap()))
    }

    fn bytes(&mut self) -> Result<Vec<u8>, DecodeError> {
        let n = self.u32()? as usize;
        Ok(self.take(n)?.to_vec())
    }

    fn f32s(&mut self) -> Result<Vec<f32>, DecodeError> {
        Ok(self.bytes()?.chunks_exact(4).map(|c| f32::from_le_bytes(c.try_into().unwrap())).collect())
    }

    fn u32s(&mut self) -> Result<Vec<u32>, DecodeError> {
        Ok(self.bytes()?.chunks_exact(4).map(|c| u32::from_le_bytes(c.try_into().unwrap())).collect())
    }

    fn string(&mut self) -> Result<String, DecodeError> {
        let n = self.u32()? as usize;
        String::from_utf8(self.take(n)?.to_vec()).map_err(|_| DecodeError("a string isn't UTF-8".into()))
    }

    /// Things placed: a list of (`u8` file, `u32` index).
    fn things(&mut self) -> Result<Vec<(u8, u32)>, DecodeError> {
        self.list(|r| Ok((r.u8()?, r.u32()?)))
    }

    fn list<T>(&mut self, mut each: impl FnMut(&mut Self) -> Result<T, DecodeError>) -> Result<Vec<T>, DecodeError> {
        let n = self.u32()? as usize;
        (0..n).map(|_| each(self)).collect()
    }
}

#[cfg(test)]
#[path = "protocol.test.rs"]
mod tests;
