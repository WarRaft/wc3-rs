'use strict'

/**
 * The World Editor (see docs/world-editor.md): a page per
 * project (`wc3.bni`) showing its map, and behind it a process of its own,
 * `wc3 editor --project <root>` (`../editor`), that does the work. The two
 * speak the editor protocol (`editor/src/protocol.rs`, its twin
 * `webview/editor/protocol.js`); this file only passes their frames
 * between them, as bytes, without reading them, and keeps one editor per
 * project: opening it again shows the one open. The process holds a lock
 * of the project too, so another VS Code window can't open a second one
 * (it ends at once with `EXIT_LOCKED`, and the page says so).
 *
 * The view WC3 Editors lists the workspace's projects and which have their
 * editor open; the command `wc3.editor.open` opens one (from the view, the
 * button over a `wc3.bni`, the Explorer's menu, the palette).
 */

const fs = require('fs')
const path = require('path')
const {spawn} = require('child_process')
const {triggerMarkup, triggerHead} = require('./trigger-markup.js')
const {window, workspace, commands, env, ConfigurationTarget, Uri, ViewColumn, EventEmitter, TreeItem, TreeItemCollapsibleState, ThemeIcon, ThemeColor, WorkspaceEdit, Range} = require('vscode')
const {kitHead, nonceOf} = require('./webview-kit')
const {takeDrops} = require('./file-drop')
const {triggersOf} = require('./no-triggers')
const {FrameReader, frameOf: frame, frameRaw, uint32} = require('./protocol')
const {addRoot} = require('./roots.js')
const disk = require('./disk')
const {manifests} = require('./project')
const {OBJECTS_SCHEME, TEXT_FORM, sibling, textUri, pathOf} = require('./uris')

/** The donate link (the README's). */
const DONATE = 'https://send.monobank.ua/jar/7uKvD6jK8T'

/**
 * The editor protocol's kinds this file reads or writes itself (the rest
 * pass between the process and the page as they are): the text forms of
 * the map's pieces, kept in step with the editor (`editor/src/protocol.rs`).
 */
const KIND = {RELOAD: 16, TEXT: 17, TEXT_CLOSED: 18, SAVE_INTO: 59, NEW_MAP: 60, COMMAND: 66, FOLLOW: 142, TEXT_OUT: 143, SAVE_DOCS: 144, MISSING: 161, ANSWER: 165}

/** `NewMap`'s frame: the root, the width and height in cells, the tileset's letter, the ground tile. */
function newMapFrame(root, width, height, tileset, fill) {
    const str = s => [uint32(Buffer.byteLength(s)), Buffer.from(s, 'utf8')]
    return frameRaw(KIND.NEW_MAP, ...str(root), uint32(width), uint32(height), ...str(tileset), ...str(fill))
}

/** The strings of a body, `n` of them, or a list of them (`list`). */
function strings(body, n, list = false) {
    let at = 0
    const one = () => {
        const len = body.readUInt32LE(at)
        const s = body.toString('utf8', at + 4, at + 4 + len)
        at += 4 + len
        return s
    }
    if (!list) return Array.from({length: n}, one)
    const count = body.readUInt32LE(0)
    at = 4
    return Array.from({length: count}, () => Array.from({length: n}, one))
}

/** `wc3_editor::EXIT_LOCKED`: another window has the project's editor. */
const EXIT_LOCKED = 3
const VIEW = 'wc3.editors'

/**
 * @typedef {object} Editor
 * @property {string} root  the project's folder
 * @property {import('vscode').WebviewPanel} panel
 * @property {import('child_process').ChildProcess | null} child
 * @property {{name: string, width: number, height: number} | null} map  what the page last said of the map
 * @property {string | null} error  what the page last said went wrong
 * @property {{pathing: number, destructables: number, decks: number, regions: number, cameras: number, bounds: number, minimap: number, region?: {name: string, x: number, y: number}} | undefined} overlays  what the page has of the overlays
 * @property {{dirty: boolean, undo: boolean, redo: boolean, message: string} | undefined} state  the edits' state the page last showed
 * @property {{name: string, bounds: number[]} | null | undefined} region  the region picked (the Regions tool)
 * @property {{index: number, name: string, target: number[], view: number[], count: number} | null | undefined} camera  the camera picked (the Cameras tool; `view` rotation, angle of attack, distance, field of view), and how many there are
 * @property {{frames: number, blocks: number, blinks: number, where: object[]} | undefined} flicker  blinks the page counted over a run of frames
 * @property {string | false | undefined} focused  the model of the thing the camera was put over (one with ribbons, or else tails)
 * @property {{width: number, height: number, margins: number[], tileset: string, mapTiles: string[], tiles: number} | undefined} mapSettings  the map's settings the page was last sent
 * @property {{day: boolean, shadows: number, fog: boolean} | undefined} light  the map's light the page has
 * @property {number | undefined} icons  how many of the object palette's icons the page has
 * @property {Map<string, string> | undefined} follow  the paths of the pieces with a text form, by their lower case
 * @property {string | undefined} picked  what the last click picked, said ('' nothing)
 * @property {{kind: number, count: number, custom: string[], changed: string[], picked: {id: string, base: string, name: string, levels: number, fields: [string, number, string, boolean][]} | null} | undefined} objects  the object editor's kind, its objects, the one picked and its fields
 * @property {{name: string, uses: {nth: number, trigger: string, line: number, text: string}[]} | undefined} usedBy  the triggers that use a name of the map's script, as last found
 * @property {{instances: number, ramps: number, missing: number, byVariation: number[]} | undefined} cliffs  the cliffs and ramps the page was last sent (the pieces by their variation)
 * @property {{height: number, water: number, wet: boolean, blight: boolean, boundary: boolean} | undefined} corner  a corner the page was asked of
 * @property {{code: number, output: string} | undefined} tested  what the last Test Map said
 * @property {{file: number, index: number}[] | undefined} pasted  the things a paste made last
 * @property {{custom: boolean, count: number, changed: [string, string][]} | undefined} constants  the gameplay constants the panel last showed: the map's own or not, how many, those changed
 * @property {{custom: boolean, count: number, changed: [string, string][]} | undefined} skin  the game interface the panel last showed, the same
 * @property {{name: string, what: number, index: number, said: string} | undefined} mapFound  what a name of the map's script was found to be (0 nothing, 1 a thing, 2 a region, 3 a camera)
 * @property {{type: string, waiting?: boolean, name?: string | null} | undefined} mapPick  a pick on the map for a trigger's parameter: waiting, or what it gave
 * @property {Object<string, string> | undefined} info  the map's info as its panel last showed it (`Session::info_fields`)
 * @property {{count: number, names: string[], picked: object | null} | undefined} sounds  the map's sounds and the one picked (the Sounds tool)
 * @property {{file: string, bytes: number, error: string, played: boolean} | undefined} played  the last sound file played: its bytes, whether it played
 * @property {{file: number, index: number, fields: [string, number][]} | null | undefined} thing  the thing picked and its fields as its panel shows them (the Select tool)
 * @property {{width: number, height: number, layers: number, water: number, cliffs: number, objects: number, animated: number, billboards: number, startLocations: number, geosetAnimated: number, emitters: number, tails: number, modelSpace: number, ribbons: number, error: number} | null} drawn  what the page drew of the terrain first
 */

/**
 * The bytes of a frame the page sent: a typed array or `ArrayBuffer` as
 * VS Code passes them, or what one turns into where it serializes them
 * (an array, an object of indices).
 */
function bytesOf(data) {
    if (data instanceof Uint8Array) return Buffer.from(data.buffer, data.byteOffset, data.byteLength)
    if (data instanceof ArrayBuffer) return Buffer.from(data)
    if (Array.isArray(data)) return Buffer.from(data)
    return Buffer.from(Object.keys(data ?? {}).sort((a, b) => a - b).map(k => data[k]))
}

/**
 * @param {import('vscode').ExtensionContext} context
 * @param {string} binary  the `wc3` binary
 * @param {(arg: unknown, title: string) => Promise<string | null>} pickManifest  the `wc3.bni` a command is about
 * @returns {Map<string, Editor>} the editors open, by project folder (for the tests)
 */
function registerWorldEditor(context, binary, pickManifest, triggers) {
    const media = Uri.joinPath(context.extensionUri, 'webview', 'editor')
    /** @type {Map<string, Editor>} */
    const editors = new Map()
    const listChanged = new EventEmitter()
    const refresh = () => listChanged.fire(undefined)

    /** Where a map's view (the layers shown, the time of day) is kept between runs. */
    const viewKey = root => `wc3.worldEditor.view:${root}`
    /**
     * The views kept in this run, by project folder: what's read on opening
     * (globalState's own may still be the one before, its update not done:
     * an editor opened again at once).
     */
    const views = new Map()
    /** The keys the person gave the editor's actions (`webview/editor/keys.js`): one setting for every map. */
    const ownKeys = () => workspace.getConfiguration('wc3').get('editor.keys') ?? {}
    const html = (webview, view) => {
        const nonce = nonceOf()
        const asset = name => webview.asWebviewUri(Uri.joinPath(media, name))
        return `<!doctype html><html><head><meta charset="utf-8">
<meta name="wc3-scroll" content="${workspace.getConfiguration('wc3').get('view.scroll', 'auto')}">
<meta http-equiv="Content-Security-Policy" content="default-src 'none'; style-src ${webview.cspSource} 'unsafe-inline'; font-src ${webview.cspSource}; img-src data:; script-src 'nonce-${nonce}'">
${kitHead(webview, context.extensionUri, nonce)}
${triggerHead(name => String(webview.asWebviewUri(Uri.joinPath(context.extensionUri, 'webview', name))))}
<link rel="stylesheet" href="${asset('editor.css')}">
</head><body>
<div class="bar title-bar"><span id="name" class="name">Opening…</span><span id="meta" class="meta"></span></div>
<div class="bar tool-bar"><span class="group"><button id="undo" class="toggle" data-tip="Undo" data-action="undo" disabled><i class="fa-solid fa-rotate-left"></i></button><button id="redo" class="toggle" data-tip="Redo" data-action="redo" disabled><i class="fa-solid fa-rotate-right"></i></button><button id="history-open" class="toggle" data-tip="History" data-action="history" data-more="Every step undo goes back through, by name: a click goes back to before it, or forward again"><i class="fa-solid fa-clock-rotate-left"></i></button><button id="save" class="toggle" data-tip="Save" data-action="save" data-more="The files changed" disabled><i class="fa-solid fa-floppy-disk"></i></button><button id="reload" class="toggle" data-tip="Reload" data-more="Read the map again, the changes not saved dropped"><i class="fa-solid fa-arrows-rotate"></i></button></span><span class="group"><button id="test-map" class="toggle" data-tip="Test map" data-action="testMap" data-more="Saved, built, and the game run with it ([test] in wc3.bni)"><i class="fa-solid fa-play test-map"></i></button></span><span class="group"><button id="tools-open" class="toggle" data-tip="Palette" data-action="window.tools" data-more="The tool's settings: a brush's size and shape, the textures, the types to place, the regions, cameras, sounds; what's to be picked, the groups"><i class="fa-solid fa-paintbrush"></i></button><button id="map-open" class="toggle" data-tip="Map" data-action="window.map" data-more="The map's size, its tiles and their pathing"><i class="fa-solid fa-ruler-combined"></i></button><button id="triggers-open" class="toggle" data-tip="Triggers" data-action="window.triggers" data-more="The map's triggers, in the trigger editor"><i class="fa-solid fa-bolt"></i></button><button id="info-open" class="toggle" data-tip="Info" data-action="window.info" data-more="The map's info: its description, loading screen, options, environment, players and forces"><i class="fa-solid fa-circle-info"></i></button><button id="constants-open" class="toggle" data-tip="Constants" data-action="window.constants" data-more="The gameplay constants: the game's, or the map's own (war3mapMisc.txt)"><i class="fa-solid fa-sliders"></i></button><button id="skin-open" class="toggle" data-tip="Interface" data-action="window.skin" data-more="The game interface: the game's, or the map's own (war3mapSkin.txt)"><i class="fa-solid fa-display"></i></button><button id="objects-open" class="toggle" data-tip="Objects" data-action="window.objects" data-more="The object editor: units, items, destructables, doodads, abilities, buffs, upgrades"><i class="fa-solid fa-cubes"></i></button></span><span id="toggles" class="toggles"></span><label class="hours" data-tip="The time of day"><i class="fa-solid fa-clock"></i><input id="hours" type="range" min="0" max="24" step="0.25"><span id="hours-value"></span></label><span class="spacer"></span><span class="group"><button id="help-open" class="toggle" data-tip="Controls" data-action="help" data-more="What does what; the keys, to change"><i class="fa-solid fa-circle-question"></i></button><button id="donate" class="toggle donate" data-tip="Donate" data-more="Support the work: a monobank jar"><i class="fa-solid fa-heart"></i></button></span></div>
<div id="tool-strip" class="bar tool-strip"></div>
<div class="stage"><canvas id="view"></canvas><div id="pick-box" class="pick-box" hidden></div><canvas id="minimap" class="minimap" hidden></canvas><div id="thing-popup" class="thing-popup" hidden>
  <div class="thing-popup-head">
    <span id="thing-popup-icon" class="thing-popup-icon"><canvas class="icon" hidden></canvas><i></i></span>
    <span class="thing-popup-name"><b id="thing-popup-title"></b><span id="thing-popup-about"></span></span>
    <button id="thing-popup-close" class="window-close" data-tip="Close" data-key="Esc"><i class="fa-solid fa-xmark"></i></button>
  </div>
  <div class="thing-popup-body">
    <div id="thing-popup-fields" class="thing-popup-fields"></div>
    <div id="thing-fields" class="thing-settings"></div>
    <div id="thing-lists" class="thing-lists"></div>
    <div id="thing-popup-ground" class="thing-popup-fields" hidden></div>
    <div id="thing-popup-where" class="thing-popup-where"></div>
    <div id="thing-popup-used"></div>
  </div>
  <div class="thing-popup-foot">
    <button id="thing-popup-object"><i class="fa-solid fa-pen-to-square"></i> Object Editor</button>
    <button id="thing-popup-stamp" data-tip="Stamp" data-action="picked.copy" data-more="What's picked held by the mouse: a click puts a copy, again and again; Esc lets it go"><i class="fa-solid fa-stamp"></i> Stamp</button>
  </div>
</div>
<div id="history" class="history" hidden>
  <div class="history-head"><b>History</b><button id="history-close" class="window-close" data-tip="Close"><i class="fa-solid fa-xmark"></i></button></div>
  <div id="history-list" class="history-list"></div>
</div>
<div id="brush-window" class="tools brush-window" hidden>
  <div class="tools-head"><b>Brush</b><button type="button" id="brush-save" data-tip="Save brush" data-more="The tool and its settings kept under a name: a button on the strip, its number key"><i class="fa-solid fa-floppy-disk"></i> Save brush</button><button type="button" id="brush-close" class="window-close" data-tip="Close"><i class="fa-solid fa-xmark"></i></button></div>
  <div id="brush-settings" class="terrain-panel">
    <div id="terrain-sizes" class="pathing-sizes">
      <button type="button" data-size="1">1</button>
      <button type="button" data-size="2">2</button>
      <button type="button" data-size="3">3</button>
      <button type="button" data-size="5">5</button>
      <button type="button" data-size="8">8</button>
      <button type="button" data-size="12">12</button>
    </div>
    <div id="terrain-size-row" class="pathing-size-row">
      <input id="size-num" type="number" min="1" max="32" step="1" aria-label="Brush size">
      <input id="size" type="range" min="1" max="32" step="1" aria-label="Brush size slider">
    </div>
    <div id="pathing-sizes" class="pathing-sizes">
      <button type="button" data-size="1">1</button>
      <button type="button" data-size="3">3</button>
      <button type="button" data-size="5">5</button>
      <button type="button" data-size="7">7</button>
      <button type="button" data-size="9">9</button>
      <button type="button" data-size="11">11</button>
    </div>
    <div id="pathing-size-row" class="pathing-size-row">
      <input id="pathing-size-num" type="number" min="1" max="64" step="1" aria-label="Pathing brush size">
      <input id="pathing-size" type="range" min="1" max="64" step="1" aria-label="Pathing brush size slider">
    </div>
    <div id="place-sizes" class="pathing-sizes place-sizes" data-tip="How many" data-more="World Editor's 1, 2, 3, 5, 8 and those between: rows of the type picked, each its own size from the next">
      <button type="button" data-size="1">1</button>
      <button type="button" data-size="2">2</button>
      <button type="button" data-size="3">3</button>
      <button type="button" data-size="4">4</button>
      <button type="button" data-size="5">5</button>
      <button type="button" data-size="6">6</button>
      <button type="button" data-size="7">7</button>
      <button type="button" data-size="8">8</button>
    </div>
    <div id="brush-shapes" class="pathing-shapes">
      <button type="button" data-shape="circle" data-tip="Circle"><span class="shape-glyph shape-circle"></span></button>
      <button type="button" data-shape="square" data-tip="Square"><span class="shape-glyph shape-square"></span></button>
      <button type="button" data-shape="diamond" data-tip="Diamond"><span class="shape-glyph shape-diamond"></span></button>
      <button type="button" data-shape="mask" data-tip="Drawn" data-more="A shape drawn by cells (below): a click or drag paints, on a painted cell clears"><i class="fa-solid fa-table-cells"></i></button>
    </div>
    <label id="strength-label">Strength <span id="strength-value"></span><input id="strength" type="range" min="0.05" max="1" step="0.05"></label>
    <div id="mask-panel" class="terrain-panel mask-panel" hidden>
      <div class="pathing-head">The shape, by cells (north up)</div>
      <div class="mask-row"><label>Cells <select id="mask-n"></select></label><button type="button" id="mask-clear">Clear</button><button type="button" id="mask-fill">Fill</button><button type="button" id="mask-invert">Invert</button></div>
      <canvas id="mask-grid" class="mask-grid" width="256" height="256"></canvas>
    </div>
  </div>
  <span id="brush-none" class="region-bounds">The tool picked lays no brush</span>
  <div class="region-panel brush-panel">
    <div class="pathing-head">Brushes saved</div>
    <div id="brush-list" class="group-list"></div>
    <span id="brush-hint" class="region-bounds"></span>
  </div>
</div>
<div id="tools" class="tools" hidden>
  <div class="tools-head"><b id="tools-head"></b></div>
  <div id="terrain-panel" class="terrain-panel" hidden>
    <div class="pathing-head">Height</div>
    <div id="terrain-height" class="terrain-tools"></div>
    <div class="pathing-head">Cliffs and water</div>
    <div id="terrain-cliffs" class="terrain-tools"></div>
    <select id="cliff-types" hidden aria-label="Cliff type"></select>
    <div id="cliff-variations" class="variations" hidden></div>
    <label id="cliff-pull-row" class="check-row" hidden data-tip="Within two levels" data-more="The corners around pulled up or down to within two cliff levels of the brush's, as World Editor does. Off: only the brush's own change; the game has no cliff for a step of three levels or more, a hole is left there"><input type="checkbox" id="cliff-pull"> Neighbours within two levels</label>
    <div class="pathing-head">Other</div>
    <div id="terrain-other" class="terrain-tools"></div>
    <div class="pathing-head">Pathing</div>
    <div id="terrain-pathing" class="terrain-tools"></div>
    <div id="pathing-flags" class="pathing-types" hidden>
      <button type="button" class="pathing-type pathing-walk" data-flag="2" data-tip="Unwalkable" data-more="Applies no walking (red)"><span class="pathing-icon"><i class="fa-solid fa-person-walking"></i></span><span>Walk</span></button>
      <button type="button" class="pathing-type pathing-fly" data-flag="4" data-tip="Unflyable" data-more="Applies no flying (green)"><span class="pathing-icon"><i class="fa-solid fa-feather"></i></span><span>Fly</span></button>
      <button type="button" class="pathing-type pathing-build" data-flag="8" data-tip="Unbuildable" data-more="Applies no building (blue)"><span class="pathing-icon"><i class="fa-solid fa-house"></i></span><span>Build</span></button>
    </div>
    <div class="pathing-files">
      <button type="button" id="pathing-import" data-tip="Import Pathing" data-more="Read pathing from a PNG, TGA or BMP picture (red no walking, green no flying, blue no building) or war3map.wpm"><i class="fa-solid fa-file-import"></i> Import…</button>
      <button type="button" id="pathing-export" data-tip="Export Pathing" data-more="Save war3map.wpm as a PNG picture"><i class="fa-solid fa-file-export"></i> Export…</button>
    </div>
    <div class="pathing-head">Texture</div>
    <div id="terrain-texture" class="terrain-tools"></div>
    <div id="textures" class="textures" hidden></div>
    <div id="texture-variations" class="variations" hidden></div>
    <label id="texture-again-row" class="check-row" hidden data-tip="Random over the same texture too" data-more="With Random: where the ground has this texture already its variation is picked anew too, once a stroke. Off, as in World Editor: only where the texture is new"><input type="checkbox" id="texture-again"> Random over the same texture too</label>
  </div>
  <div id="region-panel" class="region-panel" hidden>
    <input id="region-name" type="text" placeholder="Region's name" disabled>
    <span id="region-bounds" class="region-bounds"></span>
    <button id="region-delete" disabled>Delete region</button>
  </div>
  <div id="camera-panel" class="region-panel" hidden>
    <select id="camera-list" class="camera-list" size="6"></select>
    <input id="camera-name" type="text" placeholder="Camera's name" disabled>
    <span id="camera-hint" class="region-bounds"></span>
    <div id="camera-fields" class="camera-fields"></div>
    <button id="camera-new" title="A new camera, looking as the view does">New from view</button>
    <button id="camera-set" disabled title="The camera picked looks as the view does">Set to view</button>
    <button id="camera-look" disabled title="The view looks as the camera picked does">Look through it</button>
    <button id="camera-delete" disabled>Delete camera</button>
  </div>
  <div id="sound-panel" class="region-panel" hidden>
    <select id="sound-list" class="camera-list" size="8"></select>
    <input id="sound-new-file" type="text" data-drop="sound" placeholder="Sound\\Ambient\\…\\….wav">
    <button id="sound-browse" title="The game's and the map's sound files, to pick from">Browse…</button>
    <div id="sound-browser" class="sound-browser" hidden>
      <input id="sound-browse-search" type="search" placeholder="Search the sound files">
      <div id="sound-only"></div>
      <div id="sound-browse-list" class="obj-list"></div>
    </div>
    <button id="sound-new" title="A new sound of that file">New sound</button>
    <span id="sound-hint" class="region-bounds"></span>
    <div id="sound-fields" class="camera-fields"></div>
    <button id="sound-play" disabled title="Plays its file">Play</button>
    <button id="sound-delete" disabled>Delete sound</button>
  </div>
  <div id="symmetry-panel" class="region-panel" hidden>
    <div class="pathing-head">A new area: drag on the ground, of the kind</div>
    <div id="symmetry-kinds" class="object-random pick-kinds">
      <button data-kind="0" data-tip="Vertical" data-more="Left and right: what's done on one side done again on the other, over the upright middle line"><i class="fa-solid fa-left-right"></i></button>
      <button data-kind="1" data-tip="Horizontal" data-more="Top and bottom: over the level middle line"><i class="fa-solid fa-up-down"></i></button>
      <button data-kind="2" data-tip="Quad" data-more="The four quarters: what's done in one done again in the one beside, the one above or below, and the one across"><i class="fa-solid fa-table-cells-large"></i></button>
    </div>
    <div class="pathing-head">Areas</div>
    <div id="symmetry-list" class="group-list"></div>
    <span id="symmetry-hint" class="region-bounds"></span>
  </div>
  <div id="thing-panel" class="region-panel" hidden>
    <div class="pathing-head">What a click and a drag pick</div>
    <div id="pick-kinds" class="pick-filter">
      <label data-tip="Terrain" data-more="A drag picks a block of the ground, on whole cells, with what stands on it of the kinds on: copied, stamped, turned by quarters. Off: a drag is a box on the screen, things alone"><i class="fa-solid fa-mountain"></i><span>Terrain</span><span class="pick-count"></span><input type="checkbox" data-kind="4"></label>
      <label data-tip="Doodads" data-more="A click and a box pick doodads (off: they're passed over, what's behind them is picked)"><i class="fa-solid fa-mountain-sun"></i><span>Doodads</span><span class="pick-count"></span><input type="checkbox" data-kind="0"></label>
      <label data-tip="Destructables" data-more="A click and a box pick destructables: trees, gates, bridges"><i class="fa-solid fa-tree"></i><span>Destructables</span><span class="pick-count"></span><input type="checkbox" data-kind="1"></label>
      <label data-tip="Units" data-more="A click and a box pick units (start locations too)"><i class="fa-solid fa-person"></i><span>Units</span><span class="pick-count"></span><input type="checkbox" data-kind="2"></label>
      <label data-tip="Items" data-more="A click and a box pick items"><i class="fa-solid fa-gem"></i><span>Items</span><span class="pick-count"></span><input type="checkbox" data-kind="3"></label>
    </div>
    <div class="pathing-head">Picked</div>
    <div class="picked-row"><span id="thing-hint"></span><button type="button" id="thing-open" data-tip="Its settings" data-action="picked.open" data-more="What's picked, in a window: where it is, its scale, its owner, life, inventory …"><i class="fa-solid fa-sliders"></i> Settings</button></div>
    <div class="pathing-head groups-head"><span>Groups</span><button type="button" id="group-new" data-tip="New Group" data-more="A group of the things picked: picked again by its name, however much stands around them. Kept in groups.bni beside wc3.bni, not in the map"><i class="fa-solid fa-plus"></i> New of picked</button></div>
    <div id="group-list" class="group-list"></div>
  </div>
  <div id="objects-palette" class="objects-palette" hidden>
    <input id="object-search" type="search" placeholder="Search">
    <div id="object-only"></div>
    <select id="object-player"></select>
    <div id="object-random" class="object-random">
      <button data-random="rotation" data-tip="Random Rotation"><i class="fa-solid fa-rotate"></i></button>
      <button data-random="1" data-tip="Random Scale - Symmetric"><i class="fa-solid fa-up-right-and-down-left-from-center"></i></button>
      <button data-random="2" data-tip="Random Scale - Z only"><i class="fa-solid fa-arrows-up-down"></i></button>
      <button data-random="3" data-tip="Random Scale - XY only"><i class="fa-solid fa-arrows-left-right"></i></button>
    </div>
    <div id="object-list" class="object-list"></div>
    <button id="object-hidden" class="object-hidden" hidden></button>
  </div>
  <div id="used-by" class="used-by" hidden></div>
</div>
<div id="map-panel" class="map-panel" hidden></div>
<div id="objects-panel" class="obj-panel" hidden></div>
<div id="info-panel" class="obj-panel info-panel" hidden></div>
<div id="constants-panel" class="obj-panel info-panel" hidden></div>
<div id="skin-panel" class="obj-panel info-panel" hidden></div>
<div id="triggers-panel" class="obj-panel trg-panel" hidden><div id="trg-root" class="trg-root wtg">${triggerMarkup(true, triggers.langs())}</div></div>
<button id="window-close" class="window-close" data-tip="Close" hidden><i class="fa-solid fa-xmark"></i></button>
<div id="message" class="message" hidden><h2 id="message-title"></h2><p id="message-text"></p><button id="reopen" hidden>Reopen</button></div>
</div>
<ul id="notes" class="notes" hidden></ul>
<div class="status-bar"><span id="status" class="status"></span><span id="cursor" class="cursor"></span></div>
<div id="help" class="help" hidden><div class="help-box" role="dialog" aria-labelledby="help-title">
  <button id="help-close" class="window-close" data-tip="Close" data-key="Esc"><i class="fa-solid fa-xmark"></i></button>
  <div class="help-head"><h2 id="help-title">Controls</h2><span class="help-pages"><button id="help-controls" class="on">What does what</button><button id="help-keys">Change keys</button></span></div>
  <div id="help-changes" class="key-changes" hidden></div>
  <dl id="help-list" class="help-keys">
    <dt class="help-part">Tools (the strip under the bar; World Editor's keys)</dt><dd class="help-part"></dd>
    <dt><span data-keys="tool.select"></span>, Esc</dt><dd>Select (Esc: from any tool)</dd>
    <dt>The brush</dt><dd>The brush's window (the button after Select's), left of the tools': its size (its buttons, number, slider), shape and strength, a shape drawn by cells, the brushes saved</dd>
    <dt><span data-keys="tool.terrain"></span>, the mountain</dt><dd>The terrain's window, as World Editor's palette: height (raise, lower, plateau, smooth, noise, ripple), cliffs and water, blight and boundary, the pathing (replace, add, remove; walk, fly, build), textures last, each variation a square (Random first); the tool used last picked</dd>
    <dt><span data-keys="tool.doodads tool.units"></span></dt><dd>Place doodads / units (destructables and items: their buttons)</dd>
    <dt><span data-keys="tool.regions tool.cameras tool.sounds"></span></dt><dd>Regions / Cameras / Sounds</dd>
    <dt><span data-keys="window.tools"></span></dt><dd>The palette (the tool's settings) shown or hidden; a tool picked on the strip shows it</dd>
    <dt><span data-keys="window.triggers window.objects"></span></dt><dd>The triggers / the object editor</dd>
    <dt><span data-keys="testMap"></span></dt><dd>Test map</dd>
    <dt class="help-part">History</dt><dd class="help-part"></dd>
    <dt><span data-keys="undo redo"></span></dt><dd>Undo, redo a step</dd>
    <dt><span data-keys="history"></span>, the clock</dt><dd>The history: each step by what was done, the next undo at the top under Now, redo's greyed above; a click goes back to before a step, or forward through it</dd>
    <dt>A step</dt><dd>A stroke, a placing stroke, a paste, a set; a command of an assistant (By command: …) one step however much it does</dd>
    <dt class="help-part">Picking (the Select tool)</dt><dd class="help-part"></dd>
    <dt>Click</dt><dd>Pick what's under it</dd>
    <dt>Click again</dt><dd>At the same place, the camera not moved: the next thing there, from the inner to the outer (the bar says 2 of 5 here)</dd>
    <dt>Shift + click</dt><dd>Pick one more, or let one of those picked go</dd>
    <dt>Drag</dt><dd>Of nothing picked: a box, what stands in it picked; of the things picked: move them</dd>
    <dt>Shift + drag, from beside them</dt><dd>A box, what's in it added to those picked</dd>
    <dt>What a click and a drag pick</dt><dd>Terrain, doodads, destructables, units, items: each on or off in the Select tool's panel; off, a click passes over them to what's behind, and those picked are let go</dd>
    <dt>Drag with Terrain on</dt><dd>A block of the ground, on whole cells, and what stands on it of the kinds on. Copied (<span data-keys="picked.copy"></span>), a stamp: turned by quarters, put as high as it was, the cliffs around pulled to it; a click beside it lets it go</dd>
    <dt><span data-keys="layer.selection"></span>, <span data-keys="picked.open"></span>, double click</dt><dd>What's picked, in a window: one thing (where, facing, scale, its owner, life, inventory …, its type in the object editor); several, moved, turned, scaled together by numbers (added to each, or set for all: the window's choice); a block of the ground (where, its size, what of it is copied)</dd>
    <dt>Esc</dt><dd>Close this window, or the selection's</dd>
    <dt class="help-part">The things picked</dt><dd class="help-part"></dd>
    <dt>Alt + drag</dt><dd>Turn them after the mouse (with Shift: by 15°)</dd>
    <dt>Drag a handle</dt><dd>The frame of what's picked: a side stretches it, the other stays; a corner its whole size; the top its height; the arrow over it raises and lowers it (Z); the ring turns it. With Alt both sides, with Shift by steps and to its neighbours' edges</dd>
    <dt><span data-keys="picked.left picked.right"></span></dt><dd>Turn them by 15° (<span data-keys="picked.leftQuarter picked.rightQuarter"></span>: 90°)</dd>
    <dt><span data-keys="picked.raise picked.lower"></span></dt><dd>Raise or lower them by 16 (Z; doodads and destructables: units and items stand on the ground)</dd>
    <dt>Shift + drag, from them</dt><dd>Moved by the grid: the first of them to a step of 64 (half a tile), the others as far; what has a pathing texture is on its own grid always, with Shift on others</dd>
    <dt>Several turned and scaled</dt><dd>Around their common centre (a building of many pieces turned as one, the pieces moving round it), or each in place: the choice in the selection's window, kept</dd>
    <dt><span data-keys="picked.delete"></span></dt><dd>Delete them</dd>
    <dt><span data-keys="picked.copy picked.cut"></span></dt><dd>Copy, cut: held by the mouse as a stamp (below)</dd>
    <dt><span data-keys="picked.paste"></span></dt><dd>Paste once under the mouse, each as far from it as from their middle, turned as the stamp is; the pasted ones picked</dd>
    <dt><span data-keys="picked.pasteOver"></span></dt><dd>Paste, doodads on other doodads</dd>
    <dt>Moved, pasted</dt><dd>What has a pathing texture on the grid; doodads on what's walked on under them (stairs, bridges), as high over it as before</dd>
    <dt class="help-part">The stamp (as blueprints)</dt><dd class="help-part"></dd>
    <dt><span data-keys="picked.copy picked.cut"></span>, a group's stamp</dt><dd>The things held by the mouse, their ghosts drawn where they'd go</dd>
    <dt>Click</dt><dd>A copy there, again and again, the stamp still held; Shift + click: doodads on other doodads</dd>
    <dt><span data-keys="picked.left picked.right"></span></dt><dd>Turn it by 15° around its middle (<span data-keys="picked.leftQuarter picked.rightQuarter"></span>: 90°)</dd>
    <dt>Esc, another tool</dt><dd>Let it go (what's copied stays, for <span data-keys="picked.paste"></span>)</dd>
    <dt>Each copy</dt><dd>One undo; placed by the rules of a paste: the grid, room, doodads on what's walked on</dd>
    <dt class="help-part">Symmetry (the Symmetry tool)</dt><dd class="help-part"></dd>
    <dt>Drag</dt><dd>An area on the grid, of the kind picked: vertical (left and right), horizontal (top and bottom), quad (the four quarters)</dd>
    <dt>In an area on</dt><dd>What's done is done again in its mirrors: a brush's stroke, a thing placed (facing mirrored), a paste or stamp, a thing deleted with its twins (of its type where the mirror puts it), a facing or scale set on it; one undo for all</dd>
    <dt>Not mirrored</dt><dd>A copy (never mirrored again: no cycle); a point on a middle line (it's its own mirror); things dragged (move them, then pick the twins)</dd>
    <dt>Areas over each other</dt><dd>A point in several is mirrored by the lowest of the list that's on (marked ⚠); ↑ ↓ change the order</dd>
    <dt>Switch, kind, bin twice</dt><dd>On or off, how it mirrors, deleted (what was mirrored stays); the name: look at it, double click: rename</dd>
    <dt>Kept</dt><dd>In symmetry.bni beside wc3.bni (not in the map), at once, no Save</dd>
    <dt class="help-part">Groups</dt><dd class="help-part"></dd>
    <dt>New of picked</dt><dd>A group of the things picked (the Select tool's panel): picked again by one click, however much stands around them</dd>
    <dt>A group's name</dt><dd>Select: its things picked, to move, turn around their centre, copy, delete</dd>
    <dt>+ / −</dt><dd>The things picked added to it, taken out of it (they stay on the map)</dd>
    <dt>Double click, pen</dt><dd>Rename it</dd>
    <dt>Stamp</dt><dd>Its things held by the mouse as a stamp: put again and again, turned</dd>
    <dt>Bin, twice</dt><dd>Delete the group: its things stay on the map</dd>
    <dt>Kept</dt><dd>In groups.bni beside wc3.bni (not in the map), at once, no Save; by the things' numbers: a thing deleted and brought back by undo is in it again</dd>
    <dt class="help-part">Placing (the Place tool)</dt><dd class="help-part"></dd>
    <dt>Under the mouse</dt><dd>The type picked, its model lit where it would go</dd>
    <dt>Object editor: right click</dt><dd>A unit, item, destructable or doodad of its list to the Place tool</dd>
    <dt>Esc</dt><dd>Any tool but Select let go: Select again</dd>
    <dt>Click</dt><dd>One of the type picked in the palette</dd>
    <dt>Held</dt><dd>One at every free spot the mouse goes over</dd>
    <dt>Shift</dt><dd>Doodads may go on others (dragging and pasting them too)</dd>
    <dt>Under the mouse</dt><dd>What it would cover: green, room for it; red, none</dd>
    <dt><span data-keys="layer.collisions"></span></dt><dd>Collisions off: what's placed, moved or pasted may stand on anything (on the grid still)</dd>
    <dt class="help-part">Brushes</dt><dd class="help-part"></dd>
    <dt><span data-keys="brush.smaller brush.larger"></span></dt><dd>Smaller or larger brush</dd>
    <dt><span data-keys="brush.size1"></span> … <span data-keys="brush.size12"></span></dt><dd>Size 1, 2, 3, 5, 8, 12 (World Editor's)</dd>
    <dt>Save brush</dt><dd>The tool and its settings kept under a name (a texture and its size, a cliff type, the pathing's types, a type to place and its player …): a button on the strip</dd>
    <dt><span data-keys="brush.saved1"></span> … <span data-keys="brush.saved9"></span></dt><dd>The brushes saved, in the list's order (↑ ↓ change it)</dd>
    <dt>Kept</dt><dd>In brushes.bni beside wc3.bni (not in the map), at once, no Save; double click a name: rename; the disk: set to what's picked now; bin twice: delete</dd>
    <dt>The drawn shape (the grid button)</dt><dd>A brush of your own cells: paint them on the grid below (a click or drag; on a painted cell it clears), 1 to 16 across, stretched over the brush's size, every cell laid alike; terrain and pathing both; kept with a brush saved</dd>
    <dt>A stroke</dt><dd>One undo, however long; laid all along the way the mouse went, however quick; held still, laid again and again (the ground goes on rising, as World Editor's)</dd>
    <dt class="help-part">The view</dt><dd class="help-part"></dd>
    <dt>Right drag</dt><dd>Move the view</dd>
    <dt>Ctrl + right drag, middle drag</dt><dd>Turn the view</dd>
    <dt>Wheel, pinch</dt><dd>Zoom (Ctrl + two fingers too)</dd>
    <dt>Two fingers</dt><dd>Move the view (trackpad; the setting wc3.view.scroll)</dd>
    <dt>Alt + two fingers</dt><dd>Turn the view</dd>
    <dt><span data-keys="view.up view.down view.left view.right"></span></dt><dd>Move the view</dd>
    <dt><span data-keys="view.raise view.lower"></span></dt><dd>Raise or lower the camera</dd>
    <dt><span data-keys="view.all"></span></dt><dd>All of the map</dd>
    <dt><span data-keys="view.game"></span></dt><dd>The game's view of the same place: its angle, turn and distance</dd>
    <dt><span data-keys="layer.gameCamera"></span></dt><dd>The game's camera (follows the ground) or the developer's</dd>
    <dt>Minimap</dt><dd>Left button held: the camera there; right drag: the minimap moved about the view</dd>
    <dt><span data-keys="grid"></span></dt><dd>The grid</dd>
    <dt>The buttons above</dt><dd>The layers over the map (hover one for what it is and its key)</dd>
    <dt><span data-keys="layer.regions layer.cameras"></span></dt><dd>The regions / the cameras shown or hidden</dd>
    <dt><span data-keys="layer.doodads layer.destructableModels layer.units"></span></dt><dd>Doodads / destructables / units and items shown or hidden (World Editor's); hidden, not picked, their pathing still drawn; placing a kind shows it again</dd>
    <dt class="help-part">The map</dt><dd class="help-part"></dd>
    <dt><span data-keys="undo redo"></span></dt><dd>Undo, redo</dd>
    <dt><span data-keys="save"></span></dt><dd>Save</dd>
    <dt><span data-keys="help"></span></dt><dd>This window</dd>
</div></div>
<script type="application/json" id="view-state">${JSON.stringify(view ?? {}).replace(/</g, '\\u003c')}</script>
<script type="application/json" id="keys-state">${JSON.stringify(ownKeys()).replace(/</g, '\\u003c')}</script>
<script nonce="${nonce}" src="${asset('protocol.js')}"></script>
<script nonce="${nonce}" src="${asset('camera.js')}"></script>
<script nonce="${nonce}" src="${webview.asWebviewUri(Uri.joinPath(context.extensionUri, 'webview', 'gestures.js'))}"></script>
<script nonce="${nonce}" src="${asset('light.js')}"></script>
<script nonce="${nonce}" src="${asset('mapsettings.js')}"></script>
<script nonce="${nonce}" src="${asset('objecteditor.js')}"></script>
<script nonce="${nonce}" src="${asset('thinglists.js')}"></script>
<script nonce="${nonce}" src="${asset('mapinfo.js')}"></script>
<script nonce="${nonce}" src="${asset('constants.js')}"></script>
<script nonce="${nonce}" src="${webview.asWebviewUri(Uri.joinPath(context.extensionUri, 'webview', 'triggers.js'))}"></script>
<script nonce="${nonce}" src="${asset('terrain.js')}"></script>
<script nonce="${nonce}" src="${asset('particles.js')}"></script>
<script nonce="${nonce}" src="${asset('objects.js')}"></script>
<script nonce="${nonce}" src="${asset('overlays.js')}"></script>
<script nonce="${nonce}" src="${asset('handles.js')}"></script>
<script nonce="${nonce}" src="${asset('keys.js')}"></script>
<script nonce="${nonce}" src="${asset('editor.js')}"></script>
</body></html>`
    }

    /** The processes of editors closed, by project folder: done when each has ended (and let its project go). */
    const ending = new Map()
    /** How long a project held by another process is waited for before the page says so (a window closing, reloading). */
    const LOCK_WAIT = 5000

    /**
     * Starts the editor's process, its frames passed to the page: once
     * the project's last one (an editor of it just closed) has ended.
     */
    const start = async (editor, since = Date.now()) => {
        await ending.get(editor.root)
        // Closed meanwhile, or started again.
        if (editors.get(editor.root) !== editor || editor.child) return
        const child = spawn(binary, ['editor', '--project', editor.root], {cwd: editor.root, stdio: ['pipe', 'pipe', 'pipe']})
        editor.child = child
        let stderr = ''
        const frames = new FrameReader()
        child.stdout.on('data', chunk => {
            for (const {kind, body} of frames.push(chunk)) {
                if (kind === KIND.FOLLOW) follow(editor, strings(body, 2, true))
                else if (kind === KIND.TEXT_OUT) textOut(...strings(body, 2))
                else if (kind === KIND.SAVE_DOCS) saveDocs(strings(body, 1, true).map(([p]) => p))
                else if (kind === KIND.MISSING) askWhere(editor, strings(body, 2, true))
                else if (kind === KIND.ANSWER) {
                    // A command's answers: to who asked (the bridge), not the page.
                    const id = body.readUInt32LE(0)
                    editor.asked?.get(id)?.(strings(body.subarray(4), 1)[0])
                    editor.asked?.delete(id)
                }
                else editor.panel.webview.postMessage({type: 'frame', kind, body: new Uint8Array(body)})
            }
        })
        child.stderr.on('data', d => {
            stderr = (stderr + d).slice(-4000)
            console.error(`[wc3 editor] ${d.toString().trimEnd()}`)
        })
        const ended = (code, message) => {
            if (editor.child !== child) return
            editor.child = null
            refresh()
            // Closed by us: nothing to say.
            if (!editors.has(editor.root)) return
            const locked = code === EXIT_LOCKED
            // Held: by a process still ending (another window closing or
            // reloading), tried again for a while; by another window open, said.
            if (locked && Date.now() - since < LOCK_WAIT) {
                setTimeout(() => start(editor, since), 250)
                return
            }
            editor.panel.webview.postMessage({
                type: 'exit',
                locked,
                message: message || stderr.trim().replace(/^wc3 editor: /gm, '') || `The editor's process ended (${code}).`,
            })
        }
        child.on('error', e => ended(-1, `Can't start ${binary}: ${e.message}`))
        child.on('exit', code => ended(code))
        refresh()
    }

    /**
     * What the map's roots don't have (`Missing`): the editor always works
     * with one map, and a project's folder may be taken for one. A file to
     * save that none of them has goes into the root picked (the first
     * offered first), or a folder or map made one; a map that can't open
     * (no root, no terrain in them) gets a root, and is opened again.
     */
    const askWhere = async (editor, rows) => {
        if (editor.asking) return
        const what = rows[0]?.[0]
        const names = rows.filter(([w, v]) => w === what && v).map(([, v]) => v)
        const roots = rows.filter(([w]) => w === 'root').map(([, v]) => v)
        // The tilesets a new map may be of: letter, name, then its ground tiles' ids and names.
        const tilesets = rows.filter(([w]) => w === 'tileset').map(([, v]) => {
            const [letter, name, ...ground] = v.split('\t')
            const tiles = []
            for (let i = 0; i + 1 < ground.length; i += 2) tiles.push({id: ground[i], name: ground[i + 1]})
            return {letter, name, tiles}
        })
        const rel = p => path.relative(editor.root, p) || '.'
        const items = []
        // No terrain (or no root): a new map's files, World Editor's, in a root.
        const newMap = what === 'open'
        if (what === 'save') {
            roots.forEach((r, i) => items.push({label: `$(folder) Create in ${rel(r)}`, description: i === 0 ? 'the first root' : '', root: r}))
        } else if (names.length) {
            // In a folder only: in development a map is files, for version control, not an archive.
            roots.filter(r => !/\.w3[xm]$/i.test(r)).forEach((r, i) => items.push({label: `$(new-file) Create a new map in ${rel(r)}`, description: i === 0 ? 'the first folder root' : '', root: r, newMap: true}))
        }
        items.push({label: '$(folder-opened) Choose a folder or map as a new root…', choose: true})
        items.push({label: newMap ? '$(new-folder) Create a folder as a new root, with a new map…' : '$(new-folder) Create a folder as a new root…', create: true, newMap})
        const said = what === 'save'
            ? `${names.join(', ')}: in none of the map's roots. Where to create ${names.length === 1 ? 'it' : 'them'}?`
            : names.length
                ? `${names.join(', ')}: in none of the map's roots. Make a new map in one, or add the folder or map that has it as a root?`
                : 'The project names no map: its wc3.bni has no [map] root=. Add a folder or map as its root, or make a new map?'
        editor.asking = true
        editor.missing = {what, names, roots}
        editor.asked = (editor.asked ?? 0) + 1
        try {
            const picked = editor.test?.pick ? editor.test.pick(items) : await window.showQuickPick(items, {title: `WC3: ${path.basename(editor.root)}`, placeHolder: said, ignoreFocusOut: true})
            if (!picked) return
            let root = picked.root
            if (picked.choose) {
                const uris = editor.test?.choose ? [Uri.file(editor.test.choose)] : await window.showOpenDialog({canSelectFiles: true, canSelectFolders: true, canSelectMany: false, defaultUri: Uri.file(editor.root), filters: {Maps: ['w3x', 'w3m'], 'All files': ['*']}, openLabel: 'Use as root'})
                root = uris?.[0]?.fsPath
            } else if (picked.create) {
                const uri = editor.test?.create ? Uri.file(editor.test.create) : await window.showSaveDialog({defaultUri: Uri.file(path.join(editor.root, 'map')), saveLabel: 'Create root', title: 'A new folder to be a root of the map'})
                if (uri) {
                    fs.mkdirSync(pathOf(uri), {recursive: true})
                    root = pathOf(uri)
                }
            }
            if (!root) return
            // A new map: its tileset, the tile its ground is of, its size.
            let size = null
            let tileset = 'L'
            let fill = ''
            if (picked.newMap && tilesets.length) {
                // Lordaeron Summer first, as World Editor offers it.
                const sets = [...tilesets].sort((a, b) => (b.letter === 'L') - (a.letter === 'L')).map(t => ({label: t.name, description: t.tiles.map(x => x.name).join(', '), t}))
                const set = editor.test?.tileset ? sets.find(x => x.t.letter === editor.test.tileset) : await window.showQuickPick(sets, {title: 'WC3: a new map', placeHolder: 'Its tileset', ignoreFocusOut: true})
                if (!set) return
                tileset = set.t.letter
                // Grass first: World Editor's first map is of it.
                const tiles = [...set.t.tiles].sort((a, b) => /grass/i.test(b.name) - /grass/i.test(a.name)).map(x => ({label: x.name, description: x.id, id: x.id}))
                const tile = editor.test?.fill ? tiles.find(x => x.id === editor.test.fill) : await window.showQuickPick(tiles, {title: `WC3: a new map of ${set.t.name}`, placeHolder: 'The tile its ground is of', ignoreFocusOut: true})
                if (!tile) return
                fill = tile.id
            }
            if (picked.newMap) {
                const sizes = [64, 32, 96, 128, 160, 192, 224, 256, 320, 384, 480].map(n => ({label: `${n} × ${n}`, description: n === 64 ? "World Editor's" : '', n}))
                const chosen = editor.test?.size ? sizes.find(x => x.n === editor.test.size) : await window.showQuickPick(sizes, {title: 'WC3: a new map', placeHolder: 'Its size in cells (with the boundary World Editor leaves)', ignoreFocusOut: true})
                if (!chosen) return
                size = chosen.n
            }
            const added = !roots.some(r => path.resolve(r) === path.resolve(root))
            if (added) addRoot(editor.root, root)
            if (size) {
                editor.child?.stdin.write(newMapFrame(root, size, size, tileset, fill))
                editor.savedInto = root
                return
            }
            if (what === 'save') editor.child?.stdin.write(frame(KIND.SAVE_INTO, root))
            // The project's layers changed (a root added), or the map can open now: read again.
            if (added || what === 'open') editor.child?.stdin.write(frame(KIND.RELOAD))
            editor.savedInto = root
        } finally {
            editor.asking = false
        }
    }

    const stop = editor => {
        const child = editor.child
        editor.child = null
        if (!child) return
        // Its end awaited by the next editor of the project.
        const ended = new Promise(resolve => {
            if (child.exitCode !== null || child.signalCode !== null) resolve()
            else {
                child.once('exit', () => resolve())
                child.once('error', () => resolve())
            }
        })
        ending.set(editor.root, ended)
        ended.then(() => { if (ending.get(editor.root) === ended) ending.delete(editor.root) })
        // Closing stdin is its signal to end; then, if it doesn't, a kill.
        child.stdin.end()
        setTimeout(() => { if (child.exitCode === null) child.kill() }, 3000)
    }

    // The text forms of the map's pieces (war3map.doo ... open as text):
    // what's typed in them goes to the editor, what the editor changes
    // goes into them (they have it unsaved then), saving them is theirs.
    const key = p => p.toLowerCase()
    // A text form (war3map.doo as text ..., or kept so on disk), or the
    // map's strings, text themselves (on disk, or inside the map).
    const followed = d => d.uri.scheme === OBJECTS_SCHEME || TEXT_FORM.test(d.uri.path) || /\.wts$/i.test(d.uri.path)
    const docOf = path => workspace.textDocuments.find(d => followed(d) && key(pathOf(d.uri)) === key(path))
    const editorOf = doc => followed(doc) && [...editors.values()].find(e => e.follow?.has(key(pathOf(doc.uri))))
    const sendText = doc => {
        const e = editorOf(doc)
        if (e?.child) e.child.stdin.write(frame(KIND.TEXT, pathOf(doc.uri), doc.getText()))
    }
    function follow(editor, pieces) {
        editor.follow = new Map(pieces.map(([, p]) => [key(p), p]))
        for (const d of workspace.textDocuments) if (editorOf(d) === editor) sendText(d)
    }
    async function textOut(path, text) {
        const doc = docOf(path)
        if (!doc || doc.getText() === text) return
        const edit = new WorkspaceEdit()
        edit.replace(doc.uri, new Range(doc.positionAt(0), doc.positionAt(doc.getText().length)), text)
        await workspace.applyEdit(edit)
    }
    function saveDocs(paths) {
        for (const p of paths) docOf(p)?.save()
    }
    const timers = new Map()
    context.subscriptions.push(
        workspace.onDidOpenTextDocument(sendText),
        workspace.onDidChangeTextDocument(e => {
            if (!editorOf(e.document)) return
            const k = e.document.uri.toString()
            clearTimeout(timers.get(k))
            timers.set(k, setTimeout(() => sendText(e.document), 150))
        }),
        workspace.onDidCloseTextDocument(doc => {
            const e = editorOf(doc)
            if (e?.child) e.child.stdin.write(frame(KIND.TEXT_CLOSED, pathOf(doc.uri)))
        }),
    )

    /** Opens the editor of the project of `arg`, or shows it if it's open. */
    const open = async arg => {
        const manifest = arg?.root ? path.join(arg.root, 'wc3.bni') : await pickManifest(arg, 'Open the World Editor of which project?')
        if (!manifest) {
            window.showWarningMessage('WC3: no wc3.bni in the workspace or above the active file.')
            return null
        }
        const root = path.dirname(manifest)
        const open = editors.get(root)
        if (open) {
            open.panel.reveal()
            return open
        }
        const panel = window.createWebviewPanel('wc3.worldEditor', path.basename(root), ViewColumn.Active, {
            enableScripts: true,
            retainContextWhenHidden: true,
            // The trigger editor's page too (`webview/triggers.js` ...): it's
            // in this one's Triggers panel.
            localResourceRoots: [media, Uri.joinPath(context.extensionUri, 'webview')],
        })
        panel.iconPath = new ThemeIcon('globe')
        /** @type {Editor} */
        const editor = {root, panel, child: null, map: null, error: null, drawn: null}
        editors.set(root, editor)
        panel.webview.html = html(panel.webview, views.get(root) ?? context.globalState.get(viewKey(root)))
        takeDrops(panel.webview, () => path.join(root, 'wc3.bni'))
        panel.webview.onDidReceiveMessage(msg => {
            if (msg.type === 'frame') {
                editor.child?.stdin.write(bytesOf(msg.data))
            } else if (msg.type === 'map') {
                editor.map = msg.map
                editor.error = null
                panel.title = (editor.state?.dirty ? '● ' : '') + (msg.map.name || path.basename(root))
                refresh()
            } else if (msg.type === 'state') {
                editor.state = msg.state
                const name = editor.map?.name || path.basename(root)
                panel.title = msg.state.dirty ? `● ${name}` : name
            } else if (msg.type === 'drawn') {
                editor.drawn = msg.terrain
            } else if (msg.type === 'picked') {
                editor.picked = msg.text
            } else if (msg.type === 'objectShown') {
                editor.objectShown = msg.object
            } else if (msg.type === 'flicker') {
                editor.flicker = msg.flicker
            } else if (msg.type === 'focused') {
                editor.focused = msg.found && msg.path
            } else if (msg.type === 'mapSettings') {
                editor.mapSettings = msg.settings
            } else if (msg.type === 'light') {
                editor.light = msg.light
            } else if (msg.type === 'icons') {
                editor.icons = msg.icons
            } else if (msg.type === 'region') {
                editor.region = msg.region
            } else if (msg.type === 'camera') {
                editor.camera = msg.camera
            } else if (msg.type === 'openTriggers') {
                // The map's triggers (war3map.wtg, where its terrain is: in
                // the map or its folder), in the Triggers panel: the
                // trigger editor's own code on this page, served by its own
                // logic (`triggers.host`) through a stand-in of its tab.
                if (editor.triggers) return
                // (The map being read yet: waited for.)
                const terrain = () => [...(editor.follow?.values() ?? [])].find(p => /war3map\.w3e(\.bni)?$/i.test(p))
                // What the page says before the logic listens (its `ready`) waits.
                const t = {listeners: new Set(), waiting: [], disposed: new EventEmitter(), uri: null}
                editor.triggers = t
                const stand = {
                    webview: {
                        set html(_) {},
                        set options(_) {},
                        get cspSource() {
                            return panel.webview.cspSource
                        },
                        asWebviewUri: uri => panel.webview.asWebviewUri(uri),
                        postMessage: m => panel.webview.postMessage({type: 'trg', msg: m}),
                        onDidReceiveMessage: f => {
                            t.listeners.add(f)
                            for (const m of t.waiting.splice(0)) f(m)
                            return {dispose: () => t.listeners.delete(f)}
                        },
                    },
                    get viewColumn() {
                        return panel.viewColumn
                    },
                    onDidDispose: t.disposed.event,
                    dispose: () => t.disposed.fire(),
                }
                void (async () => {
                    let closed = false
                    panel.onDidDispose(() => (closed = true))
                    while (!terrain() && !closed) await new Promise(r => setTimeout(r, 200))
                    if (closed) return
                    t.uri = textUri(await triggersOf(path.dirname(terrain())))
                    await triggers.host(t.uri, stand)
                })().catch(e => window.showErrorMessage(`WC3: can't open the map's triggers: ${e.message ?? e}`))
            } else if (msg.type === 'usedBy') {
                // The triggers that use a name of the map's script
                // (`gg_unit_hfoo_0012`, `gg_rct_Spawn` ...): each line of
                // war3map.wtg's text naming it, by its trigger.
                const terrain = [...(editor.follow?.values() ?? [])].find(p => /war3map\.w3e(\.bni)?$/i.test(p))
                if (!terrain) return
                triggersOf(path.dirname(terrain)).then(wtg => workspace.openTextDocument(textUri(wtg))).then(doc => triggers.usesOf(doc, msg.name)).then(uses => {
                    panel.webview.postMessage({type: 'usedBy', name: msg.name, uses})
                    editor.usedBy = {name: msg.name, uses}
                }, () => panel.webview.postMessage({type: 'usedBy', name: msg.name, uses: []}))
            } else if (msg.type === 'saveTriggers') {
                // The World Editor's Save: the triggers' documents too
                // (war3map.wtg and the custom script beside it), VS Code's.
                const wtg = editor.triggers?.uri
                if (!wtg) return
                const wct = sibling(wtg, 'war3map.wct')
                for (const d of workspace.textDocuments) {
                    if (d.isDirty && [wtg, wct].some(u => u.toString().toLowerCase() === d.uri.toString().toLowerCase())) d.save()
                }
            } else if (msg.type === 'corner') {
                editor.corner = msg.corner
            } else if (msg.type === 'cameraAt') {
                editor.cameraAt = msg.cameraAt
            } else if (msg.type === 'pathingCell') {
                editor.pathingCell = msg.pathingCell
            } else if (msg.type === 'cliffs') {
                editor.cliffs = msg.cliffs
            } else if (msg.type === 'constants') {
                if (msg.book === 1) editor.skin = msg.constants
                else editor.constants = msg.constants
            } else if (msg.type === 'pasted') {
                editor.pasted = msg.pasted
            } else if (msg.type === 'tool') {
                editor.tool = msg.tool
                editor.toolAt = msg
            } else if (msg.type === 'heights') {
                editor.heights = msg.heights
            } else if (msg.type === 'drawnKinds') {
                editor.drawnKinds = msg
            } else if (msg.type === 'brushes') {
                editor.brushes = msg.brushes
            } else if (msg.type === 'ghost') {
                editor.ghost = msg.ghost
            } else if (msg.type === 'symmetry') {
                editor.symmetry = msg.symmetry
            } else if (msg.type === 'history') {
                editor.history = msg.history
            } else if (msg.type === 'stamp') {
                editor.stamp = msg.stamp
            } else if (msg.type === 'help') {
                editor.help = msg.open
            } else if (msg.type === 'groups') {
                editor.groups = msg.groups
            } else if (msg.type === 'mapFound') {
                editor.mapFound = msg.mapFound
            } else if (msg.type === 'mapPick') {
                editor.mapPick = msg.mapPick
            } else if (msg.type === 'trg') {
                // The Triggers panel's page, for the trigger editor's logic.
                const t = editor.triggers
                if (!t) return
                if (t.listeners.size) for (const f of t.listeners) f(msg.msg)
                else t.waiting.push(msg.msg)
            } else if (msg.type === 'info') {
                editor.info = msg.info
            } else if (msg.type === 'objects') {
                editor.objects = msg.objects
            } else if (msg.type === 'soundFiles') {
                editor.soundFiles = msg.soundFiles
            } else if (msg.type === 'sounds') {
                editor.sounds = msg.sounds
            } else if (msg.type === 'played') {
                editor.played = msg.played
            } else if (msg.type === 'thing') {
                editor.thing = msg.thing
            } else if (msg.type === 'area') {
                editor.area = msg.area
            } else if (msg.type === 'thingPopup') {
                editor.thingPopup = msg.popup
            } else if (msg.type === 'view') {
                views.set(root, msg.view)
                context.globalState.update(viewKey(root), msg.view)
            } else if (msg.type === 'keys') {
                workspace.getConfiguration('wc3').update('editor.keys', Object.keys(msg.keys).length ? msg.keys : undefined, ConfigurationTarget.Global).then(undefined, e => {
                    window.showErrorMessage(`WC3: the keys aren't kept: ${e.message}`)
                    panel.webview.postMessage({type: 'keys', keys: ownKeys()})
                })
            } else if (msg.type === 'donate') {
                env.openExternal(Uri.parse(DONATE))
            } else if (msg.type === 'layout') {
                editor.layout = msg.layout
            } else if (msg.type === 'overlays') {
                editor.overlays = msg.overlays
            } else if (msg.type === 'objectFile') {
                // The object editor's Export… and Import…: the file from VS Code's dialog, given back to the page.
                const ext = ['w3u', 'w3t', 'w3b', 'w3d', 'w3a', 'w3h', 'w3q'][msg.kind] ?? 'w3u'
                const filters = {'Object data': [ext]}
                const asked = msg.action === 'export'
                    ? window.showSaveDialog({defaultUri: Uri.file(path.join(editor.root, `war3map.${ext}`)), filters, saveLabel: 'Export', title: 'Export the object data'})
                    : window.showOpenDialog({canSelectMany: false, filters, openLabel: 'Import', title: "Import object data in place of the map's"}).then(u => u?.[0])
                asked.then(uri => uri && panel.webview.postMessage({type: 'objectFile', action: msg.action, kind: msg.kind, path: pathOf(uri)}))
            } else if (msg.type === 'pathingFile') {
                // HiveWE's Export Pathing and Import Pathing: a PNG picture (or war3map.wpm).
                const asked = msg.action === 'export'
                    ? window.showSaveDialog({defaultUri: Uri.file(path.join(editor.root, 'pathing_map.png')), filters: {'PNG image': ['png'], 'Pathing map': ['wpm']}, saveLabel: 'Export', title: 'Export the pathing map'})
                    : window.showOpenDialog({canSelectMany: false, defaultUri: Uri.file(editor.root), filters: {'Pathing image or WPM': ['png', 'tga', 'bmp', 'jpg', 'jpeg', 'gif', 'webp', 'wpm']}, openLabel: 'Import', title: 'Import pathing onto the map'}).then(u => u?.[0])
                asked.then(uri => uri && panel.webview.postMessage({type: 'pathingFile', action: msg.action, path: pathOf(uri)}))
            } else if (msg.type === 'openModel') {
                // A model field's eye: the model (the project's game files, its roots over them) in the model viewer.
                editor.openedModel = msg.name
                commands.executeCommand('wc3.storage.openFile', {root: editor.root, name: msg.name}).then(undefined, e => window.showErrorMessage(`WC3: ${msg.name}: ${e.message}`))
            } else if (msg.type === 'testMap') {
                // Saved: the map built and the game run with it.
                commands.executeCommand('wc3.testMap', Uri.file(path.join(editor.root, 'wc3.bni'))).then(r => (editor.tested = r))
            } else if (msg.type === 'error') {
                editor.error = msg.message
            } else if (msg.type === 'reopen') {
                stop(editor)
                start(editor)
                panel.webview.postMessage({type: 'restarted'})
            }
        })
        panel.onDidDispose(() => {
            editor.triggers?.disposed.fire()
            editor.triggers = null
            if (editor.state?.dirty) window.showWarningMessage(`WC3: the World Editor of ${path.basename(root)} was closed with changes not saved; they're lost.`)
            editors.delete(root)
            stop(editor)
            refresh()
        })
        start(editor)
        return editor
    }

    const close = node => {
        const root = node?.root ?? (node instanceof Uri ? path.dirname(pathOf(node)) : null)
        editors.get(root)?.panel.dispose()
    }

    // The projects of the workspace; a click opens one's editor.
    const byName = (a, b) => a.localeCompare(b, undefined, {sensitivity: 'base'})
    const list = {
        onDidChangeTreeData: listChanged.event,
        async getChildren(node) {
            if (node) return []
            const found = await manifests()
            return found
                .map(uri => path.dirname(pathOf(uri)))
                .sort((a, b) => byName(path.basename(a), path.basename(b)) || byName(a, b))
                .map(root => ({root}))
        },
        getTreeItem({root}) {
            const editor = editors.get(root)
            const item = new TreeItem(path.basename(root), TreeItemCollapsibleState.None)
            item.id = root
            item.iconPath = editor ? new ThemeIcon('globe', new ThemeColor('charts.green')) : new ThemeIcon('globe')
            const where = workspace.asRelativePath(root)
            item.description = [editor?.map?.name, where !== root && where !== path.basename(root) ? where : ''].filter(Boolean).join(' · ')
            item.tooltip = `${root}${editor ? '\nThe World Editor is open.' : ''}`
            item.contextValue = editor ? 'wc3.project.open' : 'wc3.project'
            item.command = {command: 'wc3.editor.open', title: 'Open World Editor', arguments: [{root}]}
            return item
        },
    }

    // Made or gone: a project, or a folder projects may be in.
    const listed = changes => {
        if (changes.some(c => c.kind === 'deleted' || c.kind === 'created' && (c.folder || path.basename(c.path).toLowerCase() === 'wc3.bni'))) refresh()
    }
    context.subscriptions.push(
        listChanged,
        disk.on('lists', listed),
        workspace.onDidChangeWorkspaceFolders(refresh),
        workspace.onDidChangeConfiguration(e => {
            if (e.affectsConfiguration('wc3.editor.keys')) for (const o of editors.values()) o.panel.webview.postMessage({type: 'keys', keys: ownKeys()})
        }),
        window.createTreeView(VIEW, {treeDataProvider: list}),
        commands.registerCommand('wc3.editor.open', arg => open(arg).catch(e => window.showErrorMessage(`WC3: ${e.message}`))),
        commands.registerCommand('wc3.editor.close', close),
        // Ctrl+Shift+C, as World Editor's: a command, as VS Code gives the
        // key to its external terminal otherwise.
        commands.registerCommand('wc3.editor.gameView', () => [...editors.values()].find(e => e.panel.active)?.panel.webview.postMessage({type: 'gameView'})),
        // F1 in the editor: its controls, not VS Code's command palette (a key the page has goes on to VS Code too).
        commands.registerCommand('wc3.editor.controls', () => [...editors.values()].find(e => e.panel.active)?.panel.webview.postMessage({type: 'controls'})),
        commands.registerCommand('wc3.editor.history', () => [...editors.values()].find(e => e.panel.active)?.panel.webview.postMessage({type: 'historyWindow'})),
        // World Editor's keys that are VS Code's too (package.json: only over the editor).
        commands.registerCommand('wc3.editor.key', args => [...editors.values()].find(e => e.panel.active)?.panel.webview.postMessage({type: 'editorKey', ...args})),
        // An object by its id (a link on a rawcode in code): the World
        // Editor of the file's project opened, its object editor showing
        // the object, of the first of `kinds` (unit, item ...; none: any)
        // that has it.
        commands.registerCommand('wc3.showObject', async ({file, kinds, id}) => {
            const manifest = await pickManifest(Uri.file(file), 'Show the object in which project?')
            if (!manifest) return
            const editor = await open({root: path.dirname(manifest)})
            if (!editor) return
            for (let waited = 0; !editor.map && !editor.error && waited < 120000; waited += 200) await new Promise(r => setTimeout(r, 200))
            const ORDER = ['unit', 'item', 'destructable', 'doodad', 'ability', 'buff', 'upgrade']
            const ks = (kinds?.length ? kinds : ORDER).map(k => ORDER.indexOf(k)).filter(k => k >= 0)
            editor.panel.webview.postMessage({type: 'showObject', kinds: ks, id})
        }),
        commands.registerCommand('wc3.editors.refresh', refresh),
        {dispose: () => editors.forEach(e => e.panel.dispose())},
    )
    // The list of projects, for the tests.
    editors.list = list
    /**
     * Commands for an assistant (MCP `editor_do`, through the bridge) run
     * in the editor open on the project at `root`, the page showing what
     * they change: their answers (JSON text); null when no editor of it is
     * open with its map (the MCP server runs them on its own then).
     */
    let asks = 0
    editors.command = (root, commands) => {
        // The same folder however it's written (macOS's /var is /private/var).
        const real = p => {
            try {
                return fs.realpathSync.native(p)
            } catch {
                return path.resolve(p)
            }
        }
        const editor = [...editors.values()].find(e => real(e.root) === real(root))
        if (!editor?.child || !editor.map) return Promise.resolve(null)
        const id = ++asks
        editor.asked ??= new Map()
        return new Promise((resolve, reject) => {
            const timer = setTimeout(() => {
                editor.asked.delete(id)
                reject(new Error('the editor didn\'t answer in 5 minutes'))
            }, 300000)
            editor.asked.set(id, json => {
                clearTimeout(timer)
                resolve(json)
            })
            const text = Buffer.from(JSON.stringify(commands), 'utf8')
            editor.child.stdin.write(frameRaw(KIND.COMMAND, uint32(id), uint32(text.length), text))
        })
    }
    return editors
}

module.exports = {registerWorldEditor}
