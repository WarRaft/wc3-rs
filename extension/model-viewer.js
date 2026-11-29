/**
 * The model viewer (`wc3.model`): a model (a `.mdx` in its text form, MDL,
 * under the objects' scheme; or a `.mdl`) drawn as the World Editor draws
 * what a map places, turned about with the mouse, its animations played,
 * in a player's colour. The text is the one truth: the view follows it
 * as it is now, saved or not (an edit shows a moment after), and a text
 * that isn't a model is said over the last one drawn. The work is the
 * viewer's process's (`wc3 model`, `editor/src/viewer.rs`): one for the
 * window, started at the first view, its textures looked up through the
 * file's project.
 */
const path = require('path')
const crypto = require('crypto')
const {spawn} = require('child_process')
const {window, workspace, commands, Uri} = require('vscode')

/** `viewer::VIEW`, `viewer::INFO`, the editor's `OBJECTS`. */
const VIEW = 1
const INFO = 2
const OBJECTS = 134
/** The largest texture side drawn. */
const CAP = 1024

/** A frame of `kind` with parts (strings or bytes). */
function frame(kind, ...parts) {
    const bufs = parts.map(p => (typeof p === 'string' ? Buffer.from(p, 'utf8') : Buffer.from(p)))
    const body = Buffer.alloc(bufs.reduce((n, p) => n + 4 + p.length, 0))
    let at = 0
    for (const p of bufs) {
        body.writeUInt32LE(p.length, at)
        p.copy(body, at + 4)
        at += 4 + p.length
    }
    const head = Buffer.alloc(5)
    head.writeUInt32LE(body.length, 0)
    head[4] = kind
    return Buffer.concat([head, body])
}

/**
 * @param {import('vscode').ExtensionContext} context
 * @param {string} binary  the `wc3` binary
 * @param {string} OBJECTS_SCHEME
 */
function registerModelViewer(context, binary, OBJECTS_SCHEME) {
    const media = Uri.joinPath(context.extensionUri, 'webview')
    /** Open views, by their document's URI, for the tests. */
    const views = new Map()
    let child = null
    let pending = Buffer.alloc(0)
    /** The view whose INFO came last: the OBJECTS frame after it is its. */
    let answering = null
    const byId = new Map()
    let next = 0

    function process() {
        if (child) return child
        child = spawn(binary, ['model'], {stdio: ['pipe', 'pipe', 'pipe']})
        child.stdout.on('data', chunk => {
            pending = Buffer.concat([pending, chunk])
            while (pending.length >= 5) {
                const len = pending.readUInt32LE(0)
                if (pending.length < 5 + len) break
                const kind = pending[4]
                const body = pending.subarray(5, 5 + len)
                pending = pending.subarray(5 + len)
                if (kind === INFO) {
                    const idLen = body.readUInt32LE(0)
                    const id = body.toString('utf8', 4, 4 + idLen)
                    const at = 4 + idLen
                    const json = body.toString('utf8', at + 4, at + 4 + body.readUInt32LE(at))
                    answering = {view: byId.get(id), info: JSON.parse(json)}
                    byId.delete(id)
                } else if (kind === OBJECTS && answering) {
                    const {view, info} = answering
                    answering = null
                    if (view && !view.disposed) {
                        view.info = info
                        view.panel.webview.postMessage({type: 'view', info, body: new Uint8Array(body)})
                    }
                }
            }
        })
        child.stderr.on('data', d => console.error(`wc3 model: ${d}`))
        const gone = () => {
            child = null
            pending = Buffer.alloc(0)
        }
        child.on('exit', gone)
        child.on('error', e => {
            gone()
            window.showErrorMessage(`WC3: can't start the model viewer (${binary}): ${e.message}`)
        })
        return child
    }

    /** Asks for `view`'s model as its text is now. */
    function ask(view) {
        const id = String(++next)
        byId.set(id, view)
        process().stdin.write(frame(VIEW, id, view.document.uri.fsPath, String(view.sequence), String(CAP), Buffer.from(view.document.getText(), 'utf8')))
    }

    const provider = {
        resolveCustomTextEditor(document, panel) {
            const {webview} = panel
            webview.options = {enableScripts: true, localResourceRoots: [media]}
            const nonce = crypto.randomBytes(16).toString('base64')
            const asset = name => webview.asWebviewUri(Uri.joinPath(media, name))
            webview.html = `<!doctype html><html><head><meta charset="utf-8">
<meta http-equiv="Content-Security-Policy" content="default-src 'none'; style-src ${webview.cspSource} 'unsafe-inline'; font-src ${webview.cspSource}; script-src 'nonce-${nonce}'">
<link rel="stylesheet" href="${asset('fontawesome/fontawesome.min.css')}">
<style>
@font-face { font-family: "Font Awesome 6 Free"; font-style: normal; font-weight: 900; font-display: block; src: url("${asset('fontawesome/fa-solid-900.woff2')}") format("woff2"); }
.fa-solid { font-family: "Font Awesome 6 Free"; font-weight: 900; }
</style>
<link rel="stylesheet" href="${asset('model.css')}">
</head><body>
<div class="bar">
<select id="sequence" title="The animation"></select>
<button id="play" title="Play or pause"><i class="fa-solid fa-pause"></i></button>
<select id="team" title="The player's colour"></select>
<button id="frame" title="All of it in view (or a double click)"><i class="fa-solid fa-expand"></i></button>
<span id="about"></span>
<button id="text" title="The model's text (MDL)"><i class="fa-solid fa-file-lines"></i> Open as Text</button>
</div>
<div id="error" hidden></div>
<canvas id="view"></canvas>
<script nonce="${nonce}" src="${asset('editor/protocol.js')}"></script>
<script nonce="${nonce}" src="${asset('editor/camera.js')}"></script>
<script nonce="${nonce}" src="${asset('editor/light.js')}"></script>
<script nonce="${nonce}" src="${asset('editor/particles.js')}"></script>
<script nonce="${nonce}" src="${asset('editor/objects.js')}"></script>
<script nonce="${nonce}" src="${asset('model.js')}"></script>
</body></html>`
            const view = {document, panel, sequence: -1, info: null, rendered: null, disposed: false}
            views.set(document.uri.toString(), view)
            let timer = null
            const changed = workspace.onDidChangeTextDocument(e => {
                if (e.document !== document) return
                clearTimeout(timer)
                timer = setTimeout(() => ask(view), 300)
            })
            webview.onDidReceiveMessage(async msg => {
                if (msg.type === 'ready') ask(view)
                else if (msg.type === 'sequence') {
                    view.sequence = msg.index
                    ask(view)
                } else if (msg.type === 'openText') {
                    await window.showTextDocument(document, {viewColumn: panel.viewColumn, preview: false})
                } else if (msg.type === 'rendered') {
                    view.rendered = msg
                }
            })
            panel.onDidDispose(() => {
                view.disposed = true
                clearTimeout(timer)
                changed.dispose()
                views.delete(document.uri.toString())
            })
        },
    }
    context.subscriptions.push(
        window.registerCustomEditorProvider('wc3.model', provider, {supportsMultipleEditorsPerDocument: true, webviewOptions: {retainContextWhenHidden: true}}),
        // A model's text (or a .mdl) in the viewer.
        commands.registerCommand('wc3.model.open', uri => {
            const file = uri instanceof Uri ? uri : window.activeTextEditor?.document.uri
            if (!file) return
            const target = /\.mdx$/i.test(file.fsPath) ? Uri.file(file.fsPath).with({scheme: OBJECTS_SCHEME}) : Uri.file(file.fsPath)
            return commands.executeCommand('vscode.openWith', target, 'wc3.model')
        }),
        // For the tests: another animation, as the page's list picks it.
        commands.registerCommand('wc3.model.sequence', ({uri, index}) => {
            const view = views.get(uri)
            if (!view) return false
            view.sequence = index
            ask(view)
            return true
        }),
        {dispose: () => child?.kill()},
    )
    return views
}

module.exports = {registerModelViewer}
