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
 */

const fs = require('fs')
const net = require('net')
const os = require('os')
const path = require('path')
const {window, commands, Uri, ViewColumn} = require('vscode')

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
 * @param {{modelViews: Map<string, any>, objectsScheme: string}} deps
 * @returns {string} the socket's address
 */
function registerBridge(context, {modelViews, objectsScheme}) {
    const address = bridgeAddress()

    /** `frames` (see the header). */
    const frames = async req => {
        const file = path.resolve(req.path ?? '')
        if (!/\.(mdx|mdl)$/i.test(file) || !fs.existsSync(file)) throw new Error(`${req.path}: no model (.mdx, .mdl) there`)
        const out = path.resolve(req.out ?? path.dirname(file))
        fs.mkdirSync(out, {recursive: true})
        const uri = (/\.mdx$/i.test(file) ? Uri.file(file).with({scheme: objectsScheme}) : Uri.file(file))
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

    const ops = {frames}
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
        fs.mkdirSync(context.globalStorageUri.fsPath, {recursive: true})
        fs.writeFileSync(path.join(context.globalStorageUri.fsPath, 'bridge.json'), JSON.stringify({address, pid: process.pid}))
    } catch {}
    context.subscriptions.push({
        dispose() {
            server.close()
            if (process.platform !== 'win32') fs.rmSync(address, {force: true})
            try {
                const f = path.join(context.globalStorageUri.fsPath, 'bridge.json')
                if (JSON.parse(fs.readFileSync(f, 'utf8')).address === address) fs.rmSync(f)
            } catch {}
        },
    })
    return address
}

module.exports = {registerBridge, bridgeAddress}
