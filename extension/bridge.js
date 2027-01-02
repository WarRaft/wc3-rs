'use strict'

/**
 * The extension's own work for the MCP server, which has no screen: a
 * local socket (a named pipe on Windows) the MCP server's tools ask
 * through. Its address is in the MCP server's environment when VS Code
 * starts it (`WC3_BRIDGE`), and in `bridge.json` in the extension's
 * global storage for one started otherwise (the window that started
 * last). A request is a line of JSON, its answer a line of JSON
 * (`{error}` when it fails).
 *
 * - `frames`: a model's animation recorded as the model viewer's Frames
 *   records it (`webview/model.js`): the model opened in the viewer
 *   beside, without the focus, its animation, the camera round it and
 *   above it, the frame over the view, then closed again.
 * - `preview`: a model's preview for WarRaft (previews.js, as the command
 *   "Make model previews" draws it): `{path}` a model on disk (its
 *   textures beside it; `project?`: the game's are its), `{project,
 *   gamepath, dress?}` the game's of a project (in the textures `dress`,
 *   previews.js `dressed`), of its game alone, nothing of its map's;
 *   `turn?` degrees round it from its front (said back in the answer);
 *   drawn out of sight (a panel "WC3: previews" beside, kept for the
 *   next), `{still, animation}` written in `out` (named `name`).
 * - `preview.drawer`: the versions it draws previews by (previews.js
 *   `DRAWER`), said to the site before its queue is drawn.
 * - `editor.do`: `{project, commands}` the World Editor's commands (MCP
 *   `editor_do`, the editor's `commands.rs`) run in the editor open on the
 *   project, the page showing what they change: `{answers}` (JSON text);
 *   `{open: false}` when none is open (the MCP server runs them itself).
 * - `ui.start`, `ui.frames`, `ui.set`, `ui.undo`, `ui.select`, `ui.code`,
 *   `ui.shot`, `ui.click`: Edit UI's session (ui-editor.js): the game
 *   started with it (answered once the map's interface is there), its
 *   frames, a change made in the game, undone, a frame lit in the layers
 *   view, the code of the changes, the game's picture (a BMP written to
 *   `to`), its mouse and keys. A frame is named as `UiEditor.find` takes
 *   it: its id, its name, an origin frame, a script's way to it.
 */

const fs = require('fs')
const net = require('net')
const os = require('os')
const path = require('path')
const {window, commands, Uri, ViewColumn} = require('vscode')
const {modelUri, pathOf} = require('./uris')
const {handleOf} = require('./ui-editor')

const sleep = ms => new Promise(r => setTimeout(r, ms))

/** Waits for `what` to be truthy (and gives it back), or fails saying `why`. */
async function until(what, why, ms) {
    const end = Date.now() + ms
    for (;;) {
        const v = await what()
        if (v) return v
        if (Date.now() > end) throw new Error(`timed out: ${typeof why === 'function' ? why() : why}`)
        await sleep(100)
    }
}

/** This window's socket: by its process. */
function bridgeAddress() {
    return process.platform === 'win32' ? `\\\\.\\pipe\\wc3-bridge-${process.pid}` : path.join(os.tmpdir(), `wc3-bridge-${process.pid}.sock`)
}

/**
 * @param {import('vscode').ExtensionContext} context
 * @param {{modelViews: Map<string, any>, uiEditor: import('./ui-editor').UiEditor, worldEditors: any}} deps
 * @returns {string} the socket's address
 */
function registerBridge(context, {modelViews, uiEditor, worldEditors}) {
    const address = bridgeAddress()

    /** `frames` (see the header). */
    const frames = async req => {
        const file = path.resolve(req.path ?? '')
        if (!/\.(mdx|mdl)$/i.test(file) || !fs.existsSync(file)) throw new Error(`${req.path}: no model (.mdx, .mdl) there`)
        const out = path.resolve(req.out ?? path.dirname(file))
        fs.mkdirSync(out, {recursive: true})
        const uri = modelUri(file)
        const key = uri.toString()
        const opened = !modelViews.has(key)
        await commands.executeCommand('vscode.openWith', uri, 'wc3.model', {viewColumn: ViewColumn.Beside, preserveFocus: true, preview: false})
        try {
            const view = await until(() => modelViews.get(key)?.rendered?.sequences?.length && modelViews.get(key), 'the model drawn', 60000)
            if (view.rendered.error) throw new Error(view.rendered.error)
            const names = view.rendered.sequences
            const wanted = req.sequence ?? 'stand'
            const index = typeof wanted === 'number' ? wanted : names.findIndex(n => n.toLowerCase() === String(wanted).toLowerCase()) >= 0 ? names.findIndex(n => n.toLowerCase() === String(wanted).toLowerCase()) : names.findIndex(n => n.toLowerCase().startsWith(String(wanted).toLowerCase()))
            if (index < 0 || index >= names.length) throw new Error(`no animation ${JSON.stringify(wanted)}: ${names.join(', ')}`)
            await commands.executeCommand('wc3.model.sequence', {uri: key, index})
            await until(() => view.rendered.sequence === index, 'the animation shown', 30000)
            view.framesWritten = null
            const options = {format: req.format ?? 'webp', fps: req.fps ?? 15, scale: req.scale ?? 1, quality: req.quality ?? 0.9, angles: req.angles ?? 1, transparent: req.transparent ?? true}
            await commands.executeCommand('wc3.model.test', {uri: key, fit: true, camera: req.camera ?? {}, framing: true, frameBox: req.box ?? {x: 0, y: 0, w: 1, h: 1}})
            await sleep(500)
            await commands.executeCommand('wc3.model.test', {uri: key, frames: options, to: out})
            const files = await until(() => view.framesWritten, 'the frames written', 600000)
            return {files, sequence: names[index], options, said: view.rendered?.frames ?? null}
        } finally {
            // Closed again when it wasn't open before.
            if (opened) {
                for (const group of window.tabGroups.all) for (const tab of group.tabs) {
                    if (tab.input?.uri?.toString() === key && tab.input?.viewType === 'wc3.model') await window.tabGroups.close(tab)
                }
            }
        }
    }

    // Edit UI's (see the header).
    const hex = id => `0x${id.toString(16)}`
    const brief = f => ({id: hex(f.id), name: f.name ?? undefined, class: f.class, parent: f.parent ? hex(f.parent) : undefined, origin: f.origin ? `${f.origin.kind} ${f.origin.index}` : undefined, child: f.child ?? undefined, shown: uiEditor.shown(f), rect: f.rect, ...f.text ? {text: f.text} : {}})
    const full = f => ({
        ...brief(f), context: f.context, handle: handleOf(uiEditor.byId, f) ?? undefined, visible: f.visible, simple: f.simple, size: f.size, layer: f.layer ?? undefined,
        points: f.points.map(p => p.to === undefined ? p : {...p, to: uiEditor.byId.get(p.to)?.name ?? hex(p.to)}),
        textures: f.textures, model: f.model ?? undefined,
        children: uiEditor.frames.filter(c => c.parent === f.id).map(c => ({id: hex(c.id), name: c.name ?? undefined, class: c.class, origin: c.origin ? `${c.origin.kind} ${c.origin.index}` : undefined, child: c.child ?? undefined})),
    })
    const frame = which => {
        if (!uiEditor.game && !uiEditor.frames.length) throw new Error('no game: start it with ui_start (Edit UI)')
        const f = uiEditor.find(which)
        if (!f) throw new Error(`no frame ${JSON.stringify(which)} (an id 0x…, a name, Name:context, ORIGIN_FRAME_… 0, or BlzFrameGetChild(…, 7); ${uiEditor.status})`)
        return f
    }
    const ui = {
        'ui.start': async req => {
            const manifest = req.path ? path.join(path.resolve(req.path), 'wc3.bni') : undefined
            if (!manifest || !fs.existsSync(manifest)) throw new Error(`${req.path}: no wc3.bni there`)
            const r = await uiEditor.open(manifest)
            if (r?.code !== 0) throw new Error(`Test Map: ${r?.output ?? 'failed'}`)
            // The map's own interface: the game past the loading screen, its
            // frames no longer coming (the map's start makes them).
            await until(() => uiEditor.state === 'game', () => `the map's interface (${uiEditor.status})`, 300000)
            const start = Date.now()
            await until(() => uiEditor.frames.length && Date.now() - Math.max(uiEditor.treeAt, start) > 2000 || Date.now() - start > 15000, 'the frames', 20000)
            return {started: true, state: uiEditor.state, status: uiEditor.status, frames: uiEditor.frames.length}
        },
        'ui.frames': async req => {
            if (req.frame !== undefined) return {state: uiEditor.state, status: uiEditor.status, frame: full(frame(req.frame))}
            if (!uiEditor.game && !uiEditor.frames.length) throw new Error('no game: start it with ui_start (Edit UI)')
            const q = String(req.find ?? '').toLowerCase()
            const part = req.under === undefined ? null : uiEditor.under(frame(req.under).id)
            const all = uiEditor.frames.filter(f => (!part || part.has(f.id)) && (!req.shown || uiEditor.shown(f)) && (!q || [f.name, f.class, f.origin && `${f.origin.kind} ${f.origin.index}`, f.text, f.model, ...f.textures.map(t => t.file)].some(s => s && s.toLowerCase().includes(q))))
            const limit = Math.max(1, Math.min(Number(req.limit) || 300, 2000))
            const from = Math.max(0, Number(req.offset) || 0)
            const more = all.length - from - limit
            return {state: uiEditor.state, status: uiEditor.status, count: all.length, frames: all.slice(from, from + limit).map(brief), ...more > 0 ? {more, next: from + limit} : {}}
        },
        'ui.set': async req => {
            const f = frame(req.frame)
            const change = {}
            if (req.points) change.points = req.points.map(p => p.to === undefined || p.to === null ? {point: p.point, x: p.x, y: p.y} : {point: p.point, to: frame(p.to).id, toPoint: p.toPoint ?? p.point, x: p.x ?? 0, y: p.y ?? 0})
            if (req.size) change.size = req.size
            if (req.visible !== undefined) change.visible = req.visible
            if (req.text !== undefined) change.text = req.text
            if (req.model !== undefined) change.model = String(req.model)
            if (req.textures) change.textures = req.textures.map(t => ({field: String(t.field), file: String(t.file ?? '')}))
            const now = await uiEditor.set(f.id, change)
            return {frame: full(now ?? f)}
        },
        'ui.undo': async req => {
            if (req.frame !== undefined) {
                const f = frame(req.frame)
                if (!uiEditor.changes.has(f.id)) throw new Error(`${f.name ?? hex(f.id)}: not changed`)
                await uiEditor.revert(f.id)
                return {undone: 1, frame: full(uiEditor.byId.get(f.id) ?? f)}
            }
            const n = uiEditor.changes.size
            const failed = await uiEditor.revertAll()
            return {undone: n - failed.length, ...failed.length ? {failed} : {}}
        },
        'ui.shot': async req => {
            if (!uiEditor.game) throw new Error('no game: start it with ui_start (Edit UI)')
            const to = path.resolve(req.to)
            fs.rmSync(to, {force: true})
            uiEditor.game.write(JSON.stringify({cmd: 'shot', path: to}) + '\n')
            // Whole once it's as long as its header says.
            await until(() => {
                try {
                    const size = fs.statSync(to).size
                    if (size < 54) return false
                    const head = Buffer.alloc(6)
                    const fd = fs.openSync(to, 'r')
                    try { fs.readSync(fd, head, 0, 6, 0) } finally { fs.closeSync(fd) }
                    return head.readUInt32LE(2) === size
                } catch { return false }
            }, 'the game\'s picture (is it drawing?)', 30000)
            return {to, state: uiEditor.state, status: uiEditor.status}
        },
        'ui.click': async req => {
            if (req.key !== undefined) {
                await uiEditor.ask({cmd: 'key', key: String(req.key)})
                return {key: req.key, status: uiEditor.status}
            }
            let at = req.at
            if (req.frame !== undefined) {
                const f = frame(req.frame)
                const [l, b, r, t] = f.rect
                if (!uiEditor.shown(f)) throw new Error(`${f.name ?? hex(f.id)} isn't shown`)
                if (!(r > l && t > b)) throw new Error(`${f.name ?? hex(f.id)} has no place on the screen`)
                at = [(l + r) / 2, (b + t) / 2]
            }
            if (!Array.isArray(at)) throw new Error('what to click: `frame`, `at` or `key`')
            await uiEditor.ask({cmd: 'mouse', do: req.do ?? 'click', at})
            // The press and its release are some frames after.
            await sleep(500)
            return {at, status: uiEditor.status}
        },
        'ui.select': async req => {
            const f = req.frame === 0 || req.frame === null ? null : frame(req.frame)
            uiEditor.select(f?.id ?? 0, false)
            uiEditor.post({type: 'selected', id: f?.id ?? 0})
            return {selected: f ? (f.name ?? hex(f.id)) : null}
        },
        'ui.code': async () => {
            const {code} = require('./ui-editor')
            return {...code(uiEditor.byId, uiEditor.changes), changed: [...uiEditor.changes.keys()].map(id => uiEditor.byId.get(id)?.name ?? hex(id))}
        },
    }
    /** `preview` (see the header): the previews' host kept while it's open. */
    let host = null
    const preview = async req => {
        const {DRAWER, drawPreview, filesOf} = require('./previews')
        const out = path.resolve(req.out ?? os.tmpdir())
        fs.mkdirSync(out, {recursive: true})
        let model
        if (req.gamepath) {
            const root = path.resolve(req.project ?? '')
            if (!fs.existsSync(path.join(root, 'wc3.bni'))) throw new Error(`${req.project}: no wc3.bni there (the game's models are read through a project's game)`)
            model = {root, gamepath: String(req.gamepath), dress: Array.isArray(req.dress) ? req.dress : undefined}
        } else {
            const file = path.resolve(req.path ?? '')
            if (!/\.(mdx|mdl)$/i.test(file) || !fs.existsSync(file)) throw new Error(`${req.path}: no model (.mdx, .mdl) there`)
            model = {file, called: req.called && String(req.called), root: req.project && path.resolve(String(req.project))}
        }
        // (Said back: an older extension knows nothing of it.)
        const turn = model.turn = Number(req.turn) || 0
        if (!host) {
            host = await commands.executeCommand('wc3.model.previewHost', 'WC3: previews')
            host.onClose(() => (host = null))
        }
        const name = String(req.name ?? path.basename(model.file ?? model.gamepath).replace(/\.[^.]+$/, ''))
        const r = await drawPreview(host, model, {to: out, name})
        if (!r?.ok) throw new Error(r?.error ?? 'not drawn')
        host.progress({made: 0, failed: 0, n: 1, max: 1, rate: 0, left: null, paused: false, done: true, state: `last: ${name}`, now: [], log: [], still: null})
        return {...filesOf(r), frames: r.frames, turn, drawer: DRAWER}
    }
    // The World Editor's commands (see the header).
    const editorDo = async req => {
        const root = path.resolve(String(req.project ?? ''))
        const answers = await worldEditors.command(root, req.commands)
        return answers === null ? {open: false} : {open: true, answers}
    }
    const ops = {frames, preview, 'preview.drawer': async () => require('./previews').DRAWER, 'editor.do': editorDo, ...ui}
    const server = net.createServer(socket => {
        let buffer = ''
        socket.setEncoding('utf8')
        socket.on('data', chunk => {
            buffer += chunk
            let at
            while ((at = buffer.indexOf('\n')) >= 0) {
                const line = buffer.slice(0, at)
                buffer = buffer.slice(at + 1)
                let req
                try {
                    req = JSON.parse(line)
                } catch {
                    socket.write(JSON.stringify({error: 'not JSON'}) + '\n')
                    continue
                }
                const op = ops[req.op]
                if (!op) {
                    socket.write(JSON.stringify({error: `no op ${JSON.stringify(req.op)}: ${Object.keys(ops).join(', ')}`}) + '\n')
                    continue
                }
                op(req).then(r => socket.write(JSON.stringify(r) + '\n'), e => socket.write(JSON.stringify({error: e instanceof Error ? e.message : String(e)}) + '\n'))
            }
        })
        socket.on('error', () => {})
    })
    if (process.platform !== 'win32') fs.rmSync(address, {force: true})
    server.listen(address)
    server.on('error', e => console.error(`wc3 bridge: ${e.message}`))
    // Where it is, for an MCP server VS Code didn't start.
    try {
        fs.mkdirSync(pathOf(context.globalStorageUri), {recursive: true})
        fs.writeFileSync(path.join(pathOf(context.globalStorageUri), 'bridge.json'), JSON.stringify({address, pid: process.pid}))
    } catch {}
    context.subscriptions.push({
        dispose() {
            server.close()
            if (process.platform !== 'win32') fs.rmSync(address, {force: true})
            try {
                const f = path.join(pathOf(context.globalStorageUri), 'bridge.json')
                if (JSON.parse(fs.readFileSync(f, 'utf8')).address === address) fs.rmSync(f)
            } catch {}
        },
    })
    return address
}

module.exports = {registerBridge, bridgeAddress}
