'use strict'

// Screen Transitions: the transitions of wc3-run's natives
// (`ScreenTransitionName` and the rest; gl-transitions') to pick from,
// tried on two pictures of the game with their parameters, the script of
// the one set given (`webview/transitions/transitions.js`). The list, the
// shaders and the script are `wc3 transitions`'s
// (`server/src/transitions.rs`).

const {commands, env, window, workspace, Uri, ViewColumn} = require('vscode')
const {kitHead, nonceOf} = require('./webview-kit')
const {runWc3} = require('./project')

/** What was picked and set, kept between runs. */
const KEPT = 'wc3.transitions.kept'

/** One page, the window's. */
class TransitionsPage {
    /**
     * @param {import('vscode').ExtensionContext} context
     * @param {string} binary
     * @param {any} storage the viewer's process (a texture's picture)
     * @param {(arg: any, title: string) => Promise<string | null>} pickManifest
     * @param {() => void} closed
     */
    constructor(context, binary, storage, pickManifest, closed) {
        Object.assign(this, {context, binary, storage, pickManifest})
        /** The text the script goes in: the one last worked in. */
        this.editor = window.activeTextEditor
        /** @type {Promise<any> | null} */
        this.project = null
        const folder = Uri.joinPath(context.extensionUri, 'webview')
        const panel = this.panel = window.createWebviewPanel('wc3.transitions', 'Screen Transitions', ViewColumn.Active, {
            enableScripts: true, retainContextWhenHidden: true, localResourceRoots: [folder],
        })
        const nonce = nonceOf()
        const at = name => panel.webview.asWebviewUri(Uri.joinPath(folder, 'transitions', name))
        const csp = panel.webview.cspSource
        panel.webview.html = `<!doctype html><html><head><meta charset="utf-8">
<meta http-equiv="Content-Security-Policy" content="default-src 'none'; img-src blob:; style-src ${csp} 'unsafe-inline'; font-src ${csp}; script-src 'nonce-${nonce}'">
${kitHead(panel.webview, context.extensionUri, nonce)}
<link rel="stylesheet" href="${at('transitions.css')}"></head><body>
<div id="list"><div class="find"><input id="search" type="search" placeholder="Search" spellcheck="false">
<select id="tag" title="Only those with this tag"></select><span id="count"></span></div><div id="cards"></div></div>
<div id="middle"><div id="stage"><canvas id="screen"></canvas><div id="said"></div></div>
<div class="play"><button id="play" class="icon" data-hotkey="Space"><i class="fa-solid fa-pause"></i></button>
<input id="progress" type="range" min="0" max="1" step="0.001" value="0" title="How far it is"></div>
<div class="script"><div class="head"><b>Script</b><select id="language" title="The script's language"><option value="jass">JASS</option><option value="zinc">Zinc</option></select><span class="gap"></span>
<button id="copy"><i class="fa-solid fa-copy"></i> Copy</button><button id="insert" title="Into the text last worked in, where its cursor is"><i class="fa-solid fa-file-import"></i> Insert</button></div>
<pre id="code"></pre>
<p class="note">For maps run by wc3-run. <a href="https://warraft.org/post/6b2f139cae09f6282607600b">The natives</a>.</p></div></div>
<div id="side"><h1 id="name"></h1><p id="about"></p><p id="by"></p>
<div class="param"><div class="label"><span>Time, seconds</span></div><div class="value"><input id="seconds-slider" type="range" min="0.1" max="5" step="0.1"><input id="seconds" type="number" min="0" max="60" step="0.1"></div></div>
<div id="params"></div><button id="reset"><i class="fa-solid fa-rotate-left"></i> Defaults</button></div>
<script nonce="${nonce}" src="${at('transitions.js')}"></script></body></html>`
        const active = window.onDidChangeActiveTextEditor(e => {
            if (e) this.editor = e
        })
        panel.webview.onDidReceiveMessage(m => this.said(m).catch(e => this.post({type: 'error', message: String(e.message ?? e)})))
        panel.onDidDispose(() => {
            active.dispose()
            closed()
        })
    }

    post(message) {
        return this.panel.webview.postMessage(message)
    }

    async run(args, input) {
        const {code, out, err} = await runWc3(this.binary, ['transitions', ...args], {input})
        if (code) throw new Error(err.trim() || `wc3 transitions: ${code}`)
        return out
    }

    async said(m) {
        switch (m.type) {
            case 'ready': {
                // (A Buffer doesn't get to a page as bytes.)
                const picture = async name => new Uint8Array(await workspace.fs.readFile(Uri.joinPath(this.context.extensionUri, 'webview', 'transitions', name)))
                const [list, from, to] = await Promise.all([this.run([]), picture('from.jpg'), picture('to.jpg')])
                const language = this.editor?.document.languageId === 'zinc' ? 'zinc' : 'jass'
                return this.post({type: 'list', list: JSON.parse(list), from, to, language, kept: this.context.globalState.get(KEPT)})
            }
            case 'keep':
                return this.context.globalState.update(KEPT, m.kept)
            case 'code':
                try {
                    return await this.post({type: 'code', n: m.n, text: await this.run(['code'], JSON.stringify(m.asked))})
                } catch (e) {
                    return this.post({type: 'code', n: m.n, error: e.message})
                }
            case 'texture':
                return this.post({type: 'texture', path: m.path, ...await this.texture(m.path)})
            case 'copy':
                await env.clipboard.writeText(m.text)
                return window.setStatusBarMessage('Script copied', 2000)
            case 'insert':
                return this.insert(m.text)
            // What it shows (the tests in the editor).
            case 'state':
                this.state = m.state
        }
    }

    /** A texture of the project's map or the game's: its PNG, or why not. */
    async texture(path) {
        this.project ??= this.pickManifest(undefined, "The texture is of which project's map?")
        const manifest = await this.project
        if (!manifest) {
            this.project = null
            return {error: 'no project open to take it from'}
        }
        const [ok, png] = await this.storage.request(this.storage.THUMB, manifest, '', path, '1024')
        return String(ok) === '1' ? {data: new Uint8Array(png)} : {error: String(png)}
    }

    /** Where the cursor is, each line at its line's indent. */
    async insert(text) {
        const document = this.editor?.document
        if (!document || document.isClosed) return window.showWarningMessage('WC3: open the script to insert into first.')
        const shown = window.visibleTextEditors.find(e => e.document === document)
        const editor = await window.showTextDocument(document, {viewColumn: shown?.viewColumn ?? this.editor.viewColumn, preserveFocus: false})
        const line = document.lineAt(editor.selection.start.line)
        const before = line.text.slice(0, editor.selection.start.character)
        const indent = /^\s*/.exec(before)[0]
        const lines = text.trimEnd().split('\n')
        // In a line with something before the cursor: on lines of their own.
        const start = before.trim() ? `\n${/^\s*/.exec(line.text)[0]}` : ''
        await editor.edit(b => b.replace(editor.selection, start + lines.join(`\n${indent}`)))
    }
}

/**
 * The command "WC3: Screen Transitions".
 *
 * @param {import('vscode').ExtensionContext} context
 * @param {string} binary
 * @param {any} storage
 * @param {(arg: any, title: string) => Promise<string | null>} pickManifest
 */
function registerTransitions(context, binary, storage, pickManifest) {
    const shown = {page: /** @type {TransitionsPage | null} */ (null)}
    context.subscriptions.push(commands.registerCommand('wc3.transitions.open', () => {
        if (shown.page) shown.page.panel.reveal()
        else shown.page = new TransitionsPage(context, binary, storage, pickManifest, () => shown.page = null)
        return shown.page
    }))
    return shown
}

module.exports = {registerTransitions}
