/**
 * The storage explorer (`wc3.storage.open`), as WhiteoutFlakes' explorer:
 * a project's game files (its game folders' archives or Reforged's
 * storage, its roots; the SD or HD ones as Reforged's graphics setting
 * says) as folders of tiles, each a picture: a texture's (the viewer's
 * process makes it small), a model's (drawn by the page with the model
 * viewer's renderer); a search over every name. A file opens read-only
 * (`wc3game:`, the game's files as a file system: a model as its text,
 * MDL, in the model viewer; a texture in the texture viewer; the rest as
 * it is), and is copied into the project (beside its `wc3.bni`, or its
 * map's root folder) to be changed.
 *
 * A `wc3game:` path is the file's as if it were in the project's folder
 * (`<project>/Units/Human/Footman/Footman.mdx`), so the viewer finds the
 * project's game files from it as from any file of the project; its query
 * says where the project is and the graphics (`?root=...&graphics=hd`).
 */
const path = require('path')
const {window, workspace, commands, Uri, EventEmitter, FileType, FileSystemError, ViewColumn} = require('vscode')
const {kitHead, nonceOf} = require('./webview-kit')
const {GAME_SCHEME, gameUri, gameFileOf, modelUri, pathOf} = require('./uris')

/**
 * @param {import('vscode').ExtensionContext} context
 * @param {{request: Function, viewModel: Function, LIST: number, READ: number, THUMB: number}} storage  the viewer's process's
 * @param {(arg: any, title: string) => Promise<string | null>} pickManifest
 */
function registerStorageExplorer(context, storage, pickManifest) {
    const media = Uri.joinPath(context.extensionUri, 'webview')
    /** Open explorers, by their project's folder, for the tests. */
    const explorers = new Map()

    const fs = {
        onDidChangeFile: new EventEmitter().event,
        watch: () => ({dispose() {}}),
        async stat(uri) {
            return {type: FileType.File, ctime: 0, mtime: 0, size: 0}
        },
        readDirectory: () => [],
        async readFile(uri) {
            const {root, graphics, name} = gameFileOf(uri)
            // A model is the viewer's text (MDL), whatever its name ends with: one
            // named .mdl may be the map's .mdx, as the game finds it.
            const asText = /\.md[xl]$/i.test(name)
            const [ok, data] = await storage.request(storage.READ, path.join(root, 'wc3.bni'), graphics, name, asText ? 'mdl' : '')
            if (ok?.toString() !== '1') throw FileSystemError.FileNotFound(`${name}: ${data?.toString() ?? 'not read'}`)
            return data
        },
        writeFile: uri => {
            throw FileSystemError.NoPermissions(uri)
        },
        delete: uri => {
            throw FileSystemError.NoPermissions(uri)
        },
        rename: uri => {
            throw FileSystemError.NoPermissions(uri)
        },
        createDirectory: uri => {
            throw FileSystemError.NoPermissions(uri)
        },
    }

    /**
     * Opens `name` of the game's files: a model in the model viewer, the
     * rest as VS Code does. A model of variations is named without its
     * number in a doodad's data (Ruins_Flower: Ruins_Flower0.mdx ...):
     * asked which, when there are several. A model of the map's own (of a
     * root) is that file, as the Explorer opens it.
     */
    async function openFile(root, graphics, name) {
        if (/\.(mdx|mdl)$/i.test(name)) {
            const read = name => storage.request(storage.READ, path.join(root, 'wc3.bni'), graphics, name, '')
            let [ok, , more] = await read(name)
            const names = ok?.toString() === '1' ? [] : (more?.toString() ?? '').split('\n').filter(Boolean)
            if (names.length) {
                const chosen = names.length === 1 ? names[0] : await window.showQuickPick(names, {title: `${name}: which variation?`})
                if (!chosen) return
                name = chosen
                ;[ok, , more] = await read(name)
            }
            if (ok?.toString() === '1' && more?.length) return commands.executeCommand('vscode.openWith', modelUri(more.toString()), 'wc3.model', {preview: false})
        }
        const uri = gameUri(root, graphics, name)
        if (/\.(mdx|mdl)$/i.test(name)) return commands.executeCommand('vscode.openWith', uri, 'wc3.model', {preview: false})
        return commands.executeCommand('vscode.open', uri, {preview: false})
    }

    /** Copies `name` into the project (beside its wc3.bni, at its path): where it went. */
    async function copyFile(root, graphics, name, to) {
        const [ok, data] = await storage.request(storage.READ, path.join(root, 'wc3.bni'), graphics, name, '')
        if (ok?.toString() !== '1') {
            window.showErrorMessage(`WC3: ${name}: ${data?.toString()}`)
            return null
        }
        const target = to ? Uri.file(to) : await window.showSaveDialog({defaultUri: Uri.file(path.join(root, ...name.split('\\'))), title: `Copy ${name} into the project`})
        if (!target) return null
        await workspace.fs.writeFile(target, data)
        window.setStatusBarMessage(`WC3: ${name} copied to ${workspace.asRelativePath(target)}`, 5000)
        return pathOf(target)
    }

    async function open(manifest) {
        const root = path.dirname(manifest)
        const known = explorers.get(root)
        if (known) {
            known.panel.reveal()
            return known
        }
        const panel = window.createWebviewPanel('wc3Storage', `Storage: ${path.basename(root)}`, ViewColumn.Active, {enableScripts: true, retainContextWhenHidden: true, localResourceRoots: [media]})
        const {webview} = panel
        const nonce = nonceOf()
        const asset = name => webview.asWebviewUri(Uri.joinPath(media, name))
        webview.html = `<!doctype html><html><head><meta charset="utf-8">
<meta http-equiv="Content-Security-Policy" content="default-src 'none'; style-src ${webview.cspSource} 'unsafe-inline'; font-src ${webview.cspSource}; img-src data: blob:; script-src 'nonce-${nonce}'">
${kitHead(webview, context.extensionUri, nonce)}
<link rel="stylesheet" href="${asset('fontawesome/fontawesome.min.css')}">
<style>
@font-face { font-family: "Font Awesome 6 Free"; font-style: normal; font-weight: 900; font-display: block; src: url("${asset('fontawesome/fa-solid-900.woff2')}") format("woff2"); }
.fa-solid { font-family: "Font Awesome 6 Free"; font-weight: 900; }
</style>
<link rel="stylesheet" href="${asset('storage.css')}">
</head><body>
<div class="bar"><b>${path.basename(root)}</b><span id="count"></span>
<label title="As Reforged's graphics setting: its SD or HD files">Graphics <select id="graphics"><option value="">The project's</option><option value="sd">SD</option><option value="hd">HD</option></select></label>
<input id="search" type="search" placeholder="Search every name (Footman, *.blp ...)">
<span class="spacer"></span><button id="copy" disabled title="The picked file into the project, to change it"><i class="fa-solid fa-copy"></i> Copy to project</button></div>
<div class="crumbs" id="crumbs"></div>
<div id="tiles"></div>
<canvas id="gl" width="192" height="192" hidden></canvas>
<script nonce="${nonce}" src="${asset('editor/protocol.js')}"></script>
<script nonce="${nonce}" src="${asset('editor/camera.js')}"></script>
<script nonce="${nonce}" src="${asset('editor/light.js')}"></script>
<script nonce="${nonce}" src="${asset('editor/particles.js')}"></script>
<script nonce="${nonce}" src="${asset('editor/objects.js')}"></script>
<script nonce="${nonce}" src="${asset('storage.js')}"></script>
</body></html>`
        const me = {panel, root, graphics: '', state: null, names: []}
        const list = async () => {
            const [names] = await storage.request(storage.LIST, manifest, me.graphics)
            me.names = names.toString('utf8').split('\n').filter(Boolean)
            webview.postMessage({type: 'names', names: me.names})
        }
        webview.onDidReceiveMessage(async msg => {
            if (msg.type === 'ready') await list()
            else if (msg.type === 'graphics') {
                me.graphics = msg.graphics
                await list()
            } else if (msg.type === 'thumb') {
                // A texture's picture (the process's), a model's drawn (the page's).
                if (/\.(blp|dds|tga)$/i.test(msg.name)) {
                    const [ok, png] = await storage.request(storage.THUMB, manifest, me.graphics, msg.name, String(msg.size ?? 96))
                    webview.postMessage({type: 'thumb', name: msg.name, png: ok?.toString() === '1' ? new Uint8Array(png) : null})
                } else {
                    const [ok, bytes] = await storage.request(storage.READ, manifest, me.graphics, msg.name, '')
                    if (ok?.toString() !== '1') return webview.postMessage({type: 'model', name: msg.name, info: null})
                    const {info, body} = await storage.viewModel(path.join(root, ...msg.name.split('\\')), bytes, me.graphics)
                    webview.postMessage({type: 'model', name: msg.name, info, body})
                }
            } else if (msg.type === 'open') await openFile(root, me.graphics, msg.name)
            else if (msg.type === 'copy') await copyFile(root, me.graphics, msg.name)
            else if (msg.type === 'state') me.state = msg
        })
        panel.onDidDispose(() => explorers.delete(root))
        explorers.set(root, me)
        return me
    }

    context.subscriptions.push(
        workspace.registerFileSystemProvider(GAME_SCHEME, fs, {isCaseSensitive: false, isReadonly: true}),
        commands.registerCommand('wc3.storage.open', async arg => {
            const manifest = typeof arg === 'string' ? arg : await pickManifest(arg, "Explore which project's game files?")
            if (manifest) return open(manifest)
            return null
        }),
        // For the tests: what the page does (`{root, ...}`), a file opened, copied.
        commands.registerCommand('wc3.storage.test', ({root, ...what}) => {
            const me = explorers.get(root)
            if (!me) return false
            me.panel.webview.postMessage({type: 'test', ...what})
            return true
        }),
        commands.registerCommand('wc3.storage.openFile', ({root, graphics, name}) => openFile(root, graphics ?? '', name)),
        commands.registerCommand('wc3.storage.copy', ({root, graphics, name, to}) => copyFile(root, graphics ?? '', name, to)),
    )
    return explorers
}

module.exports = {registerStorageExplorer}
