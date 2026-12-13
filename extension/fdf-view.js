'use strict'

// Frames: an FDF file drawn beside its text as the game lays it out,
// without the game (`webview/fdf-view.js`). The text is the one truth:
// the view follows it as typed, and a frame moved or resized in it is
// the text's `SetPoint`, `Width`, `Height` changed. The definitions,
// the layout and the changes are the viewer's process's (`wc3 model`,
// `editor/src/frames.rs`, fdf-rs), textures and fonts too.

const crypto = require('crypto')
const {commands, window, workspace, Range, Selection, TextEditorRevealType, Uri, ViewColumn, WorkspaceEdit} = require('vscode')
const {kitHead} = require('./webview-kit')

/** `viewer::FRAMES`, `viewer::SPRITE`. */
const FRAMES = 17
const SPRITE = 21

/** fdf-rs's span (1-based, the end outside) in VS Code's. */
const range = ([l, c, el, ec]) => new Range(l - 1, c - 1, el - 1, ec - 1)

/** One file's view. */
class FdfView {
    /**
     * @param {import('vscode').ExtensionContext} context
     * @param {import('vscode').TextDocument} document
     * @param {{request: (kind: number, ...parts: any[]) => Promise<Buffer[]>, READ: number, THUMB: number}} storage
     * @param {() => void} closed
     */
    constructor(context, document, storage, closed) {
        this.document = document
        this.storage = storage
        this.shown = ''
        this.race = 'Human'
        this.data = null
        this.asked = 0
        /** What's known of the models given the page, by file. */
        this.sprites = {}
        const panel = this.panel = window.createWebviewPanel('wc3.fdfView', `Frames: ${document.uri.path.split('/').pop()}`, {viewColumn: ViewColumn.Beside, preserveFocus: true}, {
            enableScripts: true, retainContextWhenHidden: true, localResourceRoots: [Uri.joinPath(context.extensionUri, 'webview')],
        })
        const nonce = crypto.randomBytes(16).toString('base64')
        const at = name => panel.webview.asWebviewUri(Uri.joinPath(context.extensionUri, 'webview', name))
        panel.webview.html = `<!doctype html><html><head><meta charset="utf-8">
<meta http-equiv="Content-Security-Policy" content="default-src 'none'; img-src blob:; style-src ${panel.webview.cspSource} 'unsafe-inline'; font-src ${panel.webview.cspSource} blob: data:; script-src 'nonce-${nonce}'">
${kitHead(panel.webview, context.extensionUri, nonce)}
<link rel="stylesheet" href="${at('fdf-view.css')}"></head><body>
<div class="bar">
<label title="The file's frames: the one drawn">Frame <select id="frame"></select></label>
<label title="Whose interface: the skin's textures (UI\\war3skins.txt)">Skin <select id="race"><option>Human</option><option>Orc</option><option>NightElf</option><option>Undead</option></select></label>
<label title="Every frame's border"><input type="checkbox" id="borders" checked>Borders</label>
<span id="said"></span></div>
<div class="main"><div class="side"><div id="tree"></div><div id="info"></div></div>
<div class="stage"><canvas id="screen" tabindex="0"></canvas></div></div>
${['editor/protocol.js', 'editor/camera.js', 'editor/light.js', 'editor/particles.js', 'editor/objects.js', 'console-models.js', 'fdf-view.js'].map(f => `<script nonce="${nonce}" src="${at(f)}"></script>`).join('\n')}</body></html>`
        let timer = null
        const later = () => {
            clearTimeout(timer)
            timer = setTimeout(() => this.ask(), 150)
        }
        const subscriptions = [
            workspace.onDidChangeTextDocument(e => e.document === document && later()),
            // The frame the cursor is in, picked in the view.
            window.onDidChangeTextEditorSelection(e => {
                if (e.textEditor.document !== document || e.kind === undefined) return
                const p = e.selections[0].active
                const frame = this.data?.frames.find(f => range(f.span).contains(p))
                if (frame && frame.name !== this.shown) {
                    this.shown = frame.name
                    this.cursor = [p.line + 1, p.character + 1]
                    this.ask()
                } else this.post({type: 'cursor', at: [p.line + 1, p.character + 1]})
            }),
        ]
        panel.webview.onDidReceiveMessage(m => this.said(m).catch(e => this.post({type: 'error', message: String(e.message ?? e)})))
        panel.onDidDispose(() => {
            clearTimeout(timer)
            for (const s of subscriptions) s.dispose()
            closed()
        })
    }

    post(message) {
        this.panel.webview.postMessage(message)
    }

    async request(shown, change = '') {
        const [ok, data] = await this.storage.request(FRAMES, this.document.uri.fsPath, this.document.getText(), shown, this.race, change)
        if (String(ok) !== '1') throw new Error(String(data))
        return JSON.parse(data.toString('utf8'))
    }

    /** The text laid out now and drawn (an older answer dropped). */
    async ask() {
        const n = ++this.asked
        try {
            const data = await this.request(this.shown)
            if (n !== this.asked) return
            this.data = data
            this.shown = data.shown ?? ''
            this.post({type: 'frames', data, cursor: this.cursor})
            this.cursor = null
        } catch (e) {
            this.post({type: 'error', message: String(e.message ?? e)})
        }
    }

    async said(m) {
        switch (m.type) {
            case 'ready':
                return this.ask()
            case 'show':
                this.shown = m.frame
                return this.ask()
            case 'race':
                this.race = m.race
                return this.ask()
            case 'texture': {
                const [ok, data] = await this.storage.request(this.storage.THUMB, this.document.uri.fsPath, '', m.file, '1024')
                return this.post({type: 'texture', file: m.file, data: String(ok) === '1' ? new Uint8Array(data) : null})
            }
            case 'sprite': {
                const [ok, said, model] = await this.storage.request(SPRITE, this.document.uri.fsPath, m.sprite, m.file, '0', m.props.join(), String(m.variant), String(m.hour), '1024')
                const found = String(ok) === '1'
                const info = found ? JSON.parse(said.toString('utf8')) : {error: String(said)}
                this.sprites[m.file] = {...info, camera: !!info.camera}
                return this.post({type: 'sprite', key: m.key, info, model: found ? new Uint8Array(model) : null})
            }
            case 'font': {
                const [ok, data] = await this.storage.request(this.storage.READ, this.document.uri.fsPath, '', m.file, '')
                return this.post({type: 'font', file: m.file, data: String(ok) === '1' ? new Uint8Array(data) : null})
            }
            case 'reveal':
                return this.reveal(range(m.span))
            case 'place':
                return this.place(m.change)
            case 'undo':
            case 'redo':
                await window.showTextDocument(this.document, {viewColumn: this.column()})
                await commands.executeCommand(m.type)
                return this.panel.reveal(undefined, false)
        }
    }

    /** Where the file's text is open. */
    column() {
        return window.visibleTextEditors.find(e => e.document === this.document)?.viewColumn ?? ViewColumn.One
    }

    /** A frame's statement shown in the text, its first line picked. */
    reveal(at) {
        const editor = window.visibleTextEditors.find(e => e.document === this.document)
        if (!editor) return
        editor.selection = new Selection(at.start, at.start)
        editor.revealRange(new Range(at.start, at.start), TextEditorRevealType.InCenterIfOutsideViewport)
    }

    /** A frame's place changed: the text's statements. */
    async place(change) {
        const version = this.document.version
        const changes = await this.request(this.shown, JSON.stringify(change))
        if (this.document.version !== version) throw new Error('the text changed meanwhile')
        const edit = new WorkspaceEdit()
        for (const c of changes) edit.replace(this.document.uri, range(c.span), c.text)
        if (!await workspace.applyEdit(edit)) throw new Error('the file can\'t be changed (the game\'s own?)')
    }
}

/**
 * The command "WC3: Frames" (an `.fdf`'s view beside it).
 *
 * @param {import('vscode').ExtensionContext} context
 * @param {any} storage the viewer's process (`model-viewer.js`'s `views.storage`)
 * @returns {Map<string, FdfView>} the views open, by their files' URIs
 */
function registerFdfView(context, storage) {
    /** @type {Map<string, FdfView>} */
    const views = new Map()
    context.subscriptions.push(commands.registerCommand('wc3.fdf.view', async uri => {
        const document = uri instanceof Uri ? await workspace.openTextDocument(uri) : window.activeTextEditor?.document
        if (document?.languageId !== 'fdf') return window.showWarningMessage('WC3: open an .fdf file to see its frames.')
        const key = document.uri.toString()
        const open = views.get(key)
        if (open) return open.panel.reveal(undefined, true)
        if (!window.visibleTextEditors.some(e => e.document === document)) await window.showTextDocument(document)
        views.set(key, new FdfView(context, document, storage, () => views.delete(key)))
    }))
    return views
}

module.exports = {registerFdfView}
