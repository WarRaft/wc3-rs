'use strict'

// Edit UI: the game started from the editor with wc3-run's layers view
// and a tab of its own ("Edit UI"): the game's frames as a tree, the
// selected one's points, size, visibility, text, textures and model, changed in the game
// as they're typed (wc3-run's `WC3RUN_INSPECT=<port>`,
// src/game/inspector.rs: one JSON object a line each way), and the code
// that makes the same changes (JASS, FDF). A frame picked in the layers
// view is selected in the tab; one selected in the tab is lit there.
// The MCP server's ui_* tools ask the same session (bridge.js).

const vscode = require('vscode')
const net = require('net')
const {kitHead, nonceOf} = require('./webview-kit')
const {takeDrops} = require('./file-drop')

/**
 * @typedef {{point: string, to?: number, toPoint?: string, x: number, y: number}} Point
 * @typedef {{field: string, file: string}} Texture
 * @typedef {{id: number, parent: number, name: string | null, context: number, origin?: {kind: string, index: number} | null, child?: number | null, class: string, simple: boolean, visible: boolean, rect: number[], size: number[], layer: number | null, points: Point[], textures: Texture[], text?: string | null, model?: string | null}} Frame
 * @typedef {{points?: Point[], size?: number[], visible?: boolean, text?: string, textures?: Texture[], model?: string}} Change
 */

/** The frame points' names (`FRAMEPOINT_*`, FDF's), by number. */
const POINTS = ['TOPLEFT', 'TOP', 'TOPRIGHT', 'LEFT', 'CENTER', 'RIGHT', 'BOTTOMLEFT', 'BOTTOM', 'BOTTOMRIGHT']

/** FDF's frame types by the game's classes (the others: their class). */
const FDF_TYPES = {
    CFrame: 'FRAME', CBackdropFrame: 'BACKDROP', CTextFrame: 'TEXT', CSpriteFrame: 'SPRITE', CModelFrame: 'MODEL',
    CButtonFrame: 'BUTTON', CGlueButtonWar3: 'GLUEBUTTON', CGlueTextButtonWar3: 'GLUETEXTBUTTON', CGlueCheckBoxWar3: 'GLUECHECKBOX',
    CHighlightFrame: 'HIGHLIGHT', CScrollBar: 'SCROLLBAR', CListBoxWar3: 'LISTBOX', CTextArea: 'TEXTAREA', CEditBox: 'EDITBOX',
    CSimpleFrame: 'SIMPLEFRAME', CSimpleButton: 'SIMPLEBUTTON', CSimpleStatusBar: 'SIMPLESTATUSBAR', CSimpleCheckbox: 'SIMPLECHECKBOX',
}

/** @param {number} v */
const num = v => String(Math.round(v * 100000) / 100000)

/** A JASS string literal. */
const jassString = s => `"${s.replace(/\\/g, '\\\\').replace(/"/g, '\\"').replace(/\n/g, '\\n')}"`

/** An FDF string literal (no escapes in FDF: a quote can't be written). */
const fdfString = s => `"${s.replace(/"/g, "'")}"`

/** The textures a frame's class has the game set (wc3-run's inspector). */
const TEXTURE_FIELDS = {CSimpleTexture: ['File'], CBackdropFrame: ['BackdropBackground', 'BackdropEdgeFile'], CSimpleButton: ['NormalTexture'], CCommandButton: ['NormalTexture']}

/**
 * How a script finds a frame: by its name, as an origin frame, or by its
 * number under its parent (`BlzFrameGetChild`); null: no way.
 *
 * @param {Map<number, Frame>} byId
 * @param {Frame | undefined} f
 * @returns {string | null}
 */
function handleOf(byId, f) {
    if (!f) return null
    if (f.name) return `BlzGetFrameByName(${jassString(f.name)}, ${f.context})`
    if (f.origin) return `BlzGetOriginFrame(${f.origin.kind}, ${f.origin.index})`
    const parent = f.child === null || f.child === undefined ? null : handleOf(byId, byId.get(f.parent))
    return parent && `BlzFrameGetChild(${parent}, ${f.child})`
}

/**
 * The code making the changes: JASS (`BlzFrame*`, what Reforged and
 * wc3-run's jass-vm have) and FDF (each changed frame's statements as
 * they are now).
 *
 * @param {Map<number, Frame>} byId
 * @param {Map<number, Change>} changes
 * @returns {{jass: string, fdf: string}}
 */
function code(byId, changes) {
    const handle = f => handleOf(byId, f)
    const label = f => f ? (f.name || (f.origin ? `${f.origin.kind} ${f.origin.index}` : '') || `a ${f.class} with no name (0x${f.id.toString(16)})`) : 'a frame gone'
    const jass = ['function ApplyUiChanges takes nothing returns nothing', '    local framehandle f']
    const fdf = []
    for (const [id, c] of changes) {
        const f = byId.get(id)
        const h = handle(f)
        jass.push(`    // ${label(f)}`)
        if (!h) jass.push('    // (no name, nor any it is in: give it a name in its FDF)')
        const put = line => jass.push(h ? `    ${line}` : `    // ${line}`)
        put(`set f = ${h ?? 'null'}`)
        if (c.points) {
            put('call BlzFrameClearAllPoints(f)')
            for (const p of c.points) {
                if (p.to === undefined) put(`call BlzFrameSetAbsPoint(f, FRAMEPOINT_${p.point}, ${num(p.x)}, ${num(p.y)})`)
                else {
                    const o = byId.get(p.to)
                    const oh = handle(o)
                    const line = `call BlzFrameSetPoint(f, FRAMEPOINT_${p.point}, ${oh ?? 'null'}, FRAMEPOINT_${p.toPoint}, ${num(p.x)}, ${num(p.y)})`
                    if (oh) put(line)
                    else jass.push(`    // ${line} (to ${label(o)})`)
                }
            }
        }
        if (c.size) put(`call BlzFrameSetSize(f, ${num(c.size[0])}, ${num(c.size[1])})`)
        if (c.visible !== undefined) put(`call BlzFrameSetVisible(f, ${c.visible})`)
        if (c.text !== undefined) put(`call BlzFrameSetText(f, ${jassString(c.text)})`)
        for (const t of c.textures ?? []) {
            // BlzFrameSetTexture: a backdrop's background, a texture's file.
            if (t.field === 'BackdropEdgeFile') jass.push(`    // BackdropEdgeFile ${jassString(t.file)}: no native sets an edge (its FDF does)`)
            else put(`call BlzFrameSetTexture(f, ${jassString(t.file)}, 0, true)`)
        }
        if (c.model !== undefined) put(`call BlzFrameSetModel(f, ${jassString(c.model)}, 0)`)
        if (!f) continue
        // FDF: the frame as it is now.
        const region = f.layer !== null && f.layer !== undefined
        const kind = region ? (f.class === 'CSimpleFontString' ? 'String' : 'Texture') : `Frame "${FDF_TYPES[f.class] ?? f.class}"`
        const lines = []
        if (f.size?.[0]) lines.push(`Width ${num(f.size[0])},`)
        if (f.size?.[1]) lines.push(`Height ${num(f.size[1])},`)
        for (const p of f.points) {
            if (p.to === undefined) lines.push(`SetAbsPoint ${p.point}, ${num(p.x)}, ${num(p.y)},`)
            else {
                const o = byId.get(p.to)
                lines.push(`${o?.name ? '' : '// '}SetPoint ${p.point}, "${o?.name ?? label(o)}", ${p.toPoint}, ${num(p.x)}, ${num(p.y)},`)
            }
        }
        // A button's NormalTexture names a Texture of its own in FDF.
        for (const t of f.textures) lines.push(t.field === 'NormalTexture' ? `// NormalTexture: a Texture with File ${fdfString(t.file)}` : `${t.field} ${fdfString(t.file)},`)
        if (f.model) lines.push(`BackgroundArt ${fdfString(f.model)},`)
        if (f.text) lines.push(`Text ${fdfString(f.text)},`)
        fdf.push(`${f.name ? '' : `// ${label(f)}\n`}${kind} "${f.name ?? ''}" {\n${lines.map(l => `    ${l}`).join('\n')}\n}`)
    }
    jass.push('    set f = null', 'endfunction')
    return {jass: changes.size ? jass.join('\n') + '\n' : '', fdf: fdf.join('\n\n') + (fdf.length ? '\n' : '')}
}

/** The session: the game, its frames, the changes made, the tab. */
class UiEditor {
    /**
     * @param {vscode.ExtensionContext} context
     * @param {(manifest: string, env: Record<string, string>) => Promise<any>} start  Test Map with this env
     */
    constructor(context, start) {
        this.context = context
        this.start = start
        /** @type {Map<number, Frame>} */
        this.byId = new Map()
        /** @type {Frame[]} */
        this.frames = []
        /** @type {Map<number, Change>} the changes made, by frame */
        this.changes = new Map()
        /** @type {Map<number, Change>} each changed frame as it was */
        this.before = new Map()
        /** @type {net.Socket | null} */
        this.game = null
        /** @type {net.Server | null} */
        this.server = null
        this.buffer = ''
        this.seq = 0
        /** @type {Map<number, (error: string | null) => void>} */
        this.waiting = new Map()
        /** @type {((frames: Frame[]) => void)[]} */
        this.treeWaiters = []
        this.selected = 0
        /** @type {vscode.WebviewPanel | undefined} */
        this.panel = undefined
        this.status = 'no game'
        /** Where the game is: '' (none yet), 'menu', 'loading', 'game'. */
        this.state = ''
        /** When the tree last changed. */
        this.treeAt = 0
    }

    /** Listening for the game: its env. */
    async env() {
        if (!this.server) {
            this.server = net.createServer(socket => {
                this.game?.destroy()
                this.game = socket
                this.buffer = ''
                this.state = ''
                this.setTree([])
                socket.setEncoding('utf8')
                socket.on('data', d => this.received(d))
                socket.on('close', () => {
                    if (this.game !== socket) return
                    this.game = null
                    this.state = ''
                    for (const w of this.waiting.values()) w('the game closed')
                    this.waiting.clear()
                    this.say('the game closed')
                })
                socket.on('error', () => {})
                this.say('the game started: its frames come')
            })
            await new Promise(resolve => this.server.listen(0, '127.0.0.1', resolve))
        }
        return {WC3RUN_INSPECT: String(/** @type {net.AddressInfo} */ (this.server.address()).port), WC3RUN_LAYERS: '1'}
    }

    /** Edit UI: the tab, then the game. */
    async open(manifest) {
        this.show()
        this.changes.clear()
        this.before.clear()
        this.post({type: 'code', ...code(this.byId, this.changes), changed: []})
        this.say('the map is built, the game starts…')
        this.manifest = manifest
        const r = await this.start(manifest, await this.env())
        if (r?.code !== 0) this.say(`Test Map failed: ${r?.output ?? ''}`.trim())
        return r
    }

    show() {
        if (this.panel) return this.panel.reveal()
        const media = vscode.Uri.joinPath(this.context.extensionUri, 'webview')
        const panel = vscode.window.createWebviewPanel('wc3.uiEditor', 'Edit UI', vscode.ViewColumn.Active, {enableScripts: true, retainContextWhenHidden: true, localResourceRoots: [media]})
        const nonce = nonceOf()
        const asset = name => panel.webview.asWebviewUri(vscode.Uri.joinPath(media, name))
        panel.webview.html = `<!doctype html><html><head><meta charset="utf-8">
<meta http-equiv="Content-Security-Policy" content="default-src 'none'; style-src ${panel.webview.cspSource}; font-src ${panel.webview.cspSource}; script-src 'nonce-${nonce}'">
${kitHead(panel.webview, this.context.extensionUri, nonce)}
<link rel="stylesheet" href="${asset('ui-editor.css')}">
</head><body><script nonce="${nonce}">window.POINTS = ${JSON.stringify(POINTS)}</script>
<script nonce="${nonce}" src="${asset('ui-editor.js')}"></script></body></html>`
        takeDrops(panel.webview, () => this.manifest)
        panel.webview.onDidReceiveMessage(m => this.message(m))
        panel.onDidDispose(() => { this.panel = undefined })
        this.panel = panel
    }

    post(m) {
        this.panel?.webview.postMessage(m)
    }

    say(status) {
        this.status = status
        this.post({type: 'status', text: status})
    }

    /** From the tab. */
    async message(m) {
        switch (m.type) {
        case 'ready':
            this.post({type: 'tree', frames: this.frames})
            this.post({type: 'status', text: this.status})
            this.post({type: 'selected', id: this.selected})
            this.post({type: 'code', ...code(this.byId, this.changes), changed: [...this.changes.keys()]})
            return
        case 'select':
            return this.select(m.id, false)
        case 'set':
            return this.set(m.id, m.change).catch(e => this.post({type: 'error', text: e.message}))
        case 'revert':
            return this.revert(m.id).catch(e => this.post({type: 'error', text: e.message}))
        case 'copy':
            await vscode.env.clipboard.writeText(m.text)
            vscode.window.setStatusBarMessage('WC3: the code copied', 2000)
            return
        }
    }

    /** @param {string} data */
    received(data) {
        this.buffer += data
        let at
        while ((at = this.buffer.indexOf('\n')) >= 0) {
            const line = this.buffer.slice(0, at)
            this.buffer = this.buffer.slice(at + 1)
            let m
            try { m = JSON.parse(line) } catch { continue }
            if (m.event === 'tree') this.setTree(m.frames || [])
            else if (m.event === 'state') {
                this.state = m.state
                this.say(this.now())
            } else if (m.event === 'picked') this.select(m.id, true)
            else if (m.event === 'dragged') this.dragged(m.id, m.change, m.was)
            else if (m.event === 'applied') {
                this.waiting.get(m.seq)?.(m.error ?? null)
                this.waiting.delete(m.seq)
            }
        }
    }

    /** What the game shows now, in words. */
    now() {
        const what = {menu: 'the menu', loading: 'a map is loading (its interface comes after)', game: 'the map is running'}[this.state] ?? 'the game starts'
        return `${what}: ${this.frames.length} frames`
    }

    /** Whether a frame is seen: it and all it's in shown. @param {Frame} f */
    shown(f) {
        for (let n = 0; f && n < 1000; n++) {
            if (!f.visible) return false
            f = this.byId.get(f.parent)
        }
        return true
    }

    /** A frame and all under it. @param {number} id @returns {Set<number>} */
    under(id) {
        const out = new Set([id])
        // A parent's before its children.
        for (const f of this.frames) if (out.has(f.parent)) out.add(f.id)
        return out
    }

    /** Something asked of the game (a click, a key), done or an error. */
    async ask(request) {
        if (!this.game) throw new Error('no game: start it with Edit UI (WC3: Edit UI)')
        const seq = ++this.seq
        const applied = new Promise(resolve => this.waiting.set(seq, resolve))
        this.game.write(JSON.stringify({...request, seq}) + '\n')
        const error = await applied
        if (error) throw new Error(error)
    }

    /** @param {Frame[]} frames */
    setTree(frames) {
        this.frames = frames
        this.byId = new Map(frames.map(f => [f.id, f]))
        this.treeAt = Date.now()
        this.say(this.now())
        this.post({type: 'tree', frames})
        if (this.changes.size) this.post({type: 'code', ...code(this.byId, this.changes), changed: [...this.changes.keys()]})
        for (const w of this.treeWaiters.splice(0)) w(frames)
    }

    /** A frame selected: here (and the layers view told), or picked there. */
    select(id, fromGame) {
        this.selected = id
        if (fromGame) this.post({type: 'selected', id})
        else this.game?.write(JSON.stringify({cmd: 'select', id}) + '\n')
    }

    /**
     * The mouse in the layers view, for the tests: a click on a frame,
     * `by` a drag of it (the window's pixels), `handle` the selected
     * one's corner or side dragged (wc3-run's `inspector::Gesture`).
     *
     * @param {number} id
     * @param {{by?: [number, number], handle?: string}} [how]
     */
    gesture(id, how = {}) {
        this.game?.write(JSON.stringify({cmd: 'gesture', id, ...how}) + '\n')
    }

    /**
     * A change made in the game; waited for till the game's tree shows it.
     *
     * @param {number} id
     * @param {Change} change
     * @returns {Promise<Frame | undefined>} the frame as it is then
     */
    async set(id, change) {
        if (!this.game) throw new Error('no game: start it with Edit UI (WC3: Edit UI)')
        const f = this.byId.get(id)
        if (!f) throw new Error(`no frame 0x${id.toString(16)}`)
        const seq = ++this.seq
        const applied = new Promise(resolve => this.waiting.set(seq, resolve))
        this.game.write(JSON.stringify({cmd: 'set', seq, id, ...change}) + '\n')
        const error = await applied
        if (error) throw new Error(error)
        // The game's tree then, and after its next frame (laid out).
        const tree = new Promise(resolve => {
            let n = 0
            const next = () => this.treeWaiters.push(() => ++n >= 2 ? resolve() : next())
            next()
        })
        this.record(id, f, change)
        await Promise.race([tree, new Promise(r => setTimeout(r, 3000))])
        this.post({type: 'code', ...code(this.byId, this.changes), changed: [...this.changes.keys()]})
        return this.byId.get(id)
    }

    /**
     * A frame dragged in the layers view (the game moved it, or resized it
     * by a corner): its points (and size) a change as the tab's are.
     *
     * @param {number} id
     * @param {{points: Point[], size?: number[]}} change
     * @param {{points: Point[], size?: number[]}} was as it was before
     */
    dragged(id, change, was) {
        const f = this.byId.get(id)
        if (!f) return
        this.record(id, {...f, points: was.points, size: was.size ?? f.size}, change)
        this.post({type: 'code', ...code(this.byId, this.changes), changed: [...this.changes.keys()]})
        this.say(`${f.name ?? f.class} ${change.size ? 'resized' : 'moved'} in the layers view`)
    }

    /**
     * A change kept: the frame as it was before its first, the change over
     * the earlier ones.
     *
     * @param {number} id
     * @param {Frame} f the frame before this change
     * @param {Change} change
     */
    record(id, f, change) {
        // As it was before the first change.
        if (!this.before.has(id)) {
            // A texture the game made (no file of its): not set back.
            const textures = (TEXTURE_FIELDS[f.class] ?? []).map(field => ({field, file: f.textures.find(t => t.field === field)?.file ?? ''}))
                .filter(t => !t.file || /[.\\/]/.test(t.file))
            this.before.set(id, {points: f.points, size: f.size, visible: f.visible, textures, ...f.text !== undefined && f.text !== null ? {text: f.text} : {}, ...f.class === 'CSpriteFrame' ? {model: f.model ?? ''} : {}})
        }
        const was = this.changes.get(id)
        // Textures by their field: a later one over an earlier.
        const textures = change.textures && [...new Map([...was?.textures ?? [], ...change.textures].map(t => [t.field, t])).values()]
        this.changes.set(id, {...was, ...change, ...textures ? {textures} : {}})
    }

    /**
     * Every change undone, the last first; those whose frame is gone
     * forgotten.
     *
     * @returns {Promise<string[]>} what couldn't be, and why
     */
    async revertAll() {
        const failed = []
        for (const id of [...this.changes.keys()].reverse()) {
            if (!this.byId.has(id)) {
                this.changes.delete(id)
                this.before.delete(id)
                continue
            }
            await this.revert(id).catch(e => failed.push(`0x${id.toString(16)}: ${e.message}`))
        }
        this.post({type: 'code', ...code(this.byId, this.changes), changed: [...this.changes.keys()]})
        return failed
    }

    /** A frame's changes undone: it set again as it was. */
    async revert(id) {
        const was = this.before.get(id)
        const changed = this.changes.get(id)
        if (!was || !changed) return
        const back = {}
        for (const k of Object.keys(changed)) if (k in was) back[k] = was[k]
        await this.set(id, back)
        this.changes.delete(id)
        this.before.delete(id)
        this.post({type: 'code', ...code(this.byId, this.changes), changed: [...this.changes.keys()]})
    }

    /**
     * A frame by its id (a number, `0x…`), its name (`Name`,
     * `Name:context`), as an origin frame (`ORIGIN_FRAME_INFO_BAR 0`), or as
     * a script finds it (`BlzGetFrameByName("Name", 0)`,
     * `BlzGetOriginFrame(ORIGIN_FRAME_INFO_BAR, 0)`,
     * `BlzFrameGetChild(<any of these>, 7)`).
     *
     * @param {string | number} which
     */
    find(which) {
        if (typeof which === 'number') return this.byId.get(which)
        const s = String(which).trim()
        let m
        if ((m = /^BlzFrameGetChild\s*\(([\s\S]*),\s*(\d+)\s*\)$/.exec(s))) {
            const parent = this.find(m[1])
            return parent && this.frames.find(f => f.parent === parent.id && f.child === Number(m[2]))
        }
        if ((m = /^BlzGetFrameByName\s*\(\s*"((?:[^"\\]|\\.)*)"\s*,\s*(\d+)\s*\)$/.exec(s))) {
            const name = m[1].replace(/\\(.)/g, '$1')
            return this.frames.find(f => f.name === name && f.context === Number(m[2]))
        }
        if ((m = /^(?:BlzGetOriginFrame\s*\(\s*)?(ORIGIN_FRAME_\w+)[\s,]*(\d+)?\s*\)?$/.exec(s))) {
            const index = Number(m[2] ?? 0)
            return this.frames.find(f => f.origin?.kind === m[1] && f.origin.index === index)
        }
        if (/^(0x[0-9a-f]+|\d+)$/i.test(s)) return this.byId.get(Number(s))
        const [name, ctx] = s.split(':')
        return this.frames.find(f => f.name === name && (ctx === undefined || f.context === Number(ctx)))
    }

    dispose() {
        this.game?.destroy()
        this.server?.close()
        this.panel?.dispose()
    }
}

/**
 * The command "WC3: Edit UI" and the session the MCP tools ask.
 *
 * @param {vscode.ExtensionContext} context
 * @param {(manifest: string, env: Record<string, string>) => Promise<any>} start  Test Map with this env
 * @param {(arg: any, title: string) => Promise<string | undefined>} pickManifest
 */
function registerUiEditor(context, start, pickManifest) {
    const editor = new UiEditor(context, start)
    context.subscriptions.push(editor, vscode.commands.registerCommand('wc3.editUi', async arg => {
        const manifest = await pickManifest(arg, 'Edit the UI of which project\'s map?')
        if (!manifest) return vscode.window.showWarningMessage('WC3: no wc3.bni in the workspace or above the active file.')
        return editor.open(manifest)
    }))
    return editor
}

module.exports = {registerUiEditor, UiEditor, code, handleOf, POINTS}
