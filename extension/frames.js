// The game's UI frames as a tree (the view "WC3 Frames"), while the game
// started from the editor runs: wc3-run tells them (`WC3RUN_INSPECT=<port>`,
// wc3-run's src/game/inspector.rs: one JSON object a line each way). A
// frame selected here is lit in wc3-run's layers view (Test Map with
// Layers); one clicked there is selected here.

const vscode = require('vscode')
const net = require('net')

const VIEW = 'wc3.frames'

/**
 * @typedef {{point: string, to?: number, toPoint?: string, x: number, y: number}} Point
 * @typedef {{field: string, file: string}} Texture
 * @typedef {{id: number, parent: number, name: string | null, context: number, class: string, simple: boolean, visible: boolean, rect: number[], layer: number | null, points: Point[], textures: Texture[], text?: string | null, model?: string | null}} Frame
 */

/** A simple frame's draw layers (a region's `layer`), as FDF names them. */
const LAYERS = ['BACKGROUND', 'BORDER', 'ARTWORK', 'OVERLAY', 'HIGHLIGHT']

/** @implements {vscode.TreeDataProvider<Frame>} */
class Frames {
    constructor() {
        this.changed = new vscode.EventEmitter()
        this.onDidChangeTreeData = this.changed.event
        /** @type {Map<number, Frame>} */
        this.byId = new Map()
        /** @type {Map<number, Frame[]>} children by parent (0: the tops) */
        this.kids = new Map()
        /** @type {net.Socket | null} */
        this.game = null
        /** @type {net.Server | null} */
        this.server = null
        this.port = 0
        this.buffer = ''
        /** A frame the game picked, being selected here (not told back). */
        this.revealing = 0
        /** @type {vscode.TreeView<Frame> | undefined} */
        this.view = undefined
    }

    /** @param {Frame[]} frames */
    set(frames) {
        this.byId = new Map(frames.map(f => [f.id, f]))
        this.kids = new Map()
        for (const f of frames) {
            const p = this.byId.has(f.parent) ? f.parent : 0
            if (!this.kids.has(p)) this.kids.set(p, [])
            this.kids.get(p).push(f)
        }
        vscode.commands.executeCommand('setContext', 'wc3.frames', frames.length > 0)
        this.changed.fire(undefined)
    }

    /** @param {Frame} [f] */
    getChildren(f) {
        return this.kids.get(f ? f.id : 0) || []
    }

    /** @param {Frame} f */
    getParent(f) {
        return this.byId.get(f.parent)
    }

    /** @param {Frame} f */
    getTreeItem(f) {
        const has = (this.kids.get(f.id) || []).length > 0
        const region = f.layer !== null && f.layer !== undefined
        const item = new vscode.TreeItem(f.name || f.class, has ? vscode.TreeItemCollapsibleState.Collapsed : vscode.TreeItemCollapsibleState.None)
        item.id = String(f.id)
        const [l, b, r, t] = f.rect
        const size = `${round(r - l)} × ${round(t - b)}`
        const files = [...(f.textures || []).map(x => x.file), ...f.model ? [f.model] : []].map(x => x.split('\\').pop())
        const text = f.text ? `"${plain(f.text).slice(0, 40)}"` : ''
        item.description = [f.name ? f.class : '', region ? LAYERS[f.layer] : '', f.visible ? '' : 'hidden', text, size, ...files].filter(Boolean).join('  ')
        item.iconPath = new vscode.ThemeIcon(!f.visible ? 'eye-closed' : region ? (f.class === 'CSimpleFontString' ? 'symbol-string' : 'symbol-color') : f.simple ? 'symbol-field' : 'symbol-class')
        const md = new vscode.MarkdownString()
        md.appendMarkdown(`**${f.name || '(no name)'}**${f.name ? `, context ${f.context}` : ''}\n\n`)
        md.appendMarkdown(`${f.class} (${region ? `a region, layer ${LAYERS[f.layer]}` : f.simple ? 'a simple frame' : 'a frame'})${f.visible ? '' : ', hidden'}\n\n`)
        md.appendMarkdown(`left ${round(l)}, bottom ${round(b)}, right ${round(r)}, top ${round(t)}; ${size}\n\n`)
        const lines = [
            ...(f.points || []).map(p => this.setPoint(p)),
            ...(f.textures || []).map(x => `${x.field} "${x.file}",`),
            ...f.model ? [`BackgroundArt "${f.model}",`] : [],
            ...f.text ? [`Text "${f.text}",`] : [],
        ]
        if (lines.length) md.appendCodeblock(lines.join('\n'), 'fdf')
        md.appendMarkdown(`\`0x${f.id.toString(16)}\``)
        item.tooltip = md
        item.contextValue = 'wc3.frame'
        return item
    }

    /**
     * A point as FDF writes it: `SetPoint TOPLEFT, "Other", BOTTOMLEFT,
     * x, y,` (a frame with no name: its class and address).
     *
     * @param {Point} p
     */
    setPoint(p) {
        if (p.to === undefined) return `SetAbsPoint ${p.point}, ${p.x}, ${p.y},`
        const o = this.byId.get(p.to)
        const other = o?.name ? `"${o.name}"` : `${o?.class || 'unknown'} 0x${p.to.toString(16)}`
        return `SetPoint ${p.point}, ${other}, ${p.toPoint}, ${p.x}, ${p.y},`
    }

    /** Listening for the game: its env. */
    async env() {
        if (!this.server) {
            this.server = net.createServer(socket => {
                this.game?.destroy()
                this.game = socket
                this.buffer = ''
                socket.setEncoding('utf8')
                socket.on('data', d => this.received(d))
                socket.on('close', () => {
                    if (this.game !== socket) return
                    this.game = null
                    this.set([])
                })
                socket.on('error', () => {})
            })
            await new Promise(resolve => this.server.listen(0, '127.0.0.1', resolve))
            this.port = /** @type {net.AddressInfo} */ (this.server.address()).port
        }
        return {WC3RUN_INSPECT: String(this.port)}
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
            if (m.event === 'tree') this.set(m.frames || [])
            else if (m.event === 'picked') this.picked(m.id)
        }
    }

    /** A frame clicked in the layers view. */
    picked(id) {
        const f = this.byId.get(id)
        if (!f || !this.view) return
        this.revealing = id
        this.view.reveal(f, {select: true, focus: false, expand: false}).then(undefined, () => {})
    }

    /** @param {readonly Frame[]} selection */
    selected(selection) {
        const id = selection[0]?.id ?? 0
        if (id === this.revealing) {
            this.revealing = 0
            return
        }
        this.revealing = 0
        this.game?.write(JSON.stringify({cmd: 'select', id}) + '\n')
    }

    dispose() {
        this.game?.destroy()
        this.server?.close()
    }
}

/**
 * A text without the game's colour codes (`|cAARRGGBB`, `|r`).
 *
 * @param {string} text
 */
function plain(text) {
    return text.replace(/\|c[0-9a-f]{8}/gi, '').replace(/\|r/gi, '').replace(/\n/g, ' ')
}

/** @param {number} v */
function round(v) {
    return Math.round(v * 10000) / 10000
}

/**
 * The view "WC3 Frames".
 *
 * @param {vscode.ExtensionContext} context
 * @returns {Frames}
 */
function register(context) {
    const frames = new Frames()
    frames.view = vscode.window.createTreeView(VIEW, {treeDataProvider: frames, showCollapseAll: true})
    context.subscriptions.push(frames, frames.view, frames.view.onDidChangeSelection(e => frames.selected(e.selection)))
    return frames
}

module.exports = {register, Frames}
