'use strict'

/**
 * WC3 extension entry point: a thin shell around the language backend,
 * `wc3 server` (see `../server`; `../cli` is the one binary, `wc3`, whose
 * `wc3 mcp` is the MCP server). All language logic is in Rust.
 *
 * The extension starts the server and talks to it over stdio in a small
 * binary protocol (`protocol.js`). It only reports what happens to
 * documents (opened, edited, language changed, closed) plus the workspace
 * folders. The server keeps every file of every project in memory, watches
 * the disk itself, and answers each change with one message per file
 * holding everything it knows about it (diagnostics, and semantic tokens
 * for open documents), including files that were never opened. Nothing
 * here asks the server anything: diagnostics are applied as they arrive,
 * and highlighting is served from the last tokens received. Only what
 * depends on the cursor is asked: go to definition, find references,
 * hover, symbol search and rename are answered from the server's symbol
 * index.
 *
 * Scripts inside maps (`.w3x`, `.w3m`) are files of the model too, at a
 * path inside the map's (`<map.w3x>/war3map.j`), and so are the game's
 * `common.j` and `Blizzard.j` when they come from its `.mpq`s. VS Code can't read them,
 * so they're shown under the `wc3map:` scheme with that path: a file
 * system whose every operation the server carries out with `storm-rs`
 * (`server/src/mapfs.rs`). A map opens as a workspace folder (Open Map as
 * Folder, from the Explorer, the WC3 Maps list, or the page a map file
 * opens in), and then its files are listed, opened, saved, copied, added,
 * renamed and deleted like any others. The game's `.mpq`s are read-only.
 *
 * Every picture opens in one viewer (`images.js`, `webview/texture.js`):
 * the game's textures (BLP, DDS, TGA) and the formats people draw in;
 * Convert Images… writes them as one another. The server decodes and
 * converts (`server/src/texture.rs`), and the page draws the mips.
 * A shadow map (`.shd`) too, its size its terrain's (the `war3map.w3e`
 * beside it, which the server reads). A pathing map (`.wpm`), which has
 * no text, opens there too: the server
 * draws it as the game's pathing textures draw pathing (red: no walking,
 * green: no flying, blue: no building) and sends each cell's flags, and
 * the page shows one flag at a time and names a cell's flags under the
 * cursor.
 *
 * Object data (`.w3a`, `.w3b`, `.w3d`, `.w3h`, `.w3q`, `.w3t`, `.w3u`)
 * opens as text: its BNI text form (`w3abdhqtu-rs`), under the `wc3obj:`
 * scheme with the file's path. That file system reads the file (from disk
 * or from inside a map) and has the server turn it into text; saving has
 * the server turn the text back into the file's bytes, and fails with the
 * reason when it can't. While it's edited, the text is a BNI document like
 * any other (highlighting, diagnostics), under the language of its file
 * (`w3a` ...), which the server reads as BNI.
 *
 * Cameras (`.w3c`) open the same way, through the same scheme: their text
 * form is BNI too, a section per camera (`w3c-rs`, `server/src/cameras.rs`).
 * Which fields a camera has depends on the game (1.31 added a local
 * rotation), which the server reads from the map's `war3map.w3i`.
 * Regions (`.w3r`) too: a section per region (`w3r-rs`,
 * `server/src/regions.rs`), a weather's name as an inlay hint after its
 * id, and `color=` as a color the picker changes. Sounds (`.w3s`) too
 * (`w3s-rs`, `server/src/sounds.rs`), with the names of their EAX
 * setting, channel and flags as inlay hints. The custom script (`.wct`)
 * too (`wct-rs`, `server/src/customtext.rs`): its text is the code, one
 * piece after another after `// @wct` marker lines, and it's code of the
 * project in the server's model; while open, the text stands for the
 * file there.
 *
 * Terrain (`.w3e`) too, but only its header: tilesets, size, position
 * (`w3e-rs`, `server/src/terrain.rs`). Saving puts the header onto the
 * file as it is, its points kept, and fails when they don't allow it.
 *
 * txt2 (`.txt2`, XGM's markup) is highlighted by the server
 * (`txt2-rs`) and has a preview beside it, as Markdown does
 * (`registerTxt2Preview`).
 *
 * Map info (`.w3i`) too: a `[w3i]` section, then a section per player,
 * force, upgrade, tech and random table (`w3i-rs`, `server/src/mapinfo.rs`).
 * Imported files (`.imp`, `imp-rs`) and minimap icons (`.mmp`, `mmp-rs`,
 * colors in the picker) too. Replays (`.w3g`) too (`w3g-rs`,
 * `server/src/replays.rs`): the game, its settings, players and slots,
 * then a line a record (turns, each player's actions, checksums, chat),
 * the game's time after each turn and an action's fields' names as inlay
 * hints. What a map places (`.doo`: `war3map.doo`
 * doodads, `war3mapUnits.doo` units, its own language) too (`doo-rs`,
 * `server/src/placement.rs`), the layout from the `war3map.w3i` beside it.
 * Triggers (`.wtg`) too (`wtg-rs`, `server/src/triggers.rs`): their
 * events, conditions and actions as lines of calls; the server reads them
 * with the project's `UI\TriggerData.txt`. A trigger of its own (`.trg`,
 * one `[trigger]` of that text, its folder its category) opens as World
 * Editor shows it (`registerTrigger`, `webview/triggers.js`), and so does the
 * `.wtg`'s text, with the map's tree beside (`webview/triggers.js` with `wtg`); Show JASS
 * shows what it's built into (`registerTriggerJass`). A collection of object data
 * (`.w3o`, World Editor's export) too: `[w3o]`, then each kind's text form.
 *
 * In `wc3.bni`, the paths of `game=`, `sources=`, `exclude=` and `root=`
 * complete from the disk and every folder along them is a link that reveals that folder (in the
 * Explorer when it's in the workspace, in the system's file manager
 * otherwise). The server finds both (`server/src/paths.rs`).
 */

const path = require('path')
const fs = require('fs')
const {spawn, execFile, execFileSync} = require('child_process')
const {
    workspace,
    languages,
    window,
    commands,
    CompletionItem,
    CompletionItemKind,
    DocumentLink,
    DocumentSymbol,
    DocumentHighlight,
    DocumentHighlightKind,
    FoldingRange,
    SignatureHelp,
    SignatureInformation,
    ParameterInformation,
    Uri,
    Range,
    RelativePattern,
    Location,
    TextEdit,
    Hover,
    MarkdownString,
    SymbolInformation,
    SymbolKind,
    WorkspaceEdit,
    Diagnostic,
    DiagnosticTag,
    DiagnosticRelatedInformation,
    EventEmitter,
    SemanticTokens,
    SemanticTokensLegend,
    ThemeColor,
    TreeItem,
    TreeItemCollapsibleState,
    FileSystemError,
    FileType,
    FilePermission,
    FileChangeType,
    FileDecoration,
    Disposable,
    CodeAction,
    CodeActionKind,
    QuickPickItemKind,
    InlayHint,
    InlayHintKind,
    Position,
    Color,
    ColorInformation,
    ColorPresentation,
    ViewColumn,
    Selection,
    TextEditorRevealType,
    env,
    lm,
    McpStdioServerDefinition,
    CodeLens,
    ProgressLocation,
    extensions,
    TabInputCustom,
} = require('vscode')
const {kitHead, nonceOf, esc, saidWhileBusy, waitingPage} = require('./webview-kit')
const {takeDrops, useBinary} = require('./file-drop')
const noTriggers = require('./no-triggers')
const {encode, decode, FrameReader, QUERY, FS_OP, FS_FLAG, OBJECTS_OP} = require('./protocol.js')
const {registerWorldEditor} = require('./world-editor.js')
const {createServerStatus} = require('./server-status.js')
const {triggerMarkup, triggerHead} = require('./trigger-markup.js')
const {isBni} = require('./bni-names.js')
const bniEdit = require('./manifest-edit')
/** A project's settings: `wc3.bni`, `wc3.local.bni`. */
const SETTINGS_PATTERN = '**/{wc3,wc3.local}.bni'
const disk = require('./disk')
const {manifestOf, manifests, runWc3, saveFiles, isSettings, settingsText, fileFor, applyText, addText} = require('./project')
const {
    TEXT_FORM, MAP_SCHEME, OBJECTS_SCHEME, PIECE_SCHEME, GAME_SCHEME, BUILT_SCHEMES, EXPANDED_SCHEME, MADE_SCHEME, MERGE_SCHEME, ALL_SETTINGS_SCHEME,
    MAP_NAME, mapOf, fileUri, mapUri, textUri, pieceUri, pieceScript,
    sourceOfView, builtUri, expandedUri, mergeUri, madeUri, allSettingsUri, manifestOfSettings,
    sibling, withExtension, pathOf, hasPath, idOf, uriOf,
} = require('./uris')

/**
 * What a trigger is shown built into (`registerTriggerJass`): each
 * language's scheme, file extension, query, command, name and icon.
 */
const SHOWN = [
    {id: 'jass', scheme: BUILT_SCHEMES.jass, ext: 'j', query: 'TRIGGER_JASS', command: 'wc3.trg.showJass', name: 'JASS', icon: 'jass.svg'},
    {id: 'lua', scheme: BUILT_SCHEMES.lua, ext: 'lua', query: 'TRIGGER_LUA', command: 'wc3.trg.showLua', name: 'Lua', icon: 'lua.svg'},
    {id: 'angelscript', scheme: BUILT_SCHEMES.angelscript, ext: 'as', query: 'TRIGGER_ANGELSCRIPT', command: 'wc3.trg.showAngelScript', name: 'AngelScript', icon: 'as.svg'},
]

/** The languages of object-data files (`package.json`), one per type, of
 * camera files (`w3c`), terrain (`w3e`), map info (`w3i`), regions
 * (`w3r`), sounds (`w3s`) and the custom script (`wct`, whose text is
 * code: JASS, or Lua in a Lua map). As `wc3obj:` text they're BNI; a file opened as is is binary,
 * not text. */
const OBJECT_LANGUAGES = new Set(['w3a', 'w3b', 'w3d', 'w3h', 'w3q', 'w3t', 'w3u', 'w3c', 'w3e', 'w3i', 'w3r', 'w3s', 'wai', 'wct', 'mmp', 'w3g', 'doo', 'wc3-units', 'wtg', 'w3o', 'mdx', 'wpm'])

/** Language ids the server analyzes (its `Language::from_id`). */
const LANGUAGES = new Set(['jass', 'zinc', 'lua', 'angelscript', 'bni', 'slk', 'wts', 'txt2', 'fdf', 'wc3-toc', 'trg', 'mdl', ...OBJECT_LANGUAGES])

/** How long highlighting waits for the server to analyze a new version. */
const TOKENS_WAIT_MS = 1000

/** @type {import('child_process').ChildProcess | null} */
let server = null
/** The status bar's item of what the server is busy with (`server-status.js`). */
let serverStatus = null

/** @type {import('vscode').DiagnosticCollection} */
let diagnostics
/**
 * Where each file's problems are shown: id → the URI they were set on. A
 * file's URI changes with what's on disk (a map's file is `wc3map:` while
 * the map is a file, `file:` once it's gone: turned into a folder,
 * deleted), so its problems are cleared where they were shown, not where
 * it would be now.
 * @type {Map<string, import('vscode').Uri>}
 */
const shownAt = new Map()

/** Documents open in the editor that the server knows: id → languageId. */
const tracked = new Map()
/** Folding asked again (no answer came: the server busy). */
const foldsChanged = new EventEmitter()
const FOLDS_AGAIN_MS = 1000

/**
 * VS Code reports a language change as close + open of the same document
 * in one go. A close waits a tick, so an open right after it becomes one
 * `lang` message instead. id → timer.
 */
const pendingClose = new Map()

/** The last tokens per open document: id → {version, data}. */
const tokens = new Map()

/** Highlighting requests waiting for a newer version: id → [{version, done}]. */
const waiting = new Map()

const tokensChanged = new EventEmitter()

/** The quick fix the server sent with a diagnostic. */
const fixes = new WeakMap()

/** How long a query waits for its answer. */
const QUERY_TIMEOUT_MS = 5000
// The trigger editor's: it says what it waits for, so it waits a project's reading out.
const TRIGGER_TIMEOUT_MS = 120000
// An outline: VS Code keeps an empty one till the text changes, so one
// asked while a big project is read again is waited for.
const OUTLINE_TIMEOUT_MS = 120000
// Fix proves each fix by reading the code again: a deprotected map's
// script (1.7 MB, 27,000 fixes) takes ~10 s.
const FIX_TIMEOUT_MS = 300000

let nextRequest = 0

/** Queries waiting for their answer: request → resolve. */
const pendingQueries = new Map()

/** Server symbol kinds → VS Code's. */
const SYMBOL_KIND = {
    function: SymbolKind.Function,
    native: SymbolKind.Function,
    global: SymbolKind.Variable,
    constant: SymbolKind.Constant,
    local: SymbolKind.Variable,
    parameter: SymbolKind.Variable,
    type: SymbolKind.Class,
    library: SymbolKind.Namespace,
    struct: SymbolKind.Struct,
    interface: SymbolKind.Interface,
    module: SymbolKind.Module,
    method: SymbolKind.Method,
    field: SymbolKind.Field,
    namespace: SymbolKind.Namespace,
    class: SymbolKind.Class,
    enum: SymbolKind.Enum,
    'enum member': SymbolKind.EnumMember,
    frame: SymbolKind.Object,
    key: SymbolKind.Key,
}

/**
 * Resolves the binary the extension ships, `wc3` (`wc3 server`, the
 * language backend; `wc3 mcp`, the MCP server).
 *
 * The newest of the packaged, cross-compiled binary under `./bin/` (produced by
 * `server/build.sh` / `server/build-mac.sh`: `<name>-macos` /
 * `<name>-linux` / `<name>-windows.exe`). It lives inside the extension
 * folder itself, because `vsce` only packages files under the folder that
 * holds `package.json`) and a local dev build
 * (`<cargo's build folder>/{release,debug}/<name>`: `cargoTarget`), so
 * day-to-day development doesn't require the full cross-compile.
 *
 * @param {import('vscode').ExtensionContext} context
 * @param {string} name the binary's name
 * @param {string} crateDir the crate's folder, for the dev build
 * @returns {string | null} null if the platform isn't supported.
 */
/**
 * Where cargo builds `crateDir` (`cargo metadata`'s target_directory, run
 * in the crate's folder: Work/.cargo/config.toml shares one folder among
 * the projects); `<crate>/target` when cargo can't say (none installed,
 * no checkout).
 *
 * @param {string} crateDir
 * @returns {string}
 */
function cargoTarget(crateDir) {
    let t = cargoTargets.get(crateDir)
    if (t) return t
    t = path.join(crateDir, 'target')
    if (fs.existsSync(path.join(crateDir, 'Cargo.toml'))) {
        for (const cargo of ['cargo', path.join(require('os').homedir(), '.cargo', 'bin', 'cargo')]) {
            try {
                const out = execFileSync(cargo, ['metadata', '--no-deps', '--format-version', '1'], {cwd: crateDir, encoding: 'utf8', stdio: ['ignore', 'pipe', 'ignore'], timeout: 20000})
                t = JSON.parse(out).target_directory
                break
            } catch {}
        }
    }
    cargoTargets.set(crateDir, t)
    return t
}
/** @type {Map<string, string>} */
const cargoTargets = new Map()

function binaryPath(context, name, crateDir) {
    const suffix = {win32: 'windows.exe', darwin: 'macos', linux: 'linux'}[process.platform]
    if (!suffix) return null

    // The newest of the packaged one and the dev builds: in a checkout a
    // packaged binary left from the last release is older than the code.
    const devName = process.platform === 'win32' ? `${name}.exe` : name
    const target = cargoTarget(crateDir)
    const found = [
        path.join(context.extensionPath, 'bin', `${name}-${suffix}`),
        path.join(target, 'release', devName),
        path.join(target, 'debug', devName),
    ].filter(p => fs.existsSync(p))
    if (!found.length) return path.join(target, 'debug', devName)
    return found.reduce((a, b) => fs.statSync(b).mtimeMs > fs.statSync(a).mtimeMs ? b : a)
}

/**
 * The one binary the extension ships, `wc3` (`wc3 server` is the language
 * backend, `wc3 mcp` the MCP server); its dev build is `../cli`'s.
 *
 * @param {import('vscode').ExtensionContext} context
 */
function serverBinaryPath(context) {
    const found = binaryPath(context, 'wc3', path.join(context.extensionPath, '..', 'cli'))
    if (!found) window.showErrorMessage(`WC3: unsupported platform: ${process.platform}`)
    return found
}

/**
 * Splitting a script into files (`wc3.jass.split`, the button over a `.j`
 * and its Explorer menu): a map's `war3map.j` taken apart into a
 * project's code by what its parts are (`wc3 split`,
 * `wc3_server::split`): triggers, JassHelper's structs and libraries,
 * cJass's, the map's (what a build makes again), functions with what only
 * they call, shared globals. What it would write is shown first; the
 * files go into a folder of the file's name beside it, and the file is
 * removed. The tests pass `{yes: true}` for the answer; the command gives
 * back the folder and its files.
 *
 * @param {import('vscode').ExtensionContext} context
 * @param {string} binary
 */
function registerSplit(context, binary) {
    const wc3 = args => runWc3(binary, args)
    context.subscriptions.push(commands.registerCommand('wc3.jass.split', async (arg, opts) => {
        const uri = arg instanceof Uri ? arg : window.activeTextEditor?.document.uri
        if (!uri || uri.scheme !== 'file' || !/\.j$/i.test(pathOf(uri))) return window.showWarningMessage('WC3: split which .j file?')
        const doc = workspace.textDocuments.find(d => pathOf(d.uri) === pathOf(uri))
        if (doc?.isDirty) await doc.save()
        const file = pathOf(uri)
        const to = file.replace(/\.j$/i, '')
        const plan = await wc3(['split', file, '--to', to, '--dry'])
        if (plan.code !== 0) return window.showErrorMessage(`WC3: ${plan.err.trim() || 'the split failed'}`)
        const {files} = JSON.parse(plan.out)
        const count = {}
        for (const f of files) {
            const kind = f.path.includes('/') ? f.path.split('/')[0] : f.path
            count[kind] = (count[kind] || 0) + 1
        }
        const what = Object.entries(count).map(([k, n]) => k.endsWith('.j') ? k : `${k}/ ${n}`).join(', ')
        const functions = files.reduce((n, f) => n + f.functions, 0)
        const go = opts?.yes ? 'Split' : await window.showInformationMessage(
            `Split ${path.basename(file)} into ${files.length} files in ${path.basename(to)}/?`,
            {modal: true, detail: `${what}.\n${functions} functions. Files of the same names there are replaced; ${path.basename(file)} is removed.`},
            'Split',
        )
        if (go !== 'Split') return
        const done = await wc3(['split', file, '--to', to, '--remove'])
        if (done.code !== 0) return window.showErrorMessage(`WC3: ${done.err.trim() || 'the split failed'}`)
        for (const tab of window.tabGroups.all.flatMap(g => g.tabs)) {
            if (pathOf(tab.input?.uri) === file) await window.tabGroups.close(tab)
        }
        await commands.executeCommand('revealInExplorer', Uri.file(to))
        window.showInformationMessage(`WC3: ${path.basename(file)} split into ${files.length} files in ${path.basename(to)}/`)
        return {to, files}
    }))
}

/**
 * Registers the MCP server (`wc3 mcp`) with VS Code
 * (`contributes.mcpServerDefinitionProviders`, id `wc3`): chat agents in
 * VS Code get its tools for the game's files (SLK, MPQ, object data,
 * triggers, code ...). VS Code starts it over stdio when a chat wants it,
 * in the first workspace folder, so relative paths are the project's. The
 * same binary as the language backend (`serverBinaryPath`). Skipped where
 * VS Code has no MCP API.
 *
 * @param {import('vscode').ExtensionContext} context
 */
function registerMcp(context) {
    if (!lm?.registerMcpServerDefinitionProvider || !McpStdioServerDefinition) return
    const command = binaryPath(context, 'wc3', path.join(context.extensionPath, '..', 'cli'))
    if (!command) return

    const changed = new EventEmitter()
    context.subscriptions.push(
        changed,
        // The folder it starts in follows the workspace.
        workspace.onDidChangeWorkspaceFolders(() => changed.fire()),
        lm.registerMcpServerDefinitionProvider('wc3', {
            onDidChangeMcpServerDefinitions: changed.event,
            provideMcpServerDefinitions() {
                if (!fs.existsSync(command)) return []
                const server = new McpStdioServerDefinition(
                    'WC3',
                    command,
                    ['mcp'],
                    // Background removal's networks: the extension's (`rmbg.js`).
                    // The game's declarations: the editor's kept copy (`declarations.js`).
                    {WC3_RMBG_HOME: path.join(pathOf(context.globalStorageUri), 'rmbg'), WC3_BRIDGE: require('./bridge').bridgeAddress(), WC3_DECLARATIONS: require('./declarations').declarationsFile(context)},
                    // A new version of the extension restarts it.
                    context.extension.packageJSON.version,
                )
                const folder = workspace.workspaceFolders?.[0]
                if (folder) server.cwd = folder.uri
                return [server]
            },
        }),
    )
}

/** @param {Buffer} frame */
function send(frame) {
    if (server && server.stdin.writable) server.stdin.write(frame)
}

/** @param {import('vscode').TextDocument} doc */
function supported(doc) {
    if (!LANGUAGES.has(doc.languageId)) return false
    // A game's model (`wc3game:`) is its MDL text as the objects' are.
    // (Or kept on disk as that text: `war3map.w3u.bni`.)
    if (OBJECT_LANGUAGES.has(doc.languageId) && !(doc.uri.scheme === 'file' && TEXT_FORM.test(doc.uri.path))) return doc.uri.scheme === OBJECTS_SCHEME || (doc.languageId === 'mdx' && doc.uri.scheme === GAME_SCHEME)
    // A trigger's JASS (Show JASS), a project's all settings: analyzed as
    // any text of their language without a file, for their highlighting.
    return hasPath(doc.uri) || doc.uri.scheme === 'untitled' || doc.uri.scheme === ALL_SETTINGS_SCHEME
        || SHOWN.some(s => s.scheme === doc.uri.scheme)
        // Views of code (what a build makes, a file without it, what
        // textmacros make): highlighted, their problems not said.
        || doc.uri.scheme === MADE_SCHEME || doc.uri.scheme === MERGE_SCHEME || doc.uri.scheme === EXPANDED_SCHEME
        // The game's files: highlighted, their problems not said.
        || doc.uri.scheme === GAME_SCHEME
}

/** The Explorer's badges of the projects loading (`loading-badges.js`). */
let loadingBadges = null

/** The game's declarations asked for and kept (`declarations.js`). */
let declarations = null

/** Sends the folders, then waits for the server to have loaded them. */
function sendRoots() {
    const roots = (workspace.workspaceFolders || [])
        .filter(f => f.uri.scheme === 'file')
        .map(f => pathOf(f.uri))
    send(encode.init(roots))
    if (!server || !loadingBadges) return
    loadingBadges.loading()
    const request = nextRequest = (nextRequest + 1) >>> 0
    loadedRequest = request
    pendingQueries.set(request, () => {
        if (loadedRequest === request) loadingBadges.loaded()
    })
    send(encode.query(request, QUERY.LOADED, '', {line: 0, character: 0}, ''))
}
/** The latest `QUERY.LOADED` sent: an earlier one's answer is not the end. */
let loadedRequest = 0

/** @param {import('vscode').TextDocument} doc */
function onOpen(doc) {
    const id = idOf(doc)
    const timer = pendingClose.get(id)
    if (timer !== undefined) {
        // The second half of a language change.
        clearTimeout(timer)
        pendingClose.delete(id)
        if (supported(doc)) {
            tracked.set(id, doc.languageId)
            send(encode.lang(id, doc.languageId))
        } else {
            forget(id)
        }
        return
    }
    if (!supported(doc) || tracked.has(id)) return
    tracked.set(id, doc.languageId)
    // The text form of object data names the file it shows, so the server
    // finds its project: its settings and its game's metadata.
    const file = hasPath(doc.uri) || doc.uri.scheme === OBJECTS_SCHEME ? pathOf(doc.uri) : ''
    send(encode.open(id, file, doc.languageId, doc.version, doc.getText()))
}

/** @param {import('vscode').TextDocument} doc */
function onClose(doc) {
    const id = idOf(doc)
    if (!tracked.has(id)) return
    pendingClose.set(id, setTimeout(() => {
        pendingClose.delete(id)
        forget(id)
    }, 0))
}

/**
 * The editor let go of a document. Its diagnostics stay until the server
 * says otherwise: a project file keeps being reported from disk.
 *
 * @param {string} id
 */
function forget(id) {
    tracked.delete(id)
    tokens.delete(id)
    send(encode.close(id))
}

/** Changes of the `wc3obj:` texts and of the custom scripts' pieces, for VS Code. */
const objectsChanged = new EventEmitter()
const piecesChanged = new EventEmitter()

/** `wc3obj:` texts VS Code watches (open in an editor of any kind). @type {Map<string, import('vscode').Uri>} */
const watchedTexts = new Map()

/** The file on disk the text `uri` (`wc3obj:`, a piece) is of: itself, its custom script, or the map it's in. */
function diskFile(uri) {
    const file = uri.scheme === PIECE_SCHEME ? path.dirname(pathOf(uri)) : pathOf(uri)
    return mapOf(file) ?? file
}

const isText = uri => uri.scheme === OBJECTS_SCHEME || uri.scheme === PIECE_SCHEME

/**
 * Files changed on disk, for the texts made of them (`wc3obj:`, a custom
 * script's pieces), which VS Code keeps a while after, sometimes with no
 * tab. Changed or made again: read again. Deleted: not the project's any
 * more, the server forgets them and what it said of them goes; one changed
 * and not saved stays: it's all that's left of the file.
 *
 * @param {import('./disk').Change[]} changes
 */
function textsChanged(changes) {
    const changeOf = uri => isText(uri) ? changes.findLast(c => disk.touches(c, diskFile(uri))) : undefined
    const docs = new Map(workspace.textDocuments.filter(d => isText(d.uri)).map(d => [d.uri.toString(), d]))
    const unsaved = new Set([...docs.values()].filter(d => d.isDirty).map(d => diskFile(d.uri).toLowerCase()))
    const kept = uri => unsaved.has(diskFile(uri).toLowerCase())
    const uris = new Map([...watchedTexts, ...[...docs].map(([key, d]) => [key, d.uri])])
    for (const [key, uri] of uris) {
        const change = changeOf(uri)
        if (!change) continue
        const piece = uri.scheme === PIECE_SCHEME
        const fire = type => (piece ? piecesChanged : objectsChanged).fire([{type, uri}])
        const doc = docs.get(key)
        if (change.kind === 'deleted') {
            if (kept(uri)) continue
            if (doc && tracked.has(idOf(doc))) forget(idOf(doc))
            fire(FileChangeType.Deleted)
            continue
        }
        if (change.kind === 'created') fire(FileChangeType.Created)
        // A piece follows its custom script's text.
        if (!piece) fire(FileChangeType.Changed)
        // Closed for the server while the file was gone.
        if (doc) onOpen(doc)
    }
    const stale = []
    diagnostics.forEach(uri => { if (changeOf(uri)?.kind === 'deleted' && !kept(uri)) stale.push(uri) })
    for (const uri of stale) diagnostics.delete(uri)
}

/**
 * A map's triggers that aren't there begun (`no-triggers.js`), for an
 * editor on them. A text of files deleted since, which VS Code keeps a
 * while, is the begun one's from here, and the server's again.
 * @param {string} wtg
 */
async function beginTriggers(wtg) {
    for (const file of await noTriggers.begin(wtg)) {
        const uri = textUri(file)
        const doc = workspace.textDocuments.find(d => d.uri.toString().toLowerCase() === uri.toString().toLowerCase())
        if (!doc || doc.isDirty) continue
        objectsChanged.fire([{type: FileChangeType.Created, uri}, {type: FileChangeType.Changed, uri}])
        const end = Date.now() + 2000
        while (doc.getText() !== noTriggers.textOf(file) && !doc.isClosed && Date.now() < end) await new Promise(r => setTimeout(r, 50))
        if (!doc.isClosed) onOpen(doc)
    }
}

/** @param {import('vscode').TextDocumentChangeEvent} e */
function onChange(e) {
    const id = idOf(e.document)
    if (!tracked.has(id) || e.contentChanges.length === 0) return
    send(encode.edit(id, e.document.version, e.contentChanges))
}

/**
 * The scripts a build made (a map's `war3map.j`, `Scripts\war3map.j`, a
 * build's output), by id, as the server says (`generated`): the next build
 * makes them anew. A lens over the first line and a mark in the explorer
 * say so; they can still be edited (a hotfix).
 */
const generated = new Set()
const generatedChanged = new EventEmitter()

/** @param {import('./protocol.js').ServerMessage & {kind: 'file'}} msg */
/** Lint rules whose code does nothing: shown faded. */
const FADED = new Set(['unused-local', 'unused-assignment', 'unused-function', 'unused-global'])

function onFile(msg) {
    // A file that left the model comes with `generated` off.
    if (msg.generated !== generated.has(msg.id)) {
        if (msg.generated) generated.add(msg.id)
        else generated.delete(msg.id)
        generatedChanged.fire(uriOf(msg.id))
    }
    // Any file: open ones and project files the editor never opened. A
    // project's all settings: none, its wc3.bni says them (the view is
    // highlighted, not checked: it repeats [build] as wc3.bni does).
    const uri = uriOf(msg.id)
    // Said of a binary file's text before the server heard it's closed.
    if (msg.id.startsWith(`${OBJECTS_SCHEME}:`) && !tracked.has(msg.id)) msg.diagnostics = []
    // Of a file before the server heard it's deleted.
    if (msg.diagnostics.length && !tracked.has(msg.id) && path.isAbsolute(msg.id) && disk.gone(diskFile(uri))) msg.diagnostics = []
    const before = shownAt.get(msg.id)
    if (before && before.toString() !== uri.toString()) diagnostics.delete(before)
    if (msg.diagnostics.length) shownAt.set(msg.id, uri)
    else shownAt.delete(msg.id)
    diagnostics.set(uri, uri.scheme === ALL_SETTINGS_SCHEME || uri.scheme === GAME_SCHEME ? [] : msg.diagnostics.map(d => {
        const [sl, sc, el, ec] = d.range
        const diagnostic = new Diagnostic(new Range(sl, sc, el, ec), d.message, d.severity)
        diagnostic.source = 'wc3'
        // The lint rule, as named in `[lint]` of wc3.bni.
        if (d.rule) diagnostic.code = d.rule
        // Code that does nothing shown faded.
        if (FADED.has(d.rule)) diagnostic.tags = [DiagnosticTag.Unnecessary]
        if (d.fix) fixes.set(diagnostic, d.fix)
        // Places that go with it: a macro's problem, where it's used.
        if (d.related.length) {
            diagnostic.relatedInformation = d.related.map(r => {
                const [rsl, rsc, rel, rec] = r.range
                return new DiagnosticRelatedInformation(new Location(uriOf(r.id), new Range(rsl, rsc, rel, rec)), r.message)
            })
        }
        return diagnostic
    }))

    // A custom script's pieces open: theirs.
    if (/\.wct$/i.test(msg.id)) showPieceDiagnostics(uriOf(msg.id))

    // Highlighting only matters for what's open.
    if (!tracked.has(msg.id)) return
    tokens.set(msg.id, {version: msg.version, data: msg.tokens})
    const queue = waiting.get(msg.id) || []
    const ready = queue.filter(w => w.version <= msg.version)
    const still = queue.filter(w => w.version > msg.version)
    if (still.length) waiting.set(msg.id, still)
    else waiting.delete(msg.id)
    for (const w of ready) w.done()
    // Nobody asked for this version (a manifest change re-analyzed the
    // file, say): tell VS Code to ask again.
    if (ready.length === 0) tokensChanged.fire()
}

/**
 * Asks the server; resolves with its answer, or `null` if there's no
 * server or it doesn't answer in time.
 *
 * @param {number} kind  one of QUERY
 * @param {string} id
 * @param {{line: number, character: number}} pos
 * @param {string} [text]
 * @param {number} [timeout]  ms
 * @returns {Promise<{text: string, locations: import('./protocol.js').WireLocation[]} | null>}
 */
function query(kind, id, pos, text = '', timeout = QUERY_TIMEOUT_MS) {
    if (!server) return Promise.resolve(null)
    const request = nextRequest = (nextRequest + 1) >>> 0
    return new Promise(resolve => {
        const timer = setTimeout(() => {
            pendingQueries.delete(request)
            resolve(null)
        }, timeout)
        pendingQueries.set(request, answer => {
            clearTimeout(timer)
            resolve(answer)
        })
        send(encode.query(request, kind, id, pos, text))
    })
}

/** @param {import('./protocol.js').WireLocation} l */
function toLocation(l) {
    const [sl, sc, el, ec] = l.range
    return new Location(uriOf(l.id), new Range(sl, sc, el, ec))
}

/** @param {import('./protocol.js').WireLocation} l */
function toSymbol(l) {
    return new SymbolInformation(l.name, SYMBOL_KIND[l.kind] ?? SymbolKind.Variable, l.container, toLocation(l))
}

/**
 * A file's outline as a tree of blocks: each declaration its whole block
 * where the server gives one (a function to its `endfunction`), else its
 * name, under the block it's in. VS Code's sticky scroll, breadcrumbs and
 * outline follow the cursor by these ranges.
 *
 * @param {import('./protocol.js').WireLocation[]} list
 */
function blockTree(list) {
    const roots = []
    /** @type {DocumentSymbol[]} */
    const open = []
    const items = list.map(l => {
        const name = new Range(...l.range)
        const range = l.block ? new Range(...l.block).union(name) : name
        return new DocumentSymbol(l.name, l.container, SYMBOL_KIND[l.kind] ?? SymbolKind.Variable, range, name)
    }).sort((a, b) => a.range.start.compareTo(b.range.start) || b.range.end.compareTo(a.range.end))
    for (const s of items) {
        while (open.length && !open[open.length - 1].range.contains(s.range)) open.pop()
        if (open.length) open[open.length - 1].children.push(s)
        else roots.push(s)
        open.push(s)
    }
    return roots
}

/**
 * A frame file's outline as a tree: each declaration under the nearest
 * one before it that its container names (a frame in its parent, a key
 * in its table, which has no declaration of its own: a node for it).
 *
 * @param {import('./protocol.js').WireLocation[]} list  in source order
 */
function frameTree(list) {
    const roots = []
    /** @type {{name: string, node: DocumentSymbol}[]} */
    const seen = []
    for (const l of list) {
        const range = new Range(...l.range)
        const node = new DocumentSymbol(l.name, '', SYMBOL_KIND[l.kind] ?? SymbolKind.Variable, range, range)
        let parent = l.container ? [...seen].reverse().find(s => s.name === l.container)?.node : undefined
        if (l.container && !parent) {
            parent = new DocumentSymbol(l.container, '', SymbolKind.Namespace, range, range)
            seen.push({name: l.container, node: parent})
            roots.push(parent)
        }
        if (parent) {
            parent.children.push(node)
            // The parent covers its children, so the outline follows the cursor.
            parent.range = parent.range.union(range)
        } else {
            roots.push(node)
        }
        seen.push({name: l.name, node})
    }
    return roots
}

/**
 * Asks the server about a rename. A refusal (the server's reason, in the
 * answer's text) is thrown, which VS Code shows to the user.
 *
 * @param {number} kind  QUERY.PREPARE_RENAME or QUERY.RENAME
 * @param {import('vscode').TextDocument} doc
 * @param {import('vscode').Position} pos
 * @param {string} [newName]
 */
async function askRename(kind, doc, pos, newName = '') {
    const answer = await query(kind, ...target(doc, pos), newName)
    if (!answer) throw new Error('WC3: the language server did not answer.')
    if (answer.text) throw new Error(answer.text)
    return answer.locations
}

// ------------------------------------------------- the custom script's pieces

/**
 * A piece of a map's custom script (`war3map.wct`) open as a document of
 * its own, `wc3code:<the custom script's path>/<name>.j`: one trigger's
 * code of custom text (`?trigger`, by the trigger's name), or the map's
 * custom script (`?header`). So a trigger's code is edited without the
 * others' in reach. It's a view of those lines, not a file: the server
 * never gets it (the code would be declared twice); what it says of the
 * custom script's lines (diagnostics, highlighting, hover, go to
 * definition ...) is shown here, its lines moved. Typing in it changes
 * the custom script's text at once, and a change there (elsewhere) comes
 * here; saving it saves the custom script (and with it the triggers).
 */

/** The open custom script's document of `uri` (a `wc3obj:` URI), if open. @param {import('vscode').Uri} uri */
function openDoc(uri) {
    const key = uri.toString().toLowerCase()
    return workspace.textDocuments.find(d => d.uri.toString().toLowerCase() === key) ?? null
}

/** A JASS string's text at the start of `s`, as the trigger texts write names. */
const jassString = s => bniEdit.unvalue(/^"(?:[^"\\]|\\.)*"/.exec(s.trim())?.[0] ?? s)

/** The triggers' names in a map's triggers' lines, in order. @param {string[]} lines */
function triggerNames(lines) {
    const out = []
    let inTrigger = false
    for (const line of lines) {
        const t = line.trim()
        if (t.startsWith('[')) {
            inTrigger = t === '[trigger]'
            if (inTrigger) out.push('')
        } else if (inTrigger && /^name\s*=/.test(t)) out[out.length - 1] = jassString(t.slice(t.indexOf('=') + 1))
    }
    return out
}

/**
 * What's made of a document's text (`make` of it), made once for each of
 * its versions: a custom script may be megabytes, asked about for every
 * name in it.
 */
function perVersion(make) {
    const kept = new WeakMap()
    return doc => {
        let k = kept.get(doc)
        if (k?.version !== doc.version) kept.set(doc, k = {version: doc.version, value: make(doc)})
        return k.value
    }
}

/** A document's lines: cut here alone, once a version. */
const linesOf = perVersion(doc => doc.getText().split(/\r\n|\r|\n/))

/** A map's triggers' document's `triggerNames`. */
const namesIn = perVersion(doc => triggerNames(linesOf(doc)))

/** A custom script's lines, and its markers among them (`//@wct trigger`). */
const scriptParts = perVersion(doc => {
    const lines = linesOf(doc)
    const markers = []
    lines.forEach((l, i) => {
        const m = /^\s*(?:\/\/|--)\s*@wct\s+(\S+)(?:\s+(\S+))?/.exec(l)
        if (m) markers.push({line: i, word: m[1], none: m[2] === 'none'})
    })
    return {lines, markers}
})

/**
 * Where the piece `uri` is in its custom script `script` (a document):
 * its code's lines `[from, to)`, its marker's line, whether it stores
 * none; `null` when it isn't there (a trigger renamed or deleted).
 */
function pieceLines(uri, script) {
    const {lines, markers} = scriptParts(script)
    const end = k => (markers[k + 1] ? markers[k + 1].line : lines.length)
    let k = -1
    if (uri.query === 'header') k = markers.findIndex(m => m.word === 'header')
    else {
        const name = decodeURIComponent(uri.query.replace(/^trigger=/, ''))
        const triggers = openDoc(sibling(script.uri, 'war3map.wtg'))
        const nth = triggers ? namesIn(triggers).indexOf(name) : -1
        if (nth < 0) return null
        k = markers.map((m, i) => (m.word === 'trigger' ? i : -1)).filter(i => i >= 0)[nth] ?? -1
    }
    if (k < 0) return null
    return {marker: markers[k].line, from: markers[k].line + 1, to: end(k), none: markers[k].none}
}

/** The piece's text in its custom script: its code, without the last line break. */
function pieceText(uri, script) {
    const at = pieceLines(uri, script)
    if (!at) return null
    return scriptParts(script).lines.slice(at.from, at.to).join('\n').replace(/\n$/, '')
}

/** Open pieces: URI → the custom script's `wc3obj:` URI. */
const pieces = new Map()

/**
 * An edit of a map's triggers and its custom script at once: the pieces
 * wait until both are done (between the two, the triggers' order and the
 * custom script's don't go together), then follow.
 * @param {import('vscode').WorkspaceEdit} edit
 */
async function applyPaired(edit) {
    pairedEdits++
    try {
        return await workspace.applyEdit(edit)
    } finally {
        pairedEdits--
        await followPieces()
    }
}
let pairedEdits = 0
/** Brings every open piece in line with its custom script (`registerPieces` sets it). */
let followPieces = async () => {}

/** A piece's document and its custom script's, when `doc` is a piece. @param {import('vscode').TextDocument} doc */
function asPiece(doc) {
    if (doc.uri.scheme !== PIECE_SCHEME) return null
    const script = openDoc(pieceScript(doc.uri))
    const at = script && pieceLines(doc.uri, script)
    return at ? {script, at} : null
}

/** What a query at `pos` in `doc` asks the server: the custom script's id and line for a piece. */
function target(doc, pos) {
    const p = asPiece(doc)
    if (!p) return [idOf(doc), pos]
    return [idOf(p.script), {line: pos.line + p.at.from, character: pos.character}]
}

/** Waits for what was just typed in the piece `doc` to be in its custom script (what the server reads), a moment at most. */
async function settled(doc) {
    if (doc.uri.scheme !== PIECE_SCHEME) return
    const script = openDoc(pieceScript(doc.uri))
    if (!script) return
    const there = () => pieceText(doc.uri, script) === doc.getText().replace(/\r\n/g, '\n').replace(/\n$/, '')
    for (let k = 0; k < 50 && !there(); k++) await new Promise(done => setTimeout(done, 10))
}

/** The script's blocks (the server's list) that are in the piece `doc`, their lines its own. */
function ownBlocks(doc, list) {
    const p = asPiece(doc)
    if (!p) return []
    const {from, to} = p.at
    const move = ([a, b, c, d]) => [a - from, b, c - from, d]
    return list.filter(l => l.range[0] >= from && l.range[2] < to).map(l => {
        // A block left open runs on past the piece: cut at its end.
        const block = l.block && (l.block[2] < to ? l.block : [l.block[0], l.block[1], to, 0])
        return {...l, range: move(l.range), block: block && move(block)}
    })
}

/** Puts a location the server gave in the piece `doc`, when it's in its lines (the piece found once for them all). */
function mover(doc) {
    const p = asPiece(doc)
    if (!p) return loc => loc
    const script = pathOf(p.script.uri).toLowerCase()
    return loc => {
        const {start, end} = loc.range
        if (start.line < p.at.from || end.line >= p.at.to || pathOf(loc.uri).toLowerCase() !== script) return loc
        return new Location(doc.uri, new Range(start.line - p.at.from, start.character, end.line - p.at.from, end.character))
    }
}

/**
 * The pieces: their file system (read from the custom script, saved by
 * saving it), and the text going both ways.
 *
 * @param {import('vscode').ExtensionContext} context
 */
function registerPieces(context) {
    const changed = piecesChanged
    const stamps = new Map()
    const scriptOf = async uri => {
        const script = await workspace.openTextDocument(pieceScript(uri))
        // Its triggers, for the triggers' places by their names.
        await workspace.openTextDocument(sibling(script.uri, 'war3map.wtg')).then(undefined, () => null)
        return script
    }
    /** A piece's text, `null` when it isn't there: its trigger gone, or the custom script's file. */
    const textOf = async uri => {
        // The file itself: VS Code keeps its text a while after it's deleted.
        if (!openDoc(pieceScript(uri))?.isDirty && !await disk.there(diskFile(uri))) return null
        return pieceText(uri, await scriptOf(uri))
    }
    /** Puts the piece's `text` into its custom script, when it differs. */
    const putBack = async (uri, text) => {
        const script = await scriptOf(uri)
        const at = pieceLines(uri, script)
        if (!at) throw FileSystemError.FileNotFound(uri)
        const now = scriptParts(script).lines.slice(at.from, at.to).join('\n').replace(/\n$/, '')
        const body = text.replace(/\r\n/g, '\n').replace(/\n$/, '')
        if (now === body) return script
        const edit = new WorkspaceEdit()
        const code = body ? body + '\n' : ''
        if (at.none && body) {
            // Code where there was none: the marker says it has some now.
            const marker = script.lineAt(at.marker).text.replace(/\s+none\s*$/, '')
            edit.replace(script.uri, new Range(at.marker, 0, at.to, 0), marker + '\n' + code)
        } else edit.replace(script.uri, new Range(at.from, 0, at.to, 0), code)
        await workspace.applyEdit(edit)
        return script
    }
    const provider = {
        onDidChangeFile: changed.event,
        watch: () => new Disposable(() => {}),
        stat: async uri => {
            const text = await textOf(uri)
            if (text === null) throw FileSystemError.FileNotFound(uri)
            return {type: FileType.File, ctime: 0, mtime: stamps.get(uri.toString()) ?? 0, size: Buffer.byteLength(text)}
        },
        readFile: async uri => {
            const text = await textOf(uri)
            if (text === null) throw FileSystemError.FileNotFound(uri)
            return Buffer.from(text, 'utf8')
        },
        // Saving a piece saves the custom script it's of. One that isn't
        // found any more (its trigger renamed or gone) has nothing to put
        // back: what was typed in it is there already.
        writeFile: async (uri, content) => {
            const found = pieceLines(uri, await scriptOf(uri))
            if (!found) return void stamps.set(uri.toString(), Date.now())
            const script = await putBack(uri, Buffer.from(content).toString('utf8'))
            if (script.isDirty) await script.save()
            stamps.set(uri.toString(), Date.now())
        },
        readDirectory: () => [],
        createDirectory: uri => { throw FileSystemError.NoPermissions(uri) },
        delete: uri => { throw FileSystemError.NoPermissions(uri) },
        rename: uri => { throw FileSystemError.NoPermissions(uri) },
    }
    let syncing = false
    /** Each open piece of the custom script `key` (or every one) given its text there. */
    const follow = async (key = null) => {
        for (const piece of workspace.textDocuments.filter(d => d.uri.scheme === PIECE_SCHEME)) {
            const script = pieceScript(piece.uri)
            if (key && script.toString().toLowerCase() !== key && sibling(script, 'war3map.wtg').toString().toLowerCase() !== key) continue
            const open = openDoc(script)
            const text = open && pieceText(piece.uri, open)
            if (text === null || text === undefined || text === piece.getText().replace(/\r\n/g, '\n').replace(/\n$/, '')) continue
            const edit = new WorkspaceEdit()
            edit.replace(piece.uri, new Range(0, 0, piece.lineCount, 0), text)
            syncing = true
            try { await workspace.applyEdit(edit) } finally { syncing = false }
        }
    }
    followPieces = () => follow()
    context.subscriptions.push(
        workspace.registerFileSystemProvider(PIECE_SCHEME, provider, {isCaseSensitive: process.platform === 'linux'}),
        workspace.onDidOpenTextDocument(doc => {
            if (doc.uri.scheme === PIECE_SCHEME) pieces.set(doc.uri.toString(), pieceScript(doc.uri))
        }),
        workspace.onDidCloseTextDocument(doc => {
            // Its problems are its custom script's, shown there.
            if (doc.uri.scheme === PIECE_SCHEME) diagnostics.delete(doc.uri)
            pieces.delete(doc.uri.toString())
        }),
        workspace.onDidChangeTextDocument(async e => {
            if (syncing || !e.contentChanges.length) return
            const doc = e.document
            // Typed in a piece: into the custom script.
            if (doc.uri.scheme === PIECE_SCHEME) {
                syncing = true
                try { await putBack(doc.uri, doc.getText()) } catch { /* gone: the piece stays as it is */ } finally { syncing = false }
                return
            }
            // The custom script (or its triggers) changed elsewhere: its
            // pieces open follow, unless it's half of an edit of both.
            const triggers = /war3map\.wtg$/i.test(doc.uri.path)
            if (!triggers && !/war3map\.wct$/i.test(doc.uri.path)) return
            if (pairedEdits === 0) await follow(doc.uri.toString().toLowerCase())
            // Its diagnostics moved with it.
            if (!triggers) showPieceDiagnostics(doc.uri)
        }),
    )
}

/** The diagnostics of the custom script `script` (a URI) in its open pieces, their lines moved. */
function showPieceDiagnostics(script) {
    const key = pathOf(script).toLowerCase()
    for (const piece of workspace.textDocuments.filter(d => d.uri.scheme === PIECE_SCHEME && pathOf(pieceScript(d.uri)).toLowerCase() === key)) {
        const p = asPiece(piece)
        // Not in it (the file deleted, its text closed): nothing's said of it.
        if (!p) {
            diagnostics.delete(piece.uri)
            continue
        }
        // The custom script's text (`wc3obj:`) is what the server analyzes.
        const all = diagnostics.get(textUri(pathOf(script))) ?? []
        const own = all.filter(d => d.range.start.line >= p.at.from && d.range.end.line < p.at.to).map(d => {
            const moved = new Diagnostic(new Range(d.range.start.line - p.at.from, d.range.start.character, d.range.end.line - p.at.from, d.range.end.character), d.message, d.severity)
            moved.source = d.source
            moved.code = d.code
            moved.relatedInformation = d.relatedInformation
            return moved
        })
        diagnostics.set(piece.uri, own)
    }
}

/** A name's kind as a completion item's. */
const COMPLETION_KIND = {
    function: CompletionItemKind.Function, native: CompletionItemKind.Function, method: CompletionItemKind.Method,
    global: CompletionItemKind.Variable, constant: CompletionItemKind.Constant, local: CompletionItemKind.Variable,
    parameter: CompletionItemKind.Variable, type: CompletionItemKind.Class, library: CompletionItemKind.Module,
    struct: CompletionItemKind.Struct, interface: CompletionItemKind.Interface, module: CompletionItemKind.Module,
    field: CompletionItemKind.Field, namespace: CompletionItemKind.Module, class: CompletionItemKind.Class,
    enum: CompletionItemKind.Enum, 'enum member': CompletionItemKind.EnumMember,
}

/**
 * Names in code (`QUERY.COMPLETION`'s `names`): what the file sees, its
 * function's locals, the keywords; each its declaration's line, its
 * hover (the doc comment, the site's link) asked when it's chosen.
 */
function nameItems(locations) {
    return locations.map(l => {
        if (!l.id) return new CompletionItem(l.name, CompletionItemKind.Keyword)
        const file = l.id.split(/[\\/]/).pop()
        const item = new CompletionItem({label: l.name, description: file}, COMPLETION_KIND[l.kind] ?? CompletionItemKind.Text)
        item.detail = l.container
        item.declaration = {id: l.id, pos: {line: l.range[0], character: l.range[1]}}
        return item
    })
}

/** Frames and keys for a string, names elsewhere (`QUERY.COMPLETION`). */
const frameNames = {
    resolveCompletionItem: async item => {
        if (!item.declaration) return item
        const answer = await query(QUERY.HOVER, item.declaration.id, item.declaration.pos)
        if (answer?.text) item.documentation = new MarkdownString(answer.text)
        return item
    },
    provideCompletionItems: async (doc, pos) => {
        await settled(doc)
        const [id, at] = target(doc, pos)
        const down = at.line - pos.line
        const answer = await query(QUERY.COMPLETION, id, at)
        if (answer?.text === 'names') return nameItems(answer.locations)
        return (answer?.locations ?? []).map(l => {
            // An object's id (`constant`): its name and kind beside it.
            const object = l.kind === 'constant'
            const item = new CompletionItem(object ? {label: l.name, description: l.container} : l.name, object ? CompletionItemKind.Value : l.kind === 'key' ? CompletionItemKind.Constant : CompletionItemKind.Class)
            item.range = new Range(l.range[0] - down, l.range[1], l.range[2] - down, l.range[3])
            item.detail = object ? l.container : `${l.kind} · ${l.container}`
            if (object) item.filterText = `${l.name} ${l.container}`
            return item
        })
    },
}

/**
 * Go to definition, find references, hover, outline, workspace symbol
 * search and rename, all answered by the server's symbol index.
 *
 * @param {import('vscode').ExtensionContext} context
 */
function registerQueries(context) {
    const selector = [...LANGUAGES].map(language => ({language}))
    const ask = async (kind, doc, pos, timeout = undefined) => (await query(kind, ...target(doc, pos), '', timeout))?.locations ?? []
    const located = (doc, list) => list.map(toLocation).map(mover(doc))
    context.subscriptions.push(
        languages.registerDefinitionProvider(selector, {
            provideDefinition: async (doc, pos) => located(doc, await ask(QUERY.DEFINITION, doc, pos)),
        }),
        // The symbol under the cursor, by meaning (not every same word): its
        // places in this file, the server's references; its declaration
        // and what sets it (`set x =`, `x =`, `x +=`) written, the rest read.
        languages.registerDocumentHighlightProvider(selector, {
            provideDocumentHighlights: async (doc, pos) => {
                const here = located(doc, await ask(QUERY.REFERENCES, doc, pos)).filter(l => l.uri.toString() === doc.uri.toString())
                if (!here.length) return []
                const decls = new Set(located(doc, await ask(QUERY.DEFINITION, doc, pos)).map(l => `${l.uri}#${l.range.start.line}:${l.range.start.character}`))
                return here.map(l => {
                    const after = doc.lineAt(l.range.end.line).text.slice(l.range.end.character)
                    const set = /^\s*(\[[^\]]*\]\s*)?([-+*/]?=)(?!=)/.test(after)
                    const declared = decls.has(`${l.uri}#${l.range.start.line}:${l.range.start.character}`)
                    return new DocumentHighlight(l.range, declared || set ? DocumentHighlightKind.Write : DocumentHighlightKind.Read)
                })
            },
        }),
        languages.registerReferenceProvider(selector, {
            provideReferences: async (doc, pos, ctx) => {
                const found = located(doc, await ask(QUERY.REFERENCES, doc, pos))
                if (ctx.includeDeclaration) return found
                const decls = located(doc, await ask(QUERY.DEFINITION, doc, pos))
                return found.filter(r => !decls.some(d => d.uri.toString() === r.uri.toString() && d.range.isEqual(r.range)))
            },
        }),
        languages.registerHoverProvider(selector, {
            provideHover: async (doc, pos) => {
                let answer = await query(QUERY.HOVER, ...target(doc, pos))
                // It wanted the game's declarations: asked for, then asked again.
                const asking = declarations?.busy()
                if (asking) {
                    const waited = await Promise.race([asking.then(() => true), new Promise(done => setTimeout(() => done(false), 3000))])
                    if (waited) answer = await query(QUERY.HOVER, ...target(doc, pos))
                }
                if (!answer || !answer.text) return null
                const text = new MarkdownString(answer.text)
                // A string table's colors come as <span style="color:...">.
                text.supportHtml = true
                return new Hover(text)
            },
        }),
        languages.registerDocumentSymbolProvider(selector, {
            provideDocumentSymbols: async doc => {
                if (doc.languageId === 'fdf') return frameTree(await ask(QUERY.DOCUMENT_SYMBOLS, doc, {line: 0, character: 0}, OUTLINE_TIMEOUT_MS))
                const found = await ask(QUERY.DOCUMENT_SYMBOLS, doc, {line: 0, character: 0}, OUTLINE_TIMEOUT_MS)
                // A piece's: the script's blocks in its lines, the same tree.
                return blockTree(doc.uri.scheme === PIECE_SCHEME ? ownBlocks(doc, found) : found)
            },
        }),
        languages.registerRenameProvider(selector, {
            prepareRename: async (doc, pos) => {
                const [here] = await askRename(QUERY.PREPARE_RENAME, doc, pos)
                if (!here) throw new Error('There\'s no symbol here to rename.')
                return {range: mover(doc)(toLocation(here)).range, placeholder: here.name}
            },
            provideRenameEdits: async (doc, pos, newName) => {
                let locations = (await askRename(QUERY.RENAME, doc, pos, newName)).map(toLocation).map(mover(doc))
                // Changing a file inside a map rewrites the map: ask first.
                const maps = new Set(locations.filter(l => l.uri.scheme === MAP_SCHEME).map(l => mapOf(pathOf(l.uri))))
                if (maps.size) {
                    const inside = locations.filter(l => l.uri.scheme === MAP_SCHEME).length
                    const names = [...maps].map(m => path.basename(m)).join(', ')
                    const rename = 'Rename'
                    const outside = 'Rename Outside Maps'
                    const choice = await window.showWarningMessage(
                        `You are changing ${maps.size === 1 ? 'an archive' : 'archives'}!`,
                        {
                            modal: true,
                            detail: `${inside} of the ${locations.length} places to rename are inside ${names}. ` +
                                'Renaming there rewrites the map file.',
                        },
                        rename,
                        outside,
                    )
                    if (!choice) return new WorkspaceEdit()
                    if (choice === outside) locations = locations.filter(l => l.uri.scheme !== MAP_SCHEME)
                }
                const edit = new WorkspaceEdit()
                for (const loc of locations) edit.replace(loc.uri, loc.range, newName)
                return edit
            },
        }),
        // In a frame file's strings, the frames and keys it sees (`"` asks);
        // in code's strings too (they link by their text alone), asked for
        // (Ctrl+Space): every string offering them as it opens would be noise.
        languages.registerCompletionItemProvider({language: 'fdf'}, frameNames, '"'),
        // The parameters of the call being typed (`QUERY.SIGNATURE_HELP`),
        // and of one the cursor's put in.
        require('./parameter-hints').registerParameterHints(['jass', 'wct', 'zinc', 'lua', 'angelscript']),
        languages.registerSignatureHelpProvider(['jass', 'wct', 'zinc', 'lua', 'angelscript'].map(language => ({language})), {
            provideSignatureHelp: async (doc, pos) => {
                const answer = await query(QUERY.SIGNATURE_HELP, ...target(doc, pos))
                if (!answer?.text) return null
                const s = JSON.parse(answer.text)
                const info = new SignatureInformation(s.label, s.doc ? new MarkdownString(s.doc) : undefined)
                info.parameters = s.params.map((p, i) => new ParameterInformation(p, s.paramDocs[i] ? new MarkdownString(s.paramDocs[i]) : undefined))
                const help = new SignatureHelp()
                help.signatures = [info]
                help.activeSignature = 0
                help.activeParameter = s.active
                return help
            },
        }, {triggerCharacters: ['(', ','], retriggerCharacters: [')']}),
        // Blocks folding: the server's (`QUERY.FOLDING`).
        // No answer (asked as the file opens, while the server's still
        // reading a big project): asked again a moment later, till one
        // comes (else VS Code keeps none till the text's changed).
        languages.registerFoldingRangeProvider(['jass', 'wct', 'zinc', 'lua', 'angelscript'].map(language => ({language})), {
            onDidChangeFoldingRanges: foldsChanged.event,
            provideFoldingRanges: async doc => {
                // A piece's: the script's folds in its lines.
                const at = doc.uri.scheme === PIECE_SCHEME ? asPiece(doc)?.at : {from: 0, to: Infinity}
                if (!at) return []
                const answer = await query(QUERY.FOLDING, target(doc, {line: 0, character: 0})[0], {line: 0, character: 0})
                if (!answer) setTimeout(() => foldsChanged.fire(), FOLDS_AGAIN_MS)
                return (answer?.text ?? '').split('\n').filter(Boolean).map(l => l.split(' ').map(Number))
                    .filter(([a, b]) => a >= at.from && b < at.to).map(([a, b]) => new FoldingRange(a - at.from, b - at.from))
            },
        }),
        languages.registerCompletionItemProvider(['jass', 'wct', 'zinc', 'lua', 'angelscript'].map(language => ({language})), frameNames, "'"),
        // A path to a file the project sees opens it: a frame file's
        // strings (`IncludeFile "UI\\FrameDef\\UI\\EscMenuTemplates.fdf"`), a
        // list's lines (`.toc`), code's strings (`BlzLoadTOCFile("...toc")`).
        languages.registerDocumentLinkProvider(['fdf', 'wc3-toc', 'jass', 'wct', 'zinc', 'lua', 'angelscript', 'bni'].map(language => ({language})), {
            provideDocumentLinks: async doc => {
                // A manifest's are its folders (`registerManifest`).
                if (isSettings(pathOf(doc.uri))) return []
                const answer = await query(QUERY.PATH_LINKS, idOf(doc), {line: 0, character: 0})
                return (answer?.locations ?? []).map(l => {
                    // A link in a text (`http://...`).
                    if (l.container === 'url') {
                        const link = new DocumentLink(new Range(...l.range), Uri.parse(l.name))
                        link.tooltip = `Open ${l.name}`
                        return link
                    }
                    // An object's id: to it in the World Editor's object editor.
                    if (l.container.startsWith('object:')) {
                        const kinds = l.container.slice('object:'.length).split(',').filter(Boolean)
                        const args = encodeURIComponent(JSON.stringify([{file: pathOf(doc.uri), kinds, id: l.name}]))
                        const link = new DocumentLink(new Range(...l.range), Uri.parse(`command:wc3.showObject?${args}`))
                        link.tooltip = `Show '${l.name}' in the object editor`
                        return link
                    }
                    const link = new DocumentLink(new Range(...l.range), uriOf(l.id))
                    link.tooltip = `Open ${l.id}`
                    return link
                })
            },
        }),
        languages.registerWorkspaceSymbolProvider({
            provideWorkspaceSymbols: async text =>
                ((await query(QUERY.WORKSPACE_SYMBOLS, '', {line: 0, character: 0}, text))?.locations ?? []).map(toSymbol),
        }),
    )
}

/**
 * Formatting code (JASS, vJASS, Zinc, AngelScript), a document or lines of
 * it (`QUERY.FORMAT`): the server only moves lines left or right to their
 * level, never adds, removes or joins one. A level is the editor's
 * indentation: `tabSize` spaces, or a tab. A piece of a custom script
 * formats its lines of the script.
 *
 * @param {import('vscode').ExtensionContext} context
 */
function registerFormatting(context) {
    const selector = ['jass', 'wct', 'zinc', 'angelscript'].map(language => ({language}))
    /**
     * @param {import('vscode').TextDocument} doc
     * @param {number} first  0-based
     * @param {number} last   0-based, inclusive
     * @param {import('vscode').FormattingOptions} options
     */
    const format = async (doc, first, last, options) => {
        const unit = options.insertSpaces ? ' '.repeat(Math.max(1, options.tabSize)) : '\t'
        const [id, at] = target(doc, {line: first, character: 0})
        const answer = await query(QUERY.FORMAT, id, {line: at.line, character: last + (at.line - first)}, unit)
        const here = doc.uri.toString()
        const move = mover(doc)
        return (answer?.locations ?? [])
            .map(l => ({text: l.name, loc: move(toLocation(l))}))
            .filter(e => e.loc.uri.toString() === here)
            .map(e => TextEdit.replace(e.loc.range, e.text))
    }
    context.subscriptions.push(
        languages.registerDocumentFormattingEditProvider(selector, {
            provideDocumentFormattingEdits: (doc, options) => format(doc, 0, doc.lineCount - 1, options),
        }),
        languages.registerDocumentRangeFormattingEditProvider(selector, {
            // A selection ending at a line's start doesn't take that line.
            provideDocumentRangeFormattingEdits: (doc, range, options) =>
                format(doc, range.start.line, range.end.character === 0 && range.end.line > range.start.line ? range.end.line - 1 : range.end.line, options),
        }),
    )
}

/**
 * Quick fixes (the light bulb): the ones the server sent with the
 * diagnostics at the cursor (removing an empty `else`, say), and those
 * that change the lines selected (`QUERY.ACTIONS`, proved to keep the
 * program: JASS's Fix's fixes, then the whole file's Fix, `wc3.fix`;
 * Zinc's, Lua's, AngelScript's empty `else`, unused local ...).
 *
 * @param {import('vscode').ExtensionContext} context
 */
function registerFixes(context) {
    const selector = [...LANGUAGES].map(language => ({language}))
    context.subscriptions.push(languages.registerCodeActionsProvider(selector, {
        async provideCodeActions(doc, range, ctx) {
            // VS Code hands over copies: find ours by range and message.
            const ours = diagnostics.get(doc.uri) ?? []
            const fromDiagnostics = ctx.diagnostics.flatMap(diagnostic => {
                const same = ours.find(o => fixes.has(o) && o.range.isEqual(diagnostic.range) && o.message === diagnostic.message)
                const fix = same && fixes.get(same)
                if (!fix) return []
                const action = new CodeAction(fix.title, CodeActionKind.QuickFix)
                action.edit = new WorkspaceEdit()
                for (const {range, text} of fix.edits) action.edit.replace(doc.uri, new Range(...range), text)
                action.diagnostics = [diagnostic]
                action.isPreferred = true
                return [action]
            })
            if (!['jass', 'zinc', 'lua', 'angelscript'].includes(doc.languageId) || asPiece(doc) || !hasPath(doc.uri)) return fromDiagnostics
            if (ctx.only && !ctx.only.contains(CodeActionKind.QuickFix)) return fromDiagnostics
            const answer = await query(QUERY.ACTIONS, idOf(doc), {line: range.start.line, character: 0}, String(range.end.line))
            const found = JSON.parse(answer?.text || '[]')
            // One a diagnostic already offers (the same edits) once.
            const same = new Set(fromDiagnostics.map(a => JSON.stringify(a.edit.get(doc.uri).map(e => [e.range.start.line, e.range.start.character, e.range.end.line, e.range.end.character, e.newText]))))
            const offered = found.filter(f => !same.has(JSON.stringify(f.edits))).map(f => {
                const action = new CodeAction(f.title, CodeActionKind.QuickFix)
                action.edit = new WorkspaceEdit()
                for (const [sl, sc, el, ec, text] of f.edits) action.edit.replace(doc.uri, new Range(sl, sc, el, ec), text)
                return action
            })
            // Fix (of the whole file) is JASS's.
            if (doc.languageId !== 'jass') return [...fromDiagnostics, ...offered]
            if (!offered.length && !fromDiagnostics.length) return []
            const all = new CodeAction('Fix the whole file (WC3 Fix)', CodeActionKind.QuickFix)
            all.command = {command: 'wc3.fix', title: 'WC3 Fix'}
            return [...fromDiagnostics, ...offered, all]
        },
    }, {providedCodeActionKinds: [CodeActionKind.QuickFix]}))
}

/**
 * The Refactor menu (`refactor.*` code actions, Ctrl+Shift+R): Extract
 * to Function (the lines selected, `refactor.extract.function`), Extract
 * to Local (an expression, `refactor.extract.local`), Inline (a local, a
 * call, a function's every call: `refactor.inline`), Move to File, a declaration of a file's top (a function, a global, a struct, a
 * library ...) into another file of the project's code, as the MCP
 * server's `code_move` (both the server's `refactor`). Where nothing
 * moves, the menu (asked for, not the light bulb's own look) shows it
 * greyed with why.
 *
 * @param {import('vscode').ExtensionContext} context
 */
function registerRefactors(context) {
    const MOVE = CodeActionKind.RefactorMove.append('file')
    context.subscriptions.push(languages.registerCodeActionsProvider({language: 'jass'}, {
        async provideCodeActions(doc, range, ctx) {
            if (asPiece(doc) || !hasPath(doc.uri)) return []
            if (ctx.only && !ctx.only.intersects(MOVE)) return []
            const answer = await query(QUERY.CONTENT, idOf(doc), {line: range.start.line, character: 0}, 'movable')
            const v = JSON.parse(answer?.text || '{"error": "the language server did not answer"}')
            // Greyed in the Refactor menu, with why; VS Code leaves it out of the light bulb's own look.
            if (v.error) {
                const action = new CodeAction('Move to File…', MOVE)
                action.disabled = {reason: v.error}
                return [action]
            }
            const action = new CodeAction(`Move '${v.name}' to File…`, MOVE)
            action.command = {command: 'wc3.refactor.moveToFile', title: 'Move to File', arguments: [doc.uri, v.name]}
            return [action]
        },
    }, {providedCodeActionKinds: [MOVE]}))
    // Extract Function: the lines selected (a selection ending at a
    // line's start leaves that line out).
    const EXTRACT = CodeActionKind.RefactorExtract.append('function')
    const linesOf = range => [range.start.line, range.end.character === 0 && range.end.line > range.start.line ? range.end.line - 1 : range.end.line]
    context.subscriptions.push(languages.registerCodeActionsProvider({language: 'jass'}, {
        async provideCodeActions(doc, range, ctx) {
            if (range.isEmpty || asPiece(doc) || !hasPath(doc.uri)) return []
            if (ctx.only && !ctx.only.intersects(EXTRACT)) return []
            const [first, last] = linesOf(range)
            const answer = await query(QUERY.CONTENT, idOf(doc), {line: first, character: 0}, `extractable\n${last}`)
            const v = JSON.parse(answer?.text || '{"error": "the language server did not answer"}')
            const action = new CodeAction('Extract to Function…', EXTRACT)
            if (v.error) action.disabled = {reason: v.error}
            else action.command = {command: 'wc3.refactor.extractFunction', title: 'Extract to Function', arguments: [doc.uri, first, last, v.name]}
            return [action]
        },
    }, {providedCodeActionKinds: [EXTRACT]}))
    // Extract to Local: the expression selected.
    const LOCAL = CodeActionKind.RefactorExtract.append('local')
    const INLINE = CodeActionKind.RefactorInline
    const ask = async (doc, at, q, timeout) => JSON.parse((await query(QUERY.CONTENT, idOf(doc), {line: at.line, character: at.character}, q, timeout))?.text || '{"error": "the language server did not answer"}')
    context.subscriptions.push(languages.registerCodeActionsProvider({language: 'jass'}, {
        async provideCodeActions(doc, range, ctx) {
            if (asPiece(doc) || !hasPath(doc.uri)) return []
            const out = []
            if (!range.isEmpty && (!ctx.only || ctx.only.intersects(LOCAL))) {
                const v = await ask(doc, range.start, `extractable local\n${range.end.line} ${range.end.character}`)
                const action = new CodeAction('Extract to Local…', LOCAL)
                if (v.error) action.disabled = {reason: v.error}
                else action.command = {command: 'wc3.refactor.extractLocal', title: 'Extract to Local', arguments: [doc.uri, range, v.name]}
                out.push(action)
            }
            if (range.isSingleLine && (!ctx.only || ctx.only.intersects(INLINE))) {
                const v = await ask(doc, range.start, 'inlinable')
                const title = v.error ? 'Inline' : v.kind === 'local' ? `Inline Local '${v.name}'` : v.kind === 'call' ? `Inline Call of '${v.name}'` : `Inline All Calls of '${v.name}'`
                const action = new CodeAction(title, INLINE)
                if (v.error) action.disabled = {reason: v.error}
                else action.command = {command: 'wc3.refactor.inline', title, arguments: [doc.uri, range.start]}
                out.push(action)
            }
            return out
        },
    }, {providedCodeActionKinds: [LOCAL, INLINE]}))
    // `given` (the tests): the name, asked of no one. Gives what the server said, or null.
    context.subscriptions.push(commands.registerCommand('wc3.refactor.extractLocal', async (uri, range, name, given) => {
        const editor = window.activeTextEditor
        const doc = await workspace.openTextDocument(uri ?? editor?.document.uri)
        range ??= editor?.selection
        if (!range || range.isEmpty) return void window.showWarningMessage('Extract to Local: select an expression first'), null
        await settled(doc)
        if (!given) {
            const probe = await ask(doc, range.start, `extractable local\n${range.end.line} ${range.end.character}`)
            if (probe.error) return void window.showWarningMessage(`Extract to Local: ${probe.error}`), probe
            given = await window.showInputBox({
                title: 'Extract to Local',
                prompt: `The local's name (${probe.type})`,
                value: name ?? probe.name,
                validateInput: n => /^[A-Za-z][A-Za-z0-9_]*$/.test(n) ? null : 'a name: a letter, then letters, digits, _',
            })
            if (!given) return null
        }
        const v = await ask(doc, range.start, `extract local\n${range.end.line} ${range.end.character}\n${given}`, FIX_TIMEOUT_MS)
        if (v.error) return void window.showWarningMessage(`Extract to Local: ${v.error}`), v
        if (!await applyText(doc, v.text)) return void window.showWarningMessage('Extract to Local: the file was not changed'), null
        const shown = window.visibleTextEditors.find(e => e.document === doc)
        if (shown) {
            const at = doc.lineAt(v.line).text.lastIndexOf(given)
            const n = new Range(v.line, Math.max(at, 0), v.line, Math.max(at, 0) + given.length)
            shown.selection = new Selection(n.start, n.end)
            shown.revealRange(n, TextEditorRevealType.InCenterIfOutsideViewport)
        }
        return v
    }))
    // Every file it changes in one edit (one undo). Gives what the server said, or null.
    context.subscriptions.push(commands.registerCommand('wc3.refactor.inline', async (uri, position) => {
        const editor = window.activeTextEditor
        const doc = await workspace.openTextDocument(uri ?? editor?.document.uri)
        position ??= editor?.selection.active
        if (!position) return null
        await settled(doc)
        const v = await ask(doc, position, 'inline', FIX_TIMEOUT_MS)
        if (v.error) return void window.showWarningMessage(`Inline: ${v.error}`), v
        const e = new WorkspaceEdit()
        for (const f of v.files) addText(e, await workspace.openTextDocument(Uri.file(f.path)), f.text)
        if (!await workspace.applyEdit(e, {isRefactoring: true})) return void window.showWarningMessage('Inline: nothing was changed'), null
        if (v.kept.length) window.showWarningMessage(`Inline: ${v.count} inlined, ${v.kept.length} kept (${v.kept.join('; ')})${v.removed ? '' : `; '${v.name}' stays`}`)
        return v
    }))
    // `name` given (the tests): asked of no one. Gives what the server said, or null.
    context.subscriptions.push(commands.registerCommand('wc3.refactor.extractFunction', async (uri, first, last, name, given) => {
        const editor = window.activeTextEditor
        const doc = await workspace.openTextDocument(uri ?? editor?.document.uri)
        if (first === undefined) {
            if (!editor || editor.selection.isEmpty) return void window.showWarningMessage('Extract to Function: select the lines first'), null
            ;[first, last] = linesOf(editor.selection)
        }
        await settled(doc)
        if (!given) {
            const probe = JSON.parse((await query(QUERY.CONTENT, idOf(doc), {line: first, character: 0}, `extractable\n${last}`))?.text || '{}')
            if (probe.error) return void window.showWarningMessage(`Extract to Function: ${probe.error}`), probe
            const takes = probe.params.length ? `takes ${probe.params.join(', ')}` : 'takes nothing'
            given = await window.showInputBox({
                title: 'Extract to Function',
                prompt: `The new function's name (${takes}, returns ${probe.returns ?? 'nothing'})`,
                value: name ?? probe.name,
                validateInput: n => /^[A-Za-z][A-Za-z0-9_]*$/.test(n) ? null : 'a name: a letter, then letters, digits, _',
            })
            if (!given) return null
        }
        const v = JSON.parse((await query(QUERY.CONTENT, idOf(doc), {line: first, character: 0}, `extract\n${last}\n${given}`, FIX_TIMEOUT_MS))?.text || '{"error": "the language server did not answer"}')
        if (v.error) return void window.showWarningMessage(`Extract to Function: ${v.error}`), v
        // The lines that changed only (the new function to the call).
        if (!await applyText(doc, v.text)) return void window.showWarningMessage('Extract to Function: the file was not changed'), null
        // The cursor on the new function's name.
        const shown = window.visibleTextEditors.find(e => e.document === doc)
        if (shown) {
            const at = doc.lineAt(v.line).text.indexOf(given)
            const name = new Range(v.line, Math.max(at, 0), v.line, Math.max(at, 0) + given.length)
            shown.selection = new Selection(name.start, name.end)
            shown.revealRange(name, TextEditorRevealType.InCenterIfOutsideViewport)
        }
        return v
    }))
    // `to`: the file, asked of no one (the tests). Gives what the server
    // said, or null.
    context.subscriptions.push(commands.registerCommand('wc3.refactor.moveToFile', async (uri, name, to) => {
        const doc = await workspace.openTextDocument(uri ?? window.activeTextEditor?.document.uri)
        if (!name) {
            const line = window.activeTextEditor?.selection.active.line ?? 0
            const v = JSON.parse((await query(QUERY.CONTENT, idOf(doc), {line, character: 0}, 'movable'))?.text || '{}')
            if (!v.name) return void window.showWarningMessage(`Move to File: ${v.error ?? 'nothing moves here'}`), null
            name = v.name
        }
        if (!to) {
            const t = JSON.parse((await query(QUERY.CONTENT, idOf(doc), {line: 0, character: 0}, 'move targets'))?.text || '{"files": []}')
            const root = t.root ?? path.dirname(pathOf(doc.uri))
            const NEW = '$(new-file) New file…'
            const PICK = '$(folder-opened) Choose a file…'
            const items = [
                ...t.files.map(f => ({label: path.relative(root, f), file: f})),
                {label: '', kind: QuickPickItemKind.Separator},
                {label: NEW}, {label: PICK},
            ]
            const chosen = await window.showQuickPick(items, {title: `Move '${name}' to File`, placeHolder: 'The file of the project\'s code it goes to', matchOnDescription: true})
            if (!chosen) return null
            if (chosen.label === NEW) {
                const at = await window.showSaveDialog({title: `Move '${name}' to a new file`, defaultUri: Uri.file(path.join(path.dirname(pathOf(doc.uri)), `${name}.j`)), filters: {JASS: ['j']}})
                if (!at) return null
                to = pathOf(at)
            } else if (chosen.label === PICK) {
                const at = await window.showOpenDialog({title: `Move '${name}' to`, defaultUri: Uri.file(root), canSelectMany: false, filters: {JASS: ['j']}})
                if (!at?.length) return null
                to = pathOf(at[0])
            } else to = chosen.file
        }
        await settled(doc)
        const v = JSON.parse((await query(QUERY.CONTENT, idOf(doc), {line: 0, character: 0}, `move\n${name}\n${to}`, FIX_TIMEOUT_MS))?.text || '{"error": "the language server did not answer"}')
        if (v.error) return void window.showWarningMessage(`Move to File: ${v.error}`), v
        // One edit, one undo: the target made or changed, the source after.
        const edit = new WorkspaceEdit()
        const target = Uri.file(v.to)
        const whole = d => new Range(0, 0, d.lineCount, 0)
        if (v.made) {
            edit.createFile(target, {ignoreIfExists: true})
            edit.insert(target, new Position(0, 0), v.to_text)
        } else edit.replace(target, whole(await workspace.openTextDocument(target)), v.to_text)
        edit.replace(doc.uri, whole(doc), v.from_text)
        if (!await workspace.applyEdit(edit, {isRefactoring: true})) return void window.showWarningMessage('Move to File: the files were not changed'), null
        return v
    }))
}

/** The command a path link runs: reveals a folder. */
const REVEAL_FOLDER = 'wc3.revealFolder'

/**
 * Path completion and folder links in `wc3.bni` (see the header).
 *
 * @param {import('vscode').ExtensionContext} context
 */
function registerManifestPaths(context) {
    const manifest = {language: 'bni', pattern: SETTINGS_PATTERN}
    const zero = {line: 0, character: 0}
    const toRange = l => new Range(...l.range)
    context.subscriptions.push(
        commands.registerCommand(REVEAL_FOLDER, folder => {
            const uri = Uri.file(folder)
            return commands.executeCommand(workspace.getWorkspaceFolder(uri) ? 'revealInExplorer' : 'revealFileInOS', uri)
        }),
        languages.registerCompletionItemProvider(manifest, {
            provideCompletionItems: async (doc, pos) => {
                const answer = await query(QUERY.PATH_COMPLETION, idOf(doc), pos)
                return (answer?.locations ?? []).map(l => {
                    const folder = l.container === 'folder'
                    const item = new CompletionItem(l.name, folder ? CompletionItemKind.Folder : CompletionItemKind.File)
                    item.range = toRange(l)
                    item.detail = l.id
                    if (folder) {
                        // Keep going down: the next folder's entries.
                        item.insertText = l.name + '/'
                        item.command = {command: 'editor.action.triggerSuggest', title: 'Suggest'}
                    }
                    return item
                })
            },
        }, '/', '\\', '=', '"'),
        languages.registerDocumentLinkProvider(manifest, {
            provideDocumentLinks: async doc => {
                const answer = await query(QUERY.PATH_LINKS, idOf(doc), zero)
                return (answer?.locations ?? []).map(l => {
                    const args = encodeURIComponent(JSON.stringify([l.id]))
                    const link = new DocumentLink(toRange(l), Uri.parse(`command:${REVEAL_FOLDER}?${args}`))
                    link.tooltip = `Reveal ${l.id}`
                    return link
                })
            },
        }),
    )
}

/** The id of the list of maps (`package.json`). */
const MAPS_VIEW = 'wc3.maps'

/** Maps the list shows. */
const MAP_GLOB = '**/*.{w3x,w3m,W3X,W3M}'

/** The command that opens a map as a workspace folder. */
const OPEN_MAP = 'wc3.openMapAsFolder'
const RESTORE_NAMES = 'wc3.map.restoreNames'
const TO_FOLDER = 'wc3.map.toFolder'
/** The pages of maps open (`registerMaps`), by the map's path: for the tests. */
const mapPages = new Map()

/** How long a file system operation may take: writing rebuilds a map. */
const FS_TIMEOUT_MS = 60000

/**
 * A file system operation inside a map, answered by the server (see
 * `server/src/mapfs.rs`). Rejects with the matching `FileSystemError`.
 *
 * @param {number} op  one of FS_OP
 * @param {import('vscode').Uri} uri
 * @param {{to?: import('vscode').Uri, flags?: number, data?: Uint8Array}} [more]
 */
function fsRequest(op, uri, more = {}) {
    if (!server) return Promise.reject(FileSystemError.Unavailable(uri))
    const request = nextRequest = (nextRequest + 1) >>> 0
    return new Promise((resolve, reject) => {
        const timer = setTimeout(() => {
            pendingQueries.delete(request)
            reject(FileSystemError.Unavailable(uri))
        }, FS_TIMEOUT_MS)
        pendingQueries.set(request, answer => {
            clearTimeout(timer)
            if (!answer.error) return resolve(answer)
            const make = FileSystemError[answer.error] ?? FileSystemError.Unavailable
            reject(answer.message ? make(`${pathOf(uri)}: ${answer.message}`) : make(uri))
        })
        send(encode.fs(request, op, pathOf(uri), pathOf(more.to) ?? '', more.flags ?? 0, more.data ?? new Uint8Array()))
    })
}

/**
 * Maps as folders (see the header): the file system under `wc3map:`, the
 * command that adds a map to the workspace, the editor a map file opens
 * in, notes on files that don't count, and the list of maps.
 *
 * @param {import('vscode').ExtensionContext} context
 */
function registerMaps(context) {
    const changed = new EventEmitter()
    const fire = (type, ...uris) => changed.fire(uris.map(uri => ({type, uri})))

    const provider = {
        onDidChangeFile: changed.event,
        // The map's file: `mapsChanged` below.
        watch: uri => disk.follow(mapOf(pathOf(uri)) ?? pathOf(uri)),

        async stat(uri) {
            const {stat} = await fsRequest(FS_OP.STAT, uri)
            return {
                type: stat.type === 'dir' ? FileType.Directory : FileType.File,
                ctime: stat.mtime,
                mtime: stat.mtime,
                size: stat.size,
                permissions: stat.readonly ? FilePermission.Readonly : undefined,
            }
        },
        async readDirectory(uri) {
            const {entries} = await fsRequest(FS_OP.READ_DIR, uri)
            return entries.map(([name, type]) => [name, type === 'dir' ? FileType.Directory : FileType.File])
        },
        async readFile(uri) {
            return (await fsRequest(FS_OP.READ, uri)).data
        },
        async writeFile(uri, data, options) {
            const exists = await provider.stat(uri).then(() => true, () => false)
            const flags = (options.create ? FS_FLAG.CREATE : 0) | (options.overwrite ? FS_FLAG.OVERWRITE : 0)
            await fsRequest(FS_OP.WRITE, uri, {flags, data})
            if (exists) fire(FileChangeType.Changed, uri)
            else fire(FileChangeType.Created, uri)
        },
        async delete(uri, options) {
            await fsRequest(FS_OP.DELETE, uri, {flags: options.recursive ? FS_FLAG.RECURSIVE : 0})
            fire(FileChangeType.Deleted, uri)
        },
        async rename(from, to, options) {
            await fsRequest(FS_OP.RENAME, from, {to, flags: options.overwrite ? FS_FLAG.OVERWRITE : 0})
            changed.fire([{type: FileChangeType.Deleted, uri: from}, {type: FileChangeType.Created, uri: to}])
        },
        async createDirectory(uri) {
            await fsRequest(FS_OP.CREATE_DIR, uri)
            fire(FileChangeType.Created, uri)
        },
    }

    // A file a map holds but the game doesn't use, or a map that can't be
    // written: said next to it.
    const decorationsChanged = new EventEmitter()
    const decorations = {
        onDidChangeFileDecorations: decorationsChanged.event,
        async provideFileDecoration(uri) {
            if (uri.scheme !== MAP_SCHEME) return undefined
            const stat = await fsRequest(FS_OP.STAT, uri).then(a => a.stat, () => null)
            if (!stat?.note) return undefined
            const unused = stat.type === 'file'
            const decoration = new FileDecoration(unused ? '−' : undefined, stat.note)
            if (unused) decoration.color = new ThemeColor('disabledForeground')
            return decoration
        },
    }

    /** Adds the map to the workspace, or shows it if it's there. */
    const openMap = target => {
        const map = target instanceof Uri ? pathOf(target) : target?.map ?? pathOf(window.activeTextEditor?.document.uri)
        if (!map || !MAP_NAME.test(map)) return
        const uri = mapUri(map)
        const folders = workspace.workspaceFolders ?? []
        if (folders.some(f => f.uri.toString() === uri.toString())) {
            return commands.executeCommand('revealInExplorer', uri)
        }
        workspace.updateWorkspaceFolders(folders.length, 0, {uri, name: path.basename(map)})
    }

    // A map file opens as a page: what the game's lobby shows of it (its
    // HM3W header: the game reads only that until the map starts, the
    // rest of war3map.w3i and its script's config then), how many of its
    // files have no name, a button that finds their names again and
    // writes them as its (listfile), and one that opens it as a folder.
    const json = answer => JSON.parse(Buffer.from(answer.data).toString('utf8'))
    const editor = {
        openCustomDocument: uri => ({uri, dispose() {}}),
        resolveCustomEditor(document, panel) {
            const map = pathOf(document.uri)
            const root = mapUri(map)
            const isOpen = () => (workspace.workspaceFolders ?? []).some(f => f.uri.toString() === root.toString())
            panel.webview.options = {enableScripts: true}
            panel.iconPath = mapIcon(map)
            const size = (() => {
                try {
                    return `${(fs.statSync(map).size / 1048576).toFixed(1)} MB`
                } catch {
                    return ''
                }
            })()
            panel.webview.html = `<!doctype html><html><head><meta charset="utf-8">
<meta http-equiv="Content-Security-Policy" content="default-src 'none'; style-src 'unsafe-inline' ${panel.webview.cspSource}; font-src ${panel.webview.cspSource}; script-src 'unsafe-inline' ${panel.webview.cspSource}">
${kitHead(panel.webview, context.extensionUri, '')}
<style>
body { font-family: var(--vscode-font-family); color: var(--vscode-foreground); padding: 2em; max-width: 60em; }
h1 { font-size: 1.4em; font-weight: 600; margin: 0 0 .3em; }
p { color: var(--vscode-descriptionForeground); margin: 0 0 1.2em; }
button { background: var(--vscode-button-background); color: var(--vscode-button-foreground); border: 0; padding: .5em 1.2em; font: inherit; cursor: pointer; border-radius: 2px; margin-right: .6em; }
button:hover { background: var(--vscode-button-hoverBackground); }
button:disabled { opacity: .5; cursor: default; }
table { border-collapse: collapse; margin: 0 0 1.4em; }
td { padding: .2em 1.2em .2em 0; vertical-align: top; }
td:first-child { color: var(--vscode-descriptionForeground); white-space: nowrap; }
.lobby { font-size: 1.1em; }
.note { color: var(--vscode-descriptionForeground); }
.warn { color: var(--vscode-editorWarning-foreground); }
.err { color: var(--vscode-errorForeground); }
#names { font-family: var(--vscode-editor-font-family); font-size: var(--vscode-editor-font-size); max-height: 50vh; overflow: auto; border: 1px solid var(--vscode-panel-border); padding: .5em .8em; margin-top: .8em; white-space: pre; }
#names:empty { display: none; }
#status { margin: .8em 0 0; }
#status:empty, #said:empty { display: none; }
#said { margin: -.8em 0 1.4em; }
.notice { border-left: 3px solid var(--vscode-editorWarning-foreground); background: var(--vscode-textBlockQuote-background); border-radius: 0 4px 4px 0; padding: .9em 1.2em 1em; margin: 0 0 1.4em; max-width: 46em; }
.notice[hidden] { display: none; }
.notice h2 { font-size: 1.15em; font-weight: 600; margin: 0 0 .4em; color: var(--vscode-editorWarning-foreground); }
.notice p { color: var(--vscode-foreground); margin: 0 0 .9em; line-height: 1.45; }
.notice .actions { display: flex; gap: .5em; flex-wrap: wrap; }
.notice button { margin: 0; }
.notice button.secondary { background: var(--vscode-button-secondaryBackground); color: var(--vscode-button-secondaryForeground); border: 1px solid var(--vscode-panel-border); }
.actions-list { display: grid; gap: 1.1em; max-width: 46em; margin-top: 1.6em; }
.actions-list section { border-top: 1px solid var(--vscode-panel-border); padding-top: 1em; }
.actions-list h2 { font-size: 1.1em; font-weight: 600; margin: 0 0 .35em; }
.actions-list p { color: var(--vscode-descriptionForeground); margin: 0 0 .8em; line-height: 1.45; }
.actions-list button { margin: 0; }
.actions-list button.secondary { background: var(--vscode-button-secondaryBackground); color: var(--vscode-button-secondaryForeground); border: 1px solid var(--vscode-panel-border); margin-left: .4em; }
.dialog-back { position: fixed; inset: 0; background: rgba(0, 0, 0, .35); display: flex; align-items: flex-start; justify-content: center; padding-top: 12vh; z-index: 10; }
.dialog-back[hidden] { display: none; }
.dialog { background: var(--vscode-editorWidget-background); color: var(--vscode-editorWidget-foreground, var(--vscode-foreground)); border: 1px solid var(--vscode-editorWidget-border, var(--vscode-panel-border)); border-radius: 8px; box-shadow: 0 8px 28px var(--vscode-widget-shadow, rgba(0, 0, 0, .5)); width: min(36em, 90vw); padding: 1.2em 1.4em 1.1em; }
.dialog h2 { font-size: 1.2em; font-weight: 600; margin: 0 0 .7em; word-break: break-word; }
.dialog p, .dialog li { line-height: 1.5; }
.dialog p { margin: 0 0 .7em; }
.dialog ul { margin: 0 0 .8em; padding-left: 1.3em; }
.dialog li { margin: .25em 0; }
.dialog code, #converted code { font-family: var(--vscode-editor-font-family); background: var(--vscode-textCodeBlock-background); padding: .05em .35em; border-radius: 3px; }
.dialog .note { color: var(--vscode-descriptionForeground); }
.dialog label { display: flex; gap: .5em; align-items: center; margin: .2em 0 .9em; cursor: pointer; }
.dialog .buttons { display: flex; gap: .5em; justify-content: flex-end; }
.dialog button { margin: 0; }
.dialog button.secondary { background: var(--vscode-button-secondaryBackground); color: var(--vscode-button-secondaryForeground); border: 1px solid var(--vscode-panel-border); }
#converted { margin: .8em 0 0; line-height: 1.5; }
#converted:empty { display: none; }
.notice.flash { animation: flash .6s ease-out 2; }
@keyframes flash { 50% { background: var(--vscode-inputValidation-warningBackground); } }
</style></head><body>
<h1>${esc(path.basename(map))}</h1>
<p>${esc(path.dirname(map))}${size ? ' · ' + size : ''}</p>
<div id="dialog" class="dialog-back" hidden></div>
<div id="project" class="notice" hidden></div>
<p id="said" class="warn"></p>
<table id="info"><tr><td>Reading</td><td class="note">...</td></tr></table>
<div class="actions-list">
<section><h2>World Editor</h2><p>The project's World Editor on this map: its terrain, what's placed on it, its objects and triggers, saved into the project's roots.</p><button id="we" disabled>Open in World Editor</button></section>
<section><h2>Files</h2><p>${isOpen() ? 'The map is open as a folder in the explorer: its files read and changed in place, the map written safely on each save.' : 'The map opened as a folder in the explorer: its files read and changed in place, the map written safely on each save.'}</p><button id="open" disabled>${isOpen() ? 'Show in Explorer' : 'Open as Folder'}</button></section>
<section><h2>Names of the files</h2><p>A protected map leaves names out of its (listfile), and a file without a name can't be shown or taken out. Restore finds them from what the map's files mention and the project's and the game's names; Deep search also tries every string the map holds with every extension (slower). The names go into the project's (listfile), a root over the map: the map itself isn't changed.</p><button id="restore" disabled>Restore (listfile)</button> <button id="deep" disabled class="secondary">Deep search</button><p id="status" class="note"></p><div id="names"></div></section>
<section><h2>Map as a folder</h2><p>The map's named files taken out into the project's folder root over it (root/, made when it has none): the map is then worked on as files, kept in version control. Files still without a name stay in the map, under the folder; their names leave the project's (listfile), which goes once empty; with none left the map is empty and goes. A copy of it as it was is kept in .backup/ first.</p><button id="folder" disabled>Convert to Folder</button><p id="converted"></p></section>
</div>
<script>
const vscode = acquireVsCodeApi()
const $ = id => document.getElementById(id)
// The game's colour codes (|cAARRGGBB ... |r) and line breaks (|n) as it draws them.
const colored = s => esc(s).replace(/\\|n/gi, '<br>').replace(/\\|c[0-9a-f]{2}([0-9a-f]{6})(.*?)(?:\\|r|$)/gi, (_, rgb, t) => '<span style="color:#' + rgb + '">' + t + '</span>').replace(/\\|r/gi, '')
$('open').onclick = () => vscode.postMessage({type: 'open'})
$('restore').onclick = () => vscode.postMessage({type: 'restore'})
$('deep').onclick = () => vscode.postMessage({type: 'restore', deep: true})
$('folder').onclick = () => vscode.postMessage({type: 'folder'})
$('we').onclick = () => vscode.postMessage({type: 'we'})
// Without a project and its game nothing works: said, and what to do offered.
const NOTHING = "Without a project and the game's folder nothing works on the map: not the World Editor, Restore (listfile), Convert to Folder, the builds or the checks."
const SAY = {
    none: s => ['No project', 'This map is in no project. ' + NOTHING, [['create', 'Create Project']]],
    noGame: s => ["No game's folder", (s.game ? "The project's game= (" + s.game + ") isn't a game's folder: there's no War3.mpq or .build.info in it. " : "The project doesn't say where the game is (game= in its wc3.bni). ") + NOTHING, [['game', "Choose the Game's Folder…"], ['manifest', 'Open wc3.bni', true]]],
    notRoot: s => ['Not one of the roots', "This map is in a project but isn't one of its roots: the project's World Editor, builds and names work on its roots, not on this map.", [['root', 'Add It as a Root'], ['manifest', 'Open wc3.bni', true]]],
    badRoot: s => ["The project's roots are wrong", 'Its root ' + s.root + ' ' + s.problem + '. The project reads its map from its roots: fix them in its wc3.bni.', [['manifest', 'Open wc3.bni']]],
}
// Without a project and its game's folder nothing is done: every action
// off until the project's check passes (the rest also until the map's
// info is read). Which are on, said to the host (the tests look).
let ready = false, projectOk = false
const ACTIONS = ['we', 'open', 'restore', 'deep', 'folder']
const apply = () => {
    for (const id of ACTIONS) $(id).disabled = !(projectOk && (ready || id === 'we' || id === 'open'))
    vscode.postMessage({type: 'shown', ready, enabled: ACTIONS.filter(id => !$(id).disabled)})
}
const enable = on => { ready = on; apply() }
// A little Markdown: **strong** and \`code\`, the rest as text.
const md = s => esc(s).replace(/\\*\\*(.+?)\\*\\*/g, '<strong>$1</strong>').replace(/\`([^\`]+)\`/g, '<code>$1</code>')
// The host's questions, in a dialog of the page (not the window's: the
// editor stays usable): a title, paragraphs and lists, a checkbox, buttons.
const ask = (id, d) => {
    const back = $('dialog')
    const parts = d.body.map(b => b.ul ? '<ul>' + b.ul.map(li => '<li>' + md(li) + '</li>').join('') + '</ul>' : '<p' + (b.note ? ' class="note"' : '') + '>' + md(b.p) + '</p>').join('')
    back.innerHTML = '<div class="dialog" role="dialog"><h2>' + md(d.title) + '</h2>' + parts +
        (d.check ? '<label><input type="checkbox" id="dialog-all"> ' + md(d.check) + '</label>' : '') +
        '<div class="buttons">' + d.buttons.map(b => '<button data-id="' + esc(b.id) + '"' + (b.primary ? '' : ' class="secondary"') + '>' + esc(b.label) + '</button>').join('') + '</div></div>'
    back.hidden = false
    const answer = choice => {
        // (Read before the dialog goes: the checkbox with it.)
        const all = !!$('dialog-all')?.checked
        back.hidden = true
        back.innerHTML = ''
        document.removeEventListener('keydown', keys)
        vscode.postMessage({type: 'answer', id, choice, all})
    }
    const keys = e => { if (e.key === 'Escape') answer('cancel') }
    document.addEventListener('keydown', keys)
    back.querySelectorAll('button').forEach(b => { b.onclick = () => answer(b.dataset.id) })
    back.querySelector('button')?.focus()
}
// A mistake in this script said to the host (the tests look).
window.onerror = message => vscode.postMessage({type: 'pageError', message: String(message)})
window.addEventListener('message', ({data: m}) => {
    if (m.type === 'info') {
        const i = m.info, h = i.header
        const rows = []
        if (h) {
            rows.push(['In the lobby', '<span class="lobby">' + colored(h.name) + '</span>' + (h.name !== '' && /\\|c/i.test(h.name) ? ' <span class="note">(' + esc(h.name) + ')</span>' : '')])
            rows.push(['Players', esc(h.players)])
            rows.push(['Flags', h.flagNames.length ? esc(h.flagNames.join(', ')) : '<span class="note">none</span>'])
        } else rows.push(['Header', '<span class="warn">no HM3W header: the game lists no name for it</span>'])
        rows.push(['Files', esc(i.files) + ' named' + (i.unnamed ? ', <span class="warn">' + esc(i.unnamed) + ' without a name</span>' : ', none without a name')])
        if (i.readonly) rows.push(['Writing', '<span class="warn">' + esc(i.readonly) + '</span>'])
        $('info').innerHTML = rows.map(([k, v]) => '<tr><td>' + k + '</td><td>' + v + '</td></tr>').join('')
        enable(true)
    } else if (m.type === 'busy') {
        enable(false)
        $('status').className = 'note'
        $('status').textContent = m.deep ? 'Trying every string of the map with every extension...' : 'Looking for the names of the files...'
    } else if (m.type === 'names') {
        const r = m.result
        enable(true)
        $('status').className = 'note'
        $('status').innerHTML = (r.found.length ? esc(r.found.length) + ' names found' + (r.written ? ", added to the project's (listfile)" : '') : "No names found that it doesn't list") + '; ' + (r.unnamed ? '<span class="warn">' + esc(r.unnamed) + ' files still without a name</span>' : 'every file has a name')
        $('names').textContent = r.found.join('\\n')
    } else if (m.type === 'project') {
        const say = SAY[m.status.state]?.(m.status)
        const box = $('project')
        box.hidden = !say
        projectOk = !say
        apply()
        if (say) {
            const [title, text, actions] = say
            const el = (tag, props) => Object.assign(document.createElement(tag), props)
            const row = el('div', {className: 'actions'})
            row.replaceChildren(...actions.map(([type, label, secondary]) => el('button', {textContent: label, className: secondary ? 'secondary' : '', onclick: () => vscode.postMessage({type})})))
            box.replaceChildren(el('h2', {textContent: title}), el('p', {textContent: text}), row)
        }
        // What was clicked can't be done: the notice shown again.
        if (say && m.refused) {
            box.classList.remove('flash')
            void box.offsetWidth
            box.classList.add('flash')
            box.scrollIntoView({block: 'nearest'})
            $('said').textContent = m.refused + ': ' + title.toLowerCase() + '.'
        } else $('said').textContent = ''
    } else if (m.type === 'ask') ask(m.id, m.dialog)
    else if (m.type === 'click') {
        if ($('dialog-all')) $('dialog-all').checked = m.all
        $('dialog').querySelector('button[data-id="' + m.choice + '"]')?.click()
    }
    else if (m.type === 'converted') {
        $('converted').className = m.result.error ? 'err' : 'note'
        $('converted').innerHTML = m.result.error ? esc('Not converted: ' + m.result.error.replace(/^not converted: /, '')) : md(m.result.done)
    } else if (m.type === 'error') {
        enable(true)
        $('status').className = 'err'
        $('status').textContent = m.message
    }
})
vscode.postMessage({type: 'ready'})
</script></body></html>`
            const me = {panel, info: null, result: null, status: null}
            const post = me.post = m => panel.webview.postMessage(m)
            // A question in the page's dialog: its answer ({choice, all});
            // the page closed, cancelled. `asking` for the tests.
            const asks = new Map()
            let asked = 0
            me.ask = dialog => new Promise(resolve => {
                const id = ++asked
                asks.set(id, resolve)
                me.asking = {id, dialog}
                post({type: 'ask', id, dialog})
            })
            panel.onDidDispose(() => { for (const r of asks.values()) r({choice: 'cancel'}) })
            // The tests click the dialog's own buttons and checkbox.
            me.click = (choice, all = false) => post({type: 'click', choice, all})
            // What the map has to be worked on: a project, its game, its
            // roots right. Nothing watches for them: checked again when the
            // page shows and before every action (`refused` names one that
            // can't be done: the notice shown again).
            me.check = (refused = null) => {
                me.status = require('./project-new').mapStatus(map)
                me.refused = me.status.state === 'ok' ? null : refused
                post({type: 'project', status: me.status, refused: me.refused})
                return me.status.state === 'ok'
            }
            panel.onDidChangeViewState(() => panel.visible && me.check())
            const showInfo = async () => {
                try {
                    me.info = json(await fsRequest(FS_OP.INFO, root))
                    post({type: 'info', info: me.info})
                } catch (e) {
                    post({type: 'error', message: e.message})
                }
            }
            me.restore = async (deep = false) => {
                post({type: 'busy', deep})
                try {
                    me.result = json(await fsRequest(FS_OP.RESTORE_NAMES, root, {flags: FS_FLAG.CREATE | (deep ? FS_FLAG.DEEP : 0)}))
                    post({type: 'names', result: me.result})
                    if (me.result.written) {
                        fire(FileChangeType.Changed, root)
                        await showInfo()
                    }
                } catch (e) {
                    me.result = {error: e.message}
                    post({type: 'error', message: e.message})
                }
                return me.result
            }
            const REFUSED = {open: 'Not opened as a folder', we: 'Not opened in the World Editor', restore: 'Not searched', folder: 'Not converted'}
            // (The page's messages: `receive`, for the tests' clicks too.)
            panel.webview.onDidReceiveMessage(me.receive = m => {
                // Every action checks first: what changed since (the game's
                // folder deleted, a wc3.bni fixed) said, or the notice gone.
                if (m.type === 'ready') {
                    me.ready = true
                    showInfo()
                    me.check()
                } else if (m.type === 'answer') {
                    me.asking = null
                    asks.get(m.id)?.({choice: m.choice, all: m.all})
                    asks.delete(m.id)
                } else if (m.type === 'pageError') me.pageError = m.message
                else if (m.type === 'shown') me.shown = m
                else if (REFUSED[m.type] && !me.check(REFUSED[m.type])) return
                else if (m.type === 'open') openMap(document.uri)
                else if (m.type === 'we') commands.executeCommand('wc3.editor.open', Uri.file(me.status.manifest))
                else if (m.type === 'manifest') me.check(), me.status.manifest && window.showTextDocument(Uri.file(me.status.manifest))
                else if (m.type === 'game') {
                    if (me.check(), me.status.state !== 'noGame') return
                    commands.executeCommand('wc3.project.setGame', Uri.file(me.status.manifest)).then(() => me.check())
                } else if (m.type === 'root') {
                    if (me.check(), me.status.state !== 'notRoot') return
                    require('./roots.js').addRoot(path.dirname(me.status.manifest), map)
                    me.check()
                } else if (m.type === 'create') {
                    if (me.check(), me.status.state !== 'none') return
                    // The map becomes the project's map.w3x (the original
                    // in .backup/): its page in this one's place.
                    commands.executeCommand('wc3.project.fromMap', document.uri).then(async project => {
                        if (!project) return
                        const made = fs.existsSync(map) ? map : path.join(project, `map${path.extname(map).toLowerCase()}`)
                        await commands.executeCommand('vscode.openWith', Uri.file(made), 'wc3.map', {viewColumn: panel.viewColumn})
                        if (made.toLowerCase() !== map.toLowerCase()) panel.dispose()
                    })
                }
                else if (m.type === 'restore') me.restore(!!m.deep)
                else if (m.type === 'folder') commands.executeCommand(TO_FOLDER, document.uri).then(() => me.check())
            })
            mapPages.set(map, me)
            panel.onDidDispose(() => mapPages.delete(map))
        },
    }

    /**
     * A map turned into a folder (Convert to Folder, see docs/projects.md): its
     * named files taken out into the project's folder root over it, asked
     * in the map's page's own dialog (opened for it when it isn't): what's
     * done, then each file the folder already has (Overwrite, Skip, for
     * the rest too). `options` for the tests: `{to, yes, skip, noTrash}`
     * (yes: nothing asked, the folder's files written over but for those
     * in `skip`). What was done (`done`, as the page says it), `{error}`,
     * or null when cancelled.
     */
    const toFolder = async (target, options = {}) => {
        const map = target instanceof Uri ? pathOf(target) : target?.map ?? target
        if (!map || !MAP_NAME.test(map)) return null
        const roots = require('./roots.js')
        // Only in a project, its game and roots right (the page's checks).
        const status = require('./project-new').mapStatus(map)
        if (status.state !== 'ok') {
            const why = {none: 'it is in no project', noGame: "its project has no game's folder", notRoot: "it isn't one of its project's roots", badRoot: `its project's root ${status.root} ${status.problem}`}[status.state]
            return {error: `not converted: ${why}`}
        }
        const project = path.dirname(status.manifest)
        // Asked in the map's page, in its own dialog (opened for a map
        // right-clicked); the tests answer with `options`.
        let ask = options.ask
        if (!ask && !options.to && !options.yes) {
            if (!mapPages.has(map)) await commands.executeCommand('vscode.openWith', Uri.file(map), 'wc3.map')
            const end = Date.now() + 10000
            while (!mapPages.get(map)?.ready && Date.now() < end) await new Promise(r => setTimeout(r, 100))
            ask = mapPages.get(map)?.ask
            if (!ask) return {error: "not converted: the map's page didn't open"}
        }
        const over = roots.folderOver(project, map)
        let folder = options.to ?? over ?? path.join(project, 'root')
        let dry
        try {
            dry = json(await fsRequest(FS_OP.EXTRACT, mapUri(map), {to: Uri.file(folder), flags: FS_FLAG.DRY}))
        } catch (e) {
            return {error: `not converted: ${e.message}`}
        }
        // Paths as the project names them.
        const rel = p => path.relative(project, p).split(path.sep).join('/') || '.'
        if (ask) {
            const answer = await ask({
                title: `Convert ${path.basename(map)} to a folder`,
                body: [
                    {p: over ? `Its files go into \`${rel(folder)}/\`, the project's folder root over the map.` : `Its files go into \`${rel(folder)}/\`, made and written as \`root=root\` right over the map.`},
                    {ul: [
                        `**${dry.files}** named files are taken out of the map, and their names out of the project's \`(listfile)\` (which goes once it's empty).`,
                        dry.unnamed ? `**${dry.unnamed}** files without a name stay in the map, under the folder (its \`_unknown\` shows them).` : 'Every file has a name: the emptied map is moved to the trash.',
                        dry.conflicts.length ? `The folder already has **${dry.conflicts.length}** of them: you'll be asked about each.` : null,
                        `A copy of the map as it is now goes into \`.backup/\` first.`,
                    ].filter(Boolean)},
                ],
                buttons: [{id: 'convert', label: 'Convert', primary: true}, {id: 'cancel', label: 'Cancel'}],
            })
            if (answer.choice !== 'convert') return null
        }
        // The folder's files of the same names: each asked (or for all).
        const skip = []
        let always = null
        for (const [i, name] of dry.conflicts.entries()) {
            let choice = always ?? (options.skip ? (options.skip.includes(name) ? 'skip' : 'overwrite') : ask ? null : 'overwrite')
            if (!choice) {
                const left = dry.conflicts.length - i - 1
                const answer = await ask({
                    title: `\`${name.replace(/\\/g, '/')}\` is already in \`${rel(folder)}/\``,
                    body: [
                        {p: `The folder has its own \`${name}\`.`},
                        {ul: ["**Overwrite**: the map's file is written over it.", "**Skip**: the folder's is kept; the map's copy still leaves the map (it's in the backup)."]},
                        {p: `${i + 1} of ${dry.conflicts.length}`, note: true},
                    ],
                    check: left ? `Do the same for the other ${left}` : null,
                    buttons: [{id: 'overwrite', label: 'Overwrite', primary: true}, {id: 'skip', label: 'Skip'}, {id: 'cancel', label: 'Cancel'}],
                })
                if (answer.choice === 'cancel' || !answer.choice) return null
                choice = answer.choice
                if (answer.all) always = choice
            }
            if (choice === 'skip') skip.push(name)
        }
        // Into the folder root over it; with none, root/ (root=root right
        // under the map, or under its (listfile)).
        if (!options.to) folder = roots.folderFor(project, map)
        // The map as it was, first: in .backup/.
        const backup = require('./project-new').backUp(project, map)
        let said
        try {
            said = json(await fsRequest(FS_OP.EXTRACT, mapUri(map), {to: Uri.file(folder), flags: FS_FLAG.OVERWRITE, data: new TextEncoder().encode(skip.join('\n'))}))
        } catch (e) {
            return {error: `not converted: ${e.message}`}
        }
        const kept = said.unnamed > 0
        // Its (listfile): the names taken out of it; emptied (or the map
        // emptied), it goes, its root= too.
        let listfile = roots.listfileOver(project, map)
        if (listfile) {
            const taken = new Set((said.taken ?? []).map(n => n.toLowerCase().replace(/\//g, '\\')))
            const left = fs.readFileSync(listfile, 'utf8').split(/\r?\n/).map(l => l.trim()).filter(l => l && !taken.has(l.toLowerCase().replace(/\//g, '\\')))
            if (kept && left.length) {
                fs.writeFileSync(listfile, left.join('\r\n') + '\r\n')
                listfile = null
            } else roots.dropRoot(project, listfile)
        }
        const rooted = roots.folderForMap(project, map, folder, kept)
        // Nothing left in it the folder hasn't: it goes.
        let removed = false
        let trouble = ''
        if (listfile) {
            try {
                await workspace.fs.delete(Uri.file(listfile), {useTrash: !options.noTrash})
            } catch (e) {
                listfile = null
            }
        }
        if (!kept) {
            const asFolder = (workspace.workspaceFolders ?? []).findIndex(f => f.uri.toString() === mapUri(map).toString())
            if (asFolder >= 0) workspace.updateWorkspaceFolders(asFolder, 1)
            try {
                await workspace.fs.delete(Uri.file(map), {useTrash: !options.noTrash})
                removed = true
            } catch (e) {
                trouble = ` ${path.basename(map)} couldn't be moved to the trash: ${e.message}`
            }
        }
        // What was done, as the page says it (Markdown-ish, see its `md`).
        const done = `**${said.written}** files taken out into \`${rel(folder)}/\`` + (said.skipped ? `, **${said.skipped}** skipped (the folder's kept)` : '') + '.' +
            (kept ? ` **${said.unnamed}** files without a name stay in the map, under the folder.` : ` The map was emptied: moved to the trash.`) +
            (listfile ? ' Its `(listfile)`, emptied, too.' : '') + ` The map as it was: \`${rel(backup)}\`.` + trouble
        return {...said, folder, rooted, kept, removed, listfile, backup, done}
    }

    // A map's page VS Code shows without giving it to us: after its
    // extension host restarted (a folder added to a window of one folder
    // makes it a workspace), a restored tab's page may never be resolved
    // ("No custom document found"), left at "Reading ..." with nothing
    // answering it. A shown one that has no page of ours a while later
    // is opened again where it was.
    const MAP_PAGE_WAIT_MS = 3000
    const reviving = new Set()
    const revive = tabs => {
        for (const tab of tabs) {
            const input = tab.input
            if (!tab.isActive || !(input instanceof TabInputCustom) || input.viewType !== 'wc3.map') continue
            const map = pathOf(input.uri)
            if (mapPages.has(map) || reviving.has(map)) continue
            reviving.add(map)
            setTimeout(async () => {
                try {
                    const now = window.tabGroups.all.flatMap(g => g.tabs).find(t => t.isActive && t.input instanceof TabInputCustom && t.input.viewType === 'wc3.map' && pathOf(t.input.uri) === map)
                    if (!now || mapPages.has(map)) return
                    const column = now.group.viewColumn
                    await window.tabGroups.close(now, true)
                    await commands.executeCommand('vscode.openWith', Uri.file(map), 'wc3.map', {viewColumn: column, preserveFocus: true})
                } finally {
                    reviving.delete(map)
                }
            }, MAP_PAGE_WAIT_MS)
        }
    }
    revive(window.tabGroups.all.flatMap(g => g.tabs))

    // The list of maps in the workspace; a click opens one as a folder.
    const listChanged = new EventEmitter()
    const byName = (a, b) => a.localeCompare(b, undefined, {sensitivity: 'base'})
    /** A map's icon: its own for `.w3m`, `.w3x`'s otherwise. */
    const mapIcon = map => Uri.file(path.join(context.extensionPath, 'icons', /\.w3m$/i.test(map) ? 'w3m.svg' : 'w3x.svg'))
    const list = {
        onDidChangeTreeData: listChanged.event,
        async getChildren(node) {
            if (node) return []
            const found = await workspace.findFiles(MAP_GLOB)
            return found
                .map(uri => pathOf(uri))
                .sort((a, b) => byName(path.basename(a), path.basename(b)) || byName(a, b))
                .map(map => ({map}))
        },
        getTreeItem({map}) {
            const item = new TreeItem(path.basename(map), TreeItemCollapsibleState.None)
            item.id = map
            item.iconPath = mapIcon(map)
            item.description = workspace.asRelativePath(path.dirname(map))
            item.tooltip = map
            item.resourceUri = Uri.file(map)
            item.contextValue = 'wc3.map'
            item.command = {command: OPEN_MAP, title: 'Open as Folder', arguments: [Uri.file(map)]}
            return item
        },
    }

    // A map changed on disk (saved by the World Editor, or by us): what's
    // shown of it is read again.
    const mapsChanged = changes => {
        const maps = new Map()
        for (const c of changes) if (MAP_NAME.test(c.path)) maps.set(c.path.toLowerCase(), {root: mapUri(c.path), change: c})
        const inside = workspace.textDocuments.map(d => d.uri).filter(u => u.scheme === MAP_SCHEME)
        for (const f of workspace.workspaceFolders ?? []) {
            const c = f.uri.scheme === MAP_SCHEME && changes.find(c => disk.touches(c, pathOf(f.uri)))
            if (c) maps.set(pathOf(f.uri).toLowerCase(), {root: f.uri, change: c})
        }
        const type = c => (c.kind === 'deleted' ? FileChangeType.Deleted : FileChangeType.Changed)
        const events = [...maps.values()].map(({root, change}) => ({type: type(change), uri: root}))
        for (const uri of inside) {
            const c = changes.find(c => disk.touches(c, pathOf(uri)))
            if (c) events.push({type: type(c), uri})
        }
        if (!events.length) return
        changed.fire(events)
        decorationsChanged.fire(undefined)
    }
    const listRefresh = () => listChanged.fire(undefined)
    // Made or gone: a map, or a folder maps may be in.
    const listed = changes => {
        if (changes.some(c => c.kind === 'deleted' || c.kind === 'created' && (c.folder || MAP_NAME.test(c.path)))) listRefresh()
    }

    context.subscriptions.push(
        changed,
        decorationsChanged,
        listChanged,
        disk.on('maps', mapsChanged),
        disk.on('lists', listed),
        workspace.registerFileSystemProvider(MAP_SCHEME, provider, {isCaseSensitive: false}),
        window.registerFileDecorationProvider(decorations),
        window.registerCustomEditorProvider('wc3.map', editor, {supportsMultipleEditorsPerDocument: true}),
        window.createTreeView(MAPS_VIEW, {treeDataProvider: list}),
        commands.registerCommand(OPEN_MAP, openMap),
        commands.registerCommand('wc3.maps.refresh', listRefresh),
        // A map turned into a folder (see `toFolder`).
        commands.registerCommand(TO_FOLDER, async (target, options) => {
            const result = await toFolder(target, options)
            const map = target instanceof Uri ? pathOf(target) : target?.map ?? target
            const page = mapPages.get(map)
            if (result && page) page.post({type: 'converted', result})
            else if (result?.error) window.showErrorMessage(`WC3: ${path.basename(map)} ${result.error}`)
            return result
        }),
        // A map's names found again: its page opened, and asked there.
        commands.registerCommand(RESTORE_NAMES, async (target, deep = false) => {
            const map = target instanceof Uri ? pathOf(target) : target?.map ?? target
            if (!map || !MAP_NAME.test(map)) return null
            await commands.executeCommand('vscode.openWith', Uri.file(map), 'wc3.map')
            const page = await new Promise(resolve => {
                const end = Date.now() + 10000
                const look = () => (mapPages.get(map)?.info || Date.now() > end ? resolve(mapPages.get(map)) : setTimeout(look, 100))
                look()
            })
            return page ? page.restore(deep) : null
        }),
        commands.registerCommand('wc3.maps.reveal', node => node?.map && commands.executeCommand('revealInExplorer', Uri.file(node.map))),
        window.tabGroups.onDidChangeTabs(({changed, opened}) => revive([...changed, ...opened])),
        workspace.onDidChangeWorkspaceFolders(listRefresh),
    )
    return list
}

/**
 * Asks the server to decode a texture file's bytes; resolves with the
 * decoded texture (whose `error` says why when it isn't one).
 *
 * @param {string} name  the file's path
 * @param {Uint8Array} data
 * @returns {Promise<import('./protocol.js').Texture>}
 */
function textureRequest(name, data) {
    if (!server) return Promise.reject(new Error('The WC3 server isn\'t running.'))
    const request = nextRequest = (nextRequest + 1) >>> 0
    return new Promise((resolve, reject) => {
        const timer = setTimeout(() => {
            pendingQueries.delete(request)
            reject(new Error('The WC3 server didn\'t answer in time.'))
        }, FS_TIMEOUT_MS)
        pendingQueries.set(request, answer => {
            clearTimeout(timer)
            resolve(answer.texture)
        })
        send(encode.texture(request, name, data))
    })
}

/**
 * Asks the server to show a picture as an icon (`images.js`): every set's
 * variants made from it, as `icons::preview`'s JSON.
 *
 * @param {string} name  the picture's path
 * @param {string} settings  its `.bni`'s text
 * @param {Uint8Array} data
 * @returns {Promise<any>}
 */
function iconsRequest(name, settings, data) {
    if (!server) return Promise.reject(new Error('The WC3 server isn\'t running.'))
    const request = nextRequest = (nextRequest + 1) >>> 0
    return new Promise((resolve, reject) => {
        const timer = setTimeout(() => {
            pendingQueries.delete(request)
            reject(new Error('The WC3 server didn\'t answer in time.'))
        }, FS_TIMEOUT_MS)
        pendingQueries.set(request, answer => {
            clearTimeout(timer)
            resolve(JSON.parse(answer.json))
        })
        send(encode.icons(request, name, settings, data))
    })
}

/**
 * Asks the server to write a picture as another format (`images.js`);
 * resolves with the file's bytes, rejects with the server's reason.
 *
 * @param {string} name  the picture's path: what it is
 * @param {string} to  blp, png, jpg, tga
 * @param {number} quality
 * @param {number} side  a BLP's longest side, 0 for as it is
 * @param {Uint8Array} data
 * @returns {Promise<Uint8Array>}
 */
function convertRequest(name, to, quality, side, data) {
    if (!server) return Promise.reject(new Error('The WC3 server isn\'t running.'))
    const request = nextRequest = (nextRequest + 1) >>> 0
    return new Promise((resolve, reject) => {
        const timer = setTimeout(() => {
            pendingQueries.delete(request)
            reject(new Error('The WC3 server didn\'t answer in time.'))
        }, FS_TIMEOUT_MS)
        pendingQueries.set(request, answer => {
            clearTimeout(timer)
            if (answer.error) reject(new Error(answer.error))
            else resolve(answer.data)
        })
        send(encode.convert(request, name, to, quality, side, data))
    })
}

/**
 * Has the server convert object data (see the header): a file's bytes to
 * its text form (`OBJECTS_OP.TO_TEXT`), or a text form back to the bytes.
 * Rejects with the server's reason when it can't.
 *
 * @param {number} op  one of OBJECTS_OP
 * @param {string} name  the file's path; its extension says what it holds
 * @param {Uint8Array} data
 * @returns {Promise<Uint8Array>}
 */
function objectsRequest(op, name, data) {
    if (!server) return Promise.reject(new Error('The WC3 server isn\'t running.'))
    const request = nextRequest = (nextRequest + 1) >>> 0
    return new Promise((resolve, reject) => {
        const timer = setTimeout(() => {
            pendingQueries.delete(request)
            reject(new Error('The WC3 server didn\'t answer in time.'))
        }, FS_TIMEOUT_MS)
        pendingQueries.set(request, answer => {
            clearTimeout(timer)
            if (answer.error) reject(new Error(answer.error))
            else resolve(answer.data)
        })
        send(encode.objects(request, op, name, data))
    })
}

/**
 * Object data as text (see the header): the `wc3obj:` file system over
 * the real files, and the editor `.w3a` ... files open in, which opens
 * their text instead.
 *
 * @param {import('vscode').ExtensionContext} context
 */
function registerObjects(context) {
    const changed = objectsChanged
    /** The file a `wc3obj:` URI shows: on disk, or inside a map. */
    const source = uri => fileUri(pathOf(uri))
    const failed = (uri, e) => FileSystemError.Unavailable(`${path.basename(pathOf(uri))}: ${e instanceof Error ? e.message : e}`)

    const provider = {
        onDidChangeFile: changed.event,
        watch(uri) {
            const following = disk.follow(diskFile(uri))
            watchedTexts.set(uri.toString(), uri)
            return new Disposable(() => {
                watchedTexts.delete(uri.toString())
                following.dispose()
            })
        },
        async stat(uri) {
            const stat = await disk.there(diskFile(uri)) ? await workspace.fs.stat(source(uri)).then(s => s, () => null) : null
            if (stat) {
                noTriggers.made(pathOf(uri))
                // (A folder too: making a file, VS Code asks if its folder is
                // there; a map is the folder of what's in it.)
                return stat.type === FileType.File && MAP_NAME.test(uri.path) ? {...stat, type: FileType.Directory} : stat
            }
            const text = noTriggers.textOf(pathOf(uri))
            if (text === undefined) throw FileSystemError.FileNotFound(uri)
            return {type: FileType.File, ctime: 0, mtime: 0, size: Buffer.byteLength(text)}
        },
        readDirectory: () => [],
        async readFile(uri) {
            const text = noTriggers.textOf(pathOf(uri))
            const there = await disk.there(diskFile(uri))
            if (text !== undefined && !(there && await workspace.fs.stat(source(uri)).then(() => true, () => false))) return Buffer.from(text, 'utf8')
            if (!there) throw FileSystemError.FileNotFound(uri)
            const data = await workspace.fs.readFile(source(uri))
            try {
                return await objectsRequest(OBJECTS_OP.TO_TEXT, pathOf(uri), data)
            } catch (e) {
                throw failed(uri, e)
            }
        },
        async writeFile(uri, content) {
            let data
            try {
                data = await objectsRequest(OBJECTS_OP.TO_BYTES, pathOf(uri), content)
            } catch (e) {
                throw failed(uri, e)
            }
            await workspace.fs.writeFile(source(uri), data)
        },
        delete: uri => {
            throw FileSystemError.NoPermissions(uri)
        },
        rename: uri => {
            throw FileSystemError.NoPermissions(uri)
        },
        createDirectory: uri => {
            throw FileSystemError.NoPermissions(uri)
        },
    }

    // A `.w3a` ... file opens its text in a text editor, in place of this
    // one; when it can't, this one says why.
    const editor = {
        openCustomDocument: uri => ({uri, dispose() {}}),
        // Not waited for: VS Code shows the page once this returns.
        resolveCustomEditor: (document, panel) => void open(document, panel),
    }
    const open = async (document, panel) => {
        const text = textUri(pathOf(document.uri))
        try {
            const doc = await waitingPage(panel, context.extensionUri, workspace.openTextDocument(text), `Opening ${path.basename(pathOf(document.uri))}`, () => serverStatus?.steps() ?? [])
            // A map's triggers: as World Editor shows them (Open as Text for the text).
            // Its custom script too, with its triggers beside it: the code of
            // custom text is theirs (Map Script in the tree opens the text).
            const triggers = /^war3map\.wct$/i.test(path.basename(pathOf(document.uri)))
                ? await workspace.openTextDocument(sibling(text, 'war3map.wtg')).then(d => d, () => null)
                : null
            if (doc.languageId === 'wtg') await commands.executeCommand('vscode.openWith', text, 'wc3.wtgTriggers', {viewColumn: panel.viewColumn, preview: false})
            // An AI file: as World Editor's AI Editor shows it (Open as Text for the text).
            else if (doc.languageId === 'wai') await commands.executeCommand('vscode.openWith', text, 'wc3.ai', {viewColumn: panel.viewColumn, preview: false})
            // A model: drawn, in the model viewer (Open as Text for the text).
            else if (doc.languageId === 'mdx') await commands.executeCommand('vscode.openWith', text, 'wc3.model', {viewColumn: panel.viewColumn, preview: false})
            else if (triggers) await commands.executeCommand('vscode.openWith', triggers.uri, 'wc3.wtgTriggers', {viewColumn: panel.viewColumn, preview: false})
            else await window.showTextDocument(doc, {viewColumn: panel.viewColumn, preview: false})
            panel.dispose()
        } catch (e) {
            // Not read: its bytes in the hex editor, the error over
            // them, what was read before it stopped marked.
            const message = (e instanceof Error ? e.message : String(e)).replace(/^cannot open \S+\. Detail: /, '').replace(/^[^:]+: (?=Can't)/, '')
            await require('./hex').showFailed(document.uri, message, panel.viewColumn)
            panel.dispose()
        }
    }

    // A map's `.w3u` ... in the object editor (World Editor's: the
    // project's map's objects), on its kind's tab; this panel closed. A
    // file in no map nor project has no editor of its own: the panel says so.
    const KINDS = {w3u: 'unit', w3t: 'item', w3b: 'destructable', w3d: 'doodad', w3a: 'ability', w3h: 'buff', w3q: 'upgrade'}
    const objectEditor = {
        openCustomDocument: uri => ({uri, dispose() {}}),
        async resolveCustomEditor(document, panel) {
            const file = pathOf(document.uri)
            const kind = KINDS[path.extname(file.replace(/\.bni$/i, '')).slice(1).toLowerCase()]
            if (mapOf(file) !== null || manifestOf(file)) {
                panel.dispose()
                await commands.executeCommand('wc3.showObject', {file, kinds: [kind]})
                return
            }
            panel.webview.html = `<!doctype html><html><head><meta charset="utf-8">
<meta http-equiv="Content-Security-Policy" content="default-src 'none'; style-src 'unsafe-inline'">
<style>body { font-family: var(--vscode-font-family); color: var(--vscode-descriptionForeground); padding: 2em; }</style>
</head><body><p>The object editor shows a map's objects: open this file from inside its map or its project.</p></body></html>`
        },
    }

    // Each field's name and type after it: inlay hints, shown but not part
    // of the text. Asked for the lines in view and as many again above and
    // below (50 at least), so scrolling finds them ready; a whole file's
    // would slow the editor down.
    const hints = {
        async provideInlayHints(doc, range) {
            const margin = Math.max(range.end.line - range.start.line, 50)
            const first = Math.max(0, range.start.line - margin)
            const last = Math.min(doc.lineCount - 1, range.end.line + margin)
            const answer = await query(QUERY.INLAY_HINTS, idOf(doc), {line: first, character: last})
            if (!answer || !answer.text) return []
            return JSON.parse(answer.text).map(([line, character, label]) => {
                const hint = new InlayHint(new Position(line, character), label)
                hint.paddingLeft = true
                return hint
            })
        },
    }
    const selector = [...OBJECT_LANGUAGES].flatMap(language => [{language, scheme: OBJECTS_SCHEME}, {language, scheme: 'file', pattern: '**/*.bni'}])

    // A region's or a minimap icon's `color=red,green,blue,alpha` as a
    // color: a swatch before
    // it that opens the color picker. The server finds the values; a
    // picked color is written back as four numbers from 0 to 255.
    const byte = v => Math.round(Math.min(Math.max(v, 0), 1) * 255)
    const colors = {
        async provideDocumentColors(doc) {
            const answer = await query(QUERY.COLORS, idOf(doc), {line: 0, character: 0})
            if (!answer || !answer.text) return []
            return JSON.parse(answer.text).map(([line, character, endLine, endCharacter, r, g, b, a]) =>
                new ColorInformation(
                    new Range(line, character, endLine, endCharacter),
                    new Color(r / 255, g / 255, b / 255, a / 255),
                ))
        },
        provideColorPresentations(color) {
            const label = [color.red, color.green, color.blue, color.alpha].map(byte).join(',')
            return [new ColorPresentation(label)]
        },
    }

    context.subscriptions.push(
        changed,
        languages.registerInlayHintsProvider(selector, hints),
        // Code: a setting below a file's header sets nothing, and says so.
        languages.registerInlayHintsProvider(['jass', 'zinc', 'lua', 'angelscript'].map(language => ({language})), hints),
        languages.registerColorProvider(selector.filter(s => ['w3r', 'mmp'].includes(s.language)), colors),
        // Code: a call's arguments its declaration says make a color
        // (`@color red green blue alpha`), written back as many as they were.
        languages.registerColorProvider(['jass', 'wct', 'bni'].map(language => ({language})), {
            provideDocumentColors: colors.provideDocumentColors,
            provideColorPresentations(color, {document, range}) {
                const was = document.getText(range)
                // A color code in a text: `|cAARRGGBB`, written as it was (`|C`, capitals).
                if (was.startsWith('|')) {
                    const hex = [color.alpha, color.red, color.green, color.blue].map(v => Math.round(v * 255).toString(16).padStart(2, '0')).join('')
                    return [new ColorPresentation(was.slice(0, 2) + (/[A-F]/.test(was.slice(2)) ? hex.toUpperCase() : hex))]
                }
                const parts = document.getText(range).split(',').length
                const bytes = [color.red, color.green, color.blue, color.alpha].map(byte).slice(0, parts >= 4 ? 4 : 3)
                return [new ColorPresentation(bytes.join(', '))]
            },
        }),
        workspace.registerFileSystemProvider(OBJECTS_SCHEME, provider, {isCaseSensitive: process.platform === 'linux'}),
        window.registerCustomEditorProvider('wc3.objects', editor, {supportsMultipleEditorsPerDocument: true}),
        require('./imports').registerImports(context, async (name, data) => String(Buffer.from(await objectsRequest(OBJECTS_OP.TO_TEXT, name, data)))),
        window.registerCustomEditorProvider('wc3.objectEditor', objectEditor, {supportsMultipleEditorsPerDocument: true}),
        // A model the other way: a .mdx written as the .mdl beside it, a
        // .mdl (its text as it is now, saved or not) as the .mdx. For the
        // tests: `{uri, to}`, the file and where to write it.
        commands.registerCommand('wc3.model.convert', async arg => {
            const given = arg instanceof Uri ? arg : arg?.uri ? Uri.parse(arg.uri) : window.activeTextEditor?.document.uri
            if (!given) return null
            const file = pathOf(given)
            const toMdl = /\.mdx$/i.test(file)
            const target = arg?.to ? Uri.file(arg.to) : Uri.file(file.replace(/\.(mdx|mdl)$/i, toMdl ? '.mdl' : '.mdx'))
            try {
                let data
                if (toMdl) data = await objectsRequest(OBJECTS_OP.TO_TEXT, file, await workspace.fs.readFile(source(Uri.file(file))))
                else {
                    const open = workspace.textDocuments.find(d => d.uri.scheme !== OBJECTS_SCHEME && pathOf(d.uri) === file)
                    const text = open ? Buffer.from(open.getText(), 'utf8') : await workspace.fs.readFile(source(Uri.file(file)))
                    data = await objectsRequest(OBJECTS_OP.TO_BYTES, pathOf(target), text)
                }
                await workspace.fs.writeFile(fileUri(pathOf(target)), data)
                window.setStatusBarMessage(`WC3: ${path.basename(file)} written as ${path.basename(pathOf(target))}`, 5000)
                return pathOf(target)
            } catch (e) {
                window.showErrorMessage(`WC3: can't convert ${path.basename(file)}: ${e instanceof Error ? e.message : e}`)
                return null
            }
        }),
    )
}

/**
 * Highlighting for every language, served from the tokens the server
 * pushed. If the document is newer than those, waits (briefly) for the
 * server's answer to the edit instead of showing stale colors.
 *
 * @param {import('./protocol.js').ServerMessage & {kind: 'legend'}} msg
 * @param {import('vscode').ExtensionContext} context
 */
/**
 * The tokens (VS Code's encoding: five numbers each, the line and start
 * relative to the one before) of lines `[from, to)`, those lines counted
 * from 0.
 *
 * @param {ArrayLike<number>} data
 * @param {number} from
 * @param {number} to
 */
function sliceTokens(data, from, to) {
    const out = []
    let line = 0
    let start = 0
    let lastLine = 0
    let lastStart = 0
    for (let i = 0; i + 4 < data.length; i += 5) {
        line += data[i]
        start = data[i] === 0 ? start + data[i + 1] : data[i + 1]
        if (line < from || line >= to) continue
        const l = line - from
        out.push(l - lastLine, l === lastLine ? start - lastStart : start, data[i + 2], data[i + 3], data[i + 4])
        lastLine = l
        lastStart = start
    }
    return new Uint32Array(out)
}

function registerTokens(msg, context) {
    const legend = new SemanticTokensLegend(msg.types, msg.modifiers)
    const provider = {
        onDidChangeSemanticTokens: tokensChanged.event,

        /** @param {import('vscode').TextDocument} doc */
        provideDocumentSemanticTokens(doc) {
            // A piece: its custom script's tokens of its lines.
            if (doc.uri.scheme === PIECE_SCHEME) {
                const p = asPiece(doc)
                const t = p && tokens.get(idOf(p.script))
                return t ? new SemanticTokens(sliceTokens(t.data, p.at.from, p.at.to)) : null
            }
            const id = idOf(doc)
            const latest = () => {
                const t = tokens.get(id)
                return t ? new SemanticTokens(t.data) : null
            }
            const cached = tokens.get(id)
            if ((cached && cached.version >= doc.version) || !tracked.has(id)) return latest()
            return new Promise(resolve => {
                const waiter = {version: doc.version, done: () => (clearTimeout(timer), resolve(latest()))}
                // Gave up waiting: answer with what there is, and leave the
                // queue, so the tokens arriving later count as unasked for
                // and make VS Code ask again (see onFile).
                const timer = setTimeout(() => {
                    const queue = (waiting.get(id) || []).filter(w => w !== waiter)
                    if (queue.length) waiting.set(id, queue)
                    else waiting.delete(id)
                    resolve(latest())
                }, TOKENS_WAIT_MS)
                const queue = waiting.get(id) || []
                queue.push(waiter)
                waiting.set(id, queue)
            })
        },
    }
    const selector = [...LANGUAGES].map(language => ({language}))
    context.subscriptions.push(languages.registerDocumentSemanticTokensProvider(selector, provider, legend))
}

/**
 * @param {string} command
 * @param {import('vscode').ExtensionContext} context
 */
function startServer(command, context) {
    const status = serverStatus = createServerStatus(context, () => pendingQueries.size)
    status.log(`Starting ${command} server`)
    server = spawn(command, ['server'], {stdio: ['pipe', 'pipe', 'pipe']})
    server.on('error', e => {
        window.showErrorMessage(
            `WC3: failed to start the language server (${e.message}). ` +
            'Run "cargo build" in cli/ (or server/build-mac.sh, server/build.sh for packaged binaries) first.',
        )
        server = null
    })
    server.on('exit', code => {
        if (server) {
            console.error(`[wc3] server exited with code ${code}`)
            status.log(`The server exited with code ${code}`)
        }
        status.update([])
        server = null
    })
    server.stderr.on('data', chunk => {
        const text = chunk.toString().trimEnd()
        console.error(`[wc3 server] ${text}`)
        status.output.appendLine(text)
    })

    const frames = new FrameReader()
    server.stdout.on('data', chunk => {
        for (const {kind, body} of frames.push(chunk)) {
            const msg = decode(kind, body)
            if (!msg) continue
            if (msg.kind === 'file') onFile(msg)
            else if (msg.kind === 'answer' || msg.kind === 'fs' || msg.kind === 'texture' || msg.kind === 'objects' || msg.kind === 'converted' || msg.kind === 'icons') {
                const done = pendingQueries.get(msg.request)
                pendingQueries.delete(msg.request)
                if (done) done(msg)
            } else if (msg.kind === 'legend') registerTokens(msg, context)
            else if (msg.kind === 'status') status.update(msg.steps)
            else if (msg.kind === 'wanted') declarations?.wanted(msg.names)
            else if (msg.kind === 'tilesLost') askTiles(msg)
        }
    })
}

/**
 * A map's own Terrain.slk went, and its tiles forbade otherwise than the
 * table that counts now: asked whether that goes to the project's tiles.bni.
 * @param {{root: string, table: string, tiles: string[]}} lost
 */
async function askTiles({root, table, tiles}) {
    // A file saved by deleting it first is back in a moment.
    await new Promise(resolve => setTimeout(resolve, 500))
    if (fs.existsSync(table)) return
    const some = tiles.slice(0, 8).join('; ') + (tiles.length > 8 ? `; and ${tiles.length - 8} more` : '')
    const keep = 'Keep in tiles.bni'
    const chosen = await window.showInformationMessage(
        `${path.basename(root)}: the map's Terrain.slk is gone. Tiles whose pathing differed from the game's: ${tiles.length} ` +
        `(walking, flying, building; 1 forbids): ${some}. Keep it in tiles.bni?`,
        keep, 'Use the Game\'s')
    if (chosen !== keep) return
    if (!server) return void window.showErrorMessage('WC3: the server isn\'t running, tiles.bni isn\'t written.')
    const request = nextRequest = (nextRequest + 1) >>> 0
    pendingQueries.set(request, answer => {
        if (answer.error) window.showErrorMessage(`WC3: ${answer.error}`)
    })
    send(encode.keepTiles(request, root))
}

/**
 * SLK tables: the text with highlighting, or a table to edit, switchable
 * (`wc3.slk.openTable` / `wc3.slk.openText`, or Reopen Editor With).
 * The table is a custom text editor: the text stays the document, so undo,
 * save and dirty state are the text's. The server reads the sheet from the
 * text (`QUERY.SLK_TABLE`) and turns a written cell into text edits
 * (`QUERY.SLK_SET_CELL`), which are applied here as a workspace edit.
 *
 * @param {import('vscode').ExtensionContext} context
 */
function registerSlk(context) {
    const media = Uri.joinPath(context.extensionUri, 'webview')
    const html = webview => {
        const nonce = nonceOf()
        const asset = name => webview.asWebviewUri(Uri.joinPath(media, name))
        return `<!doctype html><html><head><meta charset="utf-8">
<meta http-equiv="Content-Security-Policy" content="default-src 'none'; style-src ${webview.cspSource}; font-src ${webview.cspSource}; script-src 'nonce-${nonce}'">
${kitHead(webview, context.extensionUri, nonce)}
<link rel="stylesheet" href="${asset('slk.css')}">
</head><body>
<div class="bar">
  <input id="search" type="search" placeholder="Find rows" title="Show only the rows with this text">
  <label class="check" title="Show row 1, the field names, as the header"><input id="header" type="checkbox">Row 1 as header</label>
  <label class="check" title="Keep column A in view"><input id="freeze" type="checkbox">Freeze column A</label>
  <div class="spacer"></div>
  <span id="problems" class="problems" hidden></span>
  <span id="info" class="info"></span>
  <button id="open-text" title="Open the text of this file">Open as Text</button>
</div>
<div id="area" class="area">
  <canvas id="canvas"></canvas>
  <div id="scroll" class="scroll" tabindex="0"><div id="sizer"></div></div>
  <input id="editor" hidden>
  <div id="tooltip" class="tooltip" hidden></div>
  <div id="loading" class="message">Reading the table…</div>
</div>
<script nonce="${nonce}" src="${asset('slk.js')}"></script>
</body></html>`
    }

    const editor = {
        resolveCustomTextEditor(document, panel) {
            const {webview} = panel
            webview.options = {enableScripts: true, localResourceRoots: [media]}
            webview.html = html(webview)
            const id = idOf(document)

            const post = async () => {
                const answer = await query(QUERY.SLK_TABLE, id, {line: 0, character: 0})
                if (answer && answer.text) webview.postMessage({type: 'table', table: JSON.parse(answer.text)})
            }
            let timer
            const refresh = () => {
                clearTimeout(timer)
                timer = setTimeout(post, 50)
            }
            const setCell = async (row, col, text) => {
                const answer = await query(QUERY.SLK_SET_CELL, id, {line: row, character: col}, text)
                if (!answer || !answer.text) {
                    window.showErrorMessage('WC3: the language server did not answer; the cell is unchanged.')
                    return refresh()
                }
                const changes = JSON.parse(answer.text)
                if (!changes.length) return refresh()
                const edit = new WorkspaceEdit()
                for (const [l, c, el, ec, t] of changes) edit.replace(document.uri, new Range(l, c, el, ec), t)
                if (!(await workspace.applyEdit(edit))) refresh()
            }
            const subscriptions = [
                workspace.onDidChangeTextDocument(e => {
                    if (e.document.uri.toString() === document.uri.toString()) refresh()
                }),
                takeDrops(webview, () => pathOf(document.uri)),
                webview.onDidReceiveMessage(msg => {
                    if (msg.type === 'ready') post()
                    else if (msg.type === 'set') setCell(msg.row, msg.col, msg.text).catch(e => window.showErrorMessage(`WC3: ${e.message}`))
                    else if (msg.type === 'openText') commands.executeCommand('vscode.openWith', document.uri, 'default', panel.viewColumn)
                }),
            ]
            panel.onDidDispose(() => {
                clearTimeout(timer)
                subscriptions.forEach(d => d.dispose())
            })
        },
    }

    /** The `.slk` a command is about: the one it was run on, or the active one. */
    const target = uri => {
        if (uri instanceof Uri) return uri
        const tab = window.tabGroups.activeTabGroup.activeTab
        const input = tab && tab.input
        return input && input.uri instanceof Uri ? input.uri : window.activeTextEditor?.document.uri
    }
    context.subscriptions.push(
        window.registerCustomEditorProvider('wc3.slkTable', editor, {
            supportsMultipleEditorsPerDocument: true,
            webviewOptions: {retainContextWhenHidden: true},
        }),
        commands.registerCommand('wc3.slk.openTable', uri => {
            const file = target(uri)
            if (file) commands.executeCommand('vscode.openWith', file, 'wc3.slkTable')
        }),
        commands.registerCommand('wc3.slk.openText', uri => {
            const file = target(uri)
            if (file) commands.executeCommand('vscode.openWith', file, 'default')
        }),
    )
}

/**
 * A trigger of its own (`.trg`): the text, or the trigger as World Editor
 * shows it (`wc3.trg.openVisual` / `wc3.trg.openText`, or Reopen Editor
 * With). The view is a custom text editor, as the SLK table: the text
 * stays the document, so undo, save and dirty state are the text's. The
 * server reads the view from the text (`QUERY.TRIGGER_VIEW`: phrases from
 * the project's `UI\TriggerData.txt` and `UI\TriggerStrings.txt`) and
 * turns what's done in it into text edits (`QUERY.TRIGGER_EDIT`), applied
 * here as a workspace edit. Copy and paste go through the clipboard as
 * lines of the text, so they paste into a text editor too.
 *
 * A map's triggers (`.wtg`) open the same way (`wc3.wtgTriggers`, over
 * their text under the `wc3obj:` scheme): a tree of the categories,
 * triggers and variables beside it (`webview/triggers.js` with `wtg`), and the trigger
 * picked there as a `.trg` shows. The server cuts that trigger out of the
 * text (`triggers::wtg_view`): the page speaks in the lines of its
 * section, which trigger it is (from 1, its place among them) goes before
 * the text of each query, and the edits come back as edits of the whole
 * text. The tree's operations (a new trigger or category, renaming or
 * deleting one, the variables) are queries of the same kind
 * (`triggers::map_op`); the answer's `pick` is the trigger to pick after
 * one. Only World Editor's own is offered there: the variables are
 * globals, and there's no Show JASS.
 *
 * @param {import('vscode').ExtensionContext} context
 */
/**
 * A map's triggers open: which trigger each picks (by the URI of its
 * text), for its Show JASS; and what tells that JASS it changed
 * (`registerTriggerJass` sets it).
 * @type {Map<string, number>}
 */
const wtgPicked = new Map()

/**
 * The trigger editors open, by their text's URI: what the tests in the
 * editor (`e2e/`) drive them with, as the page would.
 * @type {Map<string, {receive: (msg: any) => Promise<void>, state: () => any, wct: () => any, refresh: () => Promise<void>}>}
 */
const triggerEditors = new Map()

/**
 * The current color theme's colors of code's tokens, as CSS for a page's
 * `tok` classes (`theme-tokens.js`): the theme's file and the user's
 * customizations, its own (`"[Theme]": {...}`) over the general ones.
 */
function themeTokenCss() {
    const themeTokens = require('./theme-tokens')
    const name = workspace.getConfiguration('workbench').get('colorTheme') || ''
    const file = themeTokens.themeFile(name, extensions.all)
    const theme = file ? themeTokens.readTheme(file) : {tokenColors: [], semanticTokenColors: {}, semanticHighlighting: undefined}
    const editor = workspace.getConfiguration('editor')
    const of = (setting, key) => {
        const v = editor.get(setting) || {}
        const own = v[`[${name}]`] || {}
        const list = [...(v[key] ? (Array.isArray(v[key]) ? v[key] : [v[key]]) : []), ...(own[key] ? (Array.isArray(own[key]) ? own[key] : [own[key]]) : [])]
        return key === 'rules' ? {rules: Object.assign({}, ...list)} : {textMateRules: list.flat()}
    }
    // Semantic colors on or off: the setting, else the user's `enabled` (the theme's own over the general), else the theme.
    const custom = editor.get('semanticTokenColorCustomizations') || {}
    const customized = custom[`[${name}]`]?.enabled ?? custom.enabled
    const on = themeTokens.semanticEnabled(editor.get('semanticHighlighting.enabled'), customized, theme)
    return themeTokens.css(theme, of('semanticTokenColorCustomizations', 'rules'), of('tokenColorCustomizations', 'textMateRules'), 'jass', on)
}
let onWtgPicked = (/** @type {import('vscode').Uri} */ _uri) => {}

/** A map's triggers and its custom script, each the other's (by file name). */
const PAIRED = {'war3map.wtg': 'war3map.wct', 'war3map.wct': 'war3map.wtg'}

/** A view's spans as their words (`triggers.js`'s `Span`: text, or a part with its own spans). */
function spanText(spans) {
    return (spans ?? []).map(s => (typeof s === 'string' ? s : spanText(s.s))).join('')
}

/**
 * What in a map's triggers names `name` (`gg_rct_Spawn`, `gg_unit_hfoo_0012`
 * ...): each line of `war3map.wtg`'s text that has it (`$name`), its
 * trigger and the line as World Editor's phrase (the server's view of its
 * trigger, `QUERY.TRIGGER_VIEW`, its line found by `at`), and each line
 * of the custom script beside it (`war3map.wct`) that has it, by the
 * trigger whose code it's in (`wct.code`) or the map's header (`nth` 0).
 *
 * @param {import('vscode').TextDocument} document  the map's `war3map.wtg` as text
 * @param {string} name
 * @returns {Promise<{nth: number, trigger: string, line: number, text: string, custom: boolean}[]>}
 */
async function usesOf(document, name) {
    const escaped = name.replace(/[^A-Za-z0-9_]/g, c => `\\${c}`)
    const inWtg = new RegExp(`\\$${escaped}(?![A-Za-z0-9_])`)
    const inCode = new RegExp(`(?<![A-Za-z0-9_])${escaped}(?![A-Za-z0-9_])`)
    // The wtg's lines naming it, by trigger (its place, from 1).
    const found = []
    let nth = 0
    for (const [i, line] of linesOf(document).entries()) {
        if (/^\[trigger\]/.test(line)) nth++
        else if (nth && inWtg.test(line)) found.push({nth, line: i + 1, raw: line.slice(line.indexOf('=') + 1).trim()})
    }
    const id = idOf(document)
    const views = new Map()
    const viewOf = async n => {
        if (!views.has(n)) {
            const answer = await query(QUERY.TRIGGER_VIEW, id, {line: n, character: 0})
            views.set(n, answer?.text ? JSON.parse(answer.text) : null)
        }
        return views.get(n)
    }
    const uses = []
    for (const f of found) {
        const map = await viewOf(f.nth)
        // Its line in the trigger's view, and the node on it.
        const v = (map?.at ?? []).indexOf(f.line) + 1
        let phrase = ''
        const walk = nodes => {
            for (const n of nodes ?? []) {
                if (n.line === v) phrase = spanText(n.text)
                for (const b of n.blocks ?? []) walk(b.nodes)
            }
        }
        for (const list of [map?.view?.events, map?.view?.conditions, map?.view?.actions]) walk(list)
        uses.push({nth: f.nth, trigger: map?.triggers[f.nth - 1]?.name ?? '', line: f.line, text: phrase || f.raw, custom: false})
    }
    // The custom script's lines naming it.
    const wct = await workspace.openTextDocument(sibling(document.uri, 'war3map.wct')).then(d => d, () => null)
    if (wct) {
        const map = await viewOf(1)
        const code = map?.wct?.code ?? []
        const header = map?.wct?.header
        for (const [j, line] of linesOf(wct).entries()) {
            if (!inCode.test(line)) continue
            const k = code.findIndex(c => c && c[0] < j && j < c[1])
            if (k >= 0) uses.push({nth: k + 1, trigger: map.triggers[k]?.name ?? '', line: j + 1, text: line.trim(), custom: true})
            else if (header && header[0] < j && j < header[1]) uses.push({nth: 0, trigger: '', line: j + 1, text: line.trim(), custom: true})
        }
    }
    return uses
}

function registerTrigger(context) {
    // A map's triggers and its custom script are saved together: the code
    // of its triggers of custom text is in the one by their places in the
    // other, so one without the other would put code to the wrong trigger.
    context.subscriptions.push(workspace.onDidSaveTextDocument(doc => {
        // A terrain kept as its text: its points beside it written with the
        // texture lists it has now (what they don't allow is an error
        // shown in the text).
        if (doc.uri.scheme === 'file' && /\.w3e\.bni$/i.test(doc.uri.path)) {
            objectsRequest(OBJECTS_OP.SETTLE, pathOf(doc.uri), new Uint8Array()).catch(() => {})
            return
        }
        const other = PAIRED[path.posix.basename(doc.uri.path).toLowerCase()]
        if (!other || doc.uri.scheme !== OBJECTS_SCHEME) return
        const twin = sibling(doc.uri, other).toString().toLowerCase()
        const open = workspace.textDocuments.find(d => d.isDirty && d.uri.toString().toLowerCase() === twin)
        if (open) open.save()
        // Of triggers begun with no file: the other made with the first.
        else noTriggers.make(pathOf(sibling(doc.uri, other))).catch(e => window.showErrorMessage(`WC3: can't make ${other}: ${e.message ?? e}`))
    }))
    const media = Uri.joinPath(context.extensionUri, 'webview')
    /** The page; `wtg`: a map's triggers, with their tree beside it. */
    const html = (webview, wtg) => {
        const nonce = nonceOf()
        const asset = name => webview.asWebviewUri(Uri.joinPath(media, name))
        return `<!doctype html><html><head><meta charset="utf-8">
<meta http-equiv="Content-Security-Policy" content="default-src 'none'; style-src ${webview.cspSource} 'unsafe-inline'; font-src ${webview.cspSource}; img-src data:; script-src 'nonce-${nonce}'">
${kitHead(webview, context.extensionUri, nonce)}
${triggerHead(name => String(asset(name)))}
</head><body>
<div id="trg-root" class="trg-root${wtg ? ' wtg' : ''}">
${triggerMarkup(wtg, triggerLangs())}
</div>
<script nonce="${nonce}" src="${asset('triggers.js')}"></script>
<script nonce="${nonce}">
// This tab's: the editor on its root, the page's API its host.
const page = TriggerEditor.mount(document.getElementById('trg-root'), acquireVsCodeApi())
window.addEventListener('message', e => page.receive(e.data))
</script>
</body></html>`
    }

    const editor = {
        async resolveCustomTextEditor(document, panel) {
            const {webview} = panel
            const wtg = /\.wtg$/i.test(document.uri.path)
            if (wtg && document.uri.scheme !== OBJECTS_SCHEME) {
                // The file itself: its text is what opens.
                await commands.executeCommand('vscode.openWith', textUri(pathOf(document.uri)), 'wc3.wtgTriggers', panel.viewColumn)
                return panel.dispose()
            }
            webview.options = {enableScripts: true, localResourceRoots: [media]}
            webview.html = html(webview, wtg)
            if (!wtg) return serve(document, panel)
            // Not waited for: VS Code shows the page once this returns.
            void begin(document, panel).catch(e => window.showErrorMessage(`WC3: ${e.message ?? e}`))
        },
    }

    /**
     * What's said in place of the triggers, and which of its actions was
     * clicked; null: the panel closed, or (`file`) the file is there.
     */
    const answered = (panel, page, file) => new Promise(resolve => {
        const ends = []
        const end = action => {
            ends.forEach(d => d.dispose())
            resolve(action)
        }
        ends.push(
            panel.webview.onDidReceiveMessage(m => {
                // (Its page is new: it asks.)
                if (m.type === 'ready') panel.webview.postMessage({type: 'missing', page})
                else if (m.type === 'missing') end(m.action)
            }),
            panel.onDidDispose(() => end(null)),
        )
        if (file && !mapOf(file)) {
            const watcher = workspace.createFileSystemWatcher(new RelativePattern(Uri.file(path.dirname(file)), path.basename(file)))
            ends.push(watcher, watcher.onDidCreate(() => end(null)))
        }
        panel.webview.postMessage({type: 'missing', page})
    })

    /**
     * A map's triggers opened: the editor; with none and no project to
     * make them in (`no-triggers.js`), asked first what to do, till there
     * is one to open.
     */
    const begin = async (document, panel) => {
        let gone = false
        panel.onDidDispose(() => (gone = true))
        let ready = false
        const heard = panel.webview.onDidReceiveMessage(m => m.type === 'ready' && (ready = true))
        const file = pathOf(document.uri)
        let none = await noTriggers.plan(file)
        while (!gone && none && !none.empty) {
            const action = await answered(panel, none.page, file)
            if (gone) return
            const at = action && await none.run(action).catch(e => void window.showErrorMessage(`WC3: ${e.message ?? e}`))
            if (gone) return
            if (at && at !== file) {
                // The map is a project's now, at a path of its own.
                await beginTriggers(at)
                await commands.executeCommand('vscode.openWith', textUri(at), 'wc3.wtgTriggers', {viewColumn: panel.viewColumn, preview: false})
                return panel.dispose()
            }
            none = await noTriggers.plan(file)
        }
        heard.dispose()
        if (gone) return
        serve(document, panel, none?.page)
        // Its `ready` came before this: asked to say it again.
        if (ready) panel.webview.postMessage({type: 'again'})
    }

    /** The editor of `document` in `panel`; `none`: what it says while there are no triggers (`no-triggers.js`). */
    const serve = (document, panel, none) => {
        const {webview} = panel
        const wtg = /\.wtg$/i.test(document.uri.path)
        const id = idOf(document)
        const busy = saidWhileBusy(m => webview.postMessage(m), () => serverStatus?.steps() ?? [])
        /** A query, the page told while it's answered (the server may be reading a project: waited for). */
        const ask = (...args) => busy(query(...args.concat(args.length < 4 ? [''] : []), TRIGGER_TIMEOUT_MS), 'Waiting for the language server')
        // A map's custom script beside its triggers (`war3map.wct`): the
        // code of its triggers of custom text, by their places. Open as
        // a text document, so what's edited and not saved counts. Opened
        // once the tree is shown: a big one (megabytes) keeps the server
        // busy for seconds, and the tree doesn't need it.
        /** @type {import('vscode').TextDocument | null} */
        let wct = null
        let opening = null
        const openWct = () => opening ??= !wtg ? Promise.resolve() : busy(workspace.openTextDocument(sibling(document.uri, 'war3map.wct')).then(d => void (wct = d), () => undefined), 'Reading the map\'s custom script (war3map.wct)')
        /** The last tree, for the code of its triggers. */
        let last = null
        /** The last view of a trigger (for the tests in the editor). */
        let lastView = null
        let warned = false
        /** A map's triggers: which is picked (from 1; 0: the first), and the text's line of each of its lines. */
        let picked = 0
        /** The last parameter's dialog's choices (for the tests in the editor). */
        let lastChoices = null
        /** What the page said of the line beside the tree it was asked to drag (the tests). */
        let lastSplitter = null
        /** @type {number[]} */
        let at = []
        /** A query's text: in a map's triggers, after which is picked. */
        const of = text => wtg ? `${picked}\n${text}` : text

        const post = async (select, tries = 0) => {
            const answer = await ask(QUERY.TRIGGER_VIEW, id, {line: picked, character: 0})
            // A file just made (Extract, a new trigger) the server doesn't
            // have yet: asked again till it has, for a minute.
            if (!answer || !answer.text) {
                if (tries < 120) await new Promise(r => setTimeout(r, 500)).then(() => gone || post(select, tries + 1))
                else window.showErrorMessage('WC3: the language server doesn\'t answer: WC3: Show Server Log says what it\'s on.')
                return
            }
            if (!wtg) {
                lastView = JSON.parse(answer.text)
                return webview.postMessage({type: 'view', view: lastView, select, file: path.basename(document.uri.path).replace(/\.trg$/i, '')})
            }
            const map = JSON.parse(answer.text)
            lastView = map.view
            last = map
            picked = map.picked
            at = map.at
            if (map.wct?.problem && !warned) {
                warned = true
                window.showWarningMessage(`WC3: ${map.wct.problem}.`)
            }
            if (wtgPicked.get(document.uri.toString()) !== picked) {
                wtgPicked.set(document.uri.toString(), picked)
                onWtgPicked(document.uri)
            }
            webview.postMessage({type: 'tree', tree: map, none: noTriggers.textOf(pathOf(document.uri)) === undefined ? undefined : none})
            if (map.view) webview.postMessage({type: 'view', view: map.view, select, file: ''})
            openWct()
        }
        let timer
        let gone = false
        let select = 0
        const refresh = () => {
            clearTimeout(timer)
            timer = setTimeout(() => {
                post(select)
                select = 0
            }, 50)
        }
        /** One operation of `triggers::op` on the ECA at `line`. */
        const run = async (op, line, arg = '') => {
            await openWct()
            const answer = await ask(QUERY.TRIGGER_EDIT, id, {line, character: op}, of(arg))
            if (!answer || !answer.text) {
                window.showErrorMessage('WC3: the language server did not answer; the trigger is unchanged.')
                return null
            }
            const result = JSON.parse(answer.text)
            if (result.error) {
                window.showWarningMessage(`WC3: ${result.error}`)
                return null
            }
            if (result.edits) {
                // A map's: the trigger to pick after it.
                if (wtg && result.pick !== undefined) picked = result.pick
                if (!result.edits.length && !result.files?.length && !result.wct?.length) {
                    if (result.line) webview.postMessage({type: 'select', line: result.line})
                    return result
                }
                const edit = new WorkspaceEdit()
                for (const [l, c, el, ec, t] of result.edits) edit.replace(document.uri, new Range(l, c, el, ec), t)
                // The custom script's pieces, moved with the triggers: one edit of both.
                if (wct) for (const [l, c, el, ec, t] of result.wct ?? []) edit.replace(wct.uri, new Range(l, c, el, ec), t)
                if (result.warning) window.showWarningMessage(`WC3: ${result.warning}`)
                // A variable renamed: its uses in other files too.
                for (const [file, l, c, el, ec, t] of result.files ?? []) edit.replace(uriOf(file), new Range(l, c, el, ec), t)
                // A file made with it (a trigger's code beside it): one edit, one undo.
                if (result.create) edit.createFile(Uri.file(result.create[0]), {contents: Buffer.from(result.create[1], 'utf8'), overwrite: false})
                select = result.line || 0
                if (!(await (result.wct ? applyPaired(edit) : workspace.applyEdit(edit)))) refresh()
            }
            return result
        }
        const OP = {TOGGLE: 0, DELETE: 1, MOVE: 2, PASTE: 3, COPY: 4, FIELD: 5, SET_PARAM: 6, NEW: 7, NEW_VARIABLE: 8, REPLACE: 9, SET_VARIABLE: 10, CHECK_VARIABLE: 11, RENAMED: 12,
            // A map's tree (`triggers::map_op`).
            NEW_TRIGGER: 20, NEW_CATEGORY: 21, DELETE_TRIGGER: 22, DELETE_CATEGORY: 23, RENAME_CATEGORY: 24, DELETE_VARIABLE: 25, MOVE_TRIGGER: 26,
            // Convert to Custom Text (`triggers::convert_trg`, `convert_wtg`).
            CONVERT: 27}
        /**
         * Shows the code of the `nth` trigger (from 1; 0: the map's
         * custom script) in `war3map.wct`, beside: its text editor, so
         * the code is edited as the JASS it is.
         */
        const openCode = async (nth, preserveFocus = false) => {
            await openWct()
            // A trigger file's: the `.j` of its name beside it.
            if (!wtg) {
                const code = withExtension(document.uri, '.j')
                const there = await workspace.fs.stat(code).then(() => true, () => false)
                if (!there) return window.showWarningMessage(`WC3: no ${path.basename(code.path)} beside the trigger: its code is still the map's (war3map.wct); Extract Triggers again to have it beside.`)
                return window.showTextDocument(code, {viewColumn: ViewColumn.Beside, preserveFocus, preview: true})
            }
            if (!wct) return window.showWarningMessage('WC3: the map has no custom script (war3map.wct) beside its triggers.')
            const piece = nth === 0 ? last?.wct?.header : last?.wct?.code[nth - 1]
            if (!piece) return window.showWarningMessage(`WC3: war3map.wct has no code of ${nth === 0 ? 'the map' : 'this trigger'}.`)
            // Its code alone, as a document of its own: the others' out of reach.
            const name = nth === 0 ? null : last.triggers[nth - 1].name
            const doc = await workspace.openTextDocument(pieceUri(wct.uri, name))
            const shown = window.visibleTextEditors.find(e => e.document.uri.scheme === PIECE_SCHEME && pieceScript(e.document.uri).toString() === wct.uri.toString())
            await window.showTextDocument(doc, {viewColumn: shown?.viewColumn ?? ViewColumn.Beside, preserveFocus, preview: true})
        }
        /** A piece of the trigger named `old` open: reopened as its new name's. */
        const followRename = async old => {
            const was = pieceUri(wct.uri, old).toString()
            const tab = window.tabGroups.all.flatMap(g => g.tabs).find(t => t.input?.uri?.toString() === was)
            if (!tab) return
            await post(0)
            const name = last?.triggers[picked - 1]?.name
            if (name === undefined || name === old) return
            const doc = await workspace.openTextDocument(pieceUri(wct.uri, name))
            await window.showTextDocument(doc, {viewColumn: tab.group.viewColumn, preserveFocus: true, preview: false})
            const open = workspace.textDocuments.find(d => d.uri.toString() === was)
            if (open?.isDirty) await open.save()
            await window.tabGroups.close(tab, true)
        }
        /** Shows the text at `line`: of the picked trigger's section, or (`own`) the text's. */
        const reveal = async (line, own = false) => {
            if (wtg && !own) line = at[line - 1] ?? at[0] ?? 1
            const where = new Position(Math.max(0, line - 1), 0)
            const shown = window.visibleTextEditors.find(e => e.document === document)
            const ed = shown ?? await window.showTextDocument(document, {viewColumn: ViewColumn.Beside, preserveFocus: false})
            ed.selection = new Selection(where, where)
            ed.revealRange(new Range(where, where), TextEditorRevealType.InCenterIfOutsideViewport)
            if (shown) window.showTextDocument(document, shown.viewColumn)
        }
        /**
         * Changes or deletes (`arg` empty) the variable at `line`: what's
         * safe (its uses renamed with it) at once; what breaks uses
         * (deleting a used one, a narrower scope, another type, array or
         * not, its name in custom script) only once the places are shown
         * and it's confirmed, and they're offered to go to after.
         */
        const changeVariable = async (line, arg) => {
            const answer = await ask(QUERY.TRIGGER_EDIT, id, {line, character: OP.CHECK_VARIABLE}, arg)
            if (!answer || !answer.text) return window.showErrorMessage('WC3: the language server did not answer; the trigger is unchanged.')
            const check = JSON.parse(answer.text)
            if (check.error) return window.showWarningMessage(`WC3: ${check.error}`)
            const places = check.places ?? []
            const deleting = !arg
            if (places.length) {
                const what = deleting ? 'Deleting the variable' : 'This change'
                const shown = places.slice(0, 12).map(([file, l, why]) => `${path.basename(file || document.uri.path)}:${l}: ${why}`)
                if (places.length > shown.length) shown.push(`… and ${places.length - shown.length} more`)
                const go = deleting ? 'Delete Anyway' : 'Change Anyway'
                const picked = await window.showWarningMessage(
                    `${what} breaks ${places.length} place${places.length === 1 ? '' : 's'} that will need fixing by hand.`,
                    {modal: true, detail: shown.join('\n')}, go)
                if (picked !== go) return
            }
            const done = deleting ? await run(wtg ? OP.DELETE_VARIABLE : OP.DELETE, line) : await run(OP.SET_VARIABLE, line, arg)
            if (!done) return
            if (check.renamed) window.setStatusBarMessage(`WC3: ${check.renamed} use${check.renamed === 1 ? '' : 's'} of the variable renamed`, 5000)
            if (places.length) showPlaces(places)
        }
        /** The places a change broke, to go to one by one. */
        const showPlaces = async places => {
            const show = 'Show Places'
            if (await window.showWarningMessage(`WC3: ${places.length} place${places.length === 1 ? '' : 's'} to fix.`, show) !== show) return
            // A file of `''`: this text's line (a map's triggers).
            const name = file => path.basename(file || document.uri.path)
            const items = places.map(([file, l, why]) => ({label: `${name(file)}:${l}`, description: why, detail: file || pathOf(document.uri), file, line: l}))
            for (;;) {
                const item = await window.showQuickPick(items, {title: 'Places to fix', matchOnDescription: true, ignoreFocusOut: true})
                if (!item) return
                const where = new Position(Math.max(0, item.line - 1), 0)
                if (item.file) await window.showTextDocument(uriOf(item.file), {selection: new Range(where, where), preview: false})
                else await reveal(item.line, true)
                item.label = `$(check) ${name(item.file)}:${item.line}`
            }
        }
        const handle = async msg => {
            switch (msg.type) {
            // What the page answered the tests in the editor.
            case 'e2eSplitter': lastSplitter = msg; return
            case 'ready': {
                // The theme's colors of tokens, the editor's icons once (the project's), then the view.
                webview.postMessage({type: 'tokenColors', css: themeTokenCss()})
                const icons = await ask(QUERY.TRIGGER_ICONS, id, {line: 0, character: 0}, '')
                if (icons && icons.text) webview.postMessage({type: 'icons', icons: JSON.parse(icons.text)})
                return post(0)
            }
            case 'toggle': return run(OP.TOGGLE, msg.line, msg.lines || '')
            case 'delete': return run(OP.DELETE, msg.line, msg.lines || '')
            case 'move': return run(OP.MOVE, msg.line, msg.lines ? `${msg.place}\n${msg.lines}` : msg.place)
            case 'field': return run(OP.FIELD, 0, `${msg.key}\n${msg.value}`)
            case 'renamed': {
                const done = await run(OP.RENAMED, 0, msg.from)
                // Its code open: under its new name, where it was.
                if (done && wct) await followRename(msg.from)
                return done
            }
            case 'copy':
            case 'cut': {
                const copied = await run(OP.COPY, msg.line, msg.lines || '')
                if (!copied || copied.text === undefined) return
                await env.clipboard.writeText(copied.text)
                if (msg.type === 'cut') await run(OP.DELETE, msg.line, msg.lines || '')
                return
            }
            case 'paste': {
                const text = await env.clipboard.readText()
                if (!text.trim()) return window.showWarningMessage('WC3: the clipboard is empty.')
                return run(OP.PASTE, 0, `${msg.place}\n${text}`)
            }
            case 'choices': {
                const answer = await ask(QUERY.TRIGGER_CHOICES, id, {line: msg.line, character: 0}, of(msg.path))
                if (!answer || !answer.text) return
                const choices = JSON.parse(answer.text)
                if (choices.error) return window.showWarningMessage(`WC3: ${choices.error}`)
                lastChoices = choices
                return webview.postMessage({type: 'choices', line: msg.line, path: msg.path, choices})
            }
            case 'set': return run(OP.SET_PARAM, msg.line, `${msg.path}\n${msg.kind}\n${msg.value}`)
            case 'catalog': {
                const answer = await ask(QUERY.TRIGGER_CATALOG, id, {line: 0, character: msg.kind}, '')
                if (answer && answer.text) webview.postMessage({type: 'catalog', kind: msg.kind, place: msg.place, line: msg.line || 0, items: JSON.parse(answer.text)})
                return
            }
            case 'new': return run(OP.NEW, 0, `${msg.place}\n${msg.kind} ${msg.name}`)
            case 'types': {
                const answer = await ask(QUERY.TRIGGER_CATALOG, id, {line: 0, character: 3}, '')
                if (answer && answer.text) webview.postMessage({type: 'types', line: msg.line || 0, items: JSON.parse(answer.text)})
                return
            }
            case 'newVariable':
            case 'setVariable': {
                const arg = [msg.name, msg.vtype, msg.array ? '1' : '0', msg.size, msg.scope, msg.initial].join('\n')
                return msg.type === 'setVariable' ? changeVariable(msg.line, arg) : run(OP.NEW_VARIABLE, 0, arg)
            }
            case 'deleteVariable': return changeVariable(msg.line, '')
            case 'replace': return run(OP.REPLACE, msg.line, msg.name)
            case 'reveal': return reveal(msg.line)
            case 'revealText': return reveal(msg.line, true)
            case 'pick':
                picked = msg.nth
                await post(0)
                // Custom text: its code, beside.
                if (last?.triggers[picked - 1]?.custom) await openCode(picked, true)
                return
            case 'openCode': return openCode(msg.picked ? picked : msg.nth)
            case 'convert': {
                const name = wtg ? last?.triggers[picked - 1]?.name : path.basename(document.uri.path, '.trg')
                const go = msg.confirmed ? 'Convert' : await window.showWarningMessage(
                    `Convert ${name ?? 'the trigger'} to custom text? Its events, conditions and actions become its JASS, ${wtg ? "in the map's custom script (war3map.wct)" : 'in the .j file beside it'}.`, {modal: true}, 'Convert')
                if (go !== 'Convert') return
                const result = await run(OP.CONVERT, 0)
                // Its code shown, as World Editor shows it after converting.
                if (result && !result.error) {
                    await post(0)
                    return openCode(wtg ? picked : 0, true)
                }
                return
            }
            case 'extract': return commands.executeCommand('wc3.wtg.extract', document.uri)
            case 'newCategory': return run(OP.NEW_CATEGORY, 0, msg.name)
            case 'newTrigger': return run(OP.NEW_TRIGGER, 0, `${msg.category}\n${msg.name}`)
            case 'renameCategory': return run(OP.RENAME_CATEGORY, 0, `${msg.index}\n${msg.name}`)
            case 'moveTrigger': return run(OP.MOVE_TRIGGER, 0, `${msg.moved}\n${msg.category}\n${msg.before}`)
            case 'deleteTrigger': {
                const go = await window.showWarningMessage(`Delete the trigger ${msg.name}?`, {modal: true}, 'Delete')
                return go === 'Delete' ? run(OP.DELETE_TRIGGER, 0) : undefined
            }
            case 'deleteCategory': {
                const what = msg.count ? ` and its ${msg.count} trigger${msg.count === 1 ? '' : 's'}` : ''
                const go = await window.showWarningMessage(`Delete the category ${msg.name}${what}?`, {modal: true}, 'Delete')
                return go === 'Delete' ? run(OP.DELETE_CATEGORY, 0, String(msg.index)) : undefined
            }
            case 'openText':
                // A map's: its text, which `default` would open here again.
                if (wtg) return window.showTextDocument(document, {viewColumn: panel.viewColumn, preview: false})
                return commands.executeCommand('vscode.openWith', document.uri, 'default', panel.viewColumn)
            case 'show': {
                const shown = SHOWN.find(s => s.id === msg.language)
                return shown && commands.executeCommand(shown.command, document.uri)
            }
            }
        }
        let queue = Promise.resolve()
        /** A message as the page sends it, in its turn. */
        const receive = msg => (queue = queue.then(() => handle(msg)).catch(e => window.showErrorMessage(`WC3: ${e.message}`)))
        const subscriptions = [
            workspace.onDidChangeTextDocument(e => {
                if (e.document.uri.toString() === document.uri.toString() || (wct && e.document === wct)) refresh()
            }),
            // One at a time: each edit is worked out on the text the one
            // before left (typing a name sends one after another).
            webview.onDidReceiveMessage(receive),
            takeDrops(webview, () => pathOf(document.uri)),
            // Another theme, or the user's colors changed: the page's tokens too.
            window.onDidChangeActiveColorTheme(() => webview.postMessage({type: 'tokenColors', css: themeTokenCss()})),
            workspace.onDidChangeConfiguration(e => {
                if (['workbench.colorTheme', 'editor.semanticTokenColorCustomizations', 'editor.tokenColorCustomizations', 'editor.semanticHighlighting.enabled'].some(k => e.affectsConfiguration(k))) {
                    webview.postMessage({type: 'tokenColors', css: themeTokenCss()})
                }
            }),
        ]
        // For the tests in the editor (`e2e/`): what the page would send, and what it was last sent.
        const key = document.uri.toString()
        triggerEditors.set(key, {receive, state: () => ({picked, tree: last, view: lastView, choices: lastChoices, splitter: lastSplitter}), wct: () => wct, refresh: () => post(0), page: m => webview.postMessage(m)})
        panel.onDidDispose(() => {
            gone = true
            clearTimeout(timer)
            subscriptions.forEach(d => d.dispose())
            triggerEditors.delete(key)
        })
    }

    /** The `.trg` a command is about: the one it was run on, or the active one. */
    const target = uri => {
        if (uri instanceof Uri) return uri
        const tab = window.tabGroups.activeTabGroup.activeTab
        const input = tab && tab.input
        return input && input.uri instanceof Uri ? input.uri : window.activeTextEditor?.document.uri
    }
    context.subscriptions.push(
        window.registerCustomEditorProvider('wc3.trigger', editor, {
            supportsMultipleEditorsPerDocument: true,
            webviewOptions: {retainContextWhenHidden: true},
        }),
        window.registerCustomEditorProvider('wc3.wtgTriggers', editor, {
            supportsMultipleEditorsPerDocument: true,
            webviewOptions: {retainContextWhenHidden: true},
        }),
        commands.registerCommand('wc3.wtg.openVisual', async uri => {
            let file = target(uri)
            if (!file) return
            // From the custom script: the triggers beside it.
            if (/\.wct$/i.test(file.path)) file = sibling(file, 'war3map.wtg')
            // None there: the editor says what can be done (`no-triggers.js`).
            await beginTriggers(pathOf(file))
            await commands.executeCommand('vscode.openWith', textUri(pathOf(file)), 'wc3.wtgTriggers')
        }),
        commands.registerCommand('wc3.trg.openVisual', uri => {
            const file = target(uri)
            if (file) commands.executeCommand('vscode.openWith', file, 'wc3.trigger')
        }),
        commands.registerCommand('wc3.trg.openText', async uri => {
            const file = target(uri)
            if (!file) return
            // A map's triggers: their text, which `default` would open as triggers again.
            if (/\.wtg$/i.test(file.path)) return window.showTextDocument(await workspace.openTextDocument(textUri(pathOf(file))), {preview: false})
            commands.executeCommand('vscode.openWith', file, 'default')
        }),
    )
    // Another page's place for the same trigger editor (the World
    // Editor's Triggers panel), of the triggers whose text is `uri`: `panel` its webview's stand-in
    // (`postMessage`, `onDidReceiveMessage` ...), the page has the markup.
    const host = async (uri, panel) => {
        for (;;) {
            try {
                await beginTriggers(pathOf(uri))
                return await editor.resolveCustomTextEditor(await workspace.openTextDocument(uri), panel)
            } catch (e) {
                // Not read: said in the page, not left waiting.
                const again = await answered(panel, {
                    title: 'The triggers can\'t be read',
                    text: [`${pathOf(uri)}: ${(e.message ?? String(e)).replace(/^cannot open \S+\. Detail: /, '')}`], files: [], actions: [{id: 'again', label: 'Try Again'}],
                })
                if (!again) return
                panel.webview.postMessage({type: 'again'})
            }
        }
    }
    return {host, langs: triggerLangs, usesOf}
}

/**
 * Extract Triggers (`wc3.wtg.extract`, the trigger editor's button and the
 * `.wtg` editor's title): a map's triggers taken out of it into the
 * project's code: `triggers` beside wc3.bni, a `[code] sources=` of its
 * own (added, the window says so, when no mask covers it). A window says where they go and what goes away:
 * the map's `war3map.wtg` and `war3map.wct` (to the trash), the project's
 * files standing for them; only into an empty folder (or one not there).
 * "Convert to JASS" (on at first): each trigger a `.j` as a build makes
 * it and `_triggers.j` World Editor's part (`QUERY.TRIGGER_EXTRACT`
 * `jass`), else each a `.trg`; the map's custom script `_custom.j`. The
 * server splits the text (what's edited and not saved counts). The tests
 * pass `{yes: true, jass}` for the window; the command gives back the
 * folder and its files.
 *
 * @param {import('vscode').ExtensionContext} context
 */
function registerTriggerExtract(context) {
    const plan = doc => {
        const wtg = pathOf(doc.uri)
        const onDisk = !!wtg && fs.existsSync(wtg) && fs.statSync(wtg).isFile()
        const manifest = onDisk ? manifestOf(wtg) : null
        const plan = {wtg, wct: path.join(path.dirname(wtg), 'war3map.wct'), manifest, to: null, why: null}
        plan.wctThere = onDisk && fs.existsSync(plan.wct)
        if (!onDisk) return {...plan, why: `${path.basename(wtg)} is inside a map archive: triggers are taken out of a map's folder (a root of files).`}
        if (!manifest) return {...plan, why: 'No wc3.bni above the map: the triggers go into a project\'s code.'}
        const root = path.dirname(manifest)
        // Their own folder, `triggers`, a `sources=` of its own (added
        // when no mask covers it yet).
        plan.to = path.join(root, 'triggers')
        plan.raws = bniEdit.get(settingsText(manifest), 'code', 'sources')
        plan.add = !plan.raws.map(bniEdit.unvalue).some(f => {
            const base = path.resolve(root, f.replace(/[\\/]?[^\\/]*[*?[].*$/, ''))
            return plan.to === base || plan.to.startsWith(base + path.sep)
        })
        const st = fs.statSync(plan.to, {throwIfNoEntry: false})
        if (st && (!st.isDirectory() || fs.readdirSync(plan.to).some(n => n !== '.DS_Store'))) plan.why = `${path.relative(root, plan.to)} is not empty: triggers are extracted only into an empty folder.`
        return plan
    }
    const page = (webview, p, nonce) => {
        const rel = f => p.manifest ? path.relative(path.dirname(p.manifest), f) : f
        const gone = [p.wtg, ...(p.wctThere ? [p.wct] : [])].map(f => `<li><code>${esc(rel(f))}</code></li>`).join('')
        return `<!DOCTYPE html><html><head><meta charset="utf-8">
<meta http-equiv="Content-Security-Policy" content="default-src 'none'; style-src ${webview.cspSource} 'unsafe-inline'; font-src ${webview.cspSource}; script-src 'nonce-${nonce}'">
${kitHead(webview, context.extensionUri, nonce)}
<style>
body { font: var(--vscode-font-size) var(--vscode-font-family); color: var(--vscode-foreground); padding: 16px 24px; max-width: 640px; }
h2 { font-weight: 600; margin: 0 0 16px; }
code { font-family: var(--vscode-editor-font-family); }
.to { padding: 8px 10px; background: var(--vscode-textBlockQuote-background); border-left: 3px solid var(--vscode-textLink-foreground); margin: 4px 0 16px; word-break: break-all; }
.warn { border-left: 3px solid var(--vscode-editorWarning-foreground); padding: 4px 10px; margin: 0 0 16px; }
.warn ul { margin: 6px 0; padding-left: 20px; }
.why { color: var(--vscode-errorForeground); margin: 0 0 16px; }
label { display: block; margin: 0 0 4px; }
.hint { color: var(--vscode-descriptionForeground); margin: 0 0 16px 24px; }
button { font: inherit; padding: 5px 14px; border: none; border-radius: 2px; cursor: pointer; margin-right: 8px; color: var(--vscode-button-foreground); background: var(--vscode-button-background); }
button.secondary { color: var(--vscode-button-secondaryForeground); background: var(--vscode-button-secondaryBackground); }
button:disabled { opacity: .5; cursor: default; }
</style></head><body>
<h2>Extract Triggers</h2>
<div>The triggers go into the project's code, a folder of its own:</div>
<div class="to">${p.to ? `<code>${esc(rel(p.to))}</code>` : '—'}</div>
${p.add ? `<div class="warn"><code>sources=triggers</code> is added under <code>[code]</code> in wc3.bni: the folder is the project's code.</div>` : ''}
<div class="warn">These map files are moved to the trash: the project's files stand for them, and a build makes the map of those.<ul>${gone}</ul></div>
${p.why ? `<div class="why">${esc(p.why)}</div>` : ''}
<label><input type="checkbox" id="jass" checked> Convert to JASS</label>
<div class="hint">Each trigger a .j as a build makes it (its InitTrig_), World Editor's part (variables, InitGlobals, the map's initialization) in _triggers.j. Off: each a .trg, edited as the trigger editor's.</div>
<button id="go"${p.why ? ' disabled' : ''}>Extract</button><button id="cancel" class="secondary">Cancel</button>
<script nonce="${nonce}">
const vscode = acquireVsCodeApi()
document.getElementById('go').onclick = () => vscode.postMessage({type: 'extract', jass: document.getElementById('jass').checked})
document.getElementById('cancel').onclick = () => vscode.postMessage({type: 'cancel'})
</script></body></html>`
    }
    // The window's answer: `{jass}`, or nothing (closed, cancelled).
    const ask = p => new Promise(resolve => {
        const panel = window.createWebviewPanel('wc3.extractTriggers', 'Extract Triggers', ViewColumn.Active, {enableScripts: true})
        panel.iconPath = Uri.joinPath(context.extensionUri, 'icons', 'wtg.svg')
        const nonce = nonceOf()
        panel.webview.html = page(panel.webview, p, nonce)
        let answer
        panel.webview.onDidReceiveMessage(m => {
            if (m.type === 'extract') answer = {jass: !!m.jass}
            panel.dispose()
        })
        panel.onDidDispose(() => resolve(answer))
    })
    const run = async (uri, opts) => {
        // The .wtg by its path: the one given, the text's, the tab's (the
        // trigger editor's too), as text of the map's (its edits counted).
        const target = [uri instanceof Uri ? uri : undefined, window.activeTextEditor?.document.uri, window.tabGroups.activeTabGroup.activeTab?.input?.uri]
            .find(u => u && /\.wtg$/i.test(u.path))
        if (!target) return window.showWarningMessage('WC3: open the triggers (war3map.wtg) first.')
        const doc = workspace.textDocuments.find(d => d.uri.scheme === OBJECTS_SCHEME && pathOf(d.uri) === pathOf(target))
            ?? await workspace.openTextDocument(textUri(pathOf(target)))
        const p = plan(doc)
        const answer = opts?.yes ? {jass: opts.jass ?? true} : await ask(p)
        if (!answer) return
        if (p.why) return window.showWarningMessage(`WC3: ${p.why}`)
        const reply = await query(QUERY.TRIGGER_EXTRACT, idOf(doc), {line: 0, character: 0}, answer.jass ? 'jass' : '')
        if (!reply || !reply.text) return window.showErrorMessage('WC3: the language server did not answer.')
        const result = JSON.parse(reply.text)
        if (result.error) return window.showErrorMessage(`WC3: ${result.error}`)
        if (p.add) {
            const bni = await workspace.openTextDocument(Uri.file(fileFor(p.manifest, 'code')))
            const change = new WorkspaceEdit()
            change.replace(bni.uri, new Range(bni.positionAt(0), bni.positionAt(bni.getText().length)), bniEdit.set(bni.getText(), 'code', 'sources', [...p.raws, bniEdit.value('triggers')]))
            if (!await workspace.applyEdit(change)) return window.showWarningMessage('WC3: wc3.bni was not changed: nothing extracted')
            await bni.save()
        }
        const root = Uri.file(p.to)
        const at = rel => Uri.joinPath(root, ...rel.split('/'))
        await workspace.fs.createDirectory(root)
        for (const folder of result.folders) await workspace.fs.createDirectory(at(folder))
        for (const [rel, text] of result.files) await workspace.fs.writeFile(at(rel), Buffer.from(text, 'utf8'))
        // The map's files they stand for, away: their tabs closed, the files to the trash.
        const gone = [p.wtg, ...(p.wctThere ? [p.wct] : [])]
        for (const tab of window.tabGroups.all.flatMap(g => g.tabs)) {
            const u = tab.input?.uri
            if (u && gone.includes(pathOf(u))) await window.tabGroups.close(tab, true)
        }
        for (const f of gone) {
            await workspace.fs.delete(Uri.file(f), {useTrash: true}).then(undefined, () => workspace.fs.delete(Uri.file(f)))
        }
        const ext = answer.jass ? '.j' : '.trg'
        const triggers = result.files.filter(([rel]) => rel.endsWith(ext) && !path.posix.basename(rel).startsWith('_')).length
        await commands.executeCommand('revealInExplorer', root).then(undefined, () => {})
        window.showInformationMessage(`WC3: ${triggers} triggers extracted to ${path.relative(path.dirname(p.manifest), p.to)}${answer.jass ? ' as JASS' : ''}; ${gone.map(f => path.basename(f)).join(' and ')} moved to the trash.`)
        return {to: p.to, files: result.files.map(([rel]) => rel)}
    }
    context.subscriptions.push(commands.registerCommand('wc3.wtg.extract', (uri, opts) => run(uri, opts).catch(e => window.showErrorMessage(`WC3: ${e.message}`))))
}

/**
 * A language's icon (`icons/`), as the page writes it: the SVG itself
 * (the page's policy loads no images but `data:`), read once.
 * @type {Map<string, string>}
 */
const languageIcons = new Map()
/** @param {string} name */
/** The trigger editor's Show JASS / Lua / AngelScript buttons (`trigger-markup.js`). */
function triggerLangs() {
    return SHOWN.map(s => `<button id="show-${s.id}" class="lang-button" data-tip="Show ${s.name}: what this trigger is built into, beside it" aria-label="Show ${s.name}">${languageIcon(s.icon)}</button>`).join('')
}

function languageIcon(name) {
    if (!languageIcons.has(name)) {
        let svg = ''
        try {
            svg = fs.readFileSync(path.join(__dirname, 'icons', name), 'utf8').replace(/<\?xml[^>]*>/, '').trim()
        } catch { /* not shipped: the button keeps its label */ }
        languageIcons.set(name, svg.replace('<svg ', '<svg aria-hidden="true" focusable="false" '))
    }
    return languageIcons.get(name)
}

/**
 * Show JASS, Show Lua, Show AngelScript (`wc3.trg.showJass`,
 * `wc3.trg.showLua`, `wc3.trg.showAngelScript`; [`SHOWN`]): what a
 * `.trg` is built into, beside it, read-only, under each one's scheme
 * (`<name>.j`, `.lua`, `.as`, the trigger's URI in the query). A map's
 * triggers (`.wtg`) have them too (`war3map.wtg.j` ...), of the trigger
 * picked in their view, which follows the picking. The server builds them
 * from the text as it is (`QUERY.TRIGGER_JASS`, `wtg_rs::jass`; Lua and
 * AngelScript that JASS made each by `wc3-build`, `QUERY.TRIGGER_LUA`,
 * `QUERY.TRIGGER_ANGELSCRIPT`), and they follow the text as it changes,
 * saved or not. They aren't files of the project, but the server analyzes
 * each in its language without a file: its highlighting, its diagnostics.
 *
 * @param {import('vscode').ExtensionContext} context
 */
/**
 * Expand Macros (`wc3.expandMacros`): a JASS file as its textmacros make
 * it, beside it, read-only, the server's (`QUERY.CONTENT`, "expanded":
 * the text the build's engine makes, the editor reads). It follows the
 * file as it's edited.
 *
 * @param {import('vscode').ExtensionContext} context
 */
function registerExpand(context) {
    const changed = new EventEmitter()
    /** @type {Map<string, NodeJS.Timeout>} */
    const timers = new Map()
    context.subscriptions.push(
        changed,
        workspace.registerTextDocumentContentProvider(EXPANDED_SCHEME, {
            onDidChange: changed.event,
            async provideTextDocumentContent(uri) {
                const src = sourceOfView(uri)
                const doc = workspace.textDocuments.find(d => d.uri.toString() === src.toString()) ?? await workspace.openTextDocument(src)
                const answer = await query(QUERY.CONTENT, idOf(doc), {line: 0, character: 0}, 'expanded')
                return answer ? answer.text : '// The language server did not answer.\n'
            },
        }),
        // Fix: every fix the project's [fix] leaves on, in the file and the
        // code it goes with (a map's war3map.j alone). A file open in the
        // editor is edited there and saved (one with unsaved changes of its
        // own before left unsaved); one not open is written on disk as it
        // is, never opened: a project's files don't come up in tabs.
        commands.registerCommand('wc3.fix', async () => {
            const doc = window.activeTextEditor?.document
            if (!doc || doc.languageId !== 'jass' || !hasPath(doc.uri)) return window.showWarningMessage('WC3: open a JASS file first.')
            const answer = await window.withProgress({location: ProgressLocation.Notification, title: 'WC3 Fix: fixing…'}, () => query(QUERY.FIX, idOf(doc), {line: 0, character: 0}, '', FIX_TIMEOUT_MS))
            if (!answer) return window.showErrorMessage('WC3: the language server did not answer.')
            if (!answer.locations.length) return window.showInformationMessage('WC3 Fix: nothing to fix.')
            const open = new Map(workspace.textDocuments.map(d => [d.uri.toString(), d]))
            const dirtyBefore = new Set(workspace.textDocuments.filter(d => d.isDirty).map(d => d.uri.toString()))
            const edit = new WorkspaceEdit()
            const onDisk = new Map()
            for (const l of answer.locations) {
                const uri = uriOf(l.id)
                if (open.has(uri.toString()) || uri.scheme !== 'file') edit.replace(uri, toLocation(l).range, l.name)
                else (onDisk.get(pathOf(uri)) ?? onDisk.set(pathOf(uri), []).get(pathOf(uri))).push(l)
            }
            if (edit.size) await workspace.applyEdit(edit)
            for (const [file, ls] of onDisk) {
                // A new one (a function moved to functions/): made.
                const text = fs.existsSync(file) ? fs.readFileSync(file, 'utf8') : ''
                fs.mkdirSync(path.dirname(file), {recursive: true})
                // Line starts (UTF-16 offsets, as the ranges count).
                const starts = [0]
                for (let i = 0; i < text.length; i++) if (text[i] === '\n') starts.push(i + 1)
                const at = p => (starts[p.line] ?? text.length) + p.character
                let out = text
                // From the last, so earlier offsets stay.
                for (const l of [...ls].sort((a, b) => at(toLocation(b).range.start) - at(toLocation(a).range.start))) {
                    const r = toLocation(l).range
                    out = out.slice(0, at(r.start)) + l.name + out.slice(at(r.end))
                }
                fs.writeFileSync(file, out)
            }
            const touched = new Set(answer.locations.map(l => uriOf(l.id).toString()))
            let kept = 0
            for (const d of workspace.textDocuments) {
                const k = d.uri.toString()
                if (!touched.has(k) || !open.has(k) || !d.isDirty) continue
                if (dirtyBefore.has(k)) kept++
                else await d.save()
            }
            const said = JSON.parse(answer.text || '{}')
            const counts = Object.entries(said.counts || {})
            const places = counts.reduce((n, [, c]) => n + c, 0)
            const files = touched.size
            const saved = kept ? `saved but ${kept} with unsaved changes of their own` : 'saved'
            window.showInformationMessage(`WC3 Fix: ${places} ${places === 1 ? 'place' : 'places'}${files > 1 ? ` in ${files} files` : ''} (${counts.map(([k, c]) => `${k} ${c}`).join(', ')}), ${saved}.`)
            return {places, files, kept}
        }),
        commands.registerCommand('wc3.expandMacros', async uri => {
            const src = uri instanceof Uri ? uri : window.activeTextEditor?.document.uri
            if (!src) return window.showWarningMessage('WC3: open a JASS file first.')
            const doc = await workspace.openTextDocument(expandedUri(src))
            await languages.setTextDocumentLanguage(doc, 'jass')
            await window.showTextDocument(doc, {viewColumn: ViewColumn.Beside, preview: true, preserveFocus: true})
        }),
        // After the server has the change (the text is sent as it changes).
        workspace.onDidChangeTextDocument(e => {
            const uri = expandedUri(e.document.uri)
            if (!workspace.textDocuments.some(d => d.uri.toString() === uri.toString())) return
            clearTimeout(timers.get(uri.toString()))
            timers.set(uri.toString(), setTimeout(() => changed.fire(uri), 300))
        }),
    )
}

function registerTriggerJass(context) {
    const changed = new EventEmitter()
    /** @param {typeof SHOWN[number]} shown @param {import('vscode').Uri} trg */
    const shownUri = (shown, trg) => builtUri(shown.id, shown.ext, trg)
    /** @type {Map<string, NodeJS.Timeout>} */
    const timers = new Map()
    /** What's shown of it, if it's open, is told it changed. @param {import('vscode').Uri} src */
    const refresh = src => {
        for (const shown of SHOWN) {
            const uri = shownUri(shown, src)
            if (!workspace.textDocuments.some(d => d.uri.toString() === uri.toString())) continue
            clearTimeout(timers.get(uri.toString()))
            timers.set(uri.toString(), setTimeout(() => changed.fire(uri), 150))
        }
    }
    onWtgPicked = refresh
    /** @param {typeof SHOWN[number]} shown */
    const provider = shown => ({
        onDidChange: changed.event,
        /** @param {import('vscode').Uri} uri */
        async provideTextDocumentContent(uri) {
            const trg = sourceOfView(uri)
            const doc = workspace.textDocuments.find(d => d.uri.toString() === trg.toString()) ?? await workspace.openTextDocument(trg)
            // A map's: the trigger its view picks.
            const which = /\.wtg$/i.test(trg.path) ? String(wtgPicked.get(trg.toString()) ?? 0) : ''
            const answer = await query(QUERY[shown.query], idOf(doc), {line: 0, character: 0}, which)
            const comment = shown.id === 'lua' ? '--' : '//'
            return answer ? answer.text : `${comment} The language server did not answer.\n`
        },
    })
    /** The `.trg` a command is about: the one it was run on, or the active one. */
    const target = uri => {
        if (uri instanceof Uri) return uri
        const tab = window.tabGroups.activeTabGroup.activeTab
        const input = tab && tab.input
        return input && input.uri instanceof Uri ? input.uri : window.activeTextEditor?.document.uri
    }
    for (const shown of SHOWN) {
        context.subscriptions.push(
            workspace.registerTextDocumentContentProvider(shown.scheme, provider(shown)),
            commands.registerCommand(shown.command, async uri => {
                let trg = target(uri)
                if (!trg || !/\.(trg|wtg)$/i.test(trg.path)) return window.showWarningMessage('WC3: open a trigger (.trg) or a map\'s triggers (war3map.wtg) first.')
                // A map's triggers: their text's.
                if (/\.wtg$/i.test(trg.path)) trg = textUri(pathOf(trg))
                const doc = await workspace.openTextDocument(shownUri(shown, trg))
                await window.showTextDocument(doc, {viewColumn: ViewColumn.Beside, preview: true, preserveFocus: true})
                return doc
            }),
        )
    }
    context.subscriptions.push(
        changed,
        // The text is the one truth, saved or not (the view is another way
        // to edit it): what's shown follows it as it changes, whoever
        // changes it. After the server has the change: the text is sent as
        // it changes, and this waits.
        workspace.onDidChangeTextDocument(e => {
            if (/\.(trg|wtg)$/i.test(e.document.uri.path)) refresh(e.document.uri)
        }),
    )
}

/**
 * The txt2 preview, beside the text as Markdown's (`wc3.txt2.preview`,
 * `wc3.txt2.previewSide`): a page per document showing the server's HTML
 * for it (`QUERY.TXT2_HTML`), updated as the text changes. The page and
 * the editor follow each other's scrolling by the lines blocks start at;
 * a double click in the page moves the cursor there; links open in the
 * browser.
 *
 * @param {import('vscode').ExtensionContext} context
 */
function registerTxt2Preview(context) {
    const media = Uri.joinPath(context.extensionUri, 'webview')
    /** @type {Map<string, {panel: import('vscode').WebviewPanel, doc: import('vscode').TextDocument, timer?: NodeJS.Timeout, revealing: number}>} */
    const previews = new Map()

    const page = webview => {
        const nonce = nonceOf()
        // FontAwesome 6 for `/иконка/...`: its classes, and its fonts,
        // which its stylesheet leaves to the page.
        const fa = name => webview.asWebviewUri(Uri.joinPath(media, 'fontawesome', name))
        return `<!doctype html><html><head><meta charset="utf-8">
<meta http-equiv="Content-Security-Policy" content="default-src 'none'; style-src ${webview.cspSource} 'unsafe-inline'; font-src ${webview.cspSource}; img-src https: http: data: ${webview.cspSource}; media-src https: http:; script-src 'nonce-${nonce}'">
${kitHead(webview, context.extensionUri, nonce)}
<link rel="stylesheet" href="${fa('fontawesome.min.css')}">
<style>
@font-face { font-family: "Font Awesome 6 Free"; font-style: normal; font-weight: 900; font-display: block; src: url("${fa('fa-solid-900.woff2')}") format("woff2"); }
@font-face { font-family: "Font Awesome 6 Free"; font-style: normal; font-weight: 400; font-display: block; src: url("${fa('fa-regular-400.woff2')}") format("woff2"); }
</style>
</head><body class="t2"><div id="content"></div>
<script nonce="${nonce}" src="${webview.asWebviewUri(Uri.joinPath(media, 'txt2.js'))}"></script>
</body></html>`
    }

    const editorOf = doc => window.visibleTextEditors.find(e => e.document === doc)

    const render = async (key, line) => {
        const p = previews.get(key)
        if (!p) return
        const answer = await query(QUERY.TXT2_HTML, idOf(p.doc), {line: 0, character: 0})
        if (answer) p.panel.webview.postMessage({type: 'html', html: answer.text, line})
    }

    const open = (uri, column) => {
        const editor = window.activeTextEditor
        const doc = uri ? workspace.textDocuments.find(d => d.uri.toString() === uri.toString()) : editor?.document
        if (!doc || doc.languageId !== 'txt2') return
        const key = doc.uri.toString()
        const existing = previews.get(key)
        if (existing) return existing.panel.reveal(column, true)
        const panel = window.createWebviewPanel('wc3.txt2Preview', `Preview ${path.basename(doc.uri.path)}`,
            {viewColumn: column, preserveFocus: true},
            {enableScripts: true, localResourceRoots: [media], retainContextWhenHidden: true})
        panel.iconPath = Uri.joinPath(context.extensionUri, 'icons', 'txt2.svg')
        panel.webview.html = page(panel.webview)
        const entry = {panel, doc, revealing: 0}
        previews.set(key, entry)
        panel.onDidDispose(() => previews.delete(key))
        panel.webview.onDidReceiveMessage(async msg => {
            const ed = editorOf(doc)
            if (msg.type === 'ready') {
                render(key, ed ? ed.visibleRanges[0]?.start.line + 1 : undefined)
            } else if (msg.type === 'reveal' && ed) {
                entry.revealing = Date.now()
                const at = new Position(Math.max(0, msg.line - 1), 0)
                ed.revealRange(new Range(at, at), TextEditorRevealType.AtTop)
            } else if (msg.type === 'select') {
                const at = new Position(Math.max(0, msg.line - 1), 0)
                const target = ed ?? await window.showTextDocument(doc, {viewColumn: ViewColumn.One})
                target.selection = new Selection(at, at)
                target.revealRange(new Range(at, at), TextEditorRevealType.InCenterIfOutsideViewport)
                window.showTextDocument(target.document, target.viewColumn)
            } else if (msg.type === 'open' && msg.href) {
                try {
                    env.openExternal(Uri.parse(msg.href))
                } catch { /* not a link */ }
            }
        })
    }

    context.subscriptions.push(
        commands.registerCommand('wc3.txt2.preview', uri => open(uri instanceof Uri ? uri : undefined, ViewColumn.Active)),
        commands.registerCommand('wc3.txt2.previewSide', uri => open(uri instanceof Uri ? uri : undefined, ViewColumn.Beside)),
        // After the server has the change: the text is sent as it changes,
        // and this waits.
        workspace.onDidChangeTextDocument(e => {
            const key = e.document.uri.toString()
            const p = previews.get(key)
            if (!p) return
            clearTimeout(p.timer)
            p.timer = setTimeout(() => render(key), 120)
        }),
        window.onDidChangeTextEditorVisibleRanges(e => {
            const p = previews.get(e.textEditor.document.uri.toString())
            if (!p || Date.now() - p.revealing < 400) return
            const first = e.visibleRanges[0]
            if (first) p.panel.webview.postMessage({type: 'scroll', line: first.start.line + 1})
        }),
    )
}

/**
 * The `[build]`s (or the `[test]`s) of a `wc3.bni`'s text: each one's name
 * and the line of its header; `''` for one without a name, the default.
 *
 * @param {string} text
 * @param {'build'|'test'} of
 * @returns {{name: string, line: number}[]}
 */
function manifestParts(text, of) {
    const out = []
    let current = null
    text.split(/\r\n|\r|\n/).forEach((raw, line) => {
        const t = raw.replace(/\/\/.*$/, '').trim()
        const section = /^\[([^\]]*)\]/.exec(t)
        if (section) {
            current = section[1].trim() === of ? {line, name: ''} : null
            if (current) out.push(current)
            return
        }
        const name = /^name\s*=\s*(.*)$/.exec(t)
        if (current && name && current.name === '') current.name = name[1].trim().replace(/^"(.*)"$/, '$1')
    })
    return out
}

/**
 * The context key `wc3.inProject`, kept as the active editor or tab
 * changes: whether its file has a `wc3.bni` above it (the button of Test
 * Map in the title of each of a project's files).
 *
 * @returns {import('vscode').Disposable[]}
 */
/** The last `wc3.inProject` (the tests read it). */
const inProject = {value: false}

function inProjectContext() {
    const update = () => {
        const input = window.tabGroups.activeTabGroup.activeTab?.input
        const uri = window.activeTextEditor?.document.uri ?? input?.uri ?? input?.modified
        const inside = uri instanceof Uri && uri.scheme === 'file' && manifestOf(pathOf(uri)) !== null
        inProject.value = inside
        commands.executeCommand('setContext', 'wc3.inProject', inside)
    }
    update()
    return [window.onDidChangeActiveTextEditor(update), window.tabGroups.onDidChangeTabs(update), window.tabGroups.onDidChangeTabGroups(update)]
}

/**
 * The `wc3.bni` a command is about: its argument's (a file's), the
 * active editor's project, the workspace's (asked, `title`, when there
 * are several).
 *
 * @param {unknown} arg
 * @param {string} title
 * @returns {Promise<string | null>}
 */
async function pickManifest(arg, title) {
    if (arg instanceof Uri && arg.scheme === 'file') return manifestOf(pathOf(arg))
    const active = window.activeTextEditor?.document.uri
    if (active?.scheme === 'file') {
        const m = manifestOf(pathOf(active))
        if (m) return m
    }
    const found = await manifests(50)
    if (found.length <= 1) return found[0]?.fsPath ?? null
    const picked = await window.showQuickPick(found.map(u => ({label: workspace.asRelativePath(u), uri: u})), {title})
    return pathOf(picked?.uri) ?? null
}

/**
 * All Settings (`wc3.allSettings`, the button over a `wc3.bni`): the
 * project's `wc3.bni` with every setting in it, beside it, read only
 * (`wc3 settings`' `full`: `manifest_keys::full`): its own lines as it
 * writes them, the rest at their defaults, said by inlay hints (a BNI
 * line has no comment after its value). It follows the text, saved or
 * not, as it's typed.
 *
 * @param {string} binary
 * @returns {import('vscode').Disposable}
 */
function allSettings(binary) {
    const {settingsOf} = require('./project-settings')
    const scheme = ALL_SETTINGS_SCHEME
    const changed = new EventEmitter()
    /** Each open one's hints, by its URI. */
    const hints = new Map()
    let timer
    return Disposable.from(
        changed,
        workspace.registerTextDocumentContentProvider(scheme, {
            onDidChange: changed.event,
            async provideTextDocumentContent(uri) {
                const manifest = pathOf(manifestOfSettings(uri))
                try {
                    const {full} = await settingsOf(binary, path.dirname(manifest), settingsText(manifest))
                    hints.set(uri.toString(), full.hints)
                    return full.text
                } catch (e) {
                    hints.delete(uri.toString())
                    return `// ${e.message}\n`
                }
            },
        }),
        languages.registerInlayHintsProvider({scheme}, {
            onDidChangeInlayHints: changed.event,
            provideInlayHints(doc) {
                return (hints.get(doc.uri.toString()) ?? []).filter(h => h.line < doc.lineCount).map(h => {
                    const hint = new InlayHint(doc.lineAt(h.line).range.end, h.label, InlayHintKind.Parameter)
                    hint.paddingLeft = true
                    return hint
                })
            },
        }),
        // A wc3.bni typed in: its view made again (once typing pauses).
        workspace.onDidChangeTextDocument(e => {
            if (!isSettings(pathOf(e.document.uri))) return
            const view = allSettingsUri(e.document.uri)
            if (!workspace.textDocuments.some(d => d.uri.toString() === view.toString())) return
            clearTimeout(timer)
            timer = setTimeout(() => changed.fire(view), 300)
        }),
        commands.registerCommand('wc3.allSettings', async arg => {
            const manifest = await pickManifest(arg, 'All the settings of which project?')
            if (!manifest) return window.showWarningMessage('WC3: no wc3.bni in the workspace or above the active file.')
            const view = allSettingsUri(Uri.file(manifest))
            const doc = await workspace.openTextDocument(view)
            // Already open: made again (the disk may have changed).
            changed.fire(view)
            await window.showTextDocument(doc, {viewColumn: ViewColumn.Beside, preview: false})
        }),
    )
}

/**
 * Building a project's map (`wc3.build`): from the command palette (the
 * project of the active file, else of the workspace), the Explorer's
 * menu of a `wc3.bni`, the button over an open `wc3.bni`, and a lens over
 * each of its `[build]`s (Test Map's over each `[test]`). The build runs in a process of its own (`wc3
 * build`, the binary the extension ships), so the language server goes
 * on answering; what it says goes to the output "WC3 Build". The
 * project's files open with changes are saved first: the build reads
 * the disk.
 *
 * @param {import('vscode').ExtensionContext} context
 * @param {string} binary
 */
function registerBuild(context, binary, games) {
    const output = window.createOutputChannel('WC3 Build')
    const settings = require('./project-settings')
    const debug = require('./debug')
    const pages = settings.registerProjectSettings(context, binary, games)
    let running = false

    const run = async (arg, name) => {
        if (running) return window.showWarningMessage('WC3: a build is running.')
        const manifest = await pickManifest(arg, 'Build the map of which project?')
        if (!manifest) return window.showWarningMessage('WC3: no wc3.bni in the workspace or above the active file.')
        const root = path.dirname(manifest)
        const builds = manifestParts(settingsText(manifest), 'build')
        // No name: the default build ([build] without one); with none and
        // several, which.
        if (name === undefined && builds.length > 1 && !builds.some(b => b.name === '')) {
            const picked = await window.showQuickPick(builds.map(b => ({label: b.name, name: b.name})), {title: `Build which of ${path.basename(root)}?`})
            if (!picked) return
            name = picked.name
        }
        // The build reads the disk: the project's files open with changes saved.
        await saveFiles(root)

        running = true
        output.clear()
        let logged = ''
        const say = text => {
            logged += text
            output.append(text)
        }
        const args = ['build', '--project', root, ...(name ? [name] : [])]
        const title = name || 'the default build'
        output.appendLine(`> wc3 ${args.join(' ')}`)
        const result = await window.withProgress(
            {location: ProgressLocation.Notification, title: `WC3: building ${title} of ${path.basename(root)}…`},
            () => runWc3(binary, args, {cwd: root, out: say, err: say}),
        ).finally(() => { running = false })
        // Said, not waited for: the command is done when the build is.
        // 2: written, with errors in its script (the output has them).
        if (result.code === 2) {
            output.show(true)
            const errors = (logged.match(/^error: /gm) || []).length
            window.showErrorMessage(`WC3: built, with ${errors} error${errors === 1 ? '' : 's'} in its script; see the output "WC3 Build".`)
        } else if (result.code === 0) {
            const built = /^[^:]+: (.+?) \(/.exec(result.out.trim())
            const done = built ? built[1] : root
            window.showInformationMessage(`WC3: built ${done}`, 'Reveal', 'Show Output').then(go => {
                if (go === 'Reveal') commands.executeCommand('revealFileInOS', Uri.file(done))
                if (go === 'Show Output') output.show(true)
            })
        } else {
            output.show(true)
            window.showErrorMessage('WC3: the build failed; see the output "WC3 Build".')
        }
        return {code: result.code, output: logged}
    }

    // Test Map: the game's folder checked first (`wc3 settings`: Warcraft
    // III 1.26a, run by wc3-run, or Reforged), one asked for when there's
    // none; then the map built, copied into the game's folder, the game run
    // with it (`wc3 test`, `wc3_server::test_map`); what it says to the
    // same output; the game in a terminal of its own ("Warcraft III": its
    // log there, debug.js). `name`: the [test] run; without it the default
    // one ([test] without a name), with none and several, which; `null`:
    // asked whenever there are several.
    const test = async (arg, name = undefined, env = undefined) => {
        if (running) return window.showWarningMessage('WC3: a build is running.')
        const manifest = await pickManifest(arg, 'Test the map of which project?')
        if (!manifest) return window.showWarningMessage('WC3: no wc3.bni in the workspace or above the active file.')
        const root = path.dirname(manifest)
        const names = manifestParts(settingsText(manifest), 'test').map(t => t.name)
        if (name === null || name === undefined) {
            if (names.length > 1 && (name === null || !names.includes(''))) {
                const picked = await window.showQuickPick(names.map(n => ({label: n || 'default', name: n})), {title: `Test the map of ${path.basename(root)} by which [test]?`})
                if (!picked) return
                name = picked.name
            } else name = names.length === 1 ? names[0] : ''
        }
        await saveFiles(root)
        const statusOf = async () => {
            const {tests} = await settings.settingsOf(binary, root, settingsText(manifest))
            return tests.find(t => t.name === name) ?? tests[0]
        }
        let status = await statusOf()
        if (!status.game) {
            const go = await window.showInformationMessage('WC3: Test Map needs the Warcraft III folder: 1.26a (War3.exe, Game.dll) or Reforged.', 'Choose Folder…')
            if (go !== 'Choose Folder…' || !await settings.chooseGame(binary, manifest, games, name)) return {code: -1, output: 'no game folder'}
            status = await statusOf()
        }
        if (status.error) {
            window.showErrorMessage(`WC3: Test Map: ${status.error}`, 'Choose Another Folder…', 'Settings').then(go => {
                if (go === 'Settings') pages.open(manifest)
                else if (go) settings.chooseGame(binary, manifest, games, name)
            })
            return {code: 1, output: status.error}
        }
        running = true
        output.clear()
        const result = await window.withProgress(
            {location: ProgressLocation.Notification, title: `WC3: testing the map of ${path.basename(root)}…`},
            () => debug.prepare(binary, root, text => output.append(text), name),
        ).finally(() => { running = false })
        if (result.code === 0) await debug.startGame(result.launch, env)
        else {
            output.show(true)
            const first = /^error: (.*)$/m.exec(result.err)?.[1] ?? 'see the output "WC3 Build"'
            window.showErrorMessage(`WC3: Test Map: ${first}`, 'Settings').then(go => {
                if (go) pages.open(manifest)
            })
        }
        return {code: result.code, output: (result.launch?.done ?? '') + result.err}
    }

    const lenses = new EventEmitter()
    context.subscriptions.push(
        output,
        lenses,
        // As `wc3.build`: a lens gives the test's name.
        commands.registerCommand('wc3.testMap', (arg, name) => test(arg, typeof name === 'string' ? name : undefined).catch(e => {
            window.showErrorMessage(`WC3: ${e.message}`)
        })),
        commands.registerCommand('wc3.testMapAs', arg => test(arg, null).catch(e => {
            window.showErrorMessage(`WC3: ${e.message}`)
        })),

        // Debug the Map (F5): the debug type `wc3`, breakpoints in the map's
        // code on wc3-run's VM.
        ...debug.registerDebugger(binary, pickManifest, output),
        // `wc3.inProject`: the active file is in a project (a wc3.bni above
        // it): Test Map over every file of it.
        ...inProjectContext(),
        // All Settings: wc3.bni with every setting, its own over the
        // defaults (`manifest_keys::full`), read only, beside it; following
        // its text as it's typed.
        allSettings(binary),
        // Project Settings: the page of the project's wc3.bni.
        commands.registerCommand('wc3.projectSettings', async arg => {
            const manifest = await pickManifest(arg, 'The settings of which project?')
            if (!manifest) return window.showWarningMessage('WC3: no wc3.bni in the workspace or above the active file.')
            return pages.open(manifest)
        }),
        // A menu passes the file and what it was run from (the editor
        // group's ids); a lens, the file and the build's name.
        commands.registerCommand('wc3.build', (arg, name) => run(arg, typeof name === 'string' ? name : undefined).catch(e => {
            window.showErrorMessage(`WC3: ${e.message}`)
        })),
        workspace.onDidChangeTextDocument(e => { if (isSettings(pathOf(e.document.uri))) lenses.fire() }),
        languages.registerCodeLensProvider({language: 'bni', pattern: SETTINGS_PATTERN}, {
            onDidChangeCodeLenses: lenses.event,
            provideCodeLenses(doc) {
                const lens = (of, title, command) => manifestParts(doc.getText(), of).map(b => new CodeLens(new Range(b.line, 0, b.line, 0), {
                    title: `$(play) ${title} ${b.name || '(default)'}`,
                    command,
                    arguments: [doc.uri, b.name],
                }))
                return [...lens('build', 'Build', 'wc3.build'), ...lens('test', 'Test Map', 'wc3.testMap')]
            },
        }),
    )
    // Edit UI: Test Map with wc3-run's layers view and the tab of the
    // game's frames (ui-editor.js).
    const uiEditor = require('./ui-editor').registerUiEditor(context, (manifest, env) => test(Uri.file(manifest), undefined, env), pickManifest)
    return {settingsPages: pages.pages, uiEditor}
}

/**
 * Merging a deprotected script's `main` and `config` with what the build
 * makes of the map's files: a button in the editor's title of a JASS file
 * that has them opens a diff, on the left the file's two functions (editable),
 * on the right the build's, each with what it calls of the map's part
 * put in (`InitCustomTeams`, `CreateAllUnits` ...), so they compare line
 * by line whatever order the calls were in. What the build does taken
 * out of the left (anything added there too), its Apply lens puts it
 * back: the two functions replaced, those put in taken out.
 *
 * @param {import('vscode').ExtensionContext} context
 */
function registerMade(context) {
    /** The texts of each merge, by its file's URI. */
    const texts = new Map()
    const changed = new EventEmitter()
    const of = uri => texts.get(uri.query)
    const notFound = uri => FileSystemError.FileNotFound(uri)
    /**
     * The map's own script `src` (a root's war3map.j) moved into the
     * project's code, asked first: into `[code] sources=`'s first folder,
     * else `src` (added to `sources=` in `manifest`, the project's
     * wc3.bni, saved). Its new URI, or `null` (not asked to, or it can't).
     * `yes`: not asked.
     */
    const moveIntoCode = async (src, manifest, yes = false) => {
        const bni = await workspace.openTextDocument(Uri.file(fileFor(manifest, 'code')))
        const root = path.dirname(manifest)
        const raws = bniEdit.get(bni.getText(), 'code', 'sources')
        // A folder: a plain path that is one, or isn't there and has no
        // extension (a mask or a file isn't).
        const isFolder = f => {
            if (/[*?[]/.test(f)) return false
            const st = fs.statSync(path.resolve(root, f), {throwIfNoEntry: false})
            return st ? st.isDirectory() : !path.extname(f)
        }
        const folder = raws.map(bniEdit.unvalue).find(isFolder)
        const dir = folder ?? 'src'
        const name = path.basename(pathOf(src))
        const to = Uri.file(path.resolve(root, dir, name))
        const rel = path.relative(root, pathOf(to)).split(path.sep).join('/')
        if (fs.existsSync(pathOf(to))) return void window.showWarningMessage(`Merge: ${rel} is there already: move ${name} into the project's code yourself`), null
        const what = folder ? `Move it to ${rel}?` : `Move it to ${rel} and add sources=${dir} under [code] in wc3.bni?`
        const pick = yes ? 'Move and Merge' : await window.showInformationMessage(`${name} is the map's own script: a build keeps it as it is, so there's nothing to merge it with. As the project's code, the build makes main and config of the map's files and Merge takes out what it makes again. ${what}`, {modal: true}, 'Move and Merge')
        if (pick !== 'Move and Merge') return null
        const change = new WorkspaceEdit()
        change.renameFile(src, to)
        if (!folder) {
            const text = bniEdit.set(bni.getText(), 'code', 'sources', [...raws, bniEdit.value(dir)])
            change.replace(bni.uri, new Range(bni.positionAt(0), bni.positionAt(bni.getText().length)), text)
        }
        if (!await workspace.applyEdit(change)) return void window.showWarningMessage(`Merge: ${name} was not moved`), null
        if (!folder) await bni.save()
        const doc = workspace.textDocuments.find(d => d.uri.toString() === to.toString())
        if (doc?.isDirty) await doc.save()
        await window.showTextDocument(to, {preview: false})
        return to
    }
    const sourceOf = async uri => {
        const src = sourceOfView(uri)
        return workspace.textDocuments.find(d => d.uri.toString() === src.toString()) ?? await workspace.openTextDocument(src)
    }
    const close = async uri => {
        for (const group of window.tabGroups.all) {
            for (const tab of group.tabs) {
                const input = tab.input
                // Both sides: the merge's of the same file.
                const of = input?.uri ?? input?.modified
                if (of && (of.scheme === MERGE_SCHEME || of.scheme === MADE_SCHEME) && of.query === uri.query) await window.tabGroups.close(tab)
            }
        }
    }
    // The title's button: on a JASS file with main or config.
    const hasMain = perVersion(doc => linesOf(doc).some(l => /^\s*function\s+(main|config)\b/.test(l)))
    const mergeable = doc => doc?.languageId === 'jass' && doc.uri.scheme === 'file' && hasMain(doc)
    let shownKey
    const key = () => {
        const v = mergeable(window.activeTextEditor?.document)
        if (v !== shownKey) commands.executeCommand('setContext', 'wc3.mergeable', shownKey = v)
    }
    key()
    // The same lines on both sides (each once, as many times as on the
    // other; `function`, `endfunction`, comments, blank lines aside): red,
    // to be taken out of the left.
    const same = window.createTextEditorDecorationType({
        backgroundColor: 'rgba(255, 60, 60, 0.22)',
        isWholeLine: true,
        overviewRulerColor: 'rgba(255, 60, 60, 0.8)',
        overviewRulerLane: 4,
    })
    const plain = t => !t || t.startsWith('//') || /^(function|endfunction)\b/.test(t)
    const sameLines = (a, b) => {
        const left = new Map()
        b.split('\n').forEach(l => { const t = l.trim(); if (!plain(t)) left.set(t, (left.get(t) ?? 0) + 1) })
        const out = []
        a.split('\n').forEach((l, k) => {
            const t = l.trim()
            const n = left.get(t)
            if (!plain(t) && n) {
                left.set(t, n - 1)
                out.push(new Range(k, 0, k, 0))
            }
        })
        return out
    }
    const mark = () => {
        for (const ed of window.visibleTextEditors) {
            const uri = ed.document.uri
            if (uri.scheme !== MERGE_SCHEME && uri.scheme !== MADE_SCHEME) continue
            const t = of(uri)
            if (!t) continue
            const l = uri.scheme === MERGE_SCHEME ? ed.document.getText() : workspace.textDocuments.find(d => d.uri.toString() === mergeUri(sourceOfView(uri)).toString())?.getText() ?? t.left
            ed.setDecorations(same, uri.scheme === MERGE_SCHEME ? sameLines(l, t.right) : sameLines(t.right, l))
        }
    }
    let marking
    context.subscriptions.push(
        same,
        window.onDidChangeVisibleTextEditors(mark),
        workspace.onDidChangeTextDocument(e => {
            if (e.document.uri.scheme !== MERGE_SCHEME) return
            clearTimeout(marking)
            marking = setTimeout(mark, 150)
        }),
        window.onDidChangeActiveTextEditor(key),
        // Not each keystroke (a 34k-line script read whole): on save.
        workspace.onDidSaveTextDocument(d => { if (d === window.activeTextEditor?.document) key() }),
        changed,
        languages.registerCodeLensProvider([{scheme: MERGE_SCHEME}], {
            provideCodeLenses(doc) {
                const at = new Range(0, 0, 0, 0)
                return [
                    new CodeLens(at, {title: `$(check) Apply to ${path.posix.basename(doc.uri.path)}`, tooltip: 'Put this main and config back into the file (what else you added too); the functions put in are taken out', command: 'wc3.mergeApply', arguments: [doc.uri]}),
                    new CodeLens(at, {title: '$(close) Discard', command: 'wc3.mergeDiscard', arguments: [doc.uri]}),
                ]
            },
        }),
        // The left: in memory, edited and saved there.
        workspace.registerFileSystemProvider(MERGE_SCHEME, {
            onDidChangeFile: changed.event,
            watch: () => new Disposable(() => {}),
            stat(uri) {
                const t = of(uri)
                if (!t) throw notFound(uri)
                return {type: FileType.File, ctime: 0, mtime: t.mtime, size: Buffer.byteLength(t.left)}
            },
            readDirectory: () => [],
            createDirectory() {},
            readFile(uri) {
                const t = of(uri)
                if (!t) throw notFound(uri)
                return Buffer.from(t.left)
            },
            writeFile(uri, content) {
                const t = of(uri)
                if (!t) throw notFound(uri)
                t.left = Buffer.from(content).toString()
                t.mtime = Date.now()
                changed.fire([{type: FileChangeType.Changed, uri}])
            },
            delete(uri) { texts.delete(uri.query) },
            rename() { throw FileSystemError.NoPermissions('the merge is not renamed') },
        }, {isCaseSensitive: true}),
        workspace.registerTextDocumentContentProvider(MADE_SCHEME, {
            provideTextDocumentContent: uri => of(uri)?.right ?? '// Open the merge again from its file.\n',
        }),
        // `opts.yes`: the move asked of no one (the tests). Gives the file
        // merged and both texts, or null.
        commands.registerCommand('wc3.mergeMade', async (src, opts = {}) => {
            src = src ?? window.activeTextEditor?.document.uri
            if (!src) return
            const ask = async () => {
                const doc = await sourceOf({query: src.toString()})
                const answer = await query(QUERY.CONTENT, idOf(doc), {line: 0, character: 0}, 'merge', FIX_TIMEOUT_MS)
                return answer ? JSON.parse(answer.text) : {error: 'the language server did not answer'}
            }
            let v = await ask()
            // A map root's own war3map.j: moved into the project's code
            // when asked, then merged.
            if (v.move) {
                const moved = await moveIntoCode(src, v.move, opts.yes)
                if (!moved) return
                src = moved
                // The server takes the manifest and the file anew: asked
                // until it has (a few seconds at most).
                for (let i = 0; i < 40; i++) {
                    v = await ask()
                    if (!v.move) break
                    await new Promise(r => setTimeout(r, 250))
                }
            }
            if (v.error) return void window.showWarningMessage(`Merge: ${v.error}`), null
            texts.set(src.toString(), {left: v.left, right: v.right, mtime: Date.now()})
            const l = mergeUri(src)
            changed.fire([{type: FileChangeType.Changed, uri: l}])
            for (const uri of [l, madeUri(src)]) await languages.setTextDocumentLanguage(await workspace.openTextDocument(uri), 'jass')
            // Side by side, not a diff: what's the same is what's marked.
            await window.showTextDocument(l, {preview: false})
            await window.showTextDocument(madeUri(src), {viewColumn: ViewColumn.Beside, preview: false, preserveFocus: true})
            mark()
            return {file: pathOf(src), left: v.left, right: v.right}
        }),
        // From its lens (the left's URI) or the title's button (the
        // diff's right): the merge of the file both are of.
        commands.registerCommand('wc3.mergeApply', async at => {
            const uri = mergeUri(sourceOfView(at))
            const doc = await sourceOf(uri)
            const mine = workspace.textDocuments.find(d => d.uri.toString() === uri.toString())?.getText() ?? of(uri)?.left
            if (mine === undefined) return
            const answer = await query(QUERY.CONTENT, idOf(doc), {line: 0, character: 0}, `merge apply\n${mine}`, FIX_TIMEOUT_MS)
            const v = answer ? JSON.parse(answer.text) : {error: 'the language server did not answer'}
            if (v.error) return void window.showWarningMessage(`Merge: ${v.error}`)
            const edit = new WorkspaceEdit()
            edit.replace(doc.uri, new Range(0, 0, doc.lineCount, 0), v.text)
            if (!await workspace.applyEdit(edit)) return void window.showWarningMessage('Merge: the file was not changed')
            await close(uri)
            texts.delete(uri.query)
            await window.showTextDocument(doc)
        }),
        commands.registerCommand('wc3.mergeDiscard', async at => {
            const uri = mergeUri(sourceOfView(at))
            await close(uri)
            texts.delete(uri.query)
        }),
    )
}

/**
 * A line broken after a block's opener closes what's left open there
 * (the server's `close`: each language's `blocks::close_after`, the same
 * blocks as folding and formatting): JASS's `loop` gets `endloop` under
 * it, `if x` its `then` and `endif`, a `//! textmacro` its
 * `//! endtextmacro`; Lua's `function f()` its `end`, `while x` its `do`
 * and `end`, `repeat` its `until`; a `{` left open (Zinc, AngelScript,
 * cJass) its `}`. The closer stands at the opener's line's indent, the
 * new line one unit in, the cursor on it. Not on undo or redo, nor when
 * the line broken left text on the new line.
 */
function registerCloseBlocks(context) {
    const languages = new Set(['jass', 'zinc', 'angelscript', 'lua'])
    context.subscriptions.push(workspace.onDidChangeTextDocument(async e => {
        if (e.reason !== undefined) return
        const editor = window.activeTextEditor
        const doc = e.document
        if (!editor || editor.document !== doc || !languages.has(doc.languageId) || e.contentChanges.length !== 1) return
        const c = e.contentChanges[0]
        if (c.rangeLength !== 0 || !/^\r?\n[ \t]*$/.test(c.text)) return
        const line = c.range.start.line
        const inside = line + 1
        if (inside >= doc.lineCount || !doc.lineAt(inside).isEmptyOrWhitespace) return
        const version = doc.version
        await settled(doc)
        const answer = await query(QUERY.CONTENT, ...target(doc, {line, character: 0}), 'close')
        if (!answer?.text || doc.version !== version || window.activeTextEditor !== editor) return
        const v = JSON.parse(answer.text)
        const unit = editor.options.insertSpaces ? ' '.repeat(Number(editor.options.tabSize) || 4) : '\t'
        const opener = doc.lineAt(line).text
        const base = opener.slice(0, opener.length - opener.trimStart().length)
        const indent = base + unit
        const ok = await editor.edit(b => {
            if (v.insert) {
                // Codepoints to the editor's UTF-16 columns.
                const col = [...opener].slice(0, v.at).join('').length
                b.insert(new Position(line, col), v.insert)
            }
            if (v.closer) b.replace(doc.lineAt(inside).range, `${indent}\n${base}${v.closer}`)
        }, {undoStopBefore: false, undoStopAfter: true})
        if (ok && v.closer) {
            const at = new Position(inside, indent.length)
            editor.selection = new Selection(at, at)
        }
    }))
}

/** The lens and the mark of generated scripts (see `generated`). */
function registerGenerated(context) {
    const lenses = new EventEmitter()
    const marks = new EventEmitter()
    context.subscriptions.push(
        generatedChanged,
        lenses,
        marks,
        generatedChanged.event(uri => {
            lenses.fire()
            marks.fire(uri)
        }),
        commands.registerCommand('wc3.generatedInfo', () => window.showInformationMessage(GENERATED_NOTE)),
        languages.registerCodeLensProvider([{language: 'jass'}], {
            onDidChangeCodeLenses: lenses.event,
            provideCodeLenses(doc) {
                if (!generated.has(idOf(doc))) return []
                return [new CodeLens(new Range(0, 0, 0, 0), {title: `$(warning) ${GENERATED_TITLE}`, command: 'wc3.generatedInfo', tooltip: GENERATED_NOTE})]
            },
        }),
        window.registerFileDecorationProvider({
            onDidChangeFileDecorations: marks.event,
            provideFileDecoration(uri) {
                const id = hasPath(uri) ? pathOf(uri) : uri.toString()
                if (!generated.has(id)) return undefined
                const mark = new FileDecoration('⚙', GENERATED_TITLE)
                mark.color = new ThemeColor('disabledForeground')
                return mark
            },
        }),
    )
}

const GENERATED_TITLE = 'Generated by a build: the next build makes it anew'
const GENERATED_NOTE = 'This script is what a build made (World Editor, JassHelper or this project\'s build): it is read as strict JASS, the game\'s, with nothing of the project\'s, and the next build writes it anew. Edit it at your own risk (a hotfix); the change is lost on the next build.'

module.exports = {
    /** @param {import('vscode').ExtensionContext} context */
    activate(context) {
        diagnostics = languages.createDiagnosticCollection('wc3')
        context.subscriptions.push(diagnostics, tokensChanged)
        // Before the language server: it doesn't need it.
        registerMcp(context)
        disk.registerDisk(context)

        const command = serverBinaryPath(context)
        if (!command) return
        startServer(command, context)
        registerQueries(context)
        registerFormatting(context)
        registerFixes(context)
        registerRefactors(context)
        registerManifestPaths(context)
        const mapList = registerMaps(context)
        const games = require('./game-folder').gameFolders(context, command)
        require('./project-new').registerNewProject(context, games, command)
        // `wc3` where no update moves it (`~/.wc3/bin`): what projects' `.mcp.json` name.
        execFile(command, ['install'], {timeout: 60000}, err => { if (err) console.warn(`WC3: wc3 install: ${err.message}`) })
        require('./hex').registerHex(context)
        const rmbg = require('./rmbg').registerBackgroundRemoval(context, () => binaryPath(context, 'wc3', path.join(context.extensionPath, '..', 'cli')))
        const imageViews = require('./images').registerImages(context, {texture: textureRequest, convert: convertRequest, icons: iconsRequest, rmbg})
        registerObjects(context)
        registerSlk(context)
        const triggers = registerTrigger(context)
        registerPieces(context)
        context.subscriptions.push(objectsChanged, piecesChanged, disk.on('texts', textsChanged))
        registerTriggerExtract(context)
        registerTriggerJass(context)
        registerExpand(context)
        const {settingsPages, uiEditor} = registerBuild(context, command, games)
        registerSplit(context, command)
        useBinary(command)
        const agentTools = require('./agent-tools').registerAgentTools(context, command, pickManifest)
        const warraft = require('./warraft').registerWarRaft(context, pickManifest, () => serverBinaryPath(context), games)
        registerTxt2Preview(context)
        registerGenerated(context)
        registerMade(context)
        registerCloseBlocks(context)
        const worldEditors = registerWorldEditor(context, command, pickManifest, triggers)
        const aiEditors = require('./ai-editor').registerAiEditor(context, query, QUERY)
        const modelViews = require('./model-viewer').registerModelViewer(context, command, games)
        const bridge = require('./bridge').registerBridge(context, {modelViews, uiEditor, worldEditors})
        const fdfViews = require('./fdf-view').registerFdfView(context, modelViews.storage)
        const transitions = require('./transitions').registerTransitions(context, command, modelViews.storage, pickManifest)
        const consoleViews = require('./console-view').registerConsoleView(context, modelViews.storage, pickManifest)
        const storageExplorers = require('./storage-explorer').registerStorageExplorer(context, modelViews.storage, pickManifest)

        loadingBadges = require('./loading-badges').registerLoadingBadges(context)
        sendRoots()
        declarations = require('./declarations').registerDeclarations(context, send)
        // A game's BNI `.txt` (`war3mapskin.txt`, any case) opened as text:
        // BNI (`bni-names.js`), as the server reads it.
        const asBni = doc => {
            if (doc.languageId === 'plaintext' && hasPath(doc.uri) && isBni(doc.uri.path)) languages.setTextDocumentLanguage(doc, 'bni')
        }
        context.subscriptions.push(
            workspace.onDidChangeWorkspaceFolders(sendRoots),
            workspace.onDidOpenTextDocument(asBni),
            workspace.onDidOpenTextDocument(onOpen),
            workspace.onDidCloseTextDocument(onClose),
            workspace.onDidChangeTextDocument(onChange),
        )
        for (const doc of workspace.textDocuments) {
            asBni(doc)
            onOpen(doc)
        }
        // What the tests in the editor (`e2e/`) reach.
        return {test: {settingsPages, agentTools, uiEditor, imageViews, rmbg, bridge, triggerEditors, worldEditors, aiEditors, modelViews, fdfViews, transitions, consoleViews, storageExplorers, generated, themeTokenCss, serverStatus, loadingBadges, disk, sendRoots, mapPages, mapList, hex: require("./hex").shown, warraft, inProject, PIECE_SCHEME, OBJECTS_SCHEME}}
    },

    deactivate() {
        // Closing stdin is the server's signal to exit.
        if (server) {
            const proc = server
            server = null
            proc.stdin.end()
        }
    },
}
