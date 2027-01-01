/**
 * The model viewer (`wc3.model`): a model (a `.mdx` in its text form, MDL,
 * under the objects' scheme; or a `.mdl`) drawn as the World Editor draws
 * what a map places, turned about with the mouse, its animations played,
 * in a player's colour. The text is the one truth: the view follows it
 * as it is now, saved or not (an edit shows a moment after), and a text
 * that isn't a model is said over the last one drawn. The work is the
 * viewer's process's (`wc3 model`, `editor/src/viewer.rs`): one for the
 * window, started at the first view, its textures looked up through the
 * file's project; a file in none, through the game of its first line
 * (Game: `game-folder.js`'s, the last chosen, shared by all such views). Editing in the view (`webview/model.js`) is operations
 * of `mdx-rs`'s done by the process on the text: their text replaces the
 * lines that changed, so VS Code's undo takes an edit back.
 */
const fs = require('fs')
const path = require('path')
const {spawn} = require('child_process')
const {window, workspace, commands, Uri, ViewColumn} = require('vscode')
const {FrameReader, frameOf: frame, partsOf} = require('./protocol')
const {applyText, manifestOf} = require('./project')
const {versionOf} = require('./game-folder')
const {kitHead, nonceOf} = require('./webview-kit')
const {takeDrops} = require('./file-drop')
const {dressed} = require('./previews')
const {GAME_SCHEME, fileUri, gameUri, gameFileOf, modelUri, pathOf} = require('./uris')

/** `viewer::VIEW`, `viewer::INFO`, `viewer::EDIT`, `viewer::EDITED`, the editor's `OBJECTS`. */
const VIEW = 1
const INFO = 2
const EDIT = 3
const EDITED = 4
const EXPORT = 5
const EXPORTED = 6
const SOUND = 7
const SOUNDED = 8
const PACK = 9
const PACKED = 10
/** The storage explorer's: `viewer::LIST`, `READ`, `THUMB` and their answers; the Frames view's (`viewer::FRAMED`), the Console's (`CONSOLED`, `SPRITED`, `MOVERED`). */
const LIST = 11
const READ = 13
const THUMB = 15
/** `viewer::OUTSIDE`: the game of the files in no project. */
const OUTSIDE = 25
const STORAGE_ANSWERS = new Set([12, 14, 16, 18, 20, 22, 24])
const OBJECTS = 134
/** The largest texture side drawn. */
const CAP = 1024

/**
 * @param {import('vscode').ExtensionContext} context
 * @param {string} binary  the `wc3` binary
 * @param {import('./game-folder').Games} games
 */
function registerModelViewer(context, binary, games) {
    const media = Uri.joinPath(context.extensionUri, 'webview')
    /** Open views, by their document's URI, for the tests. */
    const views = new Map()
    let child = null
    let pending = Buffer.alloc(0)
    /** The view whose INFO came last: the OBJECTS frame after it is its. */
    let answering = null
    const byId = new Map()
    /** The edits asked, by id: each one's answer's taker. */
    const edits = new Map()
    /** The exports asked, by id. */
    const exports = new Map()
    /** The sounds asked, by id. */
    const sounds = new Map()
    /** The processes frames are packed in, those free now ([`pack`]). @type {import('child_process').ChildProcess[]} */
    const packers = []
    const packing = new Set()
    /** The storage explorer's requests, by id: each its answer's parts. */
    const requests = new Map()
    /** A request of `kind` with `parts` (its id first): its answer's parts but the id. */
    function request(kind, ...parts) {
        const id = String(++next)
        return new Promise(resolve => {
            requests.set(id, resolve)
            process().stdin.write(frame(kind, id, ...parts))
        })
    }
    /** A model drawn apart from a view: its info and its objects' frame. */
    function viewModel(file, bytes, graphics, cap = 128) {
        const id = String(++next)
        return new Promise(resolve => {
            byId.set(id, (info, body) => resolve({info, body}))
            process().stdin.write(frame(VIEW, id, file, '-1', String(cap), bytes, '', '', '', graphics ?? ''))
        })
    }

    /**
     * `view`'s model as `format` (`gltf`: a .glb; `classic`: an 800 .mdx),
     * written to `to`, else where the user picks (beside the file). Where
     * it went and what was left out, or why not.
     */
    async function exportModel(view, format, to) {
        const file = pathOf(view.document.uri)
        const base = file.replace(/\.(mdx|mdl)$/i, '')
        const target = to ? Uri.file(to) : await window.showSaveDialog({
            defaultUri: Uri.file(format === 'gltf' ? `${base}.glb` : `${base}_${format}.mdx`),
            filters: format === 'gltf' ? {'glTF binary': ['glb']} : {'Warcraft III model': ['mdx']},
            title: format === 'gltf' ? 'Export glTF' : format === 'classic' ? 'Save As Classic' : 'Save As Reforged',
        })
        if (!target) return null
        const id = String(++next)
        const answer = await new Promise(resolve => {
            exports.set(id, resolve)
            process().stdin.write(frame(EXPORT, id, file, format, Buffer.from(view.document.getText(), 'utf8'), pathOf(target)))
        })
        if (!answer.ok) {
            window.showErrorMessage(`WC3: can't export ${path.basename(file)}: ${answer.data.toString('utf8')}`)
            return {ok: false, error: answer.data.toString('utf8')}
        }
        await workspace.fs.writeFile(target, answer.data)
        // Its textures beside it (their paths in the model from the map's root).
        const written = []
        for (const t of answer.textures) {
            const at = Uri.file(path.join(path.dirname(pathOf(target)), t.path.split('\\').pop()))
            await workspace.fs.writeFile(at, t.data)
            written.push(pathOf(at))
        }
        const said = answer.notes.length ? `; ${answer.notes.join('; ')}` : ''
        window.setStatusBarMessage(`WC3: ${path.basename(file)} written as ${path.basename(pathOf(target))}${said}`, 8000)
        return {ok: true, to: pathOf(target), bytes: answer.data.length, notes: answer.notes, textures: written}
    }
    let next = 0

    /**
     * The operations `ops` done on `view`'s text: the lines that changed
     * replaced. What they did, or why not.
     */
    async function edit(view, ops) {
        const id = String(++next)
        const {document} = view
        const before = document.getText()
        const answer = await new Promise(resolve => {
            edits.set(id, resolve)
            process().stdin.write(frame(EDIT, id, pathOf(document.uri), JSON.stringify(ops), Buffer.from(before, 'utf8')))
        })
        if (!answer.ok) return {ok: false, error: answer.text}
        if (document.getText() !== before) return {ok: false, error: 'the text changed meanwhile: do it again'}
        await applyText(document, answer.text)
        return {ok: true, said: answer.said}
    }

    /**
     * The frames `parts` packed (`viewer::PACK`'s, its id first) in a
     * process of its own: seconds of work each, and the one that reads the
     * models does one thing at a time (a preview's model waited behind
     * others' frames till it was given up). As many processes as are packed
     * at once; one free is taken again, or gone in half a minute.
     */
    function pack(...parts) {
        return new Promise(resolve => {
            const packer = packers.pop() ?? spawn(binary, ['model'], {stdio: ['pipe', 'pipe', 'ignore']})
            packing.add(packer)
            clearTimeout(packer.idle)
            const frames = new FrameReader()
            const done = r => {
                packer.removeAllListeners()
                packer.stdout.removeAllListeners('data')
                resolve(r)
            }
            const gone = why => {
                packing.delete(packer)
                done({ok: false, error: `the frames not packed: ${why}`})
            }
            packer.once('error', e => gone(e.message))
            packer.once('exit', code => gone(`its process ended (${code})`))
            // (Written to one that's gone: said by its exit.)
            if (!packer.stdin.listenerCount('error')) packer.stdin.on('error', () => {})
            packer.stdout.on('data', chunk => {
                for (const {kind, body} of frames.push(chunk)) {
                    if (kind !== PACKED) continue
                    const [, ok, said, ...rest] = partsOf(body)
                    const files = []
                    for (let i = 0; i + 1 < rest.length; i += 2) files.push({name: rest[i].toString('utf8'), data: Buffer.from(rest[i + 1])})
                    done(ok.toString('utf8') === '1' ? {ok: true, notes: JSON.parse(said.toString('utf8')), files} : {ok: false, error: said.toString('utf8')})
                    const leave = () => {
                        const i = packers.indexOf(packer)
                        if (i >= 0) packers.splice(i, 1)
                        packing.delete(packer)
                        packer.kill()
                    }
                    packer.once('exit', leave)
                    packer.once('error', leave)
                    packer.idle = setTimeout(leave, 30000)
                    packers.push(packer)
                    return
                }
            })
            packer.stdin.write(frame(PACK, ...parts))
        })
    }

    function process() {
        if (child) return child
        child = spawn(binary, ['model'], {stdio: ['pipe', 'pipe', 'pipe']})
        const frames = new FrameReader()
        child.stdout.on('data', chunk => {
            for (const {kind, body} of frames.push(chunk)) {
                if (STORAGE_ANSWERS.has(kind)) {
                    // Its parts: id, then the rest.
                    const out = partsOf(body).map(p => Buffer.from(p))
                    const id = out.shift().toString('utf8')
                    requests.get(id)?.(out)
                    requests.delete(id)
                } else if (kind === SOUNDED) {
                    const read = at => [body.subarray(at + 4, at + 4 + body.readUInt32LE(at)), at + 4 + body.readUInt32LE(at)]
                    const [id, a] = read(0)
                    const [ok, b] = read(a)
                    const [data] = read(b)
                    sounds.get(id.toString('utf8'))?.({ok: ok.toString('utf8') === '1', data: Buffer.from(data)})
                    sounds.delete(id.toString('utf8'))
                } else if (kind === EXPORTED) {
                    const read = at => [body.subarray(at + 4, at + 4 + body.readUInt32LE(at)), at + 4 + body.readUInt32LE(at)]
                    const [id, a] = read(0)
                    const [ok, b] = read(a)
                    const [data, c] = read(b)
                    const [notes, d] = read(c)
                    // Then each texture written with it: its path, its bytes.
                    const textures = []
                    for (let at = d; at < body.length;) {
                        const [p, e] = read(at)
                        const [b, f] = read(e)
                        textures.push({path: p.toString('utf8'), data: Buffer.from(b)})
                        at = f
                    }
                    exports.get(id.toString('utf8'))?.({ok: ok.toString('utf8') === '1', data: Buffer.from(data), notes: JSON.parse(notes.toString('utf8') || '[]'), textures})
                    exports.delete(id.toString('utf8'))
                } else if (kind === EDITED) {
                    const read = at => [body.toString('utf8', at + 4, at + 4 + body.readUInt32LE(at)), at + 4 + body.readUInt32LE(at)]
                    const [id, a] = read(0)
                    const [ok, b] = read(a)
                    const [text, c] = read(b)
                    const [said] = read(c)
                    edits.get(id)?.({ok: ok === '1', text, said: JSON.parse(said || '[]')})
                    edits.delete(id)
                } else if (kind === INFO) {
                    const idLen = body.readUInt32LE(0)
                    const id = body.toString('utf8', 4, 4 + idLen)
                    const at = 4 + idLen
                    const json = body.toString('utf8', at + 4, at + 4 + body.readUInt32LE(at))
                    answering = {view: byId.get(id), info: JSON.parse(json)}
                    byId.delete(id)
                } else if (kind === OBJECTS && answering) {
                    const {view, info} = answering
                    answering = null
                    // A model asked for apart from a view (the storage explorer's thumbnails).
                    if (typeof view === 'function') view(info, new Uint8Array(body))
                    else if (view && !view.disposed) {
                        view.info = info
                        view.panel.webview.postMessage({type: 'view', info, body: new Uint8Array(body)})
                    }
                }
            }
        })
        if (outside) tellOutside()
        child.stderr.on('data', d => console.error(`wc3 model: ${d}`))
        const gone = () => {
            child = null
            pending = Buffer.alloc(0)
        }
        child.on('exit', gone)
        child.on('error', e => {
            gone()
            window.showErrorMessage(`WC3: can't start the model viewer (${binary}): ${e.message}`)
        })
        return child
    }

    /** The game the files in no project are read with (the Game line): undefined till the first such view. @type {string | null | undefined} */
    let outside
    const tellOutside = () => child?.stdin.write(frame(OUTSIDE, outside ?? ''))
    const inNoProject = view => manifestOf(pathOf(view.document.uri)) === null

    /** The Game line of `to`'s pages: the games known, each with its version, the one now. */
    async function showGames(to) {
        const known = await games.known()
        if (outside && !known.includes(outside)) known.unshift(outside)
        const list = (await games.check(known)).map(c => ({folder: c.folder, name: path.basename(c.folder), version: versionOf(c)}))
        for (const view of to) if (!view.disposed) view.panel.webview.postMessage({type: 'games', list, current: outside})
    }

    /** `game` from here on for the files in no project: their views drawn again. */
    function setOutside(game) {
        if (game === outside) return
        outside = game
        tellOutside()
        const mine = [...views.values()].filter(inNoProject)
        mine.forEach(ask)
        showGames(mine).catch(e => console.error(`wc3 game: ${e.message}`))
    }

    /** Asks for `view`'s model as its text is now. */
    function ask(view) {
        const id = String(++next)
        byId.set(id, view)
        process().stdin.write(frame(VIEW, id, pathOf(view.document.uri), String(view.sequence), String(CAP), Buffer.from(view.document.getText(), 'utf8'), view.at === null || view.at === undefined ? '' : String(view.at), view.tileset ?? '', JSON.stringify(view.layers ?? []), view.graphics ?? ''))
    }

    /**
     * A model's texture `name` opened: the file the process finds by it
     * (the map's own, or one beside the model), else the game's, read-only.
     */
    async function openTexture(uri, name) {
        const game = uri.scheme === GAME_SCHEME ? gameFileOf(uri) : null
        const manifest = manifestOf(pathOf(uri))
        const root = game?.root || path.dirname(manifest || pathOf(uri))
        const [ok, data, own] = await request(READ, game ? path.join(root, 'wc3.bni') : pathOf(uri), game?.graphics ?? '', name, '')
        if (ok?.toString() !== '1') throw new Error(manifest || outside ? data?.toString() : 'not beside the model, and no game chosen to look in (the Game line over it)')
        if (own?.length) return commands.executeCommand('vscode.open', fileUri(own.toString()), {preview: false})
        return commands.executeCommand('wc3.storage.openFile', {root, graphics: game?.graphics ?? '', name})
    }

    /** A view's page's message (an editor's, or a page of the previews' host). */
    async function handle(view, msg) {
        const {panel, document} = view
        if (msg.type === 'ready') {
            if (inNoProject(view)) {
                // The last chosen, else the first known.
                if (outside === undefined) outside = (await games.known())[0] ?? null
                tellOutside()
                showGames([view]).catch(e => console.error(`wc3 game: ${e.message}`))
            }
            ask(view)
        } else if (msg.type === 'game') {
            // Chosen in the Game line: from its list, or a folder browsed to.
            const game = msg.folder ?? await games.browse()
            if (msg.folder) await games.remember(msg.folder)
            if (game) setOutside(game)
        } else if (msg.type === 'sequence') {
            view.sequence = msg.index
            view.at = null
            ask(view)
        } else if (msg.type === 'export') {
            const r = await exportModel(view, msg.format)
            if (r) panel.webview.postMessage({type: 'exported', ...r})
        } else if (msg.type === 'sound') {
            const id = String(++next)
            const r = await new Promise(resolve => {
                sounds.set(id, resolve)
                process().stdin.write(frame(SOUND, id, pathOf(view.document.uri), msg.path))
            })
            panel.webview.postMessage(r.ok ? {type: 'soundData', path: msg.path, ok: true, bytes: new Uint8Array(r.data)} : {type: 'soundData', path: msg.path, ok: false, error: r.data.toString('utf8')})
        } else if (msg.type === 'framesStart') {
            // Where the frames go: a folder (or the tests' own).
            let dir = msg.to
            if (!dir) {
                const picked = await window.showOpenDialog({canSelectFolders: true, canSelectFiles: false, defaultUri: Uri.file(path.dirname(pathOf(document.uri))), openLabel: 'Write the frames here'})
                dir = picked?.[0]?.fsPath
            }
            if (!dir) return
            view.frames = {dir, name: msg.name, options: msg.options, list: [], still: !!view.framesStill}
            panel.webview.postMessage({type: 'framesGo', options: msg.options})
        } else if (msg.type === 'framesFrame') {
            view.frames?.list.push(msg)
        } else if (msg.type === 'framesEnd') {
            const f = view.frames
            view.frames = null
            if (!f || msg.error) {
                panel.webview.postMessage({type: 'framesDone', ok: false, error: msg.error ?? 'no frames'})
                view.framesResolve?.({ok: false, error: msg.error ?? 'no frames'})
                view.framesResolve = null
                return
            }
            const o = f.options
            const id = String(++next)
            const frames = f.list.map(x => {
                const head = Buffer.alloc(8)
                head.writeUInt32LE(x.width, 0)
                head.writeUInt32LE(x.height, 4)
                return Buffer.concat([head, Buffer.from(x.rgba.buffer ?? x.rgba, x.rgba.byteOffset ?? 0, x.rgba.byteLength ?? x.rgba.length)])
            })
            const r = await pack(id, f.name, o.format, String(o.fps), o.crop ? '1' : '0', String(o.angles), String(o.quality ?? 1), ...frames)
            if (!r.ok) {
                panel.webview.postMessage({type: 'framesDone', ok: false, error: r.error})
                view.framesResolve?.({ok: false, error: r.error})
                view.framesResolve = null
                return
            }
            const written = []
            for (const file of r.files) {
                const at = path.join(f.dir, file.name)
                await workspace.fs.writeFile(Uri.file(at), file.data)
                written.push(at)
            }
            // One of a WebP's frames alone too (a preview's still), when asked.
            const one = f.still && f.list.find(x => x.webp)?.webp
            if (one) {
                const at = path.join(f.dir, `${f.name}_still.webp`)
                fs.writeFileSync(at, Buffer.from(one.buffer ?? one, one.byteOffset ?? 0, one.byteLength ?? one.length))
                written.push(at)
            }
            // Whether anything moves (every frame the first's: a still).
            const px = x => Buffer.from(x.rgba.buffer ?? x.rgba, x.rgba.byteOffset ?? 0, x.rgba.byteLength ?? x.rgba.length)
            const first = f.list[0] && px(f.list[0])
            const moving = f.list.some(x => !px(x).equals(first))
            view.framesWritten = written
            const done = {type: 'framesDone', ok: true, files: written, frames: f.list.length, moving, notes: r.notes}
            panel.webview.postMessage(done)
            view.framesResolve?.(done)
            view.framesResolve = null
        } else if (msg.type === 'graphics') {
            view.graphics = msg.graphics
            ask(view)
        } else if (msg.type === 'layers') {
            view.layers = msg.layers
            ask(view)
        } else if (msg.type === 'tileset') {
            view.tileset = msg.letter
            ask(view)
        } else if (msg.type === 'at') {
            // Still: the frame exactly; playing: the animation.
            if (view.at !== msg.frame || msg.again) {
                view.at = msg.frame
                ask(view)
            }
        } else if (msg.type === 'openText') {
            await window.showTextDocument(document, {viewColumn: panel.viewColumn, preview: false})
        } else if (msg.type === 'rendered') {
            view.rendered = msg
        } else if (msg.type === 'sanityModel') {
            // The sanity test's: the text as it is now, as MDX (the
            // test's MDL reader is older than ours); not a model: the text.
            const id = String(++next)
            const answer = await new Promise(resolve => {
                exports.set(id, resolve)
                process().stdin.write(frame(EXPORT, id, pathOf(document.uri), 'mdx', Buffer.from(document.getText(), 'utf8'), ''))
            })
            panel.webview.postMessage(answer.ok ? {type: 'sanityModel', bytes: new Uint8Array(answer.data)} : {type: 'sanityModel', text: document.getText()})
        } else if (msg.type === 'openTexture') {
            openTexture(document.uri, msg.name).then(undefined, e => window.showErrorMessage(`WC3: ${msg.name}: ${e?.message ?? e}`))
        } else if (msg.type === 'edit') {
            const r = await edit(view, msg.ops).catch(e => ({ok: false, error: String(e?.message ?? e)}))
            view.lastEdit = r
            panel.webview.postMessage({type: 'edited', ok: r.ok, said: r.said ?? [], error: r.error ?? ''})
        }
    }

    /**
     * The previews' host (`wc3.model.previewHost`, warraft.js's model
     * previews): one panel showing only its progress (what the caller
     * sends: `progress(state)`), the viewers drawing out of sight under
     * it, each `model.js` in a frame of its own as an editor's page (its
     * messages through the panel, `handle`d as an editor's). `open(root,
     * name, dress)`: the game's model `name` of the project at `root` (in
     * the textures `dress`, previews.js `dressed`; a
     * `wc3game:` file, its textures the game's) in a new viewer, its view
     * (`views`' by its URI: `wc3.model.frames` draws it); `openFile(file,
     * root)`: a model on disk so (its textures beside it, the game's that
     * project's; no `root`: the Game line's); `close(view)`. Read with the
     * project's game alone (`viewer::drawn_with`): its map's files aren't
     * the game's.
     * `ask({text, detail, button?, log?})`: that shown in place of the progress.
     * `onUi(f)`: the panel's buttons (`pause`, `stop`, `ask`'s: `ask`);
     * `onClose(f)`.
     */
    function previewHost(title) {
        const panel = window.createWebviewPanel('wc3Previews', title, {viewColumn: ViewColumn.Beside, preserveFocus: true}, {enableScripts: true, retainContextWhenHidden: true, localResourceRoots: [media]})
        const {webview} = panel
        const nonce = nonceOf()
        const asset = name => webview.asWebviewUri(Uri.joinPath(media, name))
        const csp = `default-src 'none'; style-src ${webview.cspSource} 'unsafe-inline'; font-src ${webview.cspSource}; img-src data: blob:; media-src blob: data:; frame-src 'self' about: data:; script-src 'nonce-${nonce}'`
        // A viewer's page: the editor's, its VS Code API the panel's (by
        // its id), its scripts and styles in it (a frame of the page's own
        // isn't served the webview's files); no sanity test.
        const inline = file => fs.readFileSync(path.join(pathOf(media), file), 'utf8').replace(/<\/(script|style)/gi, '<\\/$1')
        const scripts = ['kit.js', 'editor/protocol.js', 'editor/camera.js', 'gestures.js', 'editor/light.js', 'editor/particles.js', 'editor/objects.js', 'model.js']
        const page = `<!doctype html><html><head><meta charset="utf-8">
<meta http-equiv="Content-Security-Policy" content="${csp}">
<script nonce="${nonce}">window.acquireVsCodeApi = () => ({postMessage: m => parent.fromFrame(__FRAME_ID__, m), getState: () => null, setState: () => {}})
window.addEventListener('error', e => parent.fromFrame(__FRAME_ID__, {type: 'pageError', error: String(e.message)}))</script>
<style>${inline('kit.css')}${inline('model.css')}</style>
</head><body>${viewerBody(asset, nonce).replace(/<script[^>]*src=[^>]*><\/script>\s*/g, '')}
${scripts.map(f => `<script nonce="${nonce}">${inline(f)}</script>`).join('\n')}</body></html>`
        webview.html = `<!doctype html><html><head><meta charset="utf-8">
<meta http-equiv="Content-Security-Policy" content="${csp}">
${kitHead(webview, context.extensionUri, nonce)}
<style>
body { margin: 0; overflow: hidden; }
#frames { position: fixed; left: 0; top: 0; }
#frames iframe { position: absolute; left: 0; top: 0; width: 640px; height: 640px; border: 0; }
#ui { position: fixed; inset: 0; z-index: 1; overflow: auto; padding: 16px 20px; background: var(--vscode-editor-background); color: var(--vscode-foreground); font-family: var(--vscode-font-family); }
#ui h2 { margin: 0 0 8px; font-weight: 600; }
.stats { display: flex; flex-wrap: wrap; gap: 6px 20px; margin: 8px 0; }
.stats b { font-variant-numeric: tabular-nums; }
.dim { opacity: .7; }
.bar { height: 6px; background: var(--vscode-progressBar-background); opacity: .25; border-radius: 3px; overflow: hidden; margin: 8px 0; }
.bar > i { display: block; height: 100%; background: var(--vscode-progressBar-background); opacity: 1; }
.now { margin: 8px 0; font-family: var(--vscode-editor-font-family); font-size: 12px; }
.made { display: flex; flex-wrap: wrap; gap: 6px; margin-top: 10px; }
.made img { width: 64px; height: 64px; background: var(--vscode-editorWidget-background); border-radius: 4px; }
.log { margin-top: 10px; font-family: var(--vscode-editor-font-family); font-size: 12px; white-space: pre-wrap; }
button { margin-right: 6px; }
</style></head><body>
<div id="frames"></div>
<div id="ui"><h2>${title}</h2><div id="state" class="dim">Starting…</div></div>
<script nonce="${nonce}">
(() => {
    const vscode = acquireVsCodeApi()
    const PAGE = ${JSON.stringify(page).replace(/<\//g, '<\\/')}
    window.fromFrame = (id, m) => vscode.postMessage({type: 'frame', id, msg: m})
    const frames = new Map()
    const box = document.getElementById('frames')
    const ui = document.getElementById('ui')
    const made = []
    const esc = s => String(s).replace(/[&<>]/g, c => ({'&': '&amp;', '<': '&lt;', '>': '&gt;'})[c])
    function draw(p) {
        if (p.still) made.unshift(p.still)
        made.length = Math.min(made.length, 40)
        const all = p.made + p.failed
        ui.innerHTML = '<h2>${title}</h2>'
            + '<div class="stats"><span>made <b>' + p.made + '</b></span><span>not <b>' + p.failed + '</b></span><span>at once <b>' + p.n + '</b> of ' + p.max + '</span><span><b>' + p.rate.toFixed(1) + '</b> a minute</span>' + (p.left !== null ? '<span>left on the site <b>' + p.left + '</b></span>' : '') + '</div>'
            + (p.left ? '<div class="bar"><i style="width:' + Math.min(100, all / (all + p.left) * 100) + '%"></i></div>' : '')
            + '<div><button id="pause">' + (p.paused ? 'Go on' : 'Pause') + '</button><button id="stop">' + (p.done ? 'Done' : 'Stop') + '</button> <span class="dim">' + esc(p.state) + '</span></div>'
            + '<div class="now">' + p.now.map(esc).join('<br>') + '</div>'
            + '<div class="dim">Keep this panel in sight (another group or window is fine): hidden behind a tab, VS Code slows it down.</div>'
            + '<div class="made">' + made.map(u => '<img src="' + u + '">').join('') + '</div>'
            + '<div class="log">' + p.log.map(esc).join('\\n') + '</div>'
        document.getElementById('pause').onclick = () => vscode.postMessage({type: 'ui', action: 'pause'})
        document.getElementById('stop').onclick = () => vscode.postMessage({type: 'ui', action: 'stop'})
    }
    window.addEventListener('message', e => {
        const d = e.data
        if (d.type === 'open') {
            const f = document.createElement('iframe')
            f.srcdoc = PAGE.replace('__FRAME_ID__', JSON.stringify(d.id))
            frames.set(d.id, f)
            box.append(f)
        } else if (d.type === 'close') {
            frames.get(d.id)?.remove()
            frames.delete(d.id)
        } else if (d.type === 'to') frames.get(d.id)?.contentWindow?.postMessage(d.msg, '*')
        else if (d.type === 'progress') draw(d)
        else if (d.type === 'ask') {
            ui.innerHTML = '<h2>' + esc(d.text) + '</h2><p class="dim">' + esc(d.detail) + '</p>' + (d.button ? '<button id="ask">' + esc(d.button) + '</button>' : '') + '<div class="log">' + (d.log ?? []).map(esc).join('\\n') + '</div>'
            const b = document.getElementById('ask')
            if (b) b.onclick = () => vscode.postMessage({type: 'ui', action: 'ask'})
        }
    })
})()
</script></body></html>`
        const mine = new Map()
        let next = 0
        let onUi = () => {}
        let onClose = () => {}
        webview.onDidReceiveMessage(m => {
            if (m.type === 'frame') {
                const view = mine.get(m.id)
                if (view && !view.disposed) handle(view, m.msg)
            } else if (m.type === 'ui') onUi(m.action)
        })
        panel.onDidDispose(() => {
            for (const view of mine.values()) close(view)
            onClose()
        })
        function close(view) {
            view.disposed = true
            mine.delete(view.hostId)
            views.delete(view.document.uri.toString())
            webview.postMessage({type: 'close', id: view.hostId}).then(undefined, () => {})
        }
        /** A viewer of the model `uri` (its text `text`) opened under the panel. */
        async function viewOf(uri, text, root) {
                const id = ++next
                const view = {
                    hostId: id,
                    document: {uri, getText: () => text},
                    panel: {webview: {postMessage: msg => webview.postMessage({type: 'to', id, msg})}, viewColumn: undefined},
                    sequence: -1, info: null, rendered: null, disposed: false,
                    graphics: root && `game:${root}`,
                }
                mine.set(id, view)
                views.set(uri.toString(), view)
                await webview.postMessage({type: 'open', id})
                return view
        }
        return {
            async open(root, name, dress) {
                const [ok, data] = await request(READ, path.join(root, 'wc3.bni'), `game:${root}`, name, 'mdl')
                if (ok?.toString() !== '1') throw new Error(data?.toString() || `${name}: not read`)
                const [uri, text] = [gameUri(root, '', name), data.toString('utf8')]
                // (Of an address of its own: one model in two dresses may be drawn at once.)
                return dress?.length ? viewOf(uri.with({fragment: `dress-${next}`}), dressed(text, dress), root) : viewOf(uri, text, root)
            },
            async openFile(file, root) {
                const uri = modelUri(file)
                return viewOf(uri, Buffer.from(await workspace.fs.readFile(uri)).toString('utf8'), root)
            },
            close,
            progress: state => webview.postMessage({type: 'progress', ...state}),
            ask: what => webview.postMessage({type: 'ask', ...what}),
            onUi: f => (onUi = f),
            onClose: f => (onClose = f),
            dispose: () => panel.dispose(),
        }
    }

    /** The viewer page's body: its bars, panels, view and scripts (`asset`: a file of `webview/` as the page reaches it). */
    function viewerBody(asset, nonce) {
        return `<div class="bar" id="game-line" hidden><label title="The game's folder
The model is in no project (wc3.bni): the game's textures and sounds it names are read from here. Remembered, for every such model">Game <select id="game"></select></label><button id="game-browse" title="Another folder: Warcraft III or Reforged"><i class="fa-solid fa-folder-open"></i> Choose Folder…</button></div>
<div class="bar title"><span id="name"></span><span id="about"></span></div>
<div class="bar">
<select id="sequence" title="The animation"></select>
<button id="play" title="Play or pause"><i class="fa-solid fa-pause"></i></button>
<select id="team" title="The player's colour"></select>
<button id="frame" title="All of it in view (or a double click)"><i class="fa-solid fa-expand"></i></button>
<button id="edit" title="Edit: the model as its file has it, its vertices and bones shown"><i class="fa-solid fa-pen"></i></button>
<button id="animate" title="Animate: an animation at a frame, its bones' keys set there"><i class="fa-solid fa-film"></i></button>
<span class="tools"><button id="tool-select" title="Pick vertices (Q): drag a box; Shift adds, Alt takes off"><i class="fa-solid fa-arrow-pointer"></i></button><button id="tool-move" title="Move them (W): drag"><i class="fa-solid fa-arrows-up-down-left-right"></i></button><button id="tool-rotate" title="Turn them about the view (E): drag"><i class="fa-solid fa-rotate"></i></button><button id="tool-scale" title="Scale them (R): drag up or down"><i class="fa-solid fa-maximize"></i></button></span>
<span class="spacer"></span>
<button id="layers-open" title="Animations played over the one shown: each its weight, on a bone and what's under it"><i class="fa-solid fa-layer-group"></i></button>
<button id="view-open" title="What the view shows, its light, how fast it plays"><i class="fa-solid fa-eye"></i></button>
<button id="sequences-open" title="The animations: each its name, frames, looping, speed, rarity; one added empty or copied (its keys with it), one deleted"><i class="fa-solid fa-film"></i></button>
<button id="particles-open" title="Particle and ribbon emitters, lights, attachment points, cameras (PRE2, RIBB, LITE, ATCH, CAMS): each its fields, a new one"><i class="fa-solid fa-fire"></i></button>
<button id="materials-open" title="Materials: the geosets', their layers, the texture animations"><i class="fa-solid fa-palette"></i></button>
<button id="textures-open" title="Textures: each its picture, file, wraps; opened"><i class="fa-solid fa-image"></i></button>
<button id="sanity-open" title="Sanity test: what's wrong in the model, or unused (mdx-m3-viewer's)"><i class="fa-solid fa-stethoscope"></i></button>
<span class="menu"><button id="export-open" title="Save it for other tools, or for the classic game"><i class="fa-solid fa-file-export"></i></button><span id="export-menu" hidden><button id="export-gltf" title="A glTF binary: Blender, three.js, any glTF viewer">glTF (.glb)…</button><button id="export-classic" title="A Reforged model as the classic game reads it (version 800), its textures beside it as BLP">Classic MDX…</button><button id="export-reforged" title="A classic model in Reforged's format (1100), as Blizzard keeps its classic models there">Reforged MDX…</button></span></span>
<button id="frames-open" title="Frames
The animation recorded inside a frame you set over the view: an animated WebP with its transparency (or PNGs, a sheet, a GIF), for previews" data-hotkey="Shift+R"><i class="fa-solid fa-video"></i></button>
<button id="text" title="The model's text (MDL)"><i class="fa-solid fa-file-lines"></i></button>
</div>
<div id="layers" hidden></div>
<div id="frames-options" hidden>
<span class="dim">Set the frame over the view: drag it, its edges and corners; turn the model outside it</span>
<label title="As what: an animated WebP keeps its transparency">As <select id="frames-format"><option value="webp" selected>Animated WebP</option><option value="png">PNGs</option><option value="sheet">A sheet</option><option value="gif">A GIF</option></select></label>
<label title="Frames a second">FPS <input type="number" id="frames-fps" min="1" max="60" value="15"></label>
<label title="The frame's pixels on the screen (a Retina screen's: twice its points) times this: sharper, bigger files">Scale <select id="frames-scale"><option selected>1</option><option>2</option><option>3</option><option>4</option></select></label>
<label title="WebP: lossless, or smaller (its transparency kept either way)">Quality <select id="frames-quality"><option value="1">Lossless</option><option value="0.9" selected>90%</option><option value="0.75">75%</option></select></label>
<label title="Round the model, one after another (a sheet's rows; a WebP each)">Angles <select id="frames-angles"><option>1</option><option>4</option><option>8</option></select></label>
<label title="No background: what's drawn alone"><input type="checkbox" id="frames-transparent" checked>Transparent</label>
<span id="frames-px" class="dim"></span>
<button id="frames-go" title="Record
The animation from its start, inside the frame; where to write it asked" data-hotkey="Ctrl+Enter"><i class="fa-solid fa-circle-dot"></i></button>
<span id="frames-said"></span>
</div>
<div id="view-options" hidden>
<label><input type="checkbox" id="show-grid">Grid</label>
<label><input type="checkbox" id="show-particles">Particles</label>
<label><input type="checkbox" id="show-bones">Bones</label>
<label><input type="checkbox" id="show-attachments">Attachments</label>
<label><input type="checkbox" id="show-events">Events</label>
<label><input type="checkbox" id="show-collisions">Collision shapes</label>
<label>Camera <select id="camera"></select></label>
<label>Speed <select id="speed"><option value="0.1">×0.1</option><option value="0.25">×0.25</option><option value="0.5">×0.5</option><option value="1">×1</option><option value="1.5">×1.5</option><option value="2">×2</option></select></label>
<label title="A non-looping animation (an attack, a death) played round rather than held at its end"><input type="checkbox" id="show-loopAll">Loop all</label>
<label title="The events' sounds (the game's AnimSounds), as the animation passes them"><input type="checkbox" id="show-sounds">Sounds</label>
<label title="Their volume"><i class="fa-solid fa-volume-high"></i> <input type="range" id="volume" min="0" max="1" step="0.05"></label>
<label title="The game's light of the day for things on a tileset, rather than the view's own"><input type="checkbox" id="show-gameLight">Game light</label>
<label title="The model as this file has it, or the game's model of its name (Units\\Human\\Footman\\Footman.mdx) of its SD or HD files, as Reforged's graphics setting has it">Graphics <select id="graphics"><option value="">This file</option><option value="sd">Game's SD</option><option value="hd">Game's HD</option></select></label>
<label title="The tileset: its light of the day, and its trees' and cliffs' textures (a tree's, a cliff's replaceable one)">Tileset <select id="tileset"></select></label>
<label title="The time of day"><i class="fa-solid fa-clock"></i> <input type="range" id="hours" min="0" max="24" step="0.25" value="12"></label>
<label title="The day going round"><input type="checkbox" id="show-cycle">Day and night</label>
</div>
<div id="error" hidden></div>
<div id="game-shown" hidden></div>
<div class="panel"><span id="picked"></span>
<button id="do-all" title="Every one (Ctrl+A)">All</button><button id="do-none" title="None (Escape)">None</button>
<span class="edit-only"><button id="pick-bones" title="Pick bones, not vertices (B)"><i class="fa-solid fa-bone"></i></button></span>
<span class="vertex-only"><button id="do-delete" title="Delete them and their triangles (Delete)"><i class="fa-solid fa-trash"></i></button>
<button id="do-split" title="Their triangles into a geoset of their own">Split off</button>
<button id="do-team" title="Team colour under their triangles">Team colour</button>
<button id="do-normals" title="Their geosets' normals made again">Normals</button>
<button id="do-flip" title="Their geosets turned inside out">Flip</button>
<label>Bone <select id="rig-bone"></select></label><button id="do-rig" title="Give them to this bone">Rig</button></span>
<span class="edit-only"><input id="bone-name" placeholder="Bone_New" title="The new bone's name" size="10"><button id="do-add-bone" title="A bone at the picked vertices' middle, under the bone picked">Add bone</button>
<label>Parent <select id="parent-bone"></select></label><button id="do-parent" title="The picked bones under this one">Set</button><button id="do-delete-bones" title="The picked bones deleted: what's under them under their parents, their vertices their parents', the nodes after them renumbered"><i class="fa-solid fa-trash"></i></button></span>
<span class="anim-only"><input id="timeline" type="range" title="The frame (Left, Right)"><span id="frame-at"></span>
<button id="do-key-delete" title="The picked bones' keys at this frame deleted (Delete)">Delete keys</button></span>
<span id="said"></span></div>
<div class="view"><canvas id="view"></canvas><div id="frame-box" hidden><span data-h="move"></span><span data-h="n"></span><span data-h="s"></span><span data-h="e"></span><span data-h="w"></span><span data-h="ne"></span><span data-h="nw"></span><span data-h="se"></span><span data-h="sw"></span></div><div id="labels"></div><div id="box" hidden></div><div id="sequences" class="side" hidden></div><div id="particles" hidden></div><div id="materials" class="side-panel"></div><div id="textures" class="side-panel"></div><div id="sanity" class="side-panel"></div></div>
<script nonce="${nonce}" src="${asset('editor/protocol.js')}"></script>
<script nonce="${nonce}" src="${asset('editor/camera.js')}"></script>
<script nonce="${nonce}" src="${asset('gestures.js')}"></script>
<script nonce="${nonce}" src="${asset('editor/light.js')}"></script>
<script nonce="${nonce}" src="${asset('editor/particles.js')}"></script>
<script nonce="${nonce}" src="${asset('editor/objects.js')}"></script>
<script nonce="${nonce}" src="${asset('sanity/sanity.js')}"></script>
<script nonce="${nonce}" src="${asset('model.js')}"></script>
`
    }

    const provider = {
        resolveCustomTextEditor(document, panel) {
            const {webview} = panel
            webview.options = {enableScripts: true, localResourceRoots: [media]}
            const nonce = nonceOf()
            const asset = name => webview.asWebviewUri(Uri.joinPath(media, name))
            webview.html = `<!doctype html><html><head><meta charset="utf-8">
<meta name="wc3-scroll" content="${workspace.getConfiguration('wc3').get('view.scroll', 'auto')}">
<meta http-equiv="Content-Security-Policy" content="default-src 'none'; style-src ${webview.cspSource} 'unsafe-inline'; font-src ${webview.cspSource}; media-src blob: data:; script-src 'nonce-${nonce}'">
${kitHead(webview, context.extensionUri, nonce)}
<link rel="stylesheet" href="${asset('fontawesome/fontawesome.min.css')}">
<style>
@font-face { font-family: "Font Awesome 6 Free"; font-style: normal; font-weight: 900; font-display: block; src: url("${asset('fontawesome/fa-solid-900.woff2')}") format("woff2"); }
.fa-solid { font-family: "Font Awesome 6 Free"; font-weight: 900; }
</style>
<link rel="stylesheet" href="${asset('model.css')}">
</head><body>
${viewerBody(asset, nonce)}</body></html>`
            const view = {document, panel, sequence: -1, info: null, rendered: null, disposed: false}
            views.set(document.uri.toString(), view)
            let timer = null
            const changed = workspace.onDidChangeTextDocument(e => {
                if (e.document !== document) return
                clearTimeout(timer)
                timer = setTimeout(() => ask(view), 300)
            })
            takeDrops(webview, () => pathOf(document.uri))
            webview.onDidReceiveMessage(msg => handle(view, msg))
            panel.onDidDispose(() => {
                view.disposed = true
                clearTimeout(timer)
                changed.dispose()
                views.delete(document.uri.toString())
            })
        },
    }
    context.subscriptions.push(
        // One chosen elsewhere (Test Map, a new project) is the last chosen here too.
        games.onChange(game => outside !== undefined && setOutside(game)),
        window.registerCustomEditorProvider('wc3.model', provider, {supportsMultipleEditorsPerDocument: true, webviewOptions: {retainContextWhenHidden: true}}),
        // A model's text (or a .mdl) in the viewer.
        commands.registerCommand('wc3.model.open', uri => {
            const file = uri instanceof Uri ? uri : window.activeTextEditor?.document.uri
            if (!file) return
            return commands.executeCommand('vscode.openWith', modelUri(pathOf(file)), 'wc3.model')
        }),
        // For the tests: what the page's mouse and panel do (`webview/model.js`'s `test`).
        commands.registerCommand('wc3.model.test', ({uri, ...what}) => {
            const view = views.get(uri)
            if (!view) return false
            view.panel.webview.postMessage({type: 'test', ...what})
            return true
        }),
        // For the tests: an export without a dialog (`{uri, format, to}`).
        commands.registerCommand('wc3.model.export', async ({uri, format, to}) => {
            const view = views.get(uri)
            return view ? exportModel(view, format, to) : null
        }),
        // A script's frames (a preview: `{uri, square, frames, show,
        // camera, to, name, still}`, `webview/model.js`'s `test`): what was
        // written, once it is (`{ok, files, frames}` or `{ok: false, error}`);
        // null when the model isn't open.
        commands.registerCommand('wc3.model.frames', ({uri, still, ...what}) => {
            const view = views.get(uri)
            if (!view) return null
            return new Promise(resolve => {
                view.framesStill = !!still
                // Not drawn in 2 minutes: given up (a page that never answers).
                const late = setTimeout(() => {
                    view.framesResolve = null
                    resolve({ok: false, late: true, error: 'no frames in 2 minutes'})
                }, 120000)
                view.framesResolve = r => {
                    clearTimeout(late)
                    resolve(r)
                }
                view.panel.webview.postMessage({type: 'test', fit: true, ...what})
            })
        }),
        // The previews' host (see `previewHost`): warraft.js's.
        commands.registerCommand('wc3.model.previewHost', title => previewHost(title ?? 'WC3: Model previews')),
        // For the tests: another animation, as the page's list picks it.
        commands.registerCommand('wc3.model.sequence', ({uri, index}) => {
            const view = views.get(uri)
            if (!view) return false
            view.sequence = index
            ask(view)
            return true
        }),
        {dispose: () => [child, ...packing].forEach(p => p?.kill())},
    )
    views.storage = {request, viewModel, LIST, READ, THUMB}
    return views
}

module.exports = {registerModelViewer}
