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
 *   textures beside it), `{project, gamepath}` the game's of a project;
 *   drawn out of sight (a panel "WC3: previews" beside, kept for the
 *   next), `{still, animation}` written in `out` (named `name`).
 * - `editor.do`: `{project, commands}` the World Editor's commands (MCP
 *   `editor_do`, the editor's `commands.rs`) run in the editor open on the
 *   project, the page showing what they change: `{answers}` (JSON text);
 *   `{open: false}` when none is open (the MCP server runs them itself).
 * - `ui.start`, `ui.frames`, `ui.set`, `ui.select`, `ui.code`: Edit UI's
 *   session (ui-editor.js): the game started with it, its frames, a
 *   change made in the game, a frame lit in the layers view, the code of
 *   the changes. A frame is named by its id (a number, `0x…`) or name
 *   (`Name`, `Name:context`).
 */

const fs = require('fs')
const net = require('net')
const os = require('os')
const path = require('path')
const {window, commands, Uri, ViewColumn} = require('vscode')
const {modelUri, pathOf} = require('./uris')

const sleep = ms => new Promise(r => setTimeout(r, ms))

/** Waits for `what` to be truthy (and gives it back), or fails saying `why`. */
async function until(what, why, ms) {
    const end = Date.now() + ms
    for (;;) {
        const v = await what()
        if (v) return v
        if (Date.now() > end) throw new Error(`timed out: ${why}`)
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
    const brief = f => ({id: hex(f.id), name: f.name ?? undefined, class: f.class, parent: f.parent ? hex(f.parent) : undefined, visible: f.visible, rect: f.rect, ...f.text ? {text: f.text} : {}})
    const full = f => ({
        ...brief(f), context: f.context, origin: f.origin ? `BlzGetOriginFrame(${f.origin.kind}, ${f.origin.index})` : undefined, simple: f.simple, size: f.size, layer: f.layer ?? undefined,
        points: f.points.map(p => p.to === undefined ? p : {...p, to: uiEditor.byId.get(p.to)?.name ?? hex(p.to)}),
        textures: f.textures, model: f.model ?? undefined,
        children: uiEditor.frames.filter(c => c.parent === f.id).map(c => c.name ?? `${c.origin ? `${c.origin.kind} ${c.origin.index}` : c.class} ${hex(c.id)}`),
    })
    const frame = which => {
        if (!uiEditor.game && !uiEditor.frames.length) throw new Error('no game: start it with ui_start (Edit UI)')
        const f = uiEditor.find(which)
        if (!f) throw new Error(`no frame ${JSON.stringify(which)} (an id, 0x…, or a name, Name:context)`)
        return f
    }
    const ui = {
        'ui.start': async req => {
            const manifest = req.project ? path.join(path.resolve(req.project), 'wc3.bni') : undefined
            if (!manifest || !fs.existsSync(manifest)) throw new Error(`${req.project}: no wc3.bni there`)
            const r = await uiEditor.open(manifest)
            if (r?.code !== 0) throw new Error(`Test Map: ${r?.output ?? 'failed'}`)
            await until(() => uiEditor.frames.length > 0, 'the game\'s frames', 120000)
            return {started: true, frames: uiEditor.frames.length}
        },
        'ui.frames': async req => {
            if (req.frame !== undefined) return {status: uiEditor.status, frame: full(frame(req.frame))}
            if (!uiEditor.game && !uiEditor.frames.length) throw new Error('no game: start it with ui_start (Edit UI)')
            const q = String(req.find ?? '').toLowerCase()
            const all = uiEditor.frames.filter(f => (!req.shown || f.visible) && (!q || [f.name, f.class, f.text, f.model, ...f.textures.map(t => t.file)].some(s => s && s.toLowerCase().includes(q))))
            const limit = Math.max(1, Math.min(Number(req.limit) || 300, 2000))
            return {status: uiEditor.status, count: all.length, frames: all.slice(0, limit).map(brief), ...all.length > limit ? {more: all.length - limit} : {}}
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
        const {drawPreview, filesOf} = require('./previews')
        const out = path.resolve(req.out ?? os.tmpdir())
        fs.mkdirSync(out, {recursive: true})
        let model
        if (req.gamepath) {
            const root = path.resolve(req.project ?? '')
            if (!fs.existsSync(path.join(root, 'wc3.bni'))) throw new Error(`${req.project}: no wc3.bni there (the game's models are read through a project's game)`)
            model = {root, gamepath: String(req.gamepath)}
        } else {
            const file = path.resolve(req.path ?? '')
            if (!/\.(mdx|mdl)$/i.test(file) || !fs.existsSync(file)) throw new Error(`${req.path}: no model (.mdx, .mdl) there`)
            model = {file}
        }
        if (!host) {
            host = await commands.executeCommand('wc3.model.previewHost', 'WC3: previews')
            host.onClose(() => (host = null))
        }
        const name = String(req.name ?? path.basename(model.file ?? model.gamepath).replace(/\.[^.]+$/, ''))
        const r = await drawPreview(host, model, {to: out, name})
        if (!r?.ok) throw new Error(r?.error ?? 'not drawn')
        host.progress({made: 0, failed: 0, n: 1, max: 1, rate: 0, left: null, paused: false, done: true, state: `last: ${name}`, now: [], log: [], still: null})
        return {...filesOf(r), frames: r.frames}
    }
    // The World Editor's commands (see the header).
    const editorDo = async req => {
        const root = path.resolve(String(req.project ?? ''))
        const answers = await worldEditors.command(root, req.commands)
        return answers === null ? {open: false} : {open: true, answers}
    }
    const ops = {frames, preview, 'editor.do': editorDo, ...ui}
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
