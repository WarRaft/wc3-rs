'use strict'

// Console: the game's console as each unit of a project's map has it,
// without the game (`webview/fdf-view.js`, the Frames view's page): the
// portrait, the info panel, the inventory, the command card with its
// menus, from the map's object data, its frames where a function of the
// map's code puts them, those it makes with them (the bar's "Frames by"):
// that function's text is followed as it's typed, a frame moved here is
// its calls changed. What's drawn is the viewer's
// process's (`wc3 model`, `editor/src/console.rs`); the map's files
// saved, it's read anew.

const crypto = require('crypto')
const path = require('path')
const {commands, window, workspace, Position, Range, RelativePattern, Selection, TextEditorRevealType, Uri, ViewColumn, WorkspaceEdit} = require('vscode')
const {kitHead} = require('./webview-kit')

/** `viewer::CONSOLE`. */
const CONSOLE = 19
/** `viewer::SPRITE`. */
const SPRITE = 21
/** `viewer::MOVERS`. */
const MOVERS = 23

/** One project's view. */
class ConsoleView {
    /**
     * @param {import('vscode').ExtensionContext} context
     * @param {string} manifest the project's `wc3.bni`
     * @param {{request: (kind: number, ...parts: any[]) => Promise<Buffer[]>, READ: number, THUMB: number}} storage
     * @param {() => void} closed
     */
    constructor(context, manifest, storage, closed) {
        this.manifest = manifest
        this.storage = storage
        /** The unit picked: its place in the map's list; empty: the player's first. With a function's code: the one it starts with. */
        this.unit = ''
        this.card = ''
        this.race = ''
        this.data = null
        this.asked = 0
        /** The models the page was given (the portrait, the clock), by their frame: what they are. */
        this.sprites = {}
        /** The project's functions that place frames, and the one shown (its file, its name). */
        this.movers = []
        /** What the player did with the function's frames, in order (`moves::Act`): done again after it each time. */
        this.played = []
        this.following = false
        this.more = false
        this.memory = context.workspaceState
        /** @type {{file: string, name: string} | null} */
        this.mover = this.memory.get(`console.mover:${manifest}`) ?? null
        const panel = this.panel = window.createWebviewPanel('wc3.consoleView', `Console: ${path.basename(path.dirname(manifest))}`, ViewColumn.Active, {
            enableScripts: true, retainContextWhenHidden: true, localResourceRoots: [Uri.joinPath(context.extensionUri, 'webview')],
        })
        const nonce = crypto.randomBytes(16).toString('base64')
        const at = name => panel.webview.asWebviewUri(Uri.joinPath(context.extensionUri, 'webview', name))
        panel.webview.html = `<!doctype html><html><head><meta charset="utf-8">
<meta http-equiv="Content-Security-Policy" content="default-src 'none'; img-src blob:; style-src ${panel.webview.cspSource} 'unsafe-inline'; font-src ${panel.webview.cspSource} blob: data:; script-src 'nonce-${nonce}'">
${kitHead(panel.webview, context.extensionUri, nonce)}
<link rel="stylesheet" href="${at('fdf-view.css')}"></head><body>
<div class="bar">
<label title="The map's units: the one selected">Unit <select id="frame"></select></label>
<label title="Whose interface: the skin's textures (UI\\war3skins.txt)">Skin <select id="race"><option>Human</option><option>Orc</option><option>NightElf</option><option>Undead</option></select></label>
<label title="The function of the map's code whose frames are shown: those it makes, the game's it moves; moved here, its calls are changed">Frames by <select id="mover"></select></label>
<button id="code" title="The function in its file">Code</button>
<label title="The mouse is the player's: a frame under it is clicked, not picked, and the triggers the function registers for it (BlzTriggerRegisterFrameEvent) run, a unit's button of several selected; the keyboard too: Esc, the arrows, Tab (the next kind of those selected)"><input type="checkbox" id="play">Play</label>
<label title="The time goes on: the timers the function starts fire (those of 0 are fired already), what waits (TriggerSleepAction, PolledWait) goes on, life and mana come back"><input type="checkbox" id="run">Run timers</label>
<button id="next" hidden></button>
<button id="over" hidden title="What was clicked, turned and typed here forgotten: the frames as the function leaves them"></button>
<label title="Every frame's border"><input type="checkbox" id="borders">Borders</label>
<label title="The hour the clock shows (0 to 24)">Time of day <input type="number" id="hour" min="0" max="24" step="0.5" value="12"></label>
<span id="said"></span></div>
<div class="main"><div class="side"><div id="tree"></div><div id="info"></div></div>
<div class="stage"><canvas id="screen" tabindex="0"></canvas></div></div>
${['editor/protocol.js', 'editor/camera.js', 'editor/light.js', 'editor/particles.js', 'editor/objects.js', 'console-models.js', 'fdf-view.js'].map(f => `<script nonce="${nonce}" src="${at(f)}"></script>`).join('\n')}</body></html>`
        // The project's files changed: the map read anew.
        let timer = null
        const changed = uri => {
            if (/[\\/](\.git|\.wc3|node_modules|build)[\\/]/.test(uri.fsPath)) return
            clearTimeout(timer)
            timer = setTimeout(() => this.ask(true), 300)
        }
        // The code's: its functions looked for again, the one shown as its
        // text is now, saved or not.
        let listing = null
        let typing = null
        const code = workspace.createFileSystemWatcher(new RelativePattern(Uri.file(path.dirname(manifest)), '**/*.j'))
        const list = uri => {
            if (/[\\/](\.git|\.wc3|node_modules|build)[\\/]/.test(uri.fsPath)) return
            clearTimeout(listing)
            listing = setTimeout(() => {
                this.list().catch(() => {})
                // Another file's functions may be called.
                if (this.mover) this.ask()
            }, 300)
        }
        for (const on of [code.onDidChange, code.onDidCreate, code.onDidDelete]) on(list)
        const typed = workspace.onDidChangeTextDocument(e => {
            if (!this.mover || !e.contentChanges.length || !this.typedHere(e.document)) return
            clearTimeout(typing)
            typing = setTimeout(() => this.ask(), 60)
        })
        const watcher = workspace.createFileSystemWatcher(new RelativePattern(Uri.file(path.dirname(manifest)), '**/*.{bni,doo,w3u,w3t,w3a,w3q,w3i,wts,txt,slk,fdf,toc,blp,tga,dds,mdx,mdl,w3x,w3m}'))
        for (const on of [watcher.onDidChange, watcher.onDidCreate, watcher.onDidDelete]) on(changed)
        panel.webview.onDidReceiveMessage(m => this.said(m).catch(e => this.post({type: 'error', message: String(e.message ?? e)})))
        panel.onDidDispose(() => {
            for (const t of [timer, listing, typing]) clearTimeout(t)
            for (const d of [watcher, code, typed]) d.dispose()
            closed()
        })
    }

    post(message) {
        this.panel.webview.postMessage(message)
    }

    /** The console made and drawn (an older answer dropped). */
    async ask(anew = false) {
        const n = ++this.asked
        try {
            const data = await this.request(anew)
            if (n !== this.asked) return
            this.data = data
            this.unit = String(this.data.from ?? '')
            this.post({type: 'frames', data: this.data, anew})
        } catch (e) {
            this.post({type: 'error', message: String(e.message ?? e)})
        }
    }

    /** Asked again, once what's asked now is here. */
    async follow() {
        this.more = true
        if (this.following) return
        this.following = true
        try {
            while (this.more) {
                this.more = false
                await this.ask()
            }
        } finally {
            this.following = false
        }
    }

    /** The function shown: its document, as it is now. */
    async code() {
        if (!this.mover) return null
        return workspace.openTextDocument(Uri.file(this.mover.file))
    }

    /** A file of the project the function's frames are of: its code, the
     * FDF files and TOCs. */
    typedHere(document) {
        const file = document.uri.fsPath
        return document.uri.scheme === 'file' && /\.(j|fdf|toc)$/i.test(file) && !path.relative(path.dirname(this.manifest), file).startsWith('..')
    }

    /** What's drawn; with `change`, the code's edits that make it. */
    async request(anew, change = '') {
        let text = ''
        try {
            text = (await this.code())?.getText() ?? ''
        } catch {
            const gone = this.mover.file
            this.remember(null)
            throw new Error(`${gone} is gone`)
        }
        // The others as they're typed, saved or not.
        const typed = this.mover ? JSON.stringify(workspace.textDocuments.filter(d => d.isDirty && d.uri.fsPath !== this.mover?.file && this.typedHere(d)).map(d => [d.uri.fsPath, d.getText()])) : ''
        const [ok, data] = await this.storage.request(CONSOLE, this.manifest, this.unit, this.card, this.race, anew ? '1' : '', this.mover?.file ?? '', text, this.mover?.name ?? '', change, typed, JSON.stringify(this.played))
        if (String(ok) !== '1') throw new Error(String(data))
        return JSON.parse(data.toString('utf8'))
    }

    remember(mover) {
        if (mover?.file !== this.mover?.file || mover?.name !== this.mover?.name) this.played = []
        this.mover = mover
        this.memory.update(`console.mover:${this.manifest}`, mover ?? undefined)
        this.post({type: 'movers', list: this.shownMovers(), mover})
    }

    /** The functions to pick, the one shown among them (it may have no call yet). */
    shownMovers() {
        const m = this.mover
        const all = !m || this.movers.some(f => f.file === m.file && f.name === m.name) ? this.movers : [...this.movers, m]
        return all.map(f => ({file: f.file, name: f.name, at: path.relative(path.dirname(this.manifest), f.file)}))
    }

    /** The project's functions that place frames, looked for. */
    async list() {
        const [ok, data] = await this.storage.request(MOVERS, this.manifest)
        if (String(ok) !== '1') throw new Error(String(data))
        this.movers = JSON.parse(data.toString('utf8'))
        this.post({type: 'movers', list: this.shownMovers(), mover: this.mover})
    }

    /** A new function for the frames moved, in a file of the project's code. */
    async create() {
        const name = await window.showInputBox({title: 'A function for the frames moved (1 of 2): its name', value: 'ConsoleFrames', validateInput: v => /^[A-Za-z]\w*$/.test(v) ? null : 'Letters, digits and _, a letter first'})
        const root = path.dirname(this.manifest)
        const at = name && await window.showInputBox({title: 'A function for the frames moved (2 of 2): its file, in the project\'s code', value: path.join(path.dirname(this.movers[0] ? path.relative(root, this.movers[0].file) : 'src/x'), 'console.j'), prompt: 'A file that\'s there gets the function at its end'})
        if (at) await this.make(path.resolve(root, at), name)
        else this.remember(this.mover)
    }

    /** The function `name` made in `file`, and shown. */
    async make(file, name) {
        const uri = Uri.file(file)
        const there = await workspace.fs.stat(uri).then(() => true, () => false)
        const was = there ? (await workspace.openTextDocument(uri)).getText() : ''
        const [ok, data] = await this.storage.request(MOVERS, this.manifest, file, was, name)
        if (String(ok) !== '1') {
            this.remember(this.mover)
            throw new Error(String(data))
        }
        const {text, line} = JSON.parse(data.toString('utf8'))
        const edit = new WorkspaceEdit()
        if (!there) edit.createFile(uri)
        edit.replace(uri, new Range(new Position(0, 0), new Position(was.split('\n').length, 0)), text)
        if (!await workspace.applyEdit(edit)) throw new Error(`${file} can't be written`)
        const document = await workspace.openTextDocument(uri)
        await document.save()
        await this.list()
        // A library's is named with it.
        const scope = /^\s*library\s+(\w+)/.exec(text.split('\n').slice(0, line).reverse().find(l => /^\s*(end)?library\b/.test(l)) ?? '')?.[1]
        this.remember({file, name: scope ? `${scope}.${name}` : name})
        return this.ask()
    }

    /** The function's code shown beside, at a line of it (its own). */
    async reveal(line) {
        const document = await this.code()
        if (!document) return
        // A struct's method: after its struct's line.
        const [own, of] = this.mover.name.split('.').reverse()
        const lines = document.getText().split('\n')
        const struct = of ? lines.findIndex(l => new RegExp(`\\bstruct\\s+${of}\\b`).test(l)) : -1
        const at = line ?? Math.max(1, lines.findIndex((l, i) => i > struct && new RegExp(`\\b${struct < 0 ? 'function' : 'method'}\\s+${own}\\b`).test(l)) + 1)
        const open = window.visibleTextEditors.find(e => e.document === document)
        const editor = await window.showTextDocument(document, {viewColumn: open?.viewColumn ?? ViewColumn.Beside, preserveFocus: true})
        const place = new Position(at - 1, 0)
        editor.selection = new Selection(place, place)
        editor.revealRange(new Range(place, place), TextEditorRevealType.InCenterIfOutsideViewport)
    }

    /** A frame's place changed: the function's calls. */
    async place(change) {
        const document = await this.code()
        if (!document) throw new Error('say what the frames are moved by first ("Frames by" in the bar)')
        const version = document.version
        const edits = await this.request(false, JSON.stringify(change))
        if (document.version !== version) throw new Error('the code changed meanwhile')
        const edit = new WorkspaceEdit()
        for (const {span: [l, c, el, ec], text} of edits) edit.replace(document.uri, new Range(l - 1, c - 1, el - 1, ec - 1), text)
        if (!await workspace.applyEdit(edit)) throw new Error('the file can\'t be changed')
    }

    async said(m) {
        switch (m.type) {
            case 'ready':
                await this.list()
                return this.ask(true)
            case 'mover':
                if (m.make) return this.create()
                this.remember(m.name ? {file: m.file, name: m.name} : null)
                return this.ask()
            case 'code':
                return this.reveal(m.line)
            case 'place':
                return this.place(m.change)
            // Done with a frame: `act`; `more`: the last one's value goes
            // on; `quiet`: nothing waits for it, the page has shown it.
            case 'play': {
                const last = this.played.at(-1)
                if (m.act.act === 'time' && last?.act === 'time') last.value += m.act.value
                else if (m.more && last?.frame === m.act.frame && last.act === m.act.act) last.value = m.act.value
                else this.played.push(m.act)
                return m.quiet ? undefined : this.follow()
            }
            case 'follow':
                return this.follow()
            case 'over':
                this.played = []
                return this.follow()
            case 'undo':
            case 'redo': {
                const document = await this.code()
                if (!document) return
                await window.showTextDocument(document, {viewColumn: window.visibleTextEditors.find(e => e.document === document)?.viewColumn ?? ViewColumn.Beside})
                await commands.executeCommand(m.type)
                return this.panel.reveal(undefined, false)
            }
            case 'show':
                // With a function's code: selected, as the player would.
                if (!this.mover) this.unit = m.frame
                else if (this.data?.picked !== Number(m.frame) || this.data.group.length > 1) this.played.push({frame: '', act: 'select', value: Number(m.frame)})
                this.card = ''
                return this.ask()
            case 'card':
                this.card = m.card
                return this.ask()
            case 'race':
                this.race = m.race
                return this.ask()
            case 'texture': {
                const [ok, data] = await this.storage.request(this.storage.THUMB, this.manifest, '', m.file, '1024')
                return this.post({type: 'texture', file: m.file, data: String(ok) === '1' ? new Uint8Array(data) : null})
            }
            case 'sprite': {
                const [ok, said, model] = await this.storage.request(SPRITE, this.manifest, m.sprite, m.file, String(m.player ?? 0), (m.props ?? []).join(), String(m.variant ?? 0), String(m.hour ?? 12), '1024')
                const found = String(ok) === '1'
                const info = found ? JSON.parse(said.toString('utf8')) : {error: String(said)}
                this.sprites[m.sprite] = {...info, camera: !!info.camera, hour: m.hour, player: m.player}
                return this.post({type: 'sprite', key: m.key, info, model: found ? new Uint8Array(model) : null})
            }
            case 'font': {
                const [ok, data] = await this.storage.request(this.storage.READ, this.manifest, '', m.file, '')
                return this.post({type: 'font', file: m.file, data: String(ok) === '1' ? new Uint8Array(data) : null})
            }
        }
    }
}

/**
 * The command "WC3: Console of the Map's Units".
 *
 * @param {import('vscode').ExtensionContext} context
 * @param {any} storage the viewer's process (`model-viewer.js`'s `views.storage`)
 * @param {(arg: any, title: string) => Promise<string | null>} pickManifest
 * @returns {Map<string, ConsoleView>} the views open, by their projects' `wc3.bni`
 */
function registerConsoleView(context, storage, pickManifest) {
    /** @type {Map<string, ConsoleView>} */
    const views = new Map()
    context.subscriptions.push(commands.registerCommand('wc3.console.view', async arg => {
        const manifest = await pickManifest(arg, "The console of which project's map?")
        if (!manifest) return window.showWarningMessage('WC3: no project (a wc3.bni) to show the console of.')
        const open = views.get(manifest)
        if (open) return open.panel.reveal()
        views.set(manifest, new ConsoleView(context, manifest, storage, () => views.delete(manifest)))
    }))
    return views
}

module.exports = {registerConsoleView}
