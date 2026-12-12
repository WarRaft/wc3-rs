// The game's UI frames as a tree (the view "WC3 Frames"), while the game
// started from the editor runs: wc3-run tells them (`WC3RUN_INSPECT=<port>`,
// wc3-run's src/game/inspector.rs: one JSON object a line each way). A
// frame selected here is lit in wc3-run's layers view (Test Map with
// Layers); one clicked there is selected here.

const vscode = require('vscode')
const net = require('net')

const VIEW = 'wc3.frames'

/**
 * @typedef {{id: number, parent: number, name: string | null, context: number, class: string, simple: boolean, visible: boolean, rect: number[]}} Frame
 */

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
        const item = new vscode.TreeItem(f.name || f.class, has ? vscode.TreeItemCollapsibleState.Collapsed : vscode.TreeItemCollapsibleState.None)
        item.id = String(f.id)
        const [l, b, r, t] = f.rect
        const size = `${round(r - l)} × ${round(t - b)}`
        item.description = [f.name ? f.class : '', f.visible ? '' : 'hidden', size].filter(Boolean).join('  ')
        item.iconPath = new vscode.ThemeIcon(f.visible ? (f.simple ? 'symbol-field' : 'symbol-class') : 'eye-closed')
        const md = new vscode.MarkdownString()
        md.appendMarkdown(`**${f.name || '(no name)'}**${f.name ? `, context ${f.context}` : ''}\n\n`)
        md.appendMarkdown(`${f.class} (${f.simple ? 'a simple frame' : 'a frame'})${f.visible ? '' : ', hidden'}\n\n`)
        md.appendMarkdown(`left ${round(l)}, bottom ${round(b)}, right ${round(r)}, top ${round(t)}; ${size}\n\n`)
        md.appendMarkdown(`\`0x${f.id.toString(16)}\``)
        item.tooltip = md
        item.contextValue = 'wc3.frame'
        return item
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
