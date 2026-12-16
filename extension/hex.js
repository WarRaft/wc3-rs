'use strict'

/**
 * The hex editor (`wc3.hex`): any file's bytes, drawn on a canvas (only
 * the rows in view, at the screen's pixel ratio: no element per byte),
 * offsets, the bytes in hex and as text; a byte picked by a click or the
 * arrows, typed over in hex or as text (an undo each, saved as the file).
 * A file another editor couldn't read opens in it with that editor's
 * error over it and what it read marked: the bytes before the one it
 * stopped at in another colour, that one in the error's (`showFailed`).
 * Save As… copies any file elsewhere (`wc3.saveAs`).
 */

const path = require('path')
const {Uri, window, workspace, commands, EventEmitter} = require('vscode')
const {pathOf} = require('./uris')

const VIEW = 'wc3.hex'

/** Errors to show over a file's bytes, by its URI: `{message, at}`. */
const failures = new Map()
/** The open hex editors, by their file's URI: what they show (the tests look). */
const shown = new Map()

/** The byte an error says it was found at (`(at byte 0x1F)`), if it says. */
function stoppedAt(message) {
    const m = /\(at byte 0x([0-9a-f]+)\)/i.exec(message)
    return m ? parseInt(m[1], 16) : null
}

/**
 * `uri` opened in the hex editor in `column`, `message` (another
 * editor's error) over it, what was read before the byte it names marked.
 */
async function showFailed(uri, message, column) {
    failures.set(uri.toString(), {message, at: stoppedAt(message)})
    await commands.executeCommand('vscode.openWith', uri, VIEW, {viewColumn: column, preview: false})
}

/** A hex document: its bytes, changed in place; the edits for undo. */
class HexDocument {
    constructor(uri, data) {
        this.uri = uri
        this.data = data
        this.saved = data.slice()
    }
    dispose() {}
}

function page(webview) {
    return `<!doctype html><html><head><meta charset="utf-8">
<meta http-equiv="Content-Security-Policy" content="default-src 'none'; style-src 'unsafe-inline'; script-src 'unsafe-inline'">
<style>
html, body { height: 100%; margin: 0; overflow: hidden; }
body { display: flex; flex-direction: column; font-family: var(--vscode-font-family); color: var(--vscode-foreground); background: var(--vscode-editor-background); }
#failed { padding: .7em 1.1em; background: var(--vscode-inputValidation-errorBackground); border-bottom: 1px solid var(--vscode-inputValidation-errorBorder); line-height: 1.45; }
#failed[hidden] { display: none; }
#failed strong { display: block; margin-bottom: .2em; }
#failed .legend { color: var(--vscode-descriptionForeground); margin-top: .3em; }
#failed .read, #failed .stop { display: inline-block; width: .9em; height: .9em; vertical-align: -.1em; border-radius: 2px; margin: 0 .3em 0 .8em; }
#main { flex: 1; display: flex; min-height: 0; }
#view { flex: 1; position: relative; outline: none; }
#side { width: 27em; flex: none; overflow: auto; border-left: 1px solid var(--vscode-panel-border); padding: .7em .9em; font-size: .92em; }
#side h3 { font-size: 1em; font-weight: 600; margin: 0 0 .5em; }
#side .count { color: var(--vscode-descriptionForeground); margin: 0 0 .7em; }
#side table { border-collapse: collapse; width: 100%; table-layout: fixed; font-family: var(--vscode-editor-font-family); font-size: var(--vscode-editor-font-size); }
#side th { text-align: left; font-weight: 600; color: var(--vscode-descriptionForeground); padding: .15em .4em .15em 0; font-family: var(--vscode-font-family); }
#side td { padding: .15em .5em .15em 0; word-break: break-all; vertical-align: top; user-select: text; }
#side col.type { width: 5.2em; }
#side td:first-child { color: var(--vscode-descriptionForeground); }
#side tr.group td { padding-top: .5em; }
#side .text { font-family: var(--vscode-editor-font-family); word-break: break-all; margin-top: .8em; user-select: text; }
canvas { position: absolute; inset: 0; }
#bar { display: flex; gap: 1.4em; padding: .3em 1.1em; border-top: 1px solid var(--vscode-panel-border); font-family: var(--vscode-editor-font-family); font-size: var(--vscode-editor-font-size); color: var(--vscode-descriptionForeground); white-space: nowrap; overflow: hidden; }
#bar input { width: 7em; background: var(--vscode-input-background); color: var(--vscode-input-foreground); border: 1px solid var(--vscode-input-border, transparent); font: inherit; padding: 0 .3em; }
</style></head><body>
<div id="failed" hidden></div>
<div id="main"><div id="view" tabindex="0"><canvas id="c"></canvas></div><aside id="side"></aside></div>
<div id="bar"><span id="at"></span><span style="margin-left:auto">Go to <input id="go" placeholder="0x0"></span></div>
<script>
const vscode = acquireVsCodeApi()
// A mistake in this script said to the host (the tests look).
window.onerror = message => vscode.postMessage({type: 'pageError', message: String(message)})
const $ = id => document.getElementById(id)
const view = $('view'), canvas = $('c'), ctx = canvas.getContext('2d')
const esc = s => String(s).replace(/[&<>"]/g, c => ({'&': '&amp;', '<': '&lt;', '>': '&gt;', '"': '&quot;'})[c])
let data = new Uint8Array(0), failure = null, readonly = false
// The picked byte (where typing goes) and, with Shift, the range's other end.
let anchor = null
let first = 0, sel = 0, nibble = 0, pane = 'hex', width = 0, height = 0
const css = getComputedStyle(document.documentElement)
const color = (name, fallback) => css.getPropertyValue(name).trim() || fallback
const font = () => (css.getPropertyValue('--vscode-editor-font-size').trim() || '13px') + ' ' + (css.getPropertyValue('--vscode-editor-font-family').trim() || 'monospace')
let cw = 8, lh = 18
const ROW = 16
const rows = () => Math.max(1, Math.ceil(data.length / ROW))
const visible = () => Math.max(1, Math.floor(height / lh) - 1)
// Columns, in characters: the offset, the hex (a gap after 8), the text.
const OFF = 0, HEX = 10, TXT = HEX + ROW * 3 + 2
const hexX = i => (HEX + i * 3 + (i >= 8 ? 1 : 0)) * cw
const txtX = i => (TXT + i) * cw
const hex2 = b => b.toString(16).toUpperCase().padStart(2, '0')

function resize() {
    const dpr = window.devicePixelRatio || 1
    width = view.clientWidth
    height = view.clientHeight
    canvas.width = Math.round(width * dpr)
    canvas.height = Math.round(height * dpr)
    canvas.style.width = width + 'px'
    canvas.style.height = height + 'px'
    ctx.setTransform(dpr, 0, 0, dpr, 0, 0)
    ctx.font = font()
    cw = ctx.measureText('0').width
    lh = Math.round(parseFloat(ctx.font) * 1.45) || 18
    draw()
}
// The screen's pixel ratio changing (another display, zoom): drawn again sharp.
const watchDpr = () => matchMedia('(resolution: ' + (window.devicePixelRatio || 1) + 'dppx)').addEventListener('change', () => { resize(); watchDpr() }, {once: true})
watchDpr()
new ResizeObserver(resize).observe(view)

function draw() {
    const fg = color('--vscode-editor-foreground', '#ccc'), dim = color('--vscode-editorLineNumber-foreground', '#666')
    const readBg = color('--vscode-diffEditor-insertedTextBackground', 'rgba(80,160,80,.25)')
    const stopBg = color('--vscode-inputValidation-errorBorder', '#be1100')
    const selBg = color('--vscode-editor-selectionBackground', '#264f78')
    ctx.clearRect(0, 0, width, height)
    ctx.font = font()
    ctx.textBaseline = 'middle'
    // The header: the columns' offsets.
    ctx.fillStyle = dim
    for (let i = 0; i < ROW; i++) ctx.fillText(hex2(i), hexX(i), lh / 2)
    const at = failure?.at
    const n = visible()
    for (let r = 0; r < n; r++) {
        const row = first + r
        if (row >= rows()) break
        const y = (r + 1) * lh
        ctx.fillStyle = dim
        ctx.fillText((row * ROW).toString(16).toUpperCase().padStart(8, '0'), OFF, y + lh / 2)
        for (let i = 0; i < ROW; i++) {
            const o = row * ROW + i
            if (o >= data.length) break
            const b = data[o]
            // What the editor read before it stopped; where it stopped.
            if (at != null && o <= at) {
                ctx.fillStyle = o === at ? stopBg : readBg
                ctx.fillRect(hexX(i) - cw * .5, y, cw * 3, lh)
                ctx.fillRect(txtX(i), y, cw, lh)
            }
            const [lo, hi] = range()
            if (o >= lo && o <= hi) {
                ctx.fillStyle = selBg
                // A range's bytes joined across their gaps (not past a row's end or the middle).
                const join = o < hi && i !== ROW - 1 && i !== 7
                ctx.fillRect(hexX(i) - 1, y + 1, cw * (join ? 3 : 2) + 2, lh - 2)
                ctx.fillRect(txtX(i), y + 1, cw, lh - 2)
            }
            if (o === sel) {
                ctx.strokeStyle = fg
                ctx.lineWidth = 1
                if (pane === 'hex') ctx.strokeRect(hexX(i) + nibble * cw - .5, y + 1.5, cw, lh - 3)
                else ctx.strokeRect(txtX(i) - .5, y + 1.5, cw, lh - 3)
            }
            ctx.fillStyle = b === 0 ? dim : fg
            ctx.fillText(hex2(b), hexX(i), y + lh / 2)
            ctx.fillText(b >= 0x20 && b < 0x7f ? String.fromCharCode(b) : '.', txtX(i), y + lh / 2)
        }
    }
    // The scrollbar.
    const total = rows()
    if (total > n) {
        const h = Math.max(24, height * n / total), y = (height - h) * first / Math.max(1, total - n)
        ctx.fillStyle = color('--vscode-scrollbarSlider-background', 'rgba(121,121,121,.4)')
        ctx.fillRect(width - 10, y, 10, h)
    }
    showStatus()
}

/** The bytes picked: the range from the anchor to the cursor, or the cursor's. */
const range = () => anchor == null ? [sel, sel] : [Math.min(anchor, sel), Math.max(anchor, sel)]

function showStatus() {
    if (!data.length) { $('at').textContent = 'empty'; $('side').textContent = ''; return }
    $('at').textContent = '0x' + sel.toString(16).toUpperCase() + ' (' + sel + ') of ' + data.length + ' bytes' + (readonly ? ' · read-only' : '')
    side()
}

// The side's table: what the bytes picked read as, each number they're
// enough for, little endian and big. A single byte: read from it on,
// as far as the file goes (8 bytes at most).
function side() {
    const [lo, hi] = range()
    const picked = hi - lo + 1
    const n = anchor == null ? Math.min(8, data.length - lo) : picked
    const v = new DataView(data.buffer, data.byteOffset + lo, Math.min(n, 8))
    const hx = o => '0x' + o.toString(16).toUpperCase()
    const num = x => typeof x === 'number' && !Number.isInteger(x) ? String(+x.toPrecision(x === Math.fround(x) ? 9 : 17)) : String(x)
    const rows = []
    const row = (name, size, get, group) => { if (n >= size) rows.push('<tr' + (group ? ' class="group"' : '') + '><td>' + name + '</td><td>' + esc(num(get(true))) + '</td><td>' + esc(num(get(false))) + '</td></tr>') }
    row('int8', 1, () => v.getInt8(0), true)
    row('uint8', 1, () => v.getUint8(0))
    row('int16', 2, le => v.getInt16(0, le), true)
    row('uint16', 2, le => v.getUint16(0, le))
    row('int32', 4, le => v.getInt32(0, le), true)
    row('uint32', 4, le => v.getUint32(0, le))
    row('float32', 4, le => v.getFloat32(0, le))
    row('int64', 8, le => v.getBigInt64(0, le), true)
    row('uint64', 8, le => v.getBigUint64(0, le))
    row('float64', 8, le => v.getFloat64(0, le))
    const text = Array.from(data.subarray(lo, lo + Math.min(n, 64)), b => b >= 0x20 && b < 0x7f ? String.fromCharCode(b) : '·').join('')
    $('side').innerHTML = '<h3>' + (anchor == null ? 'From ' + hx(lo) : picked + ' bytes selected') + '</h3>' +
        '<p class="count">' + (anchor == null ? 'Shift and a click or the arrows select a range' : hx(lo) + ' to ' + hx(hi)) + '</p>' +
        '<table><col class="type"><col><col><tr><th></th><th>Little endian</th><th>Big endian</th></tr>' + rows.join('') + '</table>' +
        '<div class="text">' + esc(text) + (n > 64 ? '…' : '') + '</div>'
}

function show(o, extend = false) {
    if (extend) anchor ??= sel
    else anchor = null
    sel = Math.max(0, Math.min(data.length - 1, o))
    const row = Math.floor(sel / ROW), n = visible()
    if (row < first) first = row
    else if (row >= first + n) first = row - n + 1
    draw()
}
const scrollTo = t => { first = Math.max(0, Math.min(rows() - visible(), Math.round(t))); draw() }

view.addEventListener('wheel', e => { e.preventDefault(); scrollTo(first + e.deltaY / lh) }, {passive: false})
let dragging = false, selecting = false
// The byte under a point (and its pane), if any.
const hit = (x, y) => {
    const r = Math.floor(y / lh) - 1
    if (r < 0) return null
    const row = first + r
    for (let k = 0; k < ROW; k++) {
        if (x >= hexX(k) - cw * .5 && x < hexX(k) + cw * 2.5) return {o: row * ROW + k, pane: 'hex', nibble: x >= hexX(k) + cw ? 1 : 0}
        if (x >= txtX(k) && x < txtX(k) + cw) return {o: row * ROW + k, pane: 'txt', nibble: 0}
    }
    return null
}
view.addEventListener('mousedown', e => {
    view.focus()
    if (e.offsetX > width - 12) return (dragging = true, drag(e))
    const h = hit(e.offsetX, e.offsetY)
    if (!h || h.o >= data.length) return
    pane = h.pane
    nibble = e.shiftKey ? 0 : h.nibble
    show(h.o, e.shiftKey)
    // Dragged: a range from here.
    selecting = true
    if (!e.shiftKey) anchor = null
})
const drag = e => scrollTo((e.offsetY / height) * rows() - visible() / 2)
view.addEventListener('mousemove', e => {
    if (dragging) return drag(e)
    if (!selecting || !(e.buttons & 1)) return
    const h = hit(e.offsetX, e.offsetY)
    if (h && h.o < data.length && h.o !== sel) {
        nibble = 0
        show(h.o, true)
    }
})
window.addEventListener('mouseup', () => { dragging = false; selecting = false })

view.addEventListener('keydown', e => {
    const n = visible()
    const move = {ArrowLeft: -1, ArrowRight: 1, ArrowUp: -ROW, ArrowDown: ROW, PageUp: -ROW * n, PageDown: ROW * n}[e.key]
    if (move) { e.preventDefault(); nibble = 0; return show(sel + move, e.shiftKey) }
    if (e.key === 'Home') { e.preventDefault(); return show(e.metaKey || e.ctrlKey ? 0 : sel - sel % ROW, e.shiftKey) }
    if (e.key === 'End') { e.preventDefault(); return show(e.metaKey || e.ctrlKey ? data.length - 1 : sel - sel % ROW + ROW - 1, e.shiftKey) }
    if (e.key === 'Escape' && anchor != null) { anchor = null; return draw() }
    // Copied: the bytes picked, in hex (from the text pane: as text).
    if ((e.metaKey || e.ctrlKey) && e.key === 'c') {
        const [lo, hi] = range(), bytes = data.subarray(lo, hi + 1)
        navigator.clipboard?.writeText(pane === 'txt' ? Array.from(bytes, b => String.fromCharCode(b)).join('') : Array.from(bytes, hex2).join(' '))
        return e.preventDefault()
    }
    if ((e.metaKey || e.ctrlKey) && e.key === 'a') { e.preventDefault(); anchor = 0; sel = data.length - 1; return draw() }
    if (e.key === 'Tab') { e.preventDefault(); pane = pane === 'hex' ? 'txt' : 'hex'; nibble = 0; return draw() }
    if (e.metaKey || e.ctrlKey || e.altKey || readonly || !data.length) return
    if (pane === 'hex' && /^[0-9a-f]$/i.test(e.key)) {
        e.preventDefault()
        const d = parseInt(e.key, 16), old = data[sel]
        const value = nibble === 0 ? (d << 4) | (old & 0xf) : (old & 0xf0) | d
        set(sel, value)
        anchor = null
        if (nibble === 0) { nibble = 1; draw() } else { nibble = 0; show(sel + 1) }
    } else if (pane === 'txt' && e.key.length === 1 && e.key.charCodeAt(0) < 0x7f) {
        e.preventDefault()
        set(sel, e.key.charCodeAt(0))
        show(sel + 1)
    }
})
const set = (offset, value) => {
    if (data[offset] === value) return
    vscode.postMessage({type: 'edit', offset, value, old: data[offset]})
    data[offset] = value
}

$('go').addEventListener('keydown', e => {
    if (e.key !== 'Enter') return
    const t = $('go').value.trim(), o = /^0x/i.test(t) ? parseInt(t, 16) : parseInt(t, 10)
    if (!isNaN(o)) { show(o); view.focus() }
})

window.addEventListener('message', ({data: m}) => {
    if (m.type === 'bytes') {
        // (A Uint8Array; a Node Buffer would come as an object.)
        data = m.data instanceof Uint8Array ? m.data : new Uint8Array(Object.values(m.data ?? {}))
        readonly = m.readonly
        failure = m.failure
        const box = $('failed')
        box.hidden = !failure
        if (failure) {
            const at = failure.at
            box.innerHTML = '<strong>' + esc(m.failedTitle) + '</strong>' + esc(failure.message) +
                (at != null ? '<div class="legend"><span class="read" style="background:' + color('--vscode-diffEditor-insertedTextBackground', 'rgba(80,160,80,.25)') + '"></span>read (0x0 to 0x' + Math.max(0, at - 1).toString(16).toUpperCase() + ', ' + at + ' of ' + data.length + ' bytes)<span class="stop" style="background:' + color('--vscode-inputValidation-errorBorder', '#be1100') + '"></span>stopped at 0x' + at.toString(16).toUpperCase() + '</div>' : '')
        }
        resize()
        if (failure?.at != null) show(Math.min(failure.at, data.length - 1))
        view.focus()
        vscode.postMessage({type: 'drawn', size: data.length, sel, rows: visible(), dpr: window.devicePixelRatio, canvas: [canvas.width, canvas.height]})
    } else if (m.type === 'set') {
        data[m.offset] = m.value
        draw()
    } else if (m.type === 'goto') show(m.offset)
    else if (m.type === 'select') {
        // (The tests: a range as Shift and the arrows make it.)
        show(m.from)
        show(m.to, true)
        vscode.postMessage({type: 'side', html: $('side').innerHTML})
    }
})
vscode.postMessage({type: 'ready'})
</script></body></html>`
}

/** @param {import('vscode').ExtensionContext} context */
function registerHex(context) {
    const changed = new EventEmitter()
    const panels = new Map()
    const provider = {
        onDidChangeCustomDocument: changed.event,
        async openCustomDocument(uri) {
            return new HexDocument(uri, await workspace.fs.readFile(uri))
        },
        async resolveCustomEditor(document, panel) {
            panel.webview.options = {enableScripts: true}
            panel.webview.html = page(panel.webview)
            panels.set(document, panel)
            panel.onDidDispose(() => { panels.delete(document); shown.delete(document.uri.toString()) })
            const key = document.uri.toString()
            panel.webview.onDidReceiveMessage(async m => {
                if (m.type === 'ready') {
                    shown.set(key, {...(shown.get(key) ?? {}), ready: true})
                    const failure = failures.get(key) ?? null
                    failures.delete(key)
                    let readonly = false
                    try {
                        readonly = !!((await workspace.fs.stat(document.uri)).permissions & 1)
                    } catch {}
                    shown.set(key, {failure, document, panel})
                    panel.webview.postMessage({type: 'bytes', data: new Uint8Array(document.data), readonly, failure, failedTitle: `Can't open ${path.basename(pathOf(document.uri))}: its bytes`})
                } else if (m.type === 'pageError') {
                    shown.set(key, {...(shown.get(key) ?? {}), pageError: m.message})
                } else if (m.type === 'side') {
                    Object.assign(shown.get(key) ?? {}, {side: m.html})
                } else if (m.type === 'drawn') {
                    Object.assign(shown.get(key) ?? {}, {drawn: m})
                } else if (m.type === 'edit') {
                    document.data[m.offset] = m.value
                    const put = v => () => {
                        document.data[m.offset] = v
                        panels.get(document)?.webview.postMessage({type: 'set', offset: m.offset, value: v})
                    }
                    changed.fire({document, label: 'Byte', undo: put(m.old), redo: put(m.value)})
                }
            })
        },
        async saveCustomDocument(document) {
            await workspace.fs.writeFile(document.uri, document.data)
            document.saved = document.data.slice()
        },
        async saveCustomDocumentAs(document, to) {
            await workspace.fs.writeFile(to, document.data)
        },
        async revertCustomDocument(document) {
            document.data = await workspace.fs.readFile(document.uri)
            panels.get(document)?.webview.postMessage({type: 'bytes', data: new Uint8Array(document.data), readonly: false, failure: null})
        },
        async backupCustomDocument(document, {destination}) {
            await workspace.fs.writeFile(destination, document.data)
            return {id: destination.toString(), delete: () => workspace.fs.delete(destination).then(undefined, () => {})}
        },
    }
    context.subscriptions.push(
        window.registerCustomEditorProvider(VIEW, provider, {webviewOptions: {retainContextWhenHidden: true}, supportsMultipleEditorsPerDocument: false}),
        commands.registerCommand('wc3.hex.open', uri => uri && commands.executeCommand('vscode.openWith', uri, VIEW)),
        // Any file (one inside a map, one no name opens too) copied to a place picked.
        commands.registerCommand('wc3.saveAs', async uri => {
            if (!uri) return null
            const home = workspace.workspaceFolders?.find(f => f.uri.scheme === 'file')?.uri
            const to = await window.showSaveDialog({defaultUri: home ? Uri.joinPath(home, path.basename(uri.path)) : Uri.file(path.basename(uri.path)), title: `Save ${path.basename(uri.path)} As`})
            if (!to) return null
            await workspace.fs.writeFile(to, await workspace.fs.readFile(uri))
            return to
        }),
    )
}

module.exports = {registerHex, showFailed, stoppedAt, shown}
