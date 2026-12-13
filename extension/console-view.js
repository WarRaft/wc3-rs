'use strict'

// Console: the game's console as each unit of a project's map has it,
// without the game (`webview/fdf-view.js`, the Frames view's page): the
// portrait, the info panel, the inventory, the command card with its
// menus, from the map's object data. What's drawn is the viewer's
// process's (`wc3 model`, `editor/src/console.rs`); the map's files
// saved, it's read anew.

const crypto = require('crypto')
const path = require('path')
const {commands, window, workspace, RelativePattern, Uri, ViewColumn} = require('vscode')
const {kitHead} = require('./webview-kit')

/** `viewer::CONSOLE`. */
const CONSOLE = 19
/** `viewer::SPRITE`. */
const SPRITE = 21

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
        /** The unit picked: its place in the map's list; empty: the player's first. */
        this.unit = ''
        this.card = ''
        this.race = ''
        this.data = null
        this.asked = 0
        /** The models the page was given (the portrait, the clock), by their frame: what they are. */
        this.sprites = {}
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
        const watcher = workspace.createFileSystemWatcher(new RelativePattern(Uri.file(path.dirname(manifest)), '**/*.{bni,doo,w3u,w3t,w3a,w3q,w3i,wts,txt,slk,fdf,toc,blp,tga,dds,mdx,mdl,w3x,w3m}'))
        for (const on of [watcher.onDidChange, watcher.onDidCreate, watcher.onDidDelete]) on(changed)
        panel.webview.onDidReceiveMessage(m => this.said(m).catch(e => this.post({type: 'error', message: String(e.message ?? e)})))
        panel.onDidDispose(() => {
            clearTimeout(timer)
            watcher.dispose()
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
            const [ok, data] = await this.storage.request(CONSOLE, this.manifest, this.unit, this.card, this.race, anew ? '1' : '')
            if (n !== this.asked) return
            if (String(ok) !== '1') throw new Error(String(data))
            this.data = JSON.parse(data.toString('utf8'))
            this.unit = String(this.data.picked ?? '')
            this.post({type: 'frames', data: this.data, anew})
        } catch (e) {
            this.post({type: 'error', message: String(e.message ?? e)})
        }
    }

    async said(m) {
        switch (m.type) {
            case 'ready':
                return this.ask(true)
            case 'show':
                this.unit = m.frame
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
