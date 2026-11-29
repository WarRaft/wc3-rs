'use strict'

/**
 * Pictures: one viewer for every image (`wc3.image`, `webview/texture.js`)
 * and conversion between formats.
 *
 * The viewer opens the game's textures (BLP, DDS, TGA), the pictures
 * people draw in (PNG, JPEG, GIF, WebP, BMP, TIFF, ICO, PSD), a pathing
 * map (`.wpm`) and a shadow map (`.shd`): the extension reads the file
 * (from disk or from inside a map), the server decodes it
 * (`server/src/texture.rs`), and the page draws its mips. The file is read
 * again when it changes.
 *
 * Convert Images… (the viewer's Convert button, or the Explorer's menu on
 * any number of pictures and folders, a folder's pictures at any depth)
 * writes each picture beside itself as BLP (the game's: JPEG at a quality,
 * every mip or as many as asked), PNG, TGA or JPEG; the server converts
 * (`texture::convert`). A picture already of that format is left alone; a
 * file the conversion would write over is written over or skipped, asked
 * once. It runs with a progress that can be cancelled between pictures.
 */

const path = require('path')
const {window, workspace, commands, Uri, RelativePattern, ProgressLocation, FileType} = require('vscode')

/** Every picture the viewer opens and Convert Images… reads. */
const PICTURE = /\.(blp|dds|tga|png|jpe?g|gif|webp|bmp|tiff?|ico|psd)$/i

/** What Convert Images… writes, as its QuickPick offers them. */
const TARGETS = [
    {label: 'BLP', ext: 'blp', description: 'The game\'s textures: JPEG, with mips'},
    {label: 'PNG', ext: 'png', description: 'Lossless, with alpha'},
    {label: 'TGA', ext: 'tga', description: 'Uncompressed, with alpha'},
    {label: 'JPEG', ext: 'jpg', description: 'No alpha'},
]

/**
 * @typedef {{to?: string, quality?: number, mips?: number, existing?: 'overwrite' | 'skip'}} ConvertOptions
 *   what Convert Images… would ask; given, it isn't asked (the tests)
 */

/**
 * @param {import('vscode').ExtensionContext} context
 * @param {object} deps
 * @param {(name: string, data: Uint8Array) => Promise<any>} deps.texture  the server's decoding
 * @param {(name: string, to: string, quality: number, mips: number, data: Uint8Array) => Promise<Uint8Array>} deps.convert  the server's conversion
 * @param {string} deps.mapScheme  maps opened as folders
 * @param {(file: string) => string | null} deps.mapOf  the map a path inside one is in
 */
function registerImages(context, {texture, convert, mapScheme, mapOf}) {
    const media = Uri.joinPath(context.extensionUri, 'webview')

    /** The page, its script and style from `webview/`. */
    const html = webview => {
        const nonce = [...Array(32)].map(() => Math.floor(Math.random() * 36).toString(36)).join('')
        const asset = name => webview.asWebviewUri(Uri.joinPath(media, name))
        return `<!doctype html><html><head><meta charset="utf-8">
<meta http-equiv="Content-Security-Policy" content="default-src 'none'; style-src ${webview.cspSource}; script-src 'nonce-${nonce}'">
<link rel="stylesheet" href="${asset('texture.css')}">
</head><body>
<div id="loading" class="message"><p>Decoding…</p></div>
<div id="error" class="message" hidden><h2>Can't show this picture</h2><p id="error-text"></p></div>
<div id="viewer" hidden>
  <div class="bar">
    <div class="group" id="mips"><span class="label">Mip</span></div>
    <div class="group" id="channels"><span class="label" id="channels-label">Channels</span></div>
    <div class="group" id="background"><span class="label">Background</span></div>
    <div class="group">
      <button id="zoom-out" title="Zoom out (−)">−</button>
      <span id="zoom-value" class="zoom-value"></span>
      <button id="zoom-in" title="Zoom in (+)">+</button>
      <button id="zoom-fit" title="Fit (0)">Fit</button>
      <button id="zoom-1" title="Actual size (1)">1:1</button>
    </div>
    <div class="spacer"></div>
    <span id="info" class="info"></span>
    <button id="convert" title="Write this picture as BLP, PNG, TGA or JPEG beside it">Convert…</button>
    <button id="save" title="Save this mip as PNG">Save PNG</button>
  </div>
  <div id="stage" class="stage">
    <div id="frame" class="frame checker"><canvas id="canvas"></canvas></div>
    <div id="missing" class="message" hidden><p id="missing-text"></p></div>
  </div>
  <div class="status">
    <span id="pixel" class="pixel" hidden>
      <span id="pos"></span><span id="swatch" class="swatch"></span><span id="rgba"></span><span id="hex"></span>
    </span>
  </div>
</div>
<script nonce="${nonce}" src="${asset('texture.js')}"></script>
</body></html>`
    }

    /** Saves a mip's PNG (encoded by the page), next to the picture or its map. */
    const saveMip = async (uri, mip, png) => {
        const base = path.posix.basename(uri.path).replace(/\.[^.]+$/, '')
        const name = mip ? `${base}_mip${mip}.png` : `${base}.png`
        const file = uri.scheme === mapScheme ? mapOf(uri.fsPath) : uri.scheme === 'file' ? uri.fsPath : null
        const target = await window.showSaveDialog({
            defaultUri: file ? Uri.file(path.join(path.dirname(file), name)) : undefined,
            filters: {'PNG image': ['png']},
        })
        if (!target) return
        await workspace.fs.writeFile(target, png)
        window.setStatusBarMessage(`Saved ${workspace.asRelativePath(target)}`, 3000)
    }

    const editor = {
        openCustomDocument: uri => ({uri, dispose() {}}),
        resolveCustomEditor(document, panel) {
            const {uri} = document
            const {webview} = panel
            webview.options = {enableScripts: true, localResourceRoots: [media]}
            const ext = path.posix.extname(uri.path).slice(1).toLowerCase()
            const icon = ['wpm', 'tga', 'shd', 'blp'].includes(ext) ? ext : 'blp'
            panel.iconPath = Uri.joinPath(context.extensionUri, 'icons', `${icon}.svg`)
            webview.html = html(webview)

            const load = async () => {
                try {
                    const data = await workspace.fs.readFile(uri)
                    webview.postMessage({type: 'texture', size: data.length, texture: await texture(uri.fsPath, data)})
                } catch (e) {
                    webview.postMessage({type: 'error', message: e instanceof Error ? e.message : String(e)})
                }
            }
            const dir = uri.with({path: path.posix.dirname(uri.path)})
            const watcher = workspace.createFileSystemWatcher(new RelativePattern(dir, path.posix.basename(uri.path)))
            const fail = e => window.showErrorMessage(`WC3: ${e instanceof Error ? e.message : e}`)
            const subscriptions = [
                watcher,
                watcher.onDidChange(load),
                watcher.onDidCreate(load),
                webview.onDidReceiveMessage(msg => {
                    if (msg.type === 'ready') load()
                    else if (msg.type === 'save') saveMip(uri, msg.mip, msg.png).catch(fail)
                    else if (msg.type === 'convert') commands.executeCommand('wc3.image.convert', uri).then(undefined, fail)
                }),
            ]
            panel.onDidDispose(() => subscriptions.forEach(d => d.dispose()))
        },
    }

    /** The pictures in `uris`: files as they are, folders' at any depth. */
    const pictures = async uris => {
        const out = []
        const walk = async uri => {
            const stat = await workspace.fs.stat(uri)
            if (stat.type & FileType.Directory) {
                for (const [name] of await workspace.fs.readDirectory(uri)) await walk(Uri.joinPath(uri, name))
            } else if (PICTURE.test(uri.path)) out.push(uri)
        }
        for (const uri of uris) await walk(uri)
        const seen = new Set()
        return out.filter(u => !seen.has(u.toString()) && seen.add(u.toString()))
    }

    const exists = async uri => {
        try {
            await workspace.fs.stat(uri)
            return true
        } catch {
            return false
        }
    }

    /**
     * Convert Images… (see the header). `uri` and `uris` as the Explorer
     * gives them (the one clicked, all selected); none: the active editor's.
     * @param {import('vscode').Uri} [uri]
     * @param {import('vscode').Uri[]} [uris]
     * @param {ConvertOptions} [given]
     * @returns {Promise<{converted: string[], skipped: string[], failed: string[]} | undefined>}
     */
    const convertImages = async (uri, uris, given = {}) => {
        const chosen = uris?.length ? uris : uri ? [uri] : []
        if (!chosen.length) {
            window.showInformationMessage('WC3: pick pictures or folders in the Explorer to convert.')
            return undefined
        }
        const files = await pictures(chosen)
        if (!files.length) {
            window.showInformationMessage('WC3: there are no pictures there (BLP, DDS, TGA, PNG, JPEG, GIF, WebP, BMP, TIFF, ICO, PSD).')
            return undefined
        }
        const one = files.length === 1 ? path.posix.basename(files[0].path) : `${files.length} pictures`
        const target = given.to
            ? TARGETS.find(t => t.ext === given.to)
            : await window.showQuickPick(TARGETS, {title: `Convert ${one} to`, placeHolder: 'Each written beside itself'})
        if (!target) return undefined
        let quality = given.quality ?? 85
        if (given.quality === undefined && (target.ext === 'blp' || target.ext === 'jpg')) {
            const typed = await window.showInputBox({
                title: `${target.label}: JPEG quality`,
                value: '85',
                prompt: '1 to 100: higher looks better and takes more room',
                validateInput: v => /^\d+$/.test(v) && +v >= 1 && +v <= 100 ? null : 'A number from 1 to 100',
            })
            if (typed === undefined) return undefined
            quality = +typed
        }
        let mips = given.mips ?? 0
        if (given.mips === undefined && target.ext === 'blp') {
            const picked = await window.showQuickPick([
                {label: 'Every mip', mips: 0, description: 'Down to 1×1: what the game draws far away'},
                {label: 'Base only', mips: 1, description: 'Icons, the interface, loading screens'},
                ...[2, 3, 4, 5, 6, 7, 8].map(n => ({label: `${n} mips`, mips: n, description: ''})),
            ], {title: 'BLP: mips'})
            if (!picked) return undefined
            mips = picked.mips
        }

        const todo = files
            .filter(f => path.posix.extname(f.path).slice(1).toLowerCase().replace('jpeg', 'jpg') !== target.ext)
            .map(from => ({from, to: from.with({path: from.path.replace(/\.[^./]+$/, `.${target.ext}`)})}))
        const result = {converted: [], skipped: files.filter(f => !todo.some(t => t.from === f)).map(f => f.fsPath), failed: []}
        const taken = []
        for (const t of todo) if (await exists(t.to)) taken.push(t)
        let existing = given.existing
        if (taken.length && !existing) {
            const names = taken.slice(0, 3).map(t => path.posix.basename(t.to.path)).join(', ') + (taken.length > 3 ? ` and ${taken.length - 3} more` : '')
            const answer = await window.showWarningMessage(`${names} already there.`, {modal: true}, 'Overwrite', 'Skip Them')
            if (!answer) return undefined
            existing = answer === 'Overwrite' ? 'overwrite' : 'skip'
        }

        await window.withProgress({location: ProgressLocation.Notification, title: `Converting to ${target.label}`, cancellable: true}, async (progress, token) => {
            for (const [i, {from, to}] of todo.entries()) {
                if (token.isCancellationRequested) break
                progress.report({message: `${i + 1}/${todo.length} ${path.posix.basename(from.path)}`, increment: 100 / todo.length})
                if (existing === 'skip' && taken.some(t => t.to.toString() === to.toString())) {
                    result.skipped.push(from.fsPath)
                    continue
                }
                try {
                    const data = await workspace.fs.readFile(from)
                    await workspace.fs.writeFile(to, await convert(from.fsPath, target.ext, quality, mips, data))
                    result.converted.push(to.fsPath)
                } catch (e) {
                    result.failed.push(`${workspace.asRelativePath(from)}: ${e instanceof Error ? e.message : e}`)
                }
            }
        })
        const said = `${result.converted.length} converted to ${target.label}` + (result.skipped.length ? `, ${result.skipped.length} left alone` : '')
        if (result.failed.length) window.showWarningMessage(`WC3: ${said}, ${result.failed.length} failed: ${result.failed.slice(0, 3).join('; ')}`)
        else window.setStatusBarMessage(`WC3: ${said}`, 5000)
        return result
    }

    context.subscriptions.push(
        window.registerCustomEditorProvider('wc3.image', editor, {supportsMultipleEditorsPerDocument: true}),
        commands.registerCommand('wc3.image.convert', convertImages),
    )
}

module.exports = {registerImages, PICTURE}
