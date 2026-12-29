'use strict'

/**
 * The addresses (`Uri`s) of the whole extension: the one place that names
 * our schemes, makes their URIs and takes them apart. The rest asks here
 * and never puts one together itself: a path isn't a URI's path (on
 * Windows `d:\a` is `/d:/a`; VS Code finds no file system for a URI
 * without that leading slash), so a path on disk always goes through
 * `Uri.file`, and comes back by `pathOf`.
 *
 * | Scheme | What | Made by |
 * |---|---|---|
 * | `file` | a file on disk | `fileUri` |
 * | `wc3map` | a file inside a map, the map a folder | `fileUri`, `mapUri` |
 * | `wc3obj` | a binary file's text, at its path | `textUri` |
 * | `wc3code` | a piece of a map's custom script | `pieceUri` |
 * | `wc3game` | a file of the game's, as if in the project's folder | `gameUri` |
 * | `wc3jass`, `wc3lua`, `wc3as` | a trigger built, read-only | `builtUri` |
 * | `wc3expanded` | a script as its textmacros make it | `expandedUri` |
 * | `wc3merge`, `wc3made` | a merge's two sides | `mergeUri`, `madeUri` |
 * | `wc3-all-settings` | a `wc3.bni` with every setting | `allSettingsUri` |
 *
 * A view made of another document (the last four rows) has that
 * document's URI as its query, or its path: `sourceOfView`,
 * `manifestOfSettings`.
 */

const fs = require('fs')
const path = require('path')
const {Uri} = require('vscode')

/** Files inside maps. */
const MAP_SCHEME = 'wc3map'
/** Binary files' texts: object data, cameras, triggers, models ... */
const OBJECTS_SCHEME = 'wc3obj'
/** A piece of a map's custom script, as a document of its own (`registerPieces`). */
const PIECE_SCHEME = 'wc3code'
/** The game's files (`storage-explorer.js`): a model as its MDL text. */
const GAME_SCHEME = 'wc3game'
/** A trigger built, read-only, by the language's id (`registerTriggerJass`). */
const BUILT_SCHEMES = {jass: 'wc3jass', lua: 'wc3lua', angelscript: 'wc3as'}
/** A JASS file as its textmacros make it, read-only (`registerExpand`). */
const EXPANDED_SCHEME = 'wc3expanded'
/** What a build makes of the map's files: one function, read-only. */
const MADE_SCHEME = 'wc3made'
/** The merge's left text (`registerMade`): edited in memory. */
const MERGE_SCHEME = 'wc3merge'
/** A project's `wc3.bni` with every setting, read-only (`allSettings`). */
const ALL_SETTINGS_SCHEME = 'wc3-all-settings'

/** Archives a path can lead into: maps, and the game's `.mpq`s (the
 * server's `map::ARCHIVES`). */
const MAP_NAME = /\.(w3[xm]|mpq)$/i

/**
 * The map (or game `.mpq`) a path inside one is in: the nearest folder
 * above it named like an archive that's a file on disk.
 *
 * @param {string} file
 * @returns {string | null}
 */
function mapOf(file) {
    for (let dir = path.dirname(file); dir !== path.dirname(dir); dir = path.dirname(dir)) {
        if (!MAP_NAME.test(dir)) continue
        try {
            if (fs.statSync(dir).isFile()) return dir
        } catch {
            // Not there: keep looking above.
        }
    }
    return null
}

/** A file's URI: on disk, or inside a map (`wc3map:`). @param {string} file */
function fileUri(file) {
    return mapOf(file) === null ? Uri.file(file) : mapUri(file)
}

/** The `wc3map:` URI of a map file (the folder it opens as), or of a path inside one. @param {string} file */
function mapUri(file) {
    return Uri.file(file).with({scheme: MAP_SCHEME})
}

/** The text of a binary file (`wc3obj:`), on disk or inside a map. @param {string} file */
function textUri(file) {
    return Uri.file(file).with({scheme: OBJECTS_SCHEME})
}

/** A binary kept on disk as its text (`war3map.w3u.bni`; the server's `text_form.rs`). */
const TEXT_FORM = /\.(w3[abcdehiqrstu]|imp|wai|doo|wpm)\.bni$/i

/** What the model viewer opens of a model's file: a `.mdx`'s text (the file itself is binary), a `.mdl` as it is. @param {string} file */
function modelUri(file) {
    return /\.mdx$/i.test(file) ? textUri(file) : fileUri(file)
}

/** The piece of the custom script `script` (a `wc3obj:` URI) of the trigger `name`, or (`null`) the map's. */
function pieceUri(script, name) {
    const file = (name === null ? 'Map Script' : name).replace(/[\\/:*?"<>|]/g, '_') + '.j'
    return Uri.file(path.join(pathOf(script), file)).with({scheme: PIECE_SCHEME, query: name === null ? 'header' : `trigger=${encodeURIComponent(name)}`})
}

/** The custom script a piece is of (its `wc3obj:` URI). @param {import('vscode').Uri} uri */
function pieceScript(uri) {
    return textUri(path.dirname(pathOf(uri)))
}

/**
 * The file `name` of the game's files of the project at `root`, as if it
 * were in the project's folder, so the viewers find the project from it.
 *
 * @param {string} root
 * @param {string} graphics  '' (the project's), 'sd', 'hd'
 * @param {string} name  as the game names it (`Units\Human\...`)
 */
function gameUri(root, graphics, name) {
    return Uri.file(path.join(root, ...name.split(/[\\/]/))).with({scheme: GAME_SCHEME, query: new URLSearchParams({root, graphics}).toString()})
}

/** A `wc3game:` URI's project folder, graphics and name in the game. @param {import('vscode').Uri} uri */
function gameFileOf(uri) {
    const q = new URLSearchParams(uri.query)
    const root = q.get('root') ?? ''
    const name = uri.path.slice(Uri.file(root).path.length).replace(/^\/+/, '').replace(/\//g, '\\')
    return {root, graphics: q.get('graphics') ?? '', name}
}

/** A view (of `scheme`) made of the document `src`, shown as a file at `at`. */
const viewUri = (scheme, src, at) => Uri.from({scheme, path: at, query: src.toString()})

/** The document a view is made of. @param {import('vscode').Uri} uri */
const sourceOfView = uri => Uri.parse(uri.query)

/** The trigger (`.trg`) or a map's triggers (`.wtg`) `trg` built into `language`, whose files end with `ext`. */
function builtUri(language, ext, trg) {
    return viewUri(BUILT_SCHEMES[language], trg, `${trg.path.replace(/\.trg$/i, '')}.${ext}`)
}

/** `src` as its textmacros make it. @param {import('vscode').Uri} src */
const expandedUri = src => viewUri(EXPANDED_SCHEME, src, `${src.path.replace(/\.j$/i, '')}.expanded.j`)

/** The merge's left (what's the map's own) and right (what a build makes) of `src`. */
const mergeUri = src => viewUri(MERGE_SCHEME, src, `/${path.posix.basename(src.path)}`)
const madeUri = src => viewUri(MADE_SCHEME, src, `/${path.posix.basename(src.path)}`)

/** A `wc3.bni` with every setting, beside it, and back. @param {import('vscode').Uri} manifest */
const allSettingsUri = manifest => sibling(manifest, 'wc3 (all settings).bni').with({scheme: ALL_SETTINGS_SCHEME})
const manifestOfSettings = uri => sibling(uri, 'wc3.bni').with({scheme: 'file'})

/**
 * The path a URI names, of whatever scheme: `fsPath`, which in a scheme
 * that isn't `file` drops the server of a network folder
 * (`\\server\share`), so nobody else asks for it.
 *
 * @param {import('vscode').Uri} [uri]
 */
function pathOf(uri) {
    return uri?.authority && uri.scheme !== 'file' ? uri.with({scheme: 'file', query: '', fragment: ''}).fsPath : uri?.fsPath
}

/** The file named `name` beside `uri`, in its scheme. @param {import('vscode').Uri} uri @param {string} name */
function sibling(uri, name) {
    return uri.with({path: path.posix.join(path.posix.dirname(uri.path), name)})
}

/** `uri` with its extension made `ext` (`.png`), in its scheme. @param {import('vscode').Uri} uri @param {string} ext */
function withExtension(uri, ext) {
    return uri.with({path: uri.path.replace(/\.[^./]+$/, ext)})
}

/** Is it a file, on disk or inside a map: does it have a path? @param {import('vscode').Uri} uri */
function hasPath(uri) {
    return uri.scheme === 'file' || uri.scheme === MAP_SCHEME
}

/**
 * A document's id in the server's protocol: its path for a file (inside a
 * map too), so it matches the files the server finds on disk itself; its
 * URI otherwise.
 *
 * @param {import('vscode').TextDocument} doc
 */
function idOf(doc) {
    return hasPath(doc.uri) ? pathOf(doc.uri) : doc.uri.toString()
}

/**
 * The URI for an id. An untitled URI (`untitled:Untitled-1`) is never an
 * absolute path, so the two can't be confused.
 *
 * @param {string} id
 */
function uriOf(id) {
    return path.isAbsolute(id) ? fileUri(id) : Uri.parse(id)
}

module.exports = {
    MAP_SCHEME, OBJECTS_SCHEME, PIECE_SCHEME, GAME_SCHEME, BUILT_SCHEMES, EXPANDED_SCHEME, MADE_SCHEME, MERGE_SCHEME, ALL_SETTINGS_SCHEME,
    MAP_NAME, TEXT_FORM, mapOf, fileUri, mapUri, textUri, modelUri, pieceUri, pieceScript, gameUri, gameFileOf,
    sourceOfView, builtUri, expandedUri, mergeUri, madeUri, allSettingsUri, manifestOfSettings,
    sibling, withExtension, pathOf, hasPath, idOf, uriOf,
}
